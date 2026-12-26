//! UI-thread handle that talks to the mpv worker.

use crystal_player_domain::{MediaItem, MediaSource, MediaTrack, PlaybackState};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tracing::{debug, info};

use super::worker::{CachedSnapshot, EngineCommand, WorkerEndpoints, spawn_worker};
use crate::{EngineError, MediaEngine, PlayerEvent, VideoTarget};

/// Threaded libmpv engine implementing [`MediaEngine`].
///
/// All libmpv calls run on a dedicated worker. This handle caches snapshot
/// state for getters and uses synchronous request/response for mutating ops.
pub struct MpvEngine {
    cmd_tx: Sender<EngineCommand>,
    event_rx: Receiver<PlayerEvent>,
    cache: Arc<Mutex<CachedSnapshot>>,
    join: Option<JoinHandle<()>>,
    /// Reply receiver for a non-blocking SetVideoTarget command.
    video_target_pending: Option<Receiver<Result<(), EngineError>>>,
    /// Reply receiver for a non-blocking Load command.
    load_pending: Option<Receiver<Result<(), EngineError>>>,
    /// Shared cancellation flag checked by the worker's load wait loop.
    load_cancel: Arc<AtomicBool>,
}

impl MpvEngine {
    /// Starts the media worker and initializes libmpv (audio-first).
    pub fn new() -> Result<Self, EngineError> {
        info!("starting threaded mpv engine");
        let WorkerEndpoints {
            cmd_tx,
            event_rx,
            cache,
            join,
            load_cancel,
        } = spawn_worker()?;

        Ok(Self {
            cmd_tx,
            event_rx,
            cache,
            join,
            video_target_pending: None,
            load_pending: None,
            load_cancel,
        })
    }

    fn call(
        &self,
        build: impl FnOnce(SyncSender<Result<(), EngineError>>) -> EngineCommand,
    ) -> Result<(), EngineError> {
        let (reply_tx, reply_rx) = sync_channel(1);
        self.cmd_tx
            .send(build(reply_tx))
            .map_err(|_| EngineError::PlaybackFailed("mpv worker is not running".into()))?;
        reply_rx
            .recv()
            .map_err(|_| EngineError::PlaybackFailed("mpv worker dropped reply channel".into()))?
    }

    fn snapshot(&self) -> CachedSnapshot {
        self.cache
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.event_rx.try_recv() {
            debug!(?event, "mpv player event");
            if let PlayerEvent::Error(error) = &event {
                if let Ok(mut guard) = self.cache.lock() {
                    guard.last_error = Some(error.to_string());
                }
            }
        }
    }

    fn poll_reply(
        reply: &mut Option<Receiver<Result<(), EngineError>>>,
        context: &str,
    ) -> Option<Result<(), EngineError>> {
        let receiver = reply.as_ref()?;
        match receiver.try_recv() {
            Ok(result) => {
                *reply = None;
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                *reply = None;
                Some(Err(EngineError::PlaybackFailed(format!(
                    "mpv worker dropped {context} reply channel"
                ))))
            }
        }
    }
}

impl MediaEngine for MpvEngine {
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        self.load_cancel.store(false, Ordering::Release);
        let source = source.clone();
        let cancel = Arc::clone(&self.load_cancel);
        self.call(|reply| EngineCommand::Load {
            source,
            reply,
            cancel,
        })?;
        self.drain_events();
        Ok(())
    }

    fn begin_load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        if self.load_pending.is_some() {
            return Err(EngineError::InvalidState(
                "previous media load is still pending".into(),
            ));
        }
        self.load_cancel.store(false, Ordering::Release);
        let source = source.clone();
        let cancel = Arc::clone(&self.load_cancel);
        let (reply_tx, reply_rx) = sync_channel(1);
        self.cmd_tx
            .send(EngineCommand::Load {
                source,
                reply: reply_tx,
                cancel,
            })
            .map_err(|_| EngineError::PlaybackFailed("mpv worker is not running".into()))?;
        self.load_pending = Some(reply_rx);
        self.drain_events();
        Ok(())
    }

    fn poll_load(&mut self) -> Option<Result<(), EngineError>> {
        let result = Self::poll_reply(&mut self.load_pending, "load");
        if result.is_some() {
            self.drain_events();
        }
        result
    }

    fn has_pending_load(&self) -> bool {
        self.load_pending.is_some()
    }

    fn cancel_load(&mut self) {
        self.load_cancel.store(true, Ordering::Release);
    }

    fn play(&mut self) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::Play { reply })?;
        self.drain_events();
        Ok(())
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::Pause { reply })?;
        self.drain_events();
        Ok(())
    }

    fn stop(&mut self) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::Stop { reply })?;
        self.drain_events();
        Ok(())
    }

    fn clear_media(&mut self) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::ClearMedia { reply })?;
        self.drain_events();
        Ok(())
    }

    fn seek(&mut self, position: Duration) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::Seek { position, reply })?;
        self.drain_events();
        Ok(())
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::SetVolume { volume, reply })?;
        self.drain_events();
        Ok(())
    }

    fn set_speed(&mut self, speed: f64) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::SetSpeed { speed, reply })?;
        self.drain_events();
        Ok(())
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::SetMuted { muted, reply })?;
        self.drain_events();
        Ok(())
    }

    fn get_position(&self) -> Duration {
        self.snapshot().position
    }

    fn get_duration(&self) -> Option<Duration> {
        self.snapshot().duration
    }

    fn get_state(&self) -> PlaybackState {
        self.snapshot().state
    }

    fn get_volume(&self) -> f32 {
        self.snapshot().volume
    }

    fn get_speed(&self) -> f64 {
        self.snapshot().speed
    }

    fn is_muted(&self) -> bool {
        self.snapshot().is_muted
    }

    fn current_media(&self) -> Option<MediaItem> {
        self.snapshot().current_media
    }

    fn poll(&mut self) {
        let _ = self.cmd_tx.send(EngineCommand::Refresh);
        self.drain_events();
    }

    fn take_runtime_error(&mut self) -> Option<String> {
        self.drain_events();
        self.cache
            .lock()
            .ok()
            .and_then(|mut snap| snap.last_error.take())
    }

    fn set_video_target(&mut self, target: Option<VideoTarget>) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::SetVideoTarget { target, reply })?;
        self.drain_events();
        Ok(())
    }

    fn begin_set_video_target(&mut self, target: Option<VideoTarget>) -> Result<(), EngineError> {
        if self.video_target_pending.is_some() {
            return Err(EngineError::InvalidState(
                "previous video target update is still pending".into(),
            ));
        }
        let (reply_tx, reply_rx) = sync_channel(1);
        self.cmd_tx
            .send(EngineCommand::SetVideoTarget {
                target,
                reply: reply_tx,
            })
            .map_err(|_| EngineError::PlaybackFailed("mpv worker is not running".into()))?;
        self.video_target_pending = Some(reply_rx);
        self.drain_events();
        Ok(())
    }

    fn poll_video_target(&mut self) -> Option<Result<(), EngineError>> {
        let result = Self::poll_reply(&mut self.video_target_pending, "video target");
        if result.is_some() {
            self.drain_events();
        }
        result
    }

    fn has_pending_video_target(&self) -> bool {
        self.video_target_pending.is_some()
    }

    fn video_size(&self) -> Option<(u32, u32)> {
        self.snapshot().video_size
    }

    fn has_video_track(&self) -> bool {
        self.snapshot().has_video_track
    }

    fn tracks(&self) -> Vec<MediaTrack> {
        self.snapshot().tracks
    }

    fn select_audio_track(&mut self, track_id: i64) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::SelectAudioTrack { track_id, reply })?;
        self.drain_events();
        Ok(())
    }

    fn select_subtitle_track(&mut self, track_id: Option<i64>) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::SelectSubtitleTrack { track_id, reply })?;
        self.drain_events();
        Ok(())
    }

    fn add_subtitle_file(&mut self, path: &Path) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::AddSubtitleFile {
            path: path.to_path_buf(),
            reply,
        })?;
        self.drain_events();
        Ok(())
    }

    fn save_video_frame(&mut self, path: &Path) -> Result<(), EngineError> {
        self.call(|reply| EngineCommand::SaveVideoFrame {
            path: path.to_path_buf(),
            reply,
        })?;
        self.drain_events();
        Ok(())
    }
}

impl Drop for MpvEngine {
    fn drop(&mut self) {
        self.load_cancel.store(true, Ordering::Release);
        let _ = self.cmd_tx.send(EngineCommand::Quit);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

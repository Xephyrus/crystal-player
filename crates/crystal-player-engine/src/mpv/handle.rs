//! UI-thread handle that talks to the mpv worker.

use crystal_player_domain::{MediaItem, MediaSource, PlaybackState};
use std::sync::mpsc::{Receiver, Sender, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tracing::{debug, info};

use super::worker::{CachedSnapshot, EngineCommand, WorkerEndpoints, spawn_worker};
use crate::{EngineError, MediaEngine, PlayerEvent};

/// Threaded libmpv engine implementing [`MediaEngine`].
///
/// All libmpv calls run on a dedicated worker. This handle caches snapshot
/// state for getters and uses synchronous request/response for mutating ops.
pub struct MpvEngine {
    cmd_tx: Sender<EngineCommand>,
    event_rx: Receiver<PlayerEvent>,
    cache: Arc<Mutex<CachedSnapshot>>,
    join: Option<JoinHandle<()>>,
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
        } = spawn_worker()?;

        Ok(Self {
            cmd_tx,
            event_rx,
            cache,
            join,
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
}

impl MediaEngine for MpvEngine {
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        let source = source.clone();
        self.call(|reply| EngineCommand::Load { source, reply })?;
        self.drain_events();
        Ok(())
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
}

impl Drop for MpvEngine {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(EngineCommand::Quit);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

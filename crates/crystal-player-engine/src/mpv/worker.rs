//! Media worker thread that owns the libmpv handle.

use crystal_player_common::{DEFAULT_PLAYBACK_SPEED, DEFAULT_VOLUME};
use crystal_player_domain::{MediaItem, MediaSource, PlaybackState};
use libmpv2::Format;
use libmpv2::events::Event;
use libmpv2::mpv_end_file_reason;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tracing::{debug, error, warn};

use super::backend::{self, create_mpv};
use crate::state_machine::preserve_terminal_state;
use crate::{EngineError, PlayerEvent, VideoTarget};

const POSITION_EVENT_MIN_INTERVAL: Duration = Duration::from_millis(100);
const EVENT_POLL_TIMEOUT: Duration = Duration::from_millis(50);

/// Cached playback view shared with the UI-facing handle.
#[derive(Debug, Clone)]
pub(crate) struct CachedSnapshot {
    pub state: PlaybackState,
    pub current_media: Option<MediaItem>,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub volume: f32,
    pub speed: f64,
    pub is_muted: bool,
    /// Latest async engine error for the UI to surface (cleared when taken).
    pub last_error: Option<String>,
    /// Decoded video frame size when a video track is present.
    pub video_size: Option<(u32, u32)>,
    /// Selected video track (`vid > 0`), independent of decoded frame size.
    pub has_video_track: bool,
    /// Whether a native embed target is currently attached.
    pub video_target_attached: bool,
}

impl Default for CachedSnapshot {
    fn default() -> Self {
        Self {
            state: PlaybackState::Idle,
            current_media: None,
            position: Duration::ZERO,
            duration: None,
            volume: DEFAULT_VOLUME,
            speed: DEFAULT_PLAYBACK_SPEED,
            is_muted: false,
            last_error: None,
            video_size: None,
            has_video_track: false,
            video_target_attached: false,
        }
    }
}

pub(crate) enum EngineCommand {
    Load {
        source: MediaSource,
        reply: SyncSender<Result<(), EngineError>>,
        cancel: Arc<AtomicBool>,
    },
    Play {
        reply: SyncSender<Result<(), EngineError>>,
    },
    Pause {
        reply: SyncSender<Result<(), EngineError>>,
    },
    Stop {
        reply: SyncSender<Result<(), EngineError>>,
    },
    Seek {
        position: Duration,
        reply: SyncSender<Result<(), EngineError>>,
    },
    SetVolume {
        volume: f32,
        reply: SyncSender<Result<(), EngineError>>,
    },
    SetSpeed {
        speed: f64,
        reply: SyncSender<Result<(), EngineError>>,
    },
    SetMuted {
        muted: bool,
        reply: SyncSender<Result<(), EngineError>>,
    },
    SetVideoTarget {
        target: Option<VideoTarget>,
        reply: SyncSender<Result<(), EngineError>>,
    },
    Refresh,
    Quit,
}

/// Spawns the media worker and returns command/event channels plus shared cache.
pub(crate) fn spawn_worker() -> Result<WorkerEndpoints, EngineError> {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<EngineCommand>();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel::<PlayerEvent>(64);
    let cache = Arc::new(Mutex::new(CachedSnapshot::default()));
    let cache_for_worker = Arc::clone(&cache);
    let load_cancel = Arc::new(AtomicBool::new(false));

    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<(), EngineError>>(1);

    let join = thread::Builder::new()
        .name("crystal-mpv-worker".into())
        .spawn(move || {
            let result = run_worker(cmd_rx, event_tx, cache_for_worker, ready_tx);
            if let Err(error) = result {
                error!(%error, "mpv worker exited with error");
            }
        })
        .map_err(|error| {
            EngineError::Initialization(format!("failed to spawn mpv worker: {error}"))
        })?;

    ready_rx
        .recv()
        .map_err(|_| EngineError::Initialization("mpv worker dropped ready channel".into()))??;

    Ok(WorkerEndpoints {
        cmd_tx,
        event_rx,
        cache,
        join: Some(join),
        load_cancel,
    })
}

pub(crate) struct WorkerEndpoints {
    pub cmd_tx: Sender<EngineCommand>,
    pub event_rx: Receiver<PlayerEvent>,
    pub cache: Arc<Mutex<CachedSnapshot>>,
    pub join: Option<JoinHandle<()>>,
    pub load_cancel: Arc<AtomicBool>,
}

fn run_worker(
    cmd_rx: Receiver<EngineCommand>,
    event_tx: SyncSender<PlayerEvent>,
    cache: Arc<Mutex<CachedSnapshot>>,
    ready_tx: SyncSender<Result<(), EngineError>>,
) -> Result<(), EngineError> {
    let mpv = match create_mpv() {
        Ok(mpv) => mpv,
        Err(error) => {
            let _ = ready_tx.send(Err(error.clone()));
            return Err(error);
        }
    };

    if let Err(error) = backend::apply_defaults(&mpv) {
        let _ = ready_tx.send(Err(error.clone()));
        return Err(error);
    }

    if let Err(error) = observe_core_properties(&mpv) {
        let _ = ready_tx.send(Err(error.clone()));
        return Err(error);
    }

    let _ = ready_tx.send(Ok(()));

    let mut eof_reached = false;
    let mut attached_wid: Option<u64> = None;
    let mut last_position_emit = Instant::now()
        .checked_sub(POSITION_EVENT_MIN_INTERVAL)
        .unwrap_or_else(Instant::now);

    loop {
        match cmd_rx.recv_timeout(EVENT_POLL_TIMEOUT) {
            Ok(EngineCommand::Quit) => {
                debug!("mpv worker received quit");
                if attached_wid.take().is_some() {
                    let _ = backend::detach_video_target(&mpv);
                }
                break;
            }
            Ok(command) => {
                let command = coalesce_refresh(&cmd_rx, command);
                if matches!(command, EngineCommand::Quit) {
                    debug!("mpv worker received quit");
                    if attached_wid.take().is_some() {
                        let _ = backend::detach_video_target(&mpv);
                    }
                    break;
                }
                handle_command(
                    &mpv,
                    command,
                    &cache,
                    &event_tx,
                    &mut eof_reached,
                    &mut last_position_emit,
                    &mut attached_wid,
                );
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                debug!("mpv command channel disconnected");
                break;
            }
        }

        drain_mpv_events(
            &mpv,
            &cache,
            &event_tx,
            &mut eof_reached,
            &mut last_position_emit,
        );
    }

    Ok(())
}

/// Collapse a burst of `Refresh` commands so the UI timer cannot flood the worker.
fn coalesce_refresh(cmd_rx: &Receiver<EngineCommand>, first: EngineCommand) -> EngineCommand {
    if !matches!(first, EngineCommand::Refresh) {
        return first;
    }

    loop {
        match cmd_rx.try_recv() {
            Ok(EngineCommand::Refresh) => continue,
            Ok(other) => return other,
            Err(TryRecvError::Empty) => return EngineCommand::Refresh,
            Err(TryRecvError::Disconnected) => return EngineCommand::Quit,
        }
    }
}

fn observe_core_properties(mpv: &libmpv2::Mpv) -> Result<(), EngineError> {
    mpv.observe_property("time-pos", Format::Double, 1)
        .map_err(|error| backend::map_mpv_error("observe time-pos", error))?;
    mpv.observe_property("duration", Format::Double, 2)
        .map_err(|error| backend::map_mpv_error("observe duration", error))?;
    mpv.observe_property("pause", Format::Flag, 3)
        .map_err(|error| backend::map_mpv_error("observe pause", error))?;
    mpv.observe_property("volume", Format::Double, 4)
        .map_err(|error| backend::map_mpv_error("observe volume", error))?;
    mpv.observe_property("speed", Format::Double, 5)
        .map_err(|error| backend::map_mpv_error("observe speed", error))?;
    mpv.observe_property("mute", Format::Flag, 6)
        .map_err(|error| backend::map_mpv_error("observe mute", error))?;
    // With `keep-open=yes`, mpv pauses at EOF and signals completion through
    // this property instead of sending `EndFile(eof)`.
    mpv.observe_property("eof-reached", Format::Flag, 7)
        .map_err(|error| backend::map_mpv_error("observe eof-reached", error))?;
    mpv.observe_property("dwidth", Format::Int64, 8)
        .map_err(|error| backend::map_mpv_error("observe dwidth", error))?;
    mpv.observe_property("dheight", Format::Int64, 9)
        .map_err(|error| backend::map_mpv_error("observe dheight", error))?;
    // Track selection can flip before `dwidth` is published (vo=null chicken-egg).
    mpv.observe_property("vid", Format::Int64, 10)
        .map_err(|error| backend::map_mpv_error("observe vid", error))?;
    Ok(())
}

fn handle_command(
    mpv: &libmpv2::Mpv,
    command: EngineCommand,
    cache: &Arc<Mutex<CachedSnapshot>>,
    event_tx: &SyncSender<PlayerEvent>,
    eof_reached: &mut bool,
    last_position_emit: &mut Instant,
    attached_wid: &mut Option<u64>,
) {
    match command {
        EngineCommand::Load {
            source,
            reply,
            cancel,
        } => {
            *eof_reached = false;
            let previous = cache.lock().ok().map(|snap| snap.clone());
            update_cache(cache, |snap| {
                snap.state = PlaybackState::Loading;
                snap.last_error = None;
                snap.video_size = None;
                snap.has_video_track = false;
            });
            emit(
                event_tx,
                PlayerEvent::PlaybackStateChanged(PlaybackState::Loading),
            );

            let result = match backend::load(mpv, &source, &cancel) {
                Ok(media) => {
                    let duration = media.duration.or_else(|| backend::read_duration(mpv));
                    let mut media = media;
                    if media.duration.is_none() {
                        media.duration = duration;
                    }
                    let video_size = backend::read_video_size(mpv);
                    let has_video_track = backend::read_has_video_track(mpv);
                    update_cache(cache, |snap| {
                        snap.current_media = Some(media.clone());
                        snap.duration = media.duration;
                        snap.position = Duration::ZERO;
                        snap.state = PlaybackState::Paused;
                        snap.volume = backend::read_volume(mpv);
                        snap.speed = backend::read_speed(mpv);
                        snap.is_muted = backend::read_muted(mpv);
                        snap.video_size = video_size;
                        snap.has_video_track = has_video_track;
                        snap.last_error = None;
                    });
                    emit(event_tx, PlayerEvent::MediaLoaded(media));
                    emit(
                        event_tx,
                        PlayerEvent::PlaybackStateChanged(PlaybackState::Paused),
                    );
                    if let Some(duration) = duration {
                        emit(event_tx, PlayerEvent::DurationChanged(duration));
                    }
                    if let Some((width, height)) = video_size {
                        emit(event_tx, PlayerEvent::VideoSizeChanged { width, height });
                    }
                    Ok(())
                }
                Err(error) => {
                    // Restore prior snapshot so we never leave the UI stuck in Loading.
                    if let Some(previous) = previous {
                        update_cache(cache, |snap| {
                            *snap = previous;
                            snap.last_error = Some(error.to_string());
                        });
                    } else {
                        update_cache(cache, |snap| {
                            snap.state = PlaybackState::Idle;
                            snap.current_media = None;
                            snap.position = Duration::ZERO;
                            snap.duration = None;
                            snap.last_error = Some(error.to_string());
                        });
                    }
                    emit(event_tx, PlayerEvent::Error(error.clone()));
                    emit(
                        event_tx,
                        PlayerEvent::PlaybackStateChanged(cache_state(cache)),
                    );
                    Err(error)
                }
            };
            let _ = reply.send(result);
        }
        EngineCommand::Play { reply } => {
            let has_media = cache_has_media(cache);
            let state = cache_state(cache);
            let result = if !has_media {
                Err(EngineError::InvalidState("no media loaded".into()))
            } else {
                let prepare = if matches!(state, PlaybackState::Ended) || *eof_reached {
                    *eof_reached = false;
                    backend::seek(mpv, Duration::ZERO)
                } else {
                    Ok(())
                };
                prepare.and_then(|_| {
                    backend::play(mpv).inspect(|_| {
                        refresh_runtime_cache(mpv, cache, *eof_reached, true);
                        emit(
                            event_tx,
                            PlayerEvent::PlaybackStateChanged(cache_state(cache)),
                        );
                    })
                })
            };
            let _ = reply.send(result);
        }
        EngineCommand::Pause { reply } => {
            let state = cache_state(cache);
            let result = if !matches!(
                state,
                PlaybackState::Playing | PlaybackState::Buffering | PlaybackState::Seeking
            ) {
                Err(EngineError::InvalidState(
                    "cannot pause in current state".into(),
                ))
            } else {
                backend::pause(mpv).inspect(|_| {
                    refresh_runtime_cache(mpv, cache, *eof_reached, true);
                    emit(
                        event_tx,
                        PlayerEvent::PlaybackStateChanged(cache_state(cache)),
                    );
                })
            };
            let _ = reply.send(result);
        }
        EngineCommand::Stop { reply } => {
            *eof_reached = false;
            let result = if !cache_has_media(cache) {
                update_cache(cache, |snap| {
                    snap.state = PlaybackState::Idle;
                    snap.position = Duration::ZERO;
                });
                Ok(())
            } else {
                backend::stop(mpv).inspect(|_| {
                    update_cache(cache, |snap| {
                        snap.position = Duration::ZERO;
                        snap.state = PlaybackState::Stopped;
                    });
                    emit(
                        event_tx,
                        PlayerEvent::PlaybackStateChanged(PlaybackState::Stopped),
                    );
                    emit(event_tx, PlayerEvent::PositionChanged(Duration::ZERO));
                })
            };
            let _ = reply.send(result);
        }
        EngineCommand::Seek { position, reply } => {
            let result = if !cache_has_media(cache) {
                Err(EngineError::InvalidState("no media loaded".into()))
            } else {
                *eof_reached = false;
                backend::seek(mpv, position).inspect(|_| {
                    update_cache(cache, |snap| {
                        snap.position = position;
                        if matches!(snap.state, PlaybackState::Ended) {
                            snap.state = PlaybackState::Paused;
                        }
                    });
                    emit(event_tx, PlayerEvent::PositionChanged(position));
                })
            };
            let _ = reply.send(result);
        }
        EngineCommand::SetVolume { volume, reply } => {
            let result = backend::set_volume(mpv, volume).inspect(|_| {
                update_cache(cache, |snap| snap.volume = volume);
                emit(event_tx, PlayerEvent::VolumeChanged(volume));
            });
            let _ = reply.send(result);
        }
        EngineCommand::SetSpeed { speed, reply } => {
            let result = backend::set_speed(mpv, speed).inspect(|_| {
                update_cache(cache, |snap| snap.speed = speed);
                emit(event_tx, PlayerEvent::SpeedChanged(speed));
            });
            let _ = reply.send(result);
        }
        EngineCommand::SetMuted { muted, reply } => {
            let result = backend::set_muted(mpv, muted).inspect(|_| {
                update_cache(cache, |snap| snap.is_muted = muted);
                emit(event_tx, PlayerEvent::MutedChanged(muted));
            });
            let _ = reply.send(result);
        }
        EngineCommand::SetVideoTarget { target, reply } => {
            let result = match target {
                Some(target) if target.window_handle != 0 => {
                    if *attached_wid == Some(target.window_handle) {
                        Ok(())
                    } else {
                        // Detach any previous target first so we never stack wids.
                        if attached_wid.is_some() {
                            let _ = backend::detach_video_target(mpv);
                            *attached_wid = None;
                        }
                        match backend::attach_video_target(mpv, target.window_handle) {
                            Ok(()) => {
                                *attached_wid = Some(target.window_handle);
                                let video_size = backend::read_video_size(mpv);
                                let has_video_track = backend::read_has_video_track(mpv);
                                update_cache(cache, |snap| {
                                    snap.video_target_attached = true;
                                    snap.video_size = video_size;
                                    snap.has_video_track = has_video_track;
                                });
                                if let Some((width, height)) = video_size {
                                    emit(event_tx, PlayerEvent::VideoSizeChanged { width, height });
                                }
                                Ok(())
                            }
                            Err(error) => {
                                *attached_wid = None;
                                update_cache(cache, |snap| {
                                    snap.video_target_attached = false;
                                });
                                Err(error)
                            }
                        }
                    }
                }
                Some(_) => Err(EngineError::PlaybackFailed(
                    "video target window handle is null".into(),
                )),
                None => {
                    // Always run detach: attach may have left wid set even when
                    // our bookkeeping was cleared by a failed rollback path.
                    let result = backend::detach_video_target(mpv);
                    if result.is_ok() {
                        *attached_wid = None;
                        update_cache(cache, |snap| {
                            snap.video_target_attached = false;
                        });
                    }
                    result
                }
            };
            let _ = reply.send(result);
        }
        EngineCommand::Refresh => {
            refresh_runtime_cache(mpv, cache, *eof_reached, false);
            maybe_emit_position(cache, event_tx, last_position_emit, true);
        }
        EngineCommand::Quit => {}
    }
}

fn drain_mpv_events(
    mpv: &libmpv2::Mpv,
    cache: &Arc<Mutex<CachedSnapshot>>,
    event_tx: &SyncSender<PlayerEvent>,
    eof_reached: &mut bool,
    last_position_emit: &mut Instant,
) {
    loop {
        match mpv.wait_event(0.0) {
            None => break,
            Some(Ok(Event::Shutdown)) => {
                debug!("mpv shutdown event");
                break;
            }
            Some(Ok(Event::FileLoaded)) => {
                if let Some(duration) = backend::read_duration(mpv) {
                    update_cache(cache, |snap| {
                        snap.duration = Some(duration);
                        if let Some(media) = snap.current_media.as_mut() {
                            media.duration = Some(duration);
                        }
                    });
                    emit(event_tx, PlayerEvent::DurationChanged(duration));
                }
                publish_video_presence(mpv, cache, event_tx);
            }
            Some(Ok(Event::EndFile(reason))) => {
                // Intentional stop / redirect should not look like natural EOF.
                if reason == mpv_end_file_reason::Stop
                    || reason == mpv_end_file_reason::Quit
                    || reason == mpv_end_file_reason::Redirect
                {
                    continue;
                }
                if reason == mpv_end_file_reason::Error {
                    let error =
                        EngineError::PlaybackFailed("mpv end-file reported an error".into());
                    update_cache(cache, |snap| {
                        snap.state = PlaybackState::Error;
                        snap.last_error = Some(error.to_string());
                    });
                    emit(event_tx, PlayerEvent::Error(error));
                    emit(
                        event_tx,
                        PlayerEvent::PlaybackStateChanged(PlaybackState::Error),
                    );
                } else {
                    let was_ended = cache_state(cache) == PlaybackState::Ended;
                    *eof_reached = true;
                    update_cache(cache, |snap| {
                        snap.state = PlaybackState::Ended;
                        if let Some(duration) = snap.duration {
                            snap.position = duration;
                        }
                    });
                    if !was_ended {
                        emit(event_tx, PlayerEvent::PlaybackFinished);
                        emit(
                            event_tx,
                            PlayerEvent::PlaybackStateChanged(PlaybackState::Ended),
                        );
                    }
                }
            }
            Some(Ok(Event::PropertyChange { name, change, .. })) => match name {
                "time-pos" => {
                    if let Some(seconds) = backend::property_f64(&change) {
                        let position = backend::duration_from_secs(seconds);
                        update_cache(cache, |snap| snap.position = position);
                        maybe_emit_position(cache, event_tx, last_position_emit, false);
                    }
                }
                "duration" => {
                    if let Some(seconds) = backend::property_f64(&change) {
                        let duration = backend::duration_from_secs(seconds);
                        if duration > Duration::ZERO {
                            update_cache(cache, |snap| {
                                snap.duration = Some(duration);
                                if let Some(media) = snap.current_media.as_mut() {
                                    media.duration = Some(duration);
                                }
                            });
                            emit(event_tx, PlayerEvent::DurationChanged(duration));
                        }
                    }
                }
                "pause" => {
                    if let Some(paused) = backend::property_bool(&change) {
                        let derived = backend::playback_state_from_flags(
                            cache_has_media(cache),
                            paused,
                            *eof_reached,
                        );
                        update_cache(cache, |snap| {
                            snap.state = preserve_terminal_state(snap.state, derived, false);
                        });
                        emit(
                            event_tx,
                            PlayerEvent::PlaybackStateChanged(cache_state(cache)),
                        );
                    }
                }
                "eof-reached" => {
                    if let Some(reached) = backend::property_bool(&change) {
                        let was_reached = *eof_reached;
                        *eof_reached = reached;
                        if reached {
                            if cache_state(cache) != PlaybackState::Ended {
                                update_cache(cache, |snap| {
                                    snap.state = PlaybackState::Ended;
                                    if let Some(duration) = snap.duration {
                                        snap.position = duration;
                                    }
                                });
                                emit(event_tx, PlayerEvent::PlaybackFinished);
                                emit(
                                    event_tx,
                                    PlayerEvent::PlaybackStateChanged(PlaybackState::Ended),
                                );
                            }
                        } else if was_reached {
                            refresh_runtime_cache(mpv, cache, false, false);
                            emit(
                                event_tx,
                                PlayerEvent::PlaybackStateChanged(cache_state(cache)),
                            );
                        }
                    }
                }
                "volume" => {
                    if let Some(percent) = backend::property_f64(&change) {
                        let volume = ((percent / 100.0) as f32).clamp(0.0, 1.0);
                        update_cache(cache, |snap| snap.volume = volume);
                        emit(event_tx, PlayerEvent::VolumeChanged(volume));
                    }
                }
                "speed" => {
                    if let Some(speed) = backend::property_f64(&change) {
                        update_cache(cache, |snap| snap.speed = speed);
                        emit(event_tx, PlayerEvent::SpeedChanged(speed));
                    }
                }
                "mute" => {
                    if let Some(muted) = backend::property_bool(&change) {
                        update_cache(cache, |snap| snap.is_muted = muted);
                        emit(event_tx, PlayerEvent::MutedChanged(muted));
                    }
                }
                "dwidth" | "dheight" | "vid" => {
                    publish_video_presence(mpv, cache, event_tx);
                }
                _ => {}
            },
            Some(Ok(Event::Seek | Event::PlaybackRestart | Event::StartFile)) => {
                refresh_runtime_cache(mpv, cache, *eof_reached, false);
            }
            Some(Ok(_)) => {}
            Some(Err(error)) => {
                warn!(%error, "mpv wait_event error");
                let mapped = EngineError::PlaybackFailed(error.to_string());
                update_cache(cache, |snap| {
                    snap.last_error = Some(mapped.to_string());
                });
                emit(event_tx, PlayerEvent::Error(mapped));
            }
        }
    }
}

fn refresh_runtime_cache(
    mpv: &libmpv2::Mpv,
    cache: &Arc<Mutex<CachedSnapshot>>,
    eof_reached: bool,
    force_state: bool,
) {
    let paused = backend::read_paused(mpv);
    let position = backend::read_position(mpv);
    let duration = backend::read_duration(mpv);
    let volume = backend::read_volume(mpv);
    let speed = backend::read_speed(mpv);
    let muted = backend::read_muted(mpv);
    let video_size = backend::read_video_size(mpv);
    let has_video_track = backend::read_has_video_track(mpv);
    update_cache(cache, |snap| {
        let has_media = snap.current_media.is_some();
        snap.position = position;
        if duration.is_some() {
            snap.duration = duration;
            if let (Some(duration), Some(media)) = (duration, snap.current_media.as_mut()) {
                media.duration = Some(duration);
            }
        }
        snap.volume = volume;
        snap.speed = speed;
        snap.is_muted = muted;
        snap.video_size = video_size;
        snap.has_video_track = has_video_track;
        let derived = backend::playback_state_from_flags(has_media, paused, eof_reached);
        snap.state = preserve_terminal_state(snap.state, derived, force_state);
    });
}

/// Publishes video track / frame-size changes used by the HWND attach gate.
fn publish_video_presence(
    mpv: &libmpv2::Mpv,
    cache: &Arc<Mutex<CachedSnapshot>>,
    event_tx: &SyncSender<PlayerEvent>,
) {
    let size = backend::read_video_size(mpv);
    let has_video_track = backend::read_has_video_track(mpv);
    let previous = cache
        .lock()
        .ok()
        .map(|snap| (snap.video_size, snap.has_video_track));
    if previous == Some((size, has_video_track)) {
        return;
    }
    let previous_size = previous.and_then(|(size, _)| size);
    update_cache(cache, |snap| {
        snap.video_size = size;
        snap.has_video_track = has_video_track;
    });
    if size != previous_size {
        if let Some((width, height)) = size {
            emit(event_tx, PlayerEvent::VideoSizeChanged { width, height });
        }
    }
}

fn maybe_emit_position(
    cache: &Arc<Mutex<CachedSnapshot>>,
    event_tx: &SyncSender<PlayerEvent>,
    last_emit: &mut Instant,
    force: bool,
) {
    if !force && last_emit.elapsed() < POSITION_EVENT_MIN_INTERVAL {
        return;
    }
    let position = cache
        .lock()
        .map(|snap| snap.position)
        .unwrap_or(Duration::ZERO);
    *last_emit = Instant::now();
    emit(event_tx, PlayerEvent::PositionChanged(position));
}

fn update_cache(cache: &Arc<Mutex<CachedSnapshot>>, f: impl FnOnce(&mut CachedSnapshot)) {
    if let Ok(mut guard) = cache.lock() {
        f(&mut guard);
    }
}

fn cache_has_media(cache: &Arc<Mutex<CachedSnapshot>>) -> bool {
    cache
        .lock()
        .map(|snap| snap.current_media.is_some())
        .unwrap_or(false)
}

fn cache_state(cache: &Arc<Mutex<CachedSnapshot>>) -> PlaybackState {
    cache
        .lock()
        .map(|snap| snap.state)
        .unwrap_or(PlaybackState::Idle)
}

fn emit(event_tx: &SyncSender<PlayerEvent>, event: PlayerEvent) {
    // Bounded queue: drop when the UI is not draining rather than blocking the worker.
    let _ = event_tx.try_send(event);
}

//! Worker-side EngineCommand handling.

use super::*;

pub(super) fn handle_command(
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
                snap.tracks.clear();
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
                        snap.tracks = backend::read_tracks(mpv);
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
        EngineCommand::SelectAudioTrack { track_id, reply } => {
            let result = mpv
                .set_property("aid", track_id)
                .map_err(|error| backend::map_mpv_error("select audio track", error));
            if result.is_ok() {
                update_cache(cache, |snap| {
                    snap.tracks = backend::read_tracks(mpv);
                });
            }
            let _ = reply.send(result);
        }
        EngineCommand::SelectSubtitleTrack { track_id, reply } => {
            let result = match track_id {
                Some(track_id) => mpv.set_property("sid", track_id),
                None => mpv.set_property("sid", "no"),
            }
            .map_err(|error| backend::map_mpv_error("select subtitle track", error));
            if result.is_ok() {
                update_cache(cache, |snap| {
                    snap.tracks = backend::read_tracks(mpv);
                });
            }
            let _ = reply.send(result);
        }
        EngineCommand::AddSubtitleFile { path, reply } => {
            let path = path.to_string_lossy().into_owned();
            let result = mpv
                .command("sub-add", &[&path, "select"])
                .map_err(|error| backend::map_mpv_error("add subtitle file", error));
            if result.is_ok() {
                update_cache(cache, |snap| {
                    snap.tracks = backend::read_tracks(mpv);
                });
            }
            let _ = reply.send(result);
        }
        EngineCommand::SaveVideoFrame { path, reply } => {
            let path = path.to_string_lossy().into_owned();
            let result = mpv
                .command("screenshot-to-file", &[&path, "video"])
                .map_err(|error| backend::map_mpv_error("save video frame", error));
            let _ = reply.send(result);
        }
        EngineCommand::Refresh => {
            refresh_runtime_cache(mpv, cache, *eof_reached, false);
            maybe_emit_position(cache, event_tx, last_position_emit, true);
        }
        EngineCommand::Quit => {}
    }
}

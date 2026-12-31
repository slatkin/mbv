//! The player thread a cold start spawns: prepare and load the submitted
//! slots' sources, build the run's reporter, and run the playback run.
//!
//! `submit` decides reuse-or-cold-start and builds `PlayerThreadStart`; this
//! module is the body that payload starts.

use crate::resume::{EMBY_RESUME_RETRY_DELAYS, ResumeSeam};
use crate::{
    EmbyClient, ExecSlot, Mpv, PlaybackRun, PlayerEvent, PlayerStatus, PreparedSource,
    ProgressGuard, QueueItem, RunInit, SessionReporter, active_file_load_location, init_mpv,
    init_volume, observe_properties, prepare_source, queue_load_indices, queue_load_location,
    reassert_queue_layout, send_ep_info, spawn_progress_reporter, start_queue_playback,
};
use mbv_ids::{EmbySessionId, ItemId, MediaSourceId};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use super::PlayerThreadStart;

fn make_reporter(
    client: Option<Arc<EmbyClient>>,
    ws_tx: Option<mbv_ws::WsSender>,
    item: &QueueItem,
    status: Arc<Mutex<PlayerStatus>>,
) -> (SessionReporter, ProgressGuard) {
    let session = client.as_ref().zip(item.as_emby()).map(|(client, emby)| {
        // The ids resolve here, but the start report itself waits until the
        // run observes actual playback (`PlaybackRestart`), so a run that
        // never plays reports no session start and no server-side churn.
        let info = client.get_playback_info(&emby.id);
        (
            ItemId::new(emby.id.clone()),
            info.media_source_id,
            info.session_id,
        )
    });
    let client = client.unwrap_or_else(|| Arc::new(EmbyClient::new(mbv_config::Config::default())));
    let has_session = session.is_some();
    let (item_id, media_source_id, session_id) = session.unwrap_or_else(|| {
        (
            ItemId::empty(),
            MediaSourceId::new(""),
            EmbySessionId::new(""),
        )
    });
    let reporter = SessionReporter::new(
        client,
        ws_tx,
        item_id,
        media_source_id,
        session_id,
        item.is_audio(),
        status,
    );
    let progress = if has_session {
        spawn_progress_reporter(reporter.clone())
    } else {
        reporter.clear_session();
        let (stop_tx, _stop_rx) = mpsc::channel();
        ProgressGuard {
            stop_tx,
            handle: None,
        }
    };
    (reporter, progress)
}
/// Sets the run's exit flag when the player thread exits, however it exits:
/// the normal loop return, a pre-loop startup failure, or a panic unwinding
/// out of the thread body (design D7, review correction). Without it, a run
/// that dies before or beside `PlaybackRun::run` leaves the flag unset and a
/// replacement submitted into that teardown tail is channel-accepted but
/// never read. `PlaybackRun::run` sets the flag earlier — before `drop(mpv)`
/// — so the guard is only the backstop for the exits `run` never reaches.
struct RunExitGuard(Arc<AtomicBool>);

impl Drop for RunExitGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub(super) fn run_player_thread(mut start: PlayerThreadStart) {
    let _run_exit = RunExitGuard(Arc::clone(&start.run_exited));
    let (mpv, startup_pause_for_pipe) = match start.pre_warmed.take() {
        Some(warmed) => warmed,
        None => match init_mpv(&start.spawner, start.route.as_ref(), &start.config) {
            Ok(value) => value,
            Err(error) => {
                tracing::error!(name: "player.startup.failed", target: "player", error = %error, "mpv startup failed");
                start.status.lock().unwrap().active = false;
                let _ = start.event_tx.send(PlayerEvent::Stopped {
                    slot_id: None,
                    run_identity: start.run_identity,
                    position_ticks: 0,
                    played: false,
                    consume: false,
                    error: Some(format!("mpv startup failed: {error}")),
                });
                return;
            }
        },
    };
    // The window's mpv outlives the run it hosts, and a hand-off carries the
    // outgoing run's mute; every other run starts its own fresh child, whose
    // mute belongs to the user's `mpv.conf` (review finding 5).
    let muted = start
        .handoff_overrides
        .is_some_and(|overrides| overrides.muted);
    let write_mute = start.route.is_some() || start.handoff_overrides.is_some();
    init_volume(&mpv, &start.status, start.initial_volume, muted, write_mute);
    // Starting new playback must never inherit a prior `pause=yes` state from
    // a persistent mpv host (Android TV's in-process libmpv, the GUI window
    // host) or config; piped audio that arms startup pause unpauses on
    // PlaybackRestart instead.
    if !startup_pause_for_pipe {
        let _ = mpv.set_property("pause", false);
    }

    let active_file_projection = active_file_projection(&start.items);
    let Some(active_prepared_source) = load_queue_sources(&mpv, &start, active_file_projection)
    else {
        return;
    };
    if !active_file_projection {
        // Design D3 load-then-play: every load above was no-play, so playback
        // starts at the requested slot and the layout check must now pass.
        start_queue_playback(&mpv, start.start_idx);
        reassert_queue_layout(&mpv, start.start_idx, start.items.len());
    }
    if let Some(emby) = start
        .items
        .get(start.start_idx)
        .and_then(|slot| slot.item.as_emby())
    {
        send_ep_info(&mpv, emby);
    }
    observe_properties(&mpv, start.config.use_mpv_config);

    let PlayerThreadStart {
        config,
        status,
        event_tx,
        items,
        start_idx,
        server_url,
        token,
        contexts,
        client,
        ws_tx,
        origin,
        subtitle_prefs,
        shutdown_report_timeout,
        stop_rx,
        cmd_rx,
        wakeup_read_fd,
        run_exited,
        handoff_overrides,
        run_observed,
        ..
    } = start;
    let (reporter, progress) =
        make_reporter(client, ws_tx, &items[start_idx].item, Arc::clone(&status));
    let session = PlaybackRun::new_from_slot_items(
        items,
        RunInit {
            start_idx,
            origin,
            reporter,
            config,
            startup_pause_for_pipe,
            status,
            event_tx,
            subtitle_prefs,
            shutdown_report_timeout,
            server_url,
            token,
            contexts,
            prepared_source: Some(active_prepared_source),
            handoff_overrides,
            run_observed,
        },
    );
    session.run(
        mpv,
        &stop_rx,
        &cmd_rx,
        progress,
        wakeup_read_fd,
        &run_exited,
    );
}

/// True when a cold start must install the active-file projection: some
/// submitted slot's source is built when that slot becomes active
/// (Audiobookshelf, Subsonic), so it cannot be baked into a direct mpv URL
/// here.
fn active_file_projection(items: &[ExecSlot]) -> bool {
    items
        .iter()
        .any(|slot| slot.item.needs_active_file_projection())
}

/// The slots a cold start loads: the start slot alone in the active-file
/// projection — every later slot's source is prepared when its slot becomes
/// active — and every remaining slot in the playlist projection.
fn cold_start_load_indices(
    len: usize,
    start_idx: usize,
    active_file_projection: bool,
) -> Vec<usize> {
    if active_file_projection {
        vec![start_idx]
    } else {
        queue_load_indices(len, start_idx).collect()
    }
}

fn load_queue_sources(
    mpv: &Mpv,
    start: &PlayerThreadStart,
    active_file_projection: bool,
) -> Option<PreparedSource> {
    // Design D1: an Emby video's start position comes from Emby, fetched
    // before any `start=` option is baked into the loads below. This runs
    // before `make_reporter`, so it uses the same Emby client the reporter
    // will hold (`start.client`).
    let items: Vec<QueueItem> = start.items.iter().map(|slot| slot.item.clone()).collect();
    let items = match start.client.as_deref() {
        Some(client) => ResumeSeam::new(
            &mut |ids| client.get_items_by_ids(ids),
            &EMBY_RESUME_RETRY_DELAYS,
        )
        .refresh(items),
        None => items,
    };
    let load_indices =
        cold_start_load_indices(items.len(), start.start_idx, active_file_projection);
    let mut active_prepared_source = None;
    for index in load_indices {
        let item = &items[index];
        let mut prepared =
            match prepare_source(item, &start.server_url, &start.token, &start.contexts) {
                Ok(source) => source,
                Err(error) => {
                    start.status.lock().unwrap().active = false;
                    let _ = start.event_tx.send(PlayerEvent::Stopped {
                        slot_id: None,
                        run_identity: start.run_identity,
                        position_ticks: 0,
                        played: false,
                        consume: false,
                        error: Some(format!("failed to prepare media: {error}")),
                    });
                    return None;
                }
            };
        // A queue replacement that carries a start position starts its start
        // slot at the carried position (queue-handoff-and-take design D4),
        // replacing whatever the per-medium source baked in — no one-percent
        // gate. Every later load keeps its own source.
        if index == start.start_idx
            && let Some(secs) = start.start_position_secs
        {
            prepared.override_start_seconds(secs);
        }
        let (mode, position) = if active_file_projection {
            // An active-file load is the whole playlist, so it must start it.
            active_file_load_location()
        } else {
            queue_load_location(index, start.start_idx)
        };
        let options = prepared.mpv_load_options(item);
        tracing::info!(name: "player.queue_load.started", target: "player", { url.path = %mbv_core::applog::UrlPath(prepared.url.as_str()), mode = mode }, "queue loadfile starting");
        if let Err(error) = mpv.command(
            "loadfile",
            &[prepared.url.as_str(), mode, &position, &options],
        ) {
            tracing::warn!(name: "player.queue_load.failed", target: "player", error = %error, mode, "queue loadfile failed");
            if index == start.start_idx {
                let mut prepared = prepared;
                prepared.close(0.0);
                start.status.lock().unwrap().active = false;
                let _ = start.event_tx.send(PlayerEvent::Stopped {
                    slot_id: None,
                    run_identity: start.run_identity,
                    position_ticks: 0,
                    played: false,
                    consume: false,
                    error: Some(format!("failed to load media: {error}")),
                });
                return None;
            }
        }
        if index == start.start_idx {
            active_prepared_source = Some(prepared);
        }
    }
    active_prepared_source
}

#[cfg(test)]
mod tests {
    use super::{active_file_projection, cold_start_load_indices};
    use crate::tests::{make_feed_entry, owner_paired, subsonic_item};
    use mbv_queue::QueueItem;

    /// A cold-started multi-track Subsonic queue loads only its start slot:
    /// every later slot's stream is built when that slot becomes active, not
    /// baked into an mpv URL at submission (U7 review P1).
    #[test]
    fn a_cold_started_subsonic_queue_loads_only_its_start_slot() {
        let items = owner_paired(vec![subsonic_item("track-1"), subsonic_item("track-2")]);
        let projection = active_file_projection(&items);

        assert!(
            projection,
            "a Subsonic slot has no direct mpv URL, so the projection is active-file"
        );
        assert_eq!(
            cold_start_load_indices(items.len(), 0, projection),
            vec![0],
            "the later track is prepared at its own activation"
        );
    }

    /// The playlist projection keeps the load-then-play plan: a cold start
    /// without an activation-prepared slot loads every remaining slot.
    #[test]
    fn a_cold_started_directly_loadable_queue_loads_every_remaining_slot() {
        let items = owner_paired(vec![
            QueueItem::Feed(make_feed_entry("feed-a", "Episode A")),
            QueueItem::Feed(make_feed_entry("feed-b", "Episode B")),
        ]);
        let projection = active_file_projection(&items);

        assert!(!projection, "a Feed entry is a direct mpv URL");
        assert_eq!(
            cold_start_load_indices(items.len(), 0, projection),
            vec![0, 1]
        );
    }
}

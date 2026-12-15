use super::{
    EmbyClient, EmbyItem, ExecSlot, HandoffOverrides, Mpv, MpvRunConfig, PlaybackOrigin,
    PlaybackRun, Player, PlayerCommand, PlayerEvent, PlayerStatus, PreparedSource, ProgressGuard,
    QueueItem, QueueSlotId, RunInit, ServiceContexts, SessionReporter, SubtitlePrefs, WindowRoute,
    active_file_load_location, init_mpv, init_volume, make_wakeup_pipe, observe_properties,
    prepare_source, queue_load_indices, queue_load_location, reassert_queue_layout, send_ep_info,
    spawn_progress_reporter, start_queue_playback,
};
use crate::resume::{EMBY_RESUME_RETRY_DELAYS, ResumeSeam};
use mbv_ids::{EmbySessionId, ItemId, MediaSourceId};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use crate::mpv_session::spawn::Spawner;

/// Why `submit_queue_slots` fell through to a cold start (design D1, D5).
#[derive(Clone, Copy)]
enum ColdStartReason {
    NoRun,
    HeadlessMismatch,
    StopRequested,
    RunExited,
    SendFailed,
    Handoff,
}

impl ColdStartReason {
    fn as_str(self) -> &'static str {
        match self {
            Self::NoRun => "no_run",
            Self::HeadlessMismatch => "headless_mismatch",
            Self::StopRequested => "stop_requested",
            Self::RunExited => "run_exited",
            Self::SendFailed => "send_failed",
            Self::Handoff => "handoff",
        }
    }
}

/// The `SubmitQueue` payload of a command a failed send returned. The reuse
/// path only ever sends `SubmitQueue`, so no other variant can come back.
fn submit_queue_parts(cmd: PlayerCommand) -> (Vec<ExecSlot>, usize, Option<f64>) {
    match cmd {
        PlayerCommand::SubmitQueue {
            items,
            start_idx,
            start_position_secs,
        } => (items, start_idx, start_position_secs),
        _ => unreachable!("the reuse path only sends SubmitQueue"),
    }
}

impl Player {
    /// Play a freshly fetched Emby sequence with no pre-existing canonical
    /// queue. Callers that already own a queue must use `submit_queue_slots`
    /// with that queue's slot pairs so owner and client address the same
    /// occurrences.
    fn sequential_slot_ids(items: Vec<QueueItem>) -> Vec<ExecSlot> {
        items
            .into_iter()
            .enumerate()
            .map(|(i, item)| ExecSlot {
                slot_id: QueueSlotId::from_raw(i as u64 + 1),
                item,
            })
            .collect()
    }

    pub fn play(&self, item: &EmbyItem, client: Arc<EmbyClient>, initial_volume: u8) {
        let headless = self.headless_for(&client, item.is_audio());
        self.submit_queue_slots(
            Self::sequential_slot_ids(vec![QueueItem::Emby(Box::new(item.clone()))]),
            0,
            None,
            Some(client),
            headless,
            initial_volume,
        );
    }

    pub fn play_queue(
        &self,
        items: Vec<EmbyItem>,
        start_idx: usize,
        client: Arc<EmbyClient>,
        initial_volume: u8,
    ) {
        if items.is_empty() {
            return;
        }
        let all_audio = items
            .iter()
            .all(|i| i.media_type == "Audio" || i.item_type == "Audio");
        let headless = self.headless_for(&client, all_audio);
        let queue_items: Vec<QueueItem> = items
            .into_iter()
            .map(|i| QueueItem::Emby(Box::new(i)))
            .collect();
        self.submit_queue_slots(
            Self::sequential_slot_ids(queue_items),
            start_idx,
            None,
            Some(client),
            headless,
            initial_volume,
        );
    }

    /// Submit a canonical Bound queue. The Playback run must preserve these
    /// identities because every later command and observation addresses slots,
    /// not playlist positions.
    ///
    /// `start_position_secs` is the one-time start override of a queue
    /// replacement that carries a start position (queue-handoff-and-take
    /// design D4): the start slot starts at the carried position, with no
    /// one-percent gate, and every later start in the queue keeps its
    /// per-medium source. Every other submission is `None`.
    ///
    /// `cmd_tx` is installed at the first cold start and never cleared
    /// afterwards: it survives `stop()`, and a cold start replaces it in
    /// place. The reuse path's run-existence check therefore fixes `cmd_tx`
    /// as `Some` for its send.
    ///
    /// # Panics
    ///
    /// Panics if any of the player's shared mutexes is poisoned, i.e. a previous
    /// owner panicked while holding it: the owner state read or seeded here
    /// (`status`, `origin`, `ws_tx`, `credentials`, `audiobookshelf_context`,
    /// `subsonic_context`, `stop_tx`, `shutdown_report_timeout`, `cmd_tx`,
    /// `wakeup_fd`, `run_exited`, `pre_warmed_mpv`, `thread_handle`). An empty
    /// submission returns before locking; a submission rejected for
    /// Audiobookshelf admission still locks `audiobookshelf_context` to answer
    /// the admission question.
    pub fn submit_queue_slots(
        &self,
        items: Vec<ExecSlot>,
        start_idx: usize,
        start_position_secs: Option<f64>,
        client: Option<Arc<EmbyClient>>,
        headless: bool,
        initial_volume: u8,
    ) -> bool {
        self.submit_queue_slots_with_handoff(
            items,
            start_idx,
            start_position_secs,
            client,
            headless,
            initial_volume,
            None,
        )
    }

    /// `submit_queue_slots` carrying the outgoing run's track selection and
    /// mute state (change `toggle-video-in-window`, design D3): the Owner hands
    /// an active local video to the other playback host and the replacement run
    /// keeps the tracks and mute state the old host was playing.
    ///
    /// `handoff_overrides` is one-shot — the replacement run's first file load
    /// applies it and later slots auto-select — and it forces a cold start: a
    /// live run's command channel cannot carry it, and the handed-off run must
    /// start on the new host.
    ///
    /// # Panics
    ///
    /// Panics under the same conditions as `submit_queue_slots`: a shared
    /// mutex a previous owner panicked while holding.
    pub fn submit_queue_slots_with_handoff(
        &self,
        items: Vec<ExecSlot>,
        start_idx: usize,
        start_position_secs: Option<f64>,
        client: Option<Arc<EmbyClient>>,
        headless: bool,
        initial_volume: u8,
        handoff_overrides: Option<HandoffOverrides>,
    ) -> bool {
        if items.is_empty()
            || (items.iter().any(|slot| slot.item.is_audiobookshelf())
                && !self.can_admit_audiobookshelf())
        {
            return false;
        }
        let start_idx = start_idx.min(items.len() - 1);
        // Every accepted submission establishes a new queue identity. The
        // generation is serialized in PlayerStatus so clients can fence
        // slot-addressed commands against a locally replaced queue.
        let run_identity = self.advance_sequence_generation();
        let (reason, items, start_idx, start_position_secs) = match self.submit_into_live_run(
            headless,
            items,
            start_idx,
            start_position_secs,
            run_identity,
            handoff_overrides.is_some(),
        ) {
            Ok(()) => return true,
            Err(failed) => failed,
        };
        tracing::info!(name: "player.submit.cold_started", target: "player", reason = reason.as_str(), "queue replacement starting a new playback run");

        // Cold start: stop, join, spawn fresh player thread.
        self.stop();
        self.join();

        let config = self.cold_start_config(client.as_deref(), headless);
        let status = Arc::clone(&self.status);
        let event_tx = self.event_tx.clone();
        let ws_tx = if client.is_some() {
            self.ws_tx.lock().unwrap().clone()
        } else {
            None
        };
        let subtitle_prefs = Arc::clone(&self.subtitle_prefs);
        let shutdown_report_timeout = Arc::clone(&self.shutdown_report_timeout);
        let (server_url, token) = self.credentials.lock().unwrap().clone().unwrap_or_default();
        // The Subsonic half stays shared so a later credential change reaches a
        // slot this run prepares (add-subsonic-service review).
        let contexts = ServiceContexts::new(
            self.audiobookshelf_context.lock().unwrap().clone(),
            Arc::clone(&self.subsonic_context),
        );
        let origin = if items.len() == 1 {
            PlaybackOrigin::Standalone
        } else {
            PlaybackOrigin::Queue
        };
        *self.origin.lock().unwrap() = origin;
        self.current_is_headless.store(headless, Ordering::Relaxed);

        // Set initial status for the start item.
        let start_item = &items[start_idx].item;
        {
            let mut st = status.lock().unwrap();
            st.seed_from_item(start_item, start_idx, items.len());
            // A replacement that carries a start position seeds its carried
            // position (queue-handoff-and-take review P2): the item's stored
            // ticks would briefly report a stale position until the first
            // playback observation.
            if let Some(secs) = start_position_secs {
                st.position_ticks = mbv_emby_model::seconds_to_ticks(secs);
            }
            st.active = true;
        };

        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        *self.stop_tx.lock().unwrap() = Some(stop_tx);
        *self.shutdown_report_timeout.lock().unwrap() = None;
        // Test builds (PlayerProxy::stub) must never construct the real
        // external: the player thread's first act is `init_mpv`, a live `mpv`
        // child process whose start a test must not perform (issue #757). The
        // queue/status seeding above is what stub-backed
        // tests assert; only the real player thread (and the internal
        // command/wakeup plumbing only that thread serves) is skipped, so
        // `cmd_tx` keeps pointing at whatever the stub installed (a spy or
        // a dropped receiver).
        if self.mpv_inhibited.load(Ordering::Relaxed) {
            return true;
        }
        let (cmd_tx, cmd_rx) = mpsc::channel::<PlayerCommand>();
        *self.cmd_tx.lock().unwrap() = Some(cmd_tx);
        let wakeup_pipe = make_wakeup_pipe();
        let wakeup_read_fd = wakeup_pipe.as_ref().map_or(-1, |(r, _)| *r);
        *self.wakeup_fd.lock().unwrap() = wakeup_pipe.map(|(_, w)| w);
        let (route, pre_warmed) = self.cold_start_hosts(items[start_idx].item.is_audio());
        // The host this run plays on (design D3): the Owner reads it to decide
        // whether a requested route switch still has a run to hand off.
        self.current_is_window_host
            .store(route.is_some(), Ordering::Relaxed);
        let spawner = Arc::clone(&self.spawner);
        // A fresh exit flag for this run (design D7): the dying run's thread
        // can still set the previous flag after this point, and it must never
        // mark the new run.
        let run_exited = Arc::new(AtomicBool::new(false));
        *self.run_exited.lock().unwrap() = Arc::clone(&run_exited);

        let handle = thread::spawn(move || {
            run_player_thread(PlayerThreadStart {
                pre_warmed,
                route,
                spawner,
                config,
                status,
                event_tx,
                initial_volume,
                items,
                start_idx,
                start_position_secs,
                run_identity,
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
            });
        });
        *self.thread_handle.lock().unwrap() = Some(handle);
        true
    }

    /// The reuse path (design D1): submit into the live run when the run
    /// exists, the headless class matches, no stop was requested for it, its
    /// loop has not exited, and the send is accepted. The reported playback
    /// state does not decide this: an idle or parked run is still live.
    ///
    /// Checks 3–5 hold the `stop_tx` lock with the `cmd_tx` lock taken inside
    /// it (`stop()` takes `stop_tx`, the send takes `cmd_tx`), so a `stop()`
    /// cannot slip between the check and the send. The send helper's wake
    /// takes `wakeup_fd` inside that nesting too, the same order `stop()`
    /// already uses. The status is seeded only
    /// after the send is accepted (design D2), so a submission that then
    /// cold-starts never publishes a seeded status. On any failed check,
    /// returns the cold-start reason with the submission restored for the
    /// cold start.
    ///
    /// A handoff submission never reuses the live run (change
    /// `toggle-video-in-window`, design D3): its overrides belong to a fresh
    /// run on the new host, and `PlayerCommand::SubmitQueue` cannot carry them.
    fn submit_into_live_run(
        &self,
        headless: bool,
        mut items: Vec<ExecSlot>,
        mut start_idx: usize,
        mut start_position_secs: Option<f64>,
        run_identity: mbv_ctrl::PlaybackGeneration,
        handoff: bool,
    ) -> Result<(), (ColdStartReason, Vec<ExecSlot>, usize, Option<f64>)> {
        if handoff {
            return Err((
                ColdStartReason::Handoff,
                items,
                start_idx,
                start_position_secs,
            ));
        }
        if self.cmd_tx.lock().unwrap().is_none() {
            return Err((
                ColdStartReason::NoRun,
                items,
                start_idx,
                start_position_secs,
            ));
        }
        if self.current_is_headless.load(Ordering::Relaxed) != headless {
            return Err((
                ColdStartReason::HeadlessMismatch,
                items,
                start_idx,
                start_position_secs,
            ));
        }
        let stop_tx = self.stop_tx.lock().unwrap();
        if stop_tx.is_none() {
            return Err((
                ColdStartReason::StopRequested,
                items,
                start_idx,
                start_position_secs,
            ));
        }
        if self.run_exited.lock().unwrap().load(Ordering::Relaxed) {
            return Err((
                ColdStartReason::RunExited,
                items,
                start_idx,
                start_position_secs,
            ));
        }
        // The start item is cloned before the send because the send consumes
        // the submission; the seed itself happens after the send is accepted
        // (design D2).
        let start_item = items[start_idx].item.clone();
        let items_len = items.len();
        let cmd = PlayerCommand::SubmitQueue {
            items: std::mem::take(&mut items),
            start_idx,
            start_position_secs,
        };
        // The run-existence check above established `cmd_tx` is `Some`, and
        // with the `stop_tx` lock held no cold start can replace it (it is
        // never cleared, only installed or replaced).
        assert!(
            self.cmd_tx.lock().unwrap().is_some(),
            "the run-existence check above established cmd_tx is Some"
        );
        let sent = match self.send_command_parts(cmd) {
            Ok(()) => true,
            Err(error) => {
                (items, start_idx, start_position_secs) = submit_queue_parts(error.0);
                false
            }
        };
        drop(stop_tx);
        if sent {
            tracing::info!(name: "player.submit.reused_run", target: "player", run_identity, "queue replacement submitted into the live run");
            let mut st = self.status.lock().unwrap();
            st.seed_from_item(&start_item, start_idx, items_len);
            // The carried position seeds the status here too (queue-handoff-and-take
            // review P2); the run's queue-start seed applies the same value.
            if let Some(secs) = start_position_secs {
                st.position_ticks = mbv_emby_model::seconds_to_ticks(secs);
            }
            return Ok(());
        }
        Err((
            ColdStartReason::SendFailed,
            items,
            start_idx,
            start_position_secs,
        ))
    }

    fn cold_start_config(&self, client: Option<&EmbyClient>, headless: bool) -> MpvRunConfig {
        let (audio_pipe_path, audio_pipe_samplerate, audio_pipe_bitdepth, always_skip_intro) =
            if let Some(client) = client {
                (
                    client.config.audio_pipe_target(),
                    client.config.audio_pipe_samplerate,
                    client.config.audio_pipe_bitdepth,
                    self.always_skip_intro,
                )
            } else {
                (None, 0, 0, false)
            };
        let (audio_pipe_path, audio_device) = if audio_pipe_path.is_some() {
            (audio_pipe_path, None)
        } else {
            (None, self.audio_device.clone())
        };
        MpvRunConfig {
            headless,
            use_mpv_config: self.use_mpv_config,
            video_cache_forward_mb: self.video_cache_forward_mb,
            video_cache_back_mb: self.video_cache_back_mb,
            no_scripts: self.no_scripts,
            always_skip_intro,
            audio_pipe_path,
            audio_pipe_samplerate,
            audio_pipe_bitdepth,
            audio_device,
        }
    }
}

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

struct PlayerThreadStart {
    pre_warmed: Option<(Mpv, bool)>,
    /// The window video route this run plays on (design D5); `None` when the run
    /// starts its own `mpv` child.
    route: Option<WindowRoute>,
    /// The controller's long-lived child spawner; the on-demand start uses it
    /// when no run was pre-warmed (design D5).
    spawner: Arc<Spawner>,
    config: MpvRunConfig,
    status: Arc<Mutex<PlayerStatus>>,
    event_tx: mpsc::Sender<PlayerEvent>,
    initial_volume: u8,
    items: Vec<ExecSlot>,
    start_idx: usize,
    /// One-time start override for the start slot, in seconds
    /// (queue-handoff-and-take design D4): `None` for every submission but a
    /// queue replacement that carries a start position.
    start_position_secs: Option<f64>,
    run_identity: mbv_ctrl::PlaybackGeneration,
    server_url: String,
    token: String,
    contexts: ServiceContexts,
    client: Option<Arc<EmbyClient>>,
    ws_tx: Option<mbv_ws::WsSender>,
    origin: PlaybackOrigin,
    subtitle_prefs: Arc<Mutex<SubtitlePrefs>>,
    shutdown_report_timeout: Arc<Mutex<Option<Duration>>>,
    stop_rx: mpsc::Receiver<()>,
    cmd_rx: mpsc::Receiver<PlayerCommand>,
    wakeup_read_fd: std::os::unix::io::RawFd,
    /// This run's exit flag (design D7): the run sets it when its loop
    /// returns, before the mpv teardown, so the Controller's reuse decision
    /// never submits into a dying run.
    run_exited: Arc<AtomicBool>,
    /// The outgoing run's track selection and mute state, when this run
    /// replaces one on the other playback host (change
    /// `toggle-video-in-window`, design D3).
    handoff_overrides: Option<HandoffOverrides>,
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

fn run_player_thread(mut start: PlayerThreadStart) {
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
    init_volume(
        &mpv,
        &start.status,
        start.initial_volume,
        start
            .handoff_overrides
            .is_some_and(|overrides| overrides.muted),
    );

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

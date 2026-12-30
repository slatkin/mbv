use super::{
    EmbyClient, EmbyItem, ExecSlot, HandoffOverrides, Mpv, MpvRunConfig, PlaybackOrigin, Player,
    PlayerCommand, PlayerEvent, PlayerStatus, QueueItem, QueueSlotId, ServiceContexts,
    SubtitlePrefs, WindowRoute, make_wakeup_pipe,
};
use crate::mpv_session::spawn::Spawner;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

mod player_thread;
use player_thread::run_player_thread;

/// Why `submit_queue_slots` fell through to a cold start (design D1, D5).
#[derive(Clone, Copy)]
enum ColdStartReason {
    NoRun,
    HeadlessMismatch,
    HostMismatch,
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
            Self::HostMismatch => "host_mismatch",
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

/// Seed `status` for a cold start of `items[start_idx]` (design D2): the item's
/// own facts, its carried start position when the submission has one, and
/// nothing the run observes later (queue-handoff-and-take review P2). The item's
/// stored ticks would briefly report a stale position until the first playback
/// observation.
fn seed_cold_start_status(
    status: &Arc<Mutex<PlayerStatus>>,
    items: &[ExecSlot],
    start_idx: usize,
    start_position_secs: Option<f64>,
) {
    let mut st = status.lock().unwrap();
    st.seed_from_item(&items[start_idx].item, start_idx, items.len());
    if let Some(secs) = start_position_secs {
        st.position_ticks = mbv_emby_model::seconds_to_ticks(secs);
    }
    st.active = true;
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
        // Both Service contexts stay shared so a Queue credential or server
        // change installed after cold start reaches a slot this run prepares.
        let contexts = ServiceContexts::new(
            Arc::clone(&self.audiobookshelf_context),
            Arc::clone(&self.subsonic_context),
            Arc::clone(&self.filesystem_folders),
        );
        let origin = if items.len() == 1 {
            PlaybackOrigin::Standalone
        } else {
            PlaybackOrigin::Queue
        };
        *self.origin.lock().unwrap() = origin;
        self.current_is_headless.store(headless, Ordering::Relaxed);
        // A new submission has observed nothing yet: its status seed carries the
        // previous run's track ids, no pause, and the item's stored progress
        // until the run's first file load (review finding 1).
        self.run_observed.store(false, Ordering::Relaxed);

        seed_cold_start_status(&status, &items, start_idx, start_position_secs);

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
        let run_observed = Arc::clone(&self.run_observed);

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
                run_observed,
            });
        });
        *self.thread_handle.lock().unwrap() = Some(handle);
        true
    }

    /// The reuse path (design D1): submit into the live run when the run
    /// exists, the headless class matches, the run plays on the host this
    /// submission wants, no stop was requested for it, its loop has not
    /// exited, and the send is accepted. The reported playback state does not
    /// decide this: an idle or parked run is still live.
    ///
    /// Checks 4–6 hold the `stop_tx` lock with the `cmd_tx` lock taken inside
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
        // A run keeps its host until it ends (change `toggle-video-in-window`,
        // design D3), so a submission that wants the other host cold-starts
        // there instead of reusing a live or parked run on the host the
        // submission no longer plays on.
        let wants_window_host = self
            .window_route_for(items[start_idx].item.is_audio())
            .is_some();
        if self.current_is_window_host.load(Ordering::Relaxed) != wants_window_host {
            return Err((
                ColdStartReason::HostMismatch,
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
            // The live run has not loaded the replacement's start item yet, so
            // the track ids the status is about to hold are the outgoing
            // item's, not this submission's: no reader may take them for the
            // run's own observation until the run's next file load
            // (invariant 44).
            self.run_observed.store(false, Ordering::Relaxed);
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
    /// This run's observation flag (review finding 1): the run sets it when it
    /// initializes its track selection.
    run_observed: Arc<AtomicBool>,
}

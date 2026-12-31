use std::os::unix::io::RawFd;
use std::path::PathBuf;

use super::PlaybackOrigin;
use super::{
    AudiobookshelfPlayerContext, EmbyClient, Mpv, MpvRunConfig, PlayerCommand, PlayerEvent,
    PlayerStatus, SubsonicPlayerContext, SubtitlePrefs, WindowRoute, init_mpv,
};
use mbv_queue::QueueItem;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use crate::mpv_session::spawn::Spawner;

// Write end of a self-pipe used to wake the player event loop immediately
// (see player_session_run.rs) instead of it polling on a fixed timeout.
// Closes the fd on drop so replacing it (each play()/play_queue() call makes
// a fresh pipe) never leaks fds.
pub(super) struct WakeupWriter(pub(super) RawFd);

impl WakeupWriter {
    pub(super) fn notify(&self) {
        let byte = [0u8; 1];
        // SAFETY: the owned pipe write descriptor is valid until Drop, and `byte`
        // points to one readable byte for the requested write length.
        unsafe {
            libc::write(self.0, byte.as_ptr().cast::<libc::c_void>(), 1);
        }
    }
}

impl Drop for WakeupWriter {
    fn drop(&mut self) {
        // SAFETY: this wrapper uniquely owns the descriptor returned by pipe(2),
        // and Drop closes it exactly once.
        unsafe {
            libc::close(self.0);
        }
    }
}

// Returns (read_fd, write end) on success. Both fds are non-blocking. `None`
// on pipe(2) failure; callers fall back to bounded polling in that case.
pub(super) fn make_wakeup_pipe() -> Option<(RawFd, WakeupWriter)> {
    let mut fds = [-1i32; 2];
    // SAFETY: `fds` points to two writable i32 slots as required by pipe(2).
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        tracing::warn!(name: "player.wakeup_pipe.create_failed", target: "player", error = %std::io::Error::last_os_error(), "pipe creation failed");
        return None;
    }
    for fd in fds {
        // SAFETY: successful pipe(2) initialized both descriptors in `fds`.
        unsafe {
            libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
        }
    }
    Some((fds[0], WakeupWriter(fds[1])))
}

#[derive(Debug)]
pub struct QuitHandle {
    pub(super) stop_tx: Arc<Mutex<Option<mpsc::Sender<()>>>>,
    pub(super) shutdown_report_timeout: Arc<Mutex<Option<Duration>>>,
}

impl QuitHandle {
    /// # Panics
    ///
    /// Panics if the `stop_tx` mutex is poisoned: a previous owner panicked
    /// while holding it.
    pub fn stop(&self) {
        if let Some(tx) = self.stop_tx.lock().unwrap().take() {
            let _ = tx.send(());
        }
    }

    /// # Panics
    ///
    /// Panics if the `shutdown_report_timeout` mutex is poisoned, or if the
    /// `stop_tx` mutex is poisoned in the `stop()` this delegates to. Both mean
    /// a previous owner panicked while holding the lock.
    pub fn stop_for_shutdown(&self, timeout: Duration) {
        *self.shutdown_report_timeout.lock().unwrap() = Some(timeout);
        self.stop();
    }
}

// ── Player ────────────────────────────────────────────────────────────────────

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent player options are not mutually exclusive (design analysis, issue #804)"
)]
pub struct Player {
    pub(super) credentials: Arc<Mutex<Option<(String, String)>>>,
    pub(super) audiobookshelf_context: Arc<Mutex<Option<AudiobookshelfPlayerContext>>>,
    pub(super) subsonic_context: Arc<Mutex<Option<SubsonicPlayerContext>>>,
    /// The Owner's Filesystem folders a local file plays from. Empty until the
    /// Owner sets them, which a packaged `mbvd` never does (PR 1174 review).
    pub(super) filesystem_folders: Arc<Mutex<Vec<PathBuf>>>,
    pub(super) show_audio_window: bool,
    pub(super) use_mpv_config: bool,
    pub(super) video_cache_forward_mb: u32,
    pub(super) video_cache_back_mb: u32,
    pub(super) no_scripts: bool,
    /// Fixed for this Player's lifetime; `Some` only for packaged-daemon
    /// clocked output (see `with_audio_device`). `None` for bare mode and
    /// the Local daemon, and for any run where pipe output is selected.
    pub(super) audio_device: Option<String>,
    pub always_skip_intro: bool,
    pub subtitle_prefs: Arc<Mutex<SubtitlePrefs>>,
    pub(super) origin: Mutex<PlaybackOrigin>,
    pub(super) current_is_headless: Arc<AtomicBool>,
    /// Whether the live run plays on the Client's window video route
    /// (`true`) or its own `mpv` child (`false`): set from `route.is_some()`
    /// at each cold start. The Owner compares it before it hands an active
    /// video to the other host (change `toggle-video-in-window`, design D3).
    pub(super) current_is_window_host: Arc<AtomicBool>,
    /// Whether the live run has begun playing its item: it has initialized its
    /// track selection, so its reported track ids, pause, and position are the
    /// run's own rather than the submission's seed. Every submission clears it,
    /// and the run's first file load sets it. The Owner reads it before it hands
    /// the run's track selection to the other playback host (change
    /// `toggle-video-in-window`, review finding 1).
    pub(super) run_observed: Arc<AtomicBool>,
    /// The live run's exit flag (design D7): the run thread sets it when its
    /// loop returns, before the mpv teardown, and each cold start installs a
    /// fresh flag — so a dying run's exit can never mark the new run.
    pub(super) run_exited: Mutex<Arc<AtomicBool>>,
    pub event_tx: mpsc::Sender<PlayerEvent>,
    pub(super) stop_tx: Arc<Mutex<Option<mpsc::Sender<()>>>>,
    pub(super) shutdown_report_timeout: Arc<Mutex<Option<Duration>>>,
    pub cmd_tx: Arc<Mutex<Option<mpsc::Sender<PlayerCommand>>>>,
    pub(super) wakeup_fd: Arc<Mutex<Option<WakeupWriter>>>,
    pub(super) pre_warmed_mpv: Arc<Mutex<Option<(Mpv, bool)>>>,
    /// The window video route the Owner holds (design D5): the daemon's control
    /// path sets it while a Client's window offers one, and each run start reads
    /// it. `None` on every Owner without a route.
    pub(super) window_route: Mutex<Option<WindowRoute>>,
    /// The one long-lived child spawner. Every playback run and `pre_warm`
    /// start their `mpv` child through it, so `PR_SET_PDEATHSIG` ties each
    /// child to a thread that outlives the run (design D5).
    pub(super) spawner: Arc<Spawner>,
    /// Test-only inhibit (`PlayerProxy::stub`): `submit_queue_slots` keeps its
    /// queue/status seeding but never spawns the player thread, whose first
    /// act is `init_mpv` — a live `mpv` child process that unit tests must
    /// not start (issue #757).
    pub(super) mpv_inhibited: AtomicBool,
    pub status: Arc<Mutex<PlayerStatus>>,
    pub(super) thread_handle: Mutex<Option<thread::JoinHandle<()>>>,
    pub(super) ws_tx: Arc<Mutex<Option<mbv_ws::WsSender>>>,
}

impl std::fmt::Debug for Player {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Server URL + token are never rendered; thread/mpv handles and
        // channels have no useful Debug form.
        let has_credentials = self
            .credentials
            .lock()
            .is_ok_and(|credentials| credentials.is_some());
        f.debug_struct("Player")
            .field("has_credentials", &has_credentials)
            .field("show_audio_window", &self.show_audio_window)
            .field("use_mpv_config", &self.use_mpv_config)
            .field("video_cache_forward_mb", &self.video_cache_forward_mb)
            .field("video_cache_back_mb", &self.video_cache_back_mb)
            .field("no_scripts", &self.no_scripts)
            .field("audio_device", &self.audio_device)
            .field("always_skip_intro", &self.always_skip_intro)
            .finish_non_exhaustive()
    }
}

impl Player {
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "independent player options keep the constructor explicit (design analysis, issue #804)"
    )]
    #[must_use]
    pub fn new(
        server_url: String,
        token: String,
        show_audio_window: bool,
        use_mpv_config: bool,
        no_scripts: bool,
        always_skip_intro: bool,
        subtitle_prefs: SubtitlePrefs,
        event_tx: mpsc::Sender<PlayerEvent>,
        ws_tx: Option<mbv_ws::WsSender>,
    ) -> Self {
        Player {
            credentials: Arc::new(Mutex::new(
                (!server_url.is_empty() || !token.is_empty()).then_some((server_url, token)),
            )),
            audiobookshelf_context: Arc::new(Mutex::new(None)),
            subsonic_context: Arc::new(Mutex::new(None)),
            filesystem_folders: Arc::new(Mutex::new(Vec::new())),
            show_audio_window,
            use_mpv_config,
            video_cache_forward_mb: mbv_config::DEFAULT_VIDEO_CACHE_FORWARD_MB,
            video_cache_back_mb: mbv_config::DEFAULT_VIDEO_CACHE_BACK_MB,
            no_scripts,
            audio_device: None,
            always_skip_intro,
            subtitle_prefs: Arc::new(Mutex::new(subtitle_prefs)),
            origin: Mutex::new(PlaybackOrigin::Standalone),
            current_is_headless: Arc::new(AtomicBool::new(false)),
            current_is_window_host: Arc::new(AtomicBool::new(false)),
            run_observed: Arc::new(AtomicBool::new(false)),
            run_exited: Mutex::new(Arc::new(AtomicBool::new(false))),
            event_tx,
            stop_tx: Arc::new(Mutex::new(None)),
            shutdown_report_timeout: Arc::new(Mutex::new(None)),
            cmd_tx: Arc::new(Mutex::new(None)),
            wakeup_fd: Arc::new(Mutex::new(None)),
            pre_warmed_mpv: Arc::new(Mutex::new(None)),
            window_route: Mutex::new(None),
            spawner: Arc::new(Spawner::new()),
            mpv_inhibited: AtomicBool::new(false),
            status: Arc::new(Mutex::new(PlayerStatus::default())),
            thread_handle: Mutex::new(None),
            ws_tx: Arc::new(Mutex::new(ws_tx)),
        }
    }

    /// Returns a cloneable handle for fetching stage artwork using this
    /// Player's live Service credentials (including Queue credentials).
    #[must_use]
    pub fn artwork_handle(&self) -> crate::PlayerArtworkHandle {
        crate::PlayerArtworkHandle::new(
            Arc::clone(&self.credentials),
            Arc::clone(&self.audiobookshelf_context),
            Arc::clone(&self.subsonic_context),
        )
    }

    /// Sets the video cache budgets projected on every run for this Player's lifetime.
    #[must_use]
    pub fn with_video_cache(mut self, forward_mb: u32, back_mb: u32) -> Self {
        self.video_cache_forward_mb = forward_mb;
        self.video_cache_back_mb = back_mb;
        self
    }

    /// Sets the fixed ALSA device identifier packaged-daemon clocked output
    /// projects on every run for the remainder of this Player's lifetime
    /// (restart-required, matching `audio_device`'s owner-local semantics).
    /// Bare mode and the Local daemon must never call this.
    #[must_use]
    pub fn with_audio_device(mut self, audio_device: Option<String>) -> Self {
        self.audio_device = audio_device;
        self
    }

    /// Runs every run against the `libmpv` IPC socket that another process
    /// serves, instead of starting an `mpv` child (`add-android-tv-app` design
    /// D3). No run then owns a process, so a run's end stops playback and
    /// closes the socket, and later runs connect to the same host.
    #[must_use]
    pub fn with_external_mpv_ipc(mut self, socket_path: PathBuf) -> Self {
        self.spawner = Arc::new(Spawner::in_process(socket_path));
        self
    }

    /// The external `libmpv` IPC socket this Player runs against, when it
    /// drives a host another process serves instead of an `mpv` child
    /// (`add-android-tv-app` design D3). `None` for the child-process and
    /// window-route hosts.
    #[must_use]
    pub fn external_mpv_ipc(&self) -> Option<&std::path::Path> {
        self.spawner.external_socket()
    }

    /// # Panics
    ///
    /// Panics if the `pre_warmed_mpv` mutex is poisoned, i.e. a previous owner
    /// panicked while holding it. The lock is only taken after `init_mpv`
    /// succeeds; a failed pre-warm never reaches it.
    pub fn pre_warm(&self, pipe_path: Option<String>, samplerate: u32, bitdepth: u8) {
        if pipe_path.is_none() {
            return;
        }
        let config = MpvRunConfig {
            headless: true,
            use_mpv_config: self.use_mpv_config,
            video_cache_forward_mb: self.video_cache_forward_mb,
            video_cache_back_mb: self.video_cache_back_mb,
            no_scripts: self.no_scripts,
            always_skip_intro: self.always_skip_intro,
            audio_pipe_path: pipe_path,
            audio_pipe_samplerate: samplerate,
            audio_pipe_bitdepth: bitdepth,
            audio_device: None,
        };
        match init_mpv(&self.spawner, None, &config) {
            Ok(warmed) => {
                tracing::info!(name: "player.mpv.prewarmed", target: "player", "pre-warmed mpv for pipe output");
                *self.pre_warmed_mpv.lock().unwrap() = Some(warmed);
            }
            Err(e) => {
                tracing::warn!(name: "player.mpv.prewarm_failed", target: "player", error = %e, "mpv pre-warm failed");
            }
        }
    }

    /// Holds or clears the window video route (design D5): the daemon's control
    /// path sets it when a Client's window offers one and clears it when that
    /// Client's connection closes. Each run start reads it, so a run that
    /// already started keeps its host until it ends.
    ///
    /// # Panics
    ///
    /// Panics if the `window_route` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn set_window_route(&self, route: Option<WindowRoute>) {
        *self.window_route.lock().unwrap() = route;
    }

    /// The hosts one cold start may use (design D5): the window video route the
    /// run plays on, and the pre-warmed session it may take. The route is taken
    /// when the Owner holds one and the item is not audio (the same `is_audio`
    /// fact `headless_for` uses). A run that takes the route never takes the
    /// pre-warmed session — a pre-warmed headless child is the wrong host, so it
    /// is dropped instead — and the first video run after Owner start still
    /// plays on the route.
    ///
    /// A route the Owner has ended counts as no route (design D6): its holder's
    /// connection closed or another window holds it now, so the run starts its
    /// own child instead of failing on a route nobody hosts.
    ///
    /// # Panics
    ///
    /// Panics if the `window_route` or `pre_warmed_mpv` mutex is poisoned: a
    /// previous owner panicked while holding it.
    pub(super) fn cold_start_hosts(
        &self,
        is_audio: bool,
    ) -> (Option<WindowRoute>, Option<(Mpv, bool)>) {
        let route = self.window_route_for(is_audio);
        let pre_warmed = self.pre_warmed_mpv.lock().unwrap().take();
        if route.is_some() {
            return (route, None);
        }
        (route, pre_warmed)
    }

    /// The window video route a run of this start item plays on, or `None` for
    /// its own `mpv` child: audio never takes the route, and an ended route
    /// counts as none.
    ///
    /// # Panics
    ///
    /// Panics if the `window_route` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub(super) fn window_route_for(&self, is_audio: bool) -> Option<WindowRoute> {
        if is_audio {
            return None;
        }
        let held = self.window_route.lock().unwrap().clone();
        held.filter(WindowRoute::is_live)
    }

    /// Whether the live run plays on the Client's window video route (change
    /// `toggle-video-in-window`, design D3): `true` for a run started on the
    /// route, `false` for a run on its own `mpv` child. A run keeps its host
    /// until it ends, so the Owner reads this to see whether a requested host
    /// switch still has a live run to hand off.
    #[must_use]
    pub fn current_run_is_window_host(&self) -> bool {
        self.current_is_window_host.load(Ordering::Relaxed)
    }

    /// Whether the live run has begun playing its item (change
    /// `toggle-video-in-window`, review finding 1): its first file load has
    /// initialized the track selection, so its reported track ids, pause, and
    /// position are the run's own. A run that has not reached that point still
    /// reports the submission's seed, which carries the previous run's track ids
    /// and no pause, so the Owner must not hand those over.
    #[must_use]
    pub fn run_observed(&self) -> bool {
        self.run_observed.load(Ordering::Relaxed)
    }

    /// Mark the live run as having initialized its tracks, so a test's status is
    /// the run's own report rather than a submission's seed (change
    /// `toggle-video-in-window`, review finding 1).
    #[cfg(any(test, feature = "test"))]
    pub fn note_run_observed(&self) {
        self.run_observed.store(true, Ordering::Relaxed);
    }

    /// Update the local Player owner's Emby access after late Service setup.
    /// This is intentionally an in-process seam; it is not part of ctrl.
    ///
    /// # Panics
    ///
    /// Panics if the `credentials` mutex is poisoned: a previous owner panicked
    /// while holding it.
    pub fn update_emby_credentials(&self, server_url: String, token: String) {
        // The playback thread snapshots these fields when a run starts. The
        // mutexes keep late setup and a concurrent submission from racing.
        let mut credentials = self.credentials.lock().unwrap();
        if server_url.is_empty() && token.is_empty() {
            *credentials = None;
        } else {
            *credentials = Some((server_url, token));
        }
    }

    /// # Panics
    ///
    /// Panics if the `credentials` mutex is poisoned (through the
    /// `update_emby_credentials` call below) or if the `ws_tx` mutex is
    /// poisoned. Both mean a previous owner panicked while holding the lock.
    pub fn update_emby_runtime(&self, server_url: String, token: String, ws_tx: mbv_ws::WsSender) {
        self.update_emby_credentials(server_url, token);
        *self.ws_tx.lock().unwrap() = Some(ws_tx);
    }

    /// Drop the local Player owner's Emby access and WebSocket sender when the
    /// Service setup is removed. New Emby runs then fail admission, and no
    /// further events can be sent on the old server's socket.
    ///
    /// # Panics
    ///
    /// Panics if the credentials or `ws_tx` mutex is poisoned.
    pub fn clear_emby_runtime(&self) {
        self.update_emby_credentials(String::new(), String::new());
        *self.ws_tx.lock().unwrap() = None;
    }

    /// Replace or clear runtime-only Audiobookshelf access. This seam is
    /// deliberately in-process and is not represented by PlayerCommand/ctrl.
    ///
    /// # Panics
    ///
    /// Panics if the `audiobookshelf_context` mutex is poisoned: a previous
    /// owner panicked while holding it.
    pub fn update_audiobookshelf_context(&self, context: Option<AudiobookshelfPlayerContext>) {
        *self.audiobookshelf_context.lock().unwrap() = context;
    }

    /// Replace or clear runtime-only Subsonic access, which a track's stream
    /// request is built from when its slot is prepared (change
    /// `add-subsonic-service`, design D11). This seam is deliberately
    /// in-process and is not represented by PlayerCommand/ctrl.
    ///
    /// # Panics
    ///
    /// Panics if the `subsonic_context` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn update_subsonic_context(&self, context: Option<SubsonicPlayerContext>) {
        *self.subsonic_context.lock().unwrap() = context;
    }

    /// Replace the Filesystem folders a local file plays from (PR 1174 review).
    /// The Owner calls it on start and on every Filesystem setup change, so a
    /// removed folder or a disabled Service stops local playback at once.
    ///
    /// # Panics
    ///
    /// Panics if the `filesystem_folders` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn update_filesystem_folders(&self, folders: Vec<PathBuf>) {
        *self.filesystem_folders.lock().unwrap() = folders;
    }

    /// Audiobookshelf admission belongs only to this in-process Player. The
    /// prepared-source boundary and the closed reporting/finalization
    /// lifecycle are owner-local code paths in `PlaybackRun`; the current
    /// context is the runtime gate that makes that complete capability
    /// available. Clearing it immediately makes new Bound admission fail.
    ///
    /// # Panics
    ///
    /// Panics if the `audiobookshelf_context` mutex is poisoned: a previous
    /// owner panicked while holding it.
    pub fn can_admit_audiobookshelf(&self) -> bool {
        self.audiobookshelf_context.lock().unwrap().is_some()
    }

    /// # Panics
    ///
    /// Panics if the `audiobookshelf_context` mutex is poisoned: a previous
    /// owner panicked while holding it.
    #[cfg(any(test, feature = "test"))]
    pub fn audiobookshelf_generation(&self) -> Option<mbv_core::service_runtime::SetupGeneration> {
        self.audiobookshelf_context
            .lock()
            .unwrap()
            .as_ref()
            .map(AudiobookshelfPlayerContext::generation)
    }

    /// # Panics
    ///
    /// Panics if the `credentials` mutex is poisoned: a previous owner panicked
    /// while holding it.
    #[cfg(any(test, feature = "test"))]
    pub fn emby_credentials(&self) -> Option<(String, String)> {
        self.credentials.lock().unwrap().clone()
    }

    /// The generation of the installed Subsonic context, so the owner's wiring
    /// is observable: a track's stream request resolves through that context
    /// (change `mbvd-queue-credentials`, design D5a).
    ///
    /// # Panics
    ///
    /// Panics if the `subsonic_context` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[cfg(any(test, feature = "test"))]
    pub fn subsonic_generation(&self) -> Option<mbv_core::service_runtime::SetupGeneration> {
        self.subsonic_context
            .lock()
            .unwrap()
            .as_ref()
            .map(SubsonicPlayerContext::generation)
    }

    /// The Subsonic credential-rejection hook the installed context carries, so
    /// a test can see that the local route reports a rejection (change
    /// `mbvd-queue-credentials`, design D5a).
    ///
    /// # Panics
    ///
    /// Panics if the `subsonic_context` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[cfg(any(test, feature = "test"))]
    pub fn subsonic_rejection_hook(&self) -> Option<crate::ScrobbleRejectionHook> {
        self.subsonic_context
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|context| context.rejection_hook().cloned())
    }

    /// # Panics
    ///
    /// Panics if the `thread_handle` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn join(&self) {
        let handle = self.thread_handle.lock().unwrap().take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }

    /// Join the player thread but give up after `timeout`. Used on SIGHUP/SIGTERM
    /// so the process always exits even if an HTTP call is hanging.
    ///
    /// # Panics
    ///
    /// Panics if the `thread_handle` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn join_or_timeout(&self, timeout: std::time::Duration) {
        let handle = self.thread_handle.lock().unwrap().take();
        if let Some(h) = handle {
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            std::thread::spawn(move || {
                let _ = h.join();
                let _ = tx.send(());
            });
            let _ = rx.recv_timeout(timeout);
        }
    }

    /// Advance the active playback sequence generation.
    ///
    /// # Panics
    ///
    /// Panics if the status mutex is poisoned.
    pub fn advance_sequence_generation(&self) -> u64 {
        let mut status = self.status.lock().unwrap();
        status.sequence_generation = status.sequence_generation.saturating_add(1);
        status.sequence_generation
    }

    /// Send `cmd` to the live run's command channel and, once it is accepted,
    /// wake the run's command loop. Returns the send result: `Err` wraps the
    /// command when no run exists (`cmd_tx` is `None`) or the run's channel
    /// is closed, so the caller can recover its payload.
    ///
    /// # Panics
    ///
    /// Panics if the `cmd_tx` mutex is poisoned, or, once a command has been
    /// sent, if the `wakeup_fd` mutex is poisoned. Both mean a previous owner
    /// panicked while holding the lock.
    pub(super) fn send_command_parts(
        &self,
        cmd: PlayerCommand,
    ) -> Result<(), mpsc::SendError<PlayerCommand>> {
        let result = match self.cmd_tx.lock().unwrap().as_ref() {
            Some(tx) => tx.send(cmd),
            None => Err(mpsc::SendError(cmd)),
        };
        if result.is_ok()
            && let Some(w) = self.wakeup_fd.lock().unwrap().as_ref()
        {
            w.notify();
        }
        result
    }

    /// Returns `true` if the command was sent, `false` if the player thread is gone.
    ///
    /// # Panics
    ///
    /// Panics if the `cmd_tx` mutex is poisoned, or, once a command has been
    /// sent, if the `wakeup_fd` mutex is poisoned. Both mean a previous owner
    /// panicked while holding the lock.
    pub fn send_command(&self, cmd: PlayerCommand) -> bool {
        self.send_command_parts(cmd).is_ok()
    }

    /// Replace the command sender with a test observer and return its receiver.
    ///
    /// # Panics
    ///
    /// Panics if the command sender mutex is poisoned.
    #[cfg(any(test, feature = "test"))]
    pub fn spy_on_commands(&self) -> mpsc::Receiver<PlayerCommand> {
        let (tx, rx) = mpsc::channel();
        *self.cmd_tx.lock().unwrap() = Some(tx);
        rx
    }

    /// Marks this player so every later `submit_queue_slots` keeps its
    /// queue/status seeding but never spawns the player thread — whose
    /// first act is a live `init_mpv` child process tests must not start
    /// (issue #757).
    /// Used by externally built players that only feed the command-watching
    /// paths, e.g. `cold_player()`.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn with_mpv_inhibited(self) -> Self {
        self.mpv_inhibited
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self
    }
    /// # Panics
    ///
    /// Panics if the local `status` mutex is poisoned, or if a mutex locked by
    /// the `send_command` call this makes is poisoned (its `cmd_tx` and, on a
    /// successful send, `wakeup_fd`) — in each case a previous owner panicked
    /// while holding the lock.
    pub fn set_paused(&self, paused: bool) -> bool {
        match self.status.lock().unwrap().toggle_to_reach(paused) {
            Some(cmd) => self.send_command(cmd),
            None => false,
        }
    }

    /// Seed queue/status state without starting playback. Used when a freshly
    /// spawned local daemon should inherit a queue snapshot before any thin
    /// client connects, while an already-running daemon keeps its live state.
    ///
    /// # Panics
    ///
    /// Panics if the `status` mutex is poisoned: a previous owner panicked
    /// while holding it.
    pub fn set_initial_queue(&self, items: &[QueueItem], cursor: usize) {
        let mut st = self.status.lock().unwrap();
        if items.is_empty() {
            st.position_ticks = 0;
            st.runtime_ticks = 0;
            st.paused = false;
            st.current_idx = 0;
            st.queue_len = 0;
            st.active = false;
            st.clear_current_item_metadata();
            return;
        }

        let cursor = cursor.min(items.len().saturating_sub(1));
        let start_item = &items[cursor];
        st.seed_from_item(start_item, cursor, items.len());
        st.active = false;
    }

    // Pipe mode always forces headless (no video window), regardless of item
    // type. Reads `audio_pipe_enabled` from `client.config` (rather than a
    // field cached on `Player`) so a setting toggled mid-session takes effect
    // on the very next play() call instead of requiring an app restart.
    pub fn headless_for(&self, client: &EmbyClient, is_audio: bool) -> bool {
        client.config.audio_pipe_enabled || (!self.show_audio_window && is_audio)
    }

    /// # Panics
    ///
    /// Panics if the `stop_tx` mutex is poisoned, or if the `wakeup_fd` mutex is
    /// poisoned. Both mean a previous owner panicked while holding the lock.
    pub fn stop(&self) {
        tracing::info!(name: "player.stop.requested", target: "player", "player stop requested");
        if let Some(tx) = self.stop_tx.lock().unwrap().take() {
            let _ = tx.send(());
        }
        if let Some(w) = self.wakeup_fd.lock().unwrap().as_ref() {
            w.notify();
        }
        // Don't clear cmd_tx here: a LoadNew command sent after stop() must still
        // reach the thread so it can cancel the quit and load the new file instead.
    }

    /// # Panics
    ///
    /// Panics if the `shutdown_report_timeout` mutex is poisoned, or if the
    /// `stop_tx`/`wakeup_fd` mutexes are poisoned in the `stop()` this delegates
    /// to. All mean a previous owner panicked while holding the lock.
    pub fn stop_for_shutdown(&self, timeout: Duration) {
        *self.shutdown_report_timeout.lock().unwrap() = Some(timeout);
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_debug_redacts_credentials() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let player = Player::new(
            "http://emby:8096".to_string(),
            "emby-secret-token".to_string(),
            false,
            false,
            false,
            false,
            SubtitlePrefs::default(),
            tx,
            None,
        );
        let rendered = format!("{player:?}");
        assert!(rendered.contains("Player"));
        assert!(!rendered.contains("emby-secret-token"));
    }
}

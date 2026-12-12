//! The GUI Client's core thread (design D3 of `add-tauri-gui-client`): one
//! synchronous thread creates the `App`, attaches to the Owner, and runs
//! `ClientCore::tick` in a loop behind the window.
//!
//! The window's handlers never touch the `App`. They push a [`CoreInput`]
//! value into the thread's channel, and the thread waits on that channel with
//! a timeout of `CLIENT_IDLE_CADENCE`, so an input, a `ClientWaker` wake, or
//! the idle cadence each produce one tick. Each tick sends the batch of the
//! sections it changed through the section sink, and sends nothing when no
//! section changed (design D2). `main` wires that sink to the window channel,
//! and the window pushes into the channel; the tests mock both, so no window
//! or tokio runtime runs here (design D12).

use std::fmt;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::gui_core::{GuiCore, GuiPinCommand};
use mbv_client_core::{
    CLIENT_IDLE_CADENCE, ClientCore, WindowFocusRequest, WindowVideoCoreRequest, load_config,
};
use mbv_config::ensure_runtime_dir;
use mbv_surfaces::FocusStack;
use mbv_surfaces::queue::QueueSurface;
use mbv_surfaces::queue_playback::QueuePlaybackSurface;
use mbv_surfaces::status_bar::StatusBarSurface;
use mbv_ui_model::queue_rows::queue_media_rows;
use mbv_ui_model::settings::PanelFocus;
use mbv_ui_msg::{ComponentId, KeyEvent};

use crate::art::ArtRequest;
use crate::attach::{AttachCampaign, LibraryOwnerSteps};
use crate::bridge::keys::KeyTarget;
use crate::bridge::layout::{LayoutReport, LayoutSize, ListId};
use crate::bridge::sections::GuiSectionBatch;
use crate::leaves::QueueLeaf;
use crate::painted_choices::PaintedChoices;
use crate::sections::{SectionLedger, SectionSources, SentRevisions};

mod intents;
mod launch_restore;
mod overlays;
mod pointer;
mod settings;
mod tick_host;

use self::launch_restore::GuiLaunchRestore;

/// One message the core thread's channel carries (design D3): the front
/// end's translated input, a layout report, the wake value the installed
/// `ClientWaker` sends, or the window's close.
#[derive(Debug)]
pub enum CoreInput {
    /// A key chord, translated on the Rust side (design D6), with the panel
    /// the window's pointer resolved for it (design D2 of
    /// `gui-pointer-target-interaction`). The core sets its Panel focus from
    /// the target, then routes the key through `GuiCore::route_gui_input` with the
    /// focused surface as its leaf.
    Key { key: KeyEvent, target: KeyTarget },
    /// A pointer event the window received and no control claimed: a move, a
    /// release, a cancel, a leave, or a wheel. It names no target and no
    /// point — a press arrives as a [`CoreInput::PointerAct`] — so its one
    /// effect is the silent prefix-mode disarm every pointer event applies.
    PointerActivity,
    /// A press or right press the window root received and no control
    /// claimed (design D8): it lands outside every painted control, so it
    /// disarms prefix mode and closes the open overlay, if any, without
    /// reaching what is painted beneath.
    OutsidePress,
    /// A layout report from the window. The report applies to the Surface
    /// state's capacity; it marks no section and forces no batch (design D4).
    Layout(LayoutReport),
    /// One Library panel request (add-gui-library-panel design D2): the
    /// window content's `library` command. The core applies it through
    /// [`GuiCore::apply_gui_library_command`], after the Panel-focus adapter sets
    /// Library focus (design D3 of `gui-pointer-target-interaction`).
    Library(crate::gui_core::GuiLibraryCommand),
    /// One Settings screen request (`add-gui-settings-screen` design D5): the
    /// window content's `settings` command. The core applies it through
    /// [`GuiCore::apply_gui_settings_command`].
    Settings(crate::gui_core::GuiSettingsCommand),
    /// One Playlists screen request: the window content's `playlists`
    /// command, applied through [`GuiCore::apply_gui_playlists_command`].
    Playlists(crate::gui_core::GuiPlaylistsCommand),
    /// One Snapcast screen request (`add-snapcast-service` design D8): the
    /// top bar's Snapcast route and the screen's own controls, applied
    /// through [`GuiCore::apply_gui_snapcast_command`].
    Snapcast(crate::gui_core::GuiSnapcastCommand),
    /// One pin request the window reports (design D10 of `add-gui-pin-window`):
    /// a refusal flashes the host's reason as a warning toast, and an accepted
    /// pin's state is held for the launch-state save and reported to the local
    /// Owner (`ReportPinnedWindow`).
    Pin(crate::gui_core::GuiPinCommand),
    /// One neutral list act (design D7 of `gui-component-architecture`): the
    /// core resolves it against the frames the window painted and runs the
    /// destination's own command. An act the window owns resolves to nothing.
    List(crate::bridge::intent::GuiListIntent),
    /// One neutral Hero act (design D7): the core resolves it against the Hero
    /// the window painted and runs the destination's own command. An act the
    /// window owns resolves to nothing.
    Hero(crate::bridge::intent::GuiHeroIntent),
    /// One pointer act (design D8): the component names the semantic target
    /// it painted and the gesture, so the core runs the per-target handling
    /// the hit map reaches today. Until the components send it, the act is a
    /// documented no-op.
    PointerAct(crate::bridge::intent::GuiPointerAct),
    /// The window asks for a full snapshot (design D4): the core releases
    /// every section the window holds, so the next batch carries every present
    /// section at its current revision. It marks no section.
    Sync,
    /// One image load the `mbv-art` scheme raised (design D7 of
    /// `gui-change-driven-sections`): the tick host answers it through the
    /// `App`'s read-only cache queries, with no mark and no `input_received`.
    Art(ArtRequest),
    /// The wake value the installed `ClientWaker` sends (design D3), so
    /// Owner events and timers wake the core as they wake the TUI.
    Wake,
    /// Whether the window can host a video run's mpv core
    /// (`add-gui-inline-video` design D7, D8): `true` once its renderer runs
    /// on the GL backend, `false` when the window closes. The App keeps the
    /// fact; the `video_in_window` setting and the Owner's advertised
    /// capability gate the offer it sends (design D7).
    WindowVideoRoute { available: bool },
    /// The window's answer to the Owner's request that it host `run`'s mpv
    /// core (`add-gui-inline-video` design D7): `Ok(())` when the core lives
    /// and its IPC socket listens, `Err(reason)` with the text the Owner fails
    /// the run with.
    WindowVideoCoreReply {
        run: u64,
        result: Result<(), String>,
    },
    /// The window closed (design D9). The `main` window's `Destroyed` event
    /// delivers it (design D9's close delivery): the App's waker keeps the
    /// channel connected for the core thread's whole life, so a sender drop
    /// cannot carry the close, and the run ends on this input instead. The
    /// attached run answers it as a quit: the quit edge runs (a no-op on the
    /// window that is already gone), the run ends, and the run's exit
    /// boundary tears the shared state down before the `App`'s drop releases
    /// the Client.
    Close,
}

/// The sink every sent batch goes through (design D1). Production wires
/// the window channel's `WindowEvent::Batch`; the tests mock it with a
/// channel.
pub type SectionSink = Box<dyn Fn(GuiSectionBatch) + Send + 'static>;

/// The edge that closes the window (design D9): a routed quit key's close, and
/// an announced Owner shutdown's orderly exit, wired by `main` to the window's
/// close. The tests capture it with a channel.
pub type QuitSink = Box<dyn Fn() + Send + 'static>;

/// What the Owner asks the window to do with its pinned state (`gui-pin-window`
/// design D12, D13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinnedWindowRequest {
    /// Hide the window when shown, show it when hidden (the Owner's toggle).
    Toggle,
    /// Pin (`true`) or unpin (`false`) the window, as a header press does.
    Set(bool),
}

/// The edge that forwards the Owner's pinned-window requests to the window
/// (`gui-pin-window` design D12, D13): `main` wires it to the window channel.
/// The tests capture it with a channel.
pub type PinnedWindowSink = Box<dyn Fn(PinnedWindowRequest) + Send + 'static>;

/// The edge that pushes the Owner's request that this window host a video run's
/// mpv core (`add-gui-inline-video` design D7): `main` wires it to the window
/// channel, and the window's route answers through `CoreLink`. The tests
/// capture it with a channel.
pub type WindowVideoSink = Box<dyn Fn(WindowVideoCoreRequest) + Send + 'static>;

/// The edge that pushes the Owner's request that this window come forward
/// (`add-gui-inline-video` design D16, D19): `main` wires it to the window
/// channel, and the window brings itself forward. The tests capture it with a
/// channel.
pub type FocusWindowSink = Box<dyn Fn(WindowFocusRequest) + Send + 'static>;

/// Start the core thread (design D3): it loads the configuration, attaches
/// to the Owner, and runs the tick loop for the life of the window. The
/// thread ends when the window closes: `main` sends a [`CoreInput::Close`]
/// through the returned sender. The window's `CoreLink` pushes through the
/// same sender and never touches the `App` (design D3).
/// The App's waker keeps the channel connected for the thread's whole life,
/// so a sender drop cannot carry the close.
///
/// The caller joins the returned handle after the window's event loop ends:
/// the run's exit boundary runs the shared Client exit teardown, and the
/// join holds the process until it completes, so a quit or a window close
/// persists its state before the process exits.
#[must_use]
pub fn spawn(
    sink: SectionSink,
    quit: QuitSink,
    pin_toggle: PinnedWindowSink,
    window_video: WindowVideoSink,
    focus_window: FocusWindowSink,
) -> (Sender<CoreInput>, JoinHandle<()>) {
    let (tx, rx) = mpsc::channel();
    // The waker's clone stays inside the `App`; the returned sender goes to
    // the commands' managed state.
    let waker_tx = tx.clone();
    let handle = std::thread::spawn(move || {
        if let Err(error) = ensure_runtime_dir() {
            tracing::error!(
                name: "gui_core.runtime_dir_failed",
                target: "gui_core",
                error = %error,
                "runtime directory unavailable; the core thread ends"
            );
            return;
        }
        let config = match load_config() {
            Ok(config) => config,
            Err(error) => {
                tracing::error!(
                    name: "gui_core.config_failed",
                    target: "gui_core",
                    error = %error,
                    "configuration failed to load; the core thread ends"
                );
                return;
            }
        };
        // The GUI Client's `ClientCapabilities` claim the local link's
        // `named-queues` (gui-named-queues design D7) before its first Owner
        // connection, and its attach claims no Pin-swap participation.
        let steps = LibraryOwnerSteps::new(&config);
        attach_and_run(
            rx,
            sink,
            quit,
            pin_toggle,
            window_video,
            focus_window,
            &steps,
            waker_tx,
        );
    });
    (tx, handle)
}

/// Attach to the Owner and run the core's loop (`add-gui-inline-video` put the
/// attached core's held facts on one path): the campaign's pre-attach states
/// first, then the [`CoreThread`] over the `App` it attached, the facts the
/// window reported before the attach, the waker, and the loop.
fn attach_and_run(
    rx: Receiver<CoreInput>,
    sink: SectionSink,
    quit: QuitSink,
    pin_toggle: PinnedWindowSink,
    window_video: WindowVideoSink,
    focus_window: FocusWindowSink,
    steps: &LibraryOwnerSteps,
    waker: Sender<CoreInput>,
) {
    let outcome = {
        let mut campaign = AttachCampaign::new(&rx, &sink, steps);
        let outcome = campaign.run();
        (
            outcome,
            campaign.sent_revisions(),
            campaign.pinned_fact(),
            campaign.video_route_fact(),
        )
    };
    match outcome {
        (Ok(app), sent, pinned, video_route) => {
            let mut core = CoreThread::new(
                GuiCore::new(app),
                rx,
                sink,
                quit,
                pin_toggle,
                window_video,
                focus_window,
            );
            core.resume_after_attach(sent);
            if let Some(pinned) = pinned {
                core.apply_pre_attach_pin(pinned);
            }
            if let Some(available) = video_route {
                core.apply_pre_attach_video_route(available);
            }
            core.install_waker(waker);
            core.run();
        }
        (Err(end), ..) => tracing::info!(
            name: "gui_core.attach_ended",
            target: "gui_core",
            end = ?end,
            "the attach ended without an App"
        ),
    }
}

/// The core thread's state (design D3): the [`GuiCore`] wrapping the attached
/// `App`, the first slice's Surface state, and the channel every input and
/// wake feeds. The GUI Client owns its `App` by composition (design D4 of
/// `decouple-client-core`), so every core read and write goes through the
/// wrapper.
pub struct CoreThread {
    core: GuiCore,
    focus: FocusStack,
    queue: QueueSurface,
    /// The Queue playback Surface state: the transport band's focus
    /// presentation and the seek throttle.
    playback: QueuePlaybackSurface,
    status_bar: StatusBarSurface,
    /// The panel container's painted size from the last `LayoutReport`
    /// (design D10). The window picks the panel state from the panel
    /// container's measured size, the same measurement this report carries,
    /// so the core stores it without classifying it: the reported capacity
    /// already measures the layout that size painted.
    container_size: LayoutSize,
    rx: Receiver<CoreInput>,
    sink: SectionSink,
    /// The edge that closes the window (design D9): a routed quit key closes
    /// the window through it.
    quit: QuitSink,
    /// The edge that forwards the Owner's pinned-window toggle (design D12).
    pin_toggle: PinnedWindowSink,
    /// The edge that pushes the Owner's request that this window host a video
    /// run's mpv core (`add-gui-inline-video` design D7).
    window_video: WindowVideoSink,
    /// The edge that pushes the Owner's request that this window come forward
    /// (`add-gui-inline-video` design D16, D19).
    focus_window: FocusWindowSink,
    /// The inputs one step's wait collected, for the tick's input phase.
    pending: Vec<CoreInput>,
    /// The section ledger (design D2): the last built value of each section,
    /// the revision it carries, and what the window holds.
    ledger: SectionLedger,
    /// The open overlay's choice lists as the last sent batch painted them
    /// (add-tauri-gui-client row 6.5): a chooser or popover row's press
    /// resolves its painted index against these, so a list change between the
    /// paint and the press selects the painted choice or nothing.
    painted: PaintedChoices,
    /// The wait between ticks. Production keeps `CLIENT_IDLE_CADENCE`; the
    /// step test zeroes it.
    idle_cadence: Duration,
    /// The saved GUI launch location and its restore phase (design D9).
    launch_restore: GuiLaunchRestore,
}

impl CoreThread {
    /// A core over an attached `App` (design D3): it owns the first slice's
    /// Surface state and the channel every input and wake feeds.
    #[must_use]
    pub fn new(
        mut core: GuiCore,
        rx: Receiver<CoreInput>,
        sink: SectionSink,
        quit: QuitSink,
        pin_toggle: PinnedWindowSink,
        window_video: WindowVideoSink,
        focus_window: FocusWindowSink,
    ) -> Self {
        // The GUI Client's App rules come first (add-gui-library-panel design
        // D4, D9): the GUI arranges its own panels from its measured size and
        // keeps its own launch location, so the TUI's Mini check and its hidden
        // empty queue column never apply here. These rules sit on top of the
        // capabilities `attach_owner` recorded for this Client.
        // The GUI presents no letter-pill row, so no list narrows to a group.
        core.app_mut().disable_letter_pills();
        let mut focus = FocusStack::new();
        // The first slice mounts the Queue panel, the Queue playback band,
        // and the Status bar (design D4). The Library panel mounts beside the
        // Queue (add-gui-library-panel task row 2.1). Panel focus is not
        // window state (`gui-pointer-target-interaction` design D3): the
        // core sets it per key, and the Library command path sets it before
        // each Library command.
        focus.mount(ComponentId::Queue);
        focus.mount(ComponentId::QueuePlaybackPanel);
        focus.mount(ComponentId::StatusBarPanel);
        focus.mount(ComponentId::Library);
        // The shared Service startup step every Client runs once after the
        // attach (add-gui-library-panel design D11): the Service startup
        // workers, the startup feed fetch, capability registration, and the
        // idle feed. Then the launch Home load, whose content the App
        // stores for the Home projection that lands in row 6.2. A client the
        // attach brought (`owner_link`'s
        // `cached_emby_client`) starts neither startup worker, so the GUI
        // starts the playback-target discovery it feeds here; a startup the
        // drain reports starts it in the drain host instead. The client is read
        // after that step, because a disabled Emby Service drops the attached
        // client there (change `per-source-settings-pages`, design D3), and a
        // disabled Service starts no discovery.
        core.app_mut().start_client_services();
        let _home = core.app_mut().load_home_at_startup();
        if core.app().has_emby_client() {
            core.app_mut().start_playback_target_discovery();
        }
        // The GUI's own launch location (design D9), read once before the
        // first step: the TUI's launch state never moves this Client's tab,
        // and this file is the only location it restores. A start with no
        // saved location — or one that fails to load — restores no saved
        // collection sets. Every start opens on Home, whatever the file holds.
        let saved = mbv_config::load_gui_launch_state().unwrap_or_else(mbv_config::first_launch);
        // The held pin state starts at the saved one until the window's startup
        // pin fact (row 12.5 of `add-gui-pin-window`) carries the actual state the
        // host accepted.
        core.seed_saved_pin(saved.pinned);
        let launch_restore = GuiLaunchRestore::Destination(saved);
        let mut thread = Self {
            core,
            focus,
            queue: QueueSurface::new(),
            playback: QueuePlaybackSurface::new(),
            status_bar: StatusBarSurface::new(),
            container_size: LayoutSize::default(),
            rx,
            sink,
            quit,
            pin_toggle,
            window_video,
            focus_window,
            pending: Vec::new(),
            ledger: SectionLedger::default(),
            painted: PaintedChoices::default(),
            idle_cadence: CLIENT_IDLE_CADENCE,
            launch_restore,
        };
        // The saved location applies over the core's startup state (design
        // D9): a launch the attach brought a catalog for restores here, and a
        // launch whose catalog lands through the startup worker restores on
        // that drain.
        thread.restore_launch_location();
        // A Client's test seeds and reads the state beside the `App` (row 8.1
        // of `decouple-client-core`), and the restore above wrote this core's
        // own, so the state it left goes back out at construction: the test
        // reads the restored sets with no step needing to run.
        thread.publish_seeded_gui_state();
        thread
    }

    /// Move Panel focus on both authorities together (add-gui-library-panel
    /// design D4): the App's stored Panel focus, which its key gates read,
    /// through its public GUI entry, then the core's `FocusStack`.
    fn take_panel_focus(&mut self, focus: PanelFocus) {
        self.core.set_gui_panel_focus(focus);
        self.focus.set_panel_focus(focus);
    }

    /// Set Panel focus on both authorities, skipped when the two already hold
    /// it (design D3 of `gui-pointer-target-interaction`): the GUI keeps no
    /// Panel focus, so the core sets it per key from the key's [`KeyTarget`],
    /// and before each Library command the window asked for.
    fn apply_panel_focus(&mut self, focus: PanelFocus) {
        if self.focus.panel_focus() == focus && self.core.gui_panel_focus() == focus {
            return;
        }
        self.take_panel_focus(focus);
    }

    /// Install the wake the App's relays invoke (design D3): every wake feeds
    /// a [`CoreInput::Wake`] into the core's own channel, so Owner events and
    /// timers wake the core as they wake the TUI.
    pub fn install_waker(&self, tx: Sender<CoreInput>) {
        ClientCore::from_app(self.core.app()).install_waker(move || {
            let _ = tx.send(CoreInput::Wake);
        });
    }

    /// Continue the revisions the attach campaign sent (design D4). The
    /// attached core's first batch carries `attach: null` at a revision past
    /// the campaign's, so the window applies it.
    pub fn resume_after_attach(&mut self, sent: SentRevisions) {
        self.ledger.resume(sent);
    }

    /// Apply the window's startup pin fact that the attach campaign held before
    /// the attach (row 12.5 of `add-gui-pin-window`). It applies directly, so
    /// no input queued behind it can be overtaken by a stale fact.
    pub fn apply_pre_attach_pin(&mut self, pinned: bool) {
        self.core
            .apply_gui_pin_command(GuiPinCommand::Pinned(pinned));
    }

    /// Apply the route availability the window reported before the attach
    /// (`add-gui-inline-video` design D7, D8). It applies directly, so the offer
    /// goes out on the connection the attach made, before the first tick.
    pub fn apply_pre_attach_video_route(&mut self, available: bool) {
        self.core.app_mut().set_window_video_route_offer(available);
    }

    /// Adopt the wait cadence a test pins; production keeps
    /// `CLIENT_IDLE_CADENCE`. A zeroed cadence makes a step's wait
    /// non-blocking.
    pub fn set_idle_cadence_for_test(&mut self, cadence: Duration) {
        self.idle_cadence = cadence;
    }

    /// Turn the section audit on or off (design D3): with it on, every tick
    /// builds each clean gated section and panics when the build differs from
    /// the last built value, which names a missed mark. The core-thread tests
    /// run with it on; production never turns it on.
    pub fn set_section_audit_for_test(&mut self, on: bool) {
        self.ledger.set_audit_for_test(on);
    }

    /// Move the playhead anchor's send instant back by `by` (design D5's
    /// drift rule), so a core-thread test's next collect predicts from an
    /// older anchor with no real wait. Production never calls it.
    pub fn backdate_playhead_anchor_for_test(&mut self, by: Duration) {
        self.ledger.backdate_playhead_anchor_for_test(by);
    }

    /// Mark the sections a catalog landing marks (design D3 rule 2), for a test
    /// whose seed lands the catalog between ticks. The startup drain marks every
    /// gated section when it lands a catalog (`DrainHook::DrainStartupWorkers`), and
    /// this call marks the same rows. Production never calls it.
    pub fn mark_startup_landing_for_test(&mut self) {
        self.mark_hook(crate::sections::DrainHook::DrainStartupWorkers);
    }

    /// Mark the sections a library completion marks (design D3 rule 2), for a
    /// test whose seed stands in for completions the library drain applies. The
    /// drain marks these rows when it reports a completion
    /// (`DrainHook::DrainLibEvents`), and this call marks the same rows. Production
    /// never calls it.
    pub fn mark_library_landing_for_test(&mut self) {
        self.mark_hook(crate::sections::DrainHook::DrainLibEvents);
    }

    /// The Settings screen's open section, for a Client's test that asserts a
    /// key opened, closed, or switched it (`add-gui-settings-screen` rows
    /// 3.2, 3.3). The settings section carries it to the window; this is the
    /// read a Client's test has.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_panel_toggles_for_test(&self) -> crate::gui_core::PanelTogglesProjection {
        self.core.panel_toggles_projection()
    }

    pub fn gui_settings_section_for_test(&self) -> Option<crate::gui_core::GuiSettingsSection> {
        self.core.gui_settings().map(|state| state.section)
    }

    /// One Library flat list's active sort, for a Client's test that asserts
    /// the sort a command or a launch restore left the destination in.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_list_sort_for_test(
        &self,
        target: crate::gui_core::GuiSortTarget,
    ) -> crate::gui_core::GuiListSort {
        self.core.gui_list_sort(target)
    }

    /// The Library panel's destination tabs, for a Client's test that asserts
    /// which destinations a launch or a catalog change presented and which
    /// one is current.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_library_tabs_for_test(&self) -> crate::gui_core::GuiLibraryTabs {
        self.core.gui_library_tabs()
    }

    /// The active destination's kind, for a Client's test that asserts the
    /// destination a command or a drain opened.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_active_destination_for_test(&self) -> Option<crate::gui_core::GuiDestinationKind> {
        self.core.gui_active_destination()
    }

    /// Whether the Playlists screen is open, for a Client's test that asserts
    /// a key or a drained request opened or closed it.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_playlists_open_for_test(&self) -> bool {
        self.core.gui_playlists_open_for_test()
    }

    /// The Feeds section's content the GUI's core projects: the secrets-free
    /// subscription list and the add's progress, for a test that asserts what
    /// a command or a drained result left behind.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_settings_feeds_for_test(&self) -> crate::gui_core::GuiSettingsFeedsProjection {
        self.core.gui_settings_feeds()
    }

    /// Whether a playback-target refresh is waiting for a tick that has an
    /// Emby client, for a test whose stub holds none.
    #[doc(hidden)]
    #[must_use]
    pub fn playback_target_refresh_requested_for_test(&self) -> bool {
        self.core.app().playback_target_refresh_pending()
    }

    /// Apply one `LayoutReport` to the Surface state's capacity (design D4,
    /// task row 2.4): the reported whole rows become the Queue viewport's
    /// height — the paging stride's source and the resting scroll's clamp.
    /// The reported container size is stored as painted (design D10): the
    /// panel-state decision it feeds stays in the window's container queries,
    /// and the capacity the same report carries already measures the layout
    /// that size painted.
    fn apply_layout(&mut self, report: &LayoutReport) {
        for list in &report.lists {
            match list.list {
                ListId::Queue => {
                    self.queue.set_viewport_height(list.whole_rows);
                }
            }
        }
        self.container_size = report.container_size;
    }

    /// Route one translated key chord through the shared router with the
    /// focused surface as the leaf (design D4, task row 2.4). The first
    /// slice's only focusable surface is the Queue; with no focused surface
    /// no leaf can consume anything. Returns whether the `App` asked to
    /// quit, which the GUI Client answers by closing its window.
    ///
    /// The Panel-focus adapter runs first (design D3 of
    /// `gui-pointer-target-interaction`): the key's [`KeyTarget`] sets the
    /// stack's Panel focus — `Queue` for a Queue target, `Library` for none —
    /// so the Queue leaf is built only while the stack's focus is the Queue.
    /// `ComponentId::Library` stays mounted, so a key with no Queue target
    /// meets only the leafless global and transport chords.
    fn route_key(&mut self, key: KeyEvent, target: KeyTarget) -> bool {
        let focus = match target {
            KeyTarget::Queue => PanelFocus::Queue,
            KeyTarget::None => PanelFocus::Library,
        };
        self.apply_panel_focus(focus);
        if self.focus.focused().as_ref() != Some(&ComponentId::Queue) {
            return self.core.route_gui_input(key, None);
        }
        let Self { core, queue, .. } = self;
        let mut leaf = QueueLeaf::new(queue);
        core.route_gui_input(key, Some(&mut leaf))
    }

    /// Run the loop (design D3): wait for input, wake, or the idle cadence,
    /// then tick. The loop ends when the window closes — its close arrives
    /// as a [`CoreInput::Close`], a routed quit key answers the same way,
    /// and an announced exit path the App's drains recorded — the Owner
    /// shutdown's quit signal (`daemon-disconnect-handling`: "Clients exit
    /// cleanly on an announced shutdown", the TUI run loop's `'outer` break
    /// on `QUIT_REQUESTED`) ends it through the quit edge — or when the
    /// channel itself ends.
    ///
    /// The run's exit boundary saves the GUI's launch location first (design
    /// D9: the orderly exit's save, and the only write of that file), then
    /// runs the shared Client exit teardown once, after the loop, whichever
    /// edge ended it — a routed quit, the window's close, the Owner's
    /// announced shutdown, or a channel end: the deferred settings save
    /// flushes, the auto-reconnect record persists, and the daemon-lifetime
    /// policy applies (daemon-lifecycle "Quitting a client follows Stay
    /// Alive and offers no detach"). The join in `main`
    /// holds the process until it completes, so the teardown survives the
    /// window's close.
    pub fn run(&mut self) {
        while self.step() {}
        self.save_launch_location();
        self.core.app_mut().client_exit_teardown();
    }

    /// Take the GUI Client's own state a Client's test seeded beside its
    /// `App`, at the start of one step (row 8.1 of `decouple-client-core`):
    /// the `App` seams write a state that is not this core's, so the step takes
    /// that one before it reads anything. Production builds no sidecar, so the
    /// call does nothing there.
    fn take_seeded_gui_state(&mut self) {
        self.core.take_seeded_gui_state_for_test();
    }

    /// Publish this core's own state back beside the `App` a Client's test
    /// holds, at the end of one step (row 8.1 of `decouple-client-core`), so
    /// the test's `*_for_test` reads answer with the state the step left.
    /// Production builds no sidecar, so the call does nothing there.
    fn publish_seeded_gui_state(&self) {
        self.core.publish_seeded_gui_state_for_test();
    }

    /// One step: wait for the next input, run one tick, and send the batch of
    /// the sections the tick changed (design D2). Returns whether the loop
    /// continues.
    pub fn step(&mut self) -> bool {
        // A Client's test seeds through the `App` seams, which write the state
        // beside the `App` (row 8.1 of `decouple-client-core`), so the step
        // takes it before it reads anything: the sections it builds and the
        // batch it sends already carry the seed.
        self.take_seeded_gui_state();
        match self.rx.recv_timeout(self.idle_cadence) {
            Ok(input) => {
                self.pending.push(input);
                // Take every input already queued beside it, so a wake that
                // arrives while a command is pending never delays that
                // command to a later step.
                while let Ok(input) = self.rx.try_recv() {
                    self.pending.push(input);
                }
            }
            // The idle cadence keeps the maintenance phases running with no
            // input queued.
            Err(RecvTimeoutError::Timeout) => {}
            // The channel itself ended: the same consequence as the window's
            // close, and unreachable while the App's waker holds its sender.
            // The step hands its state back before it returns either way, so
            // the sidecar slot never stands empty.
            Err(RecvTimeoutError::Disconnected) => {
                self.publish_seeded_gui_state();
                return false;
            }
        }
        let outcome = ClientCore::tick(self, Instant::now());
        // The Owner's request that this window host a video run's mpv core
        // reaches the window after the tick that stored it
        // (`add-gui-inline-video` design D7): the App hands it out once, and
        // the window's answer crosses back on `CoreLink`.
        self.push_window_video_request();
        // The Owner's request that this window come forward reaches the window
        // after the tick that stored it (`add-gui-inline-video` design D19): the
        // App hands it out once, so two requests ahead of one drain are one
        // window that comes forward once.
        self.push_focus_window_request();
        // A tick that re-attached the local Owner re-reports the held pinned fact
        // on the new connection (`gui-pin-window` D12).
        self.core.resync_pinned_report();
        // The run-loop quit signal the TUI's `'outer` loop breaks on
        // (`shell/run.rs`): an announced Owner shutdown sets it from the
        // App's drain half, and the GUI Client takes the same orderly exit
        // — the quit edge closes the window, and the run's exit boundary in
        // `run` saves the launch location and tears the shared state down.
        if outcome.quit_requested || self.core.app().quit_requested() {
            tracing::info!(
                name: "gui_core.run_quit",
                target: "gui_core",
                input_quit = outcome.quit_requested,
                reason = ?self.core.app().exit_message(),
                "the GUI run ends through the quit edge"
            );
            // The routed quit closes the window through the quit edge (design
            // D9). The step hands its state back before it returns either way,
            // so the sidecar slot never stands empty.
            (self.quit)();
            self.publish_seeded_gui_state();
            return false;
        }
        // A restart re-reads the landed Owner snapshot next iteration; the
        // sections wait for it, as the TUI's run loop does.
        if !outcome.restart_requested {
            self.send_sections();
        }
        // The step done, its state goes back beside the `App` (row 8.1 of
        // `decouple-client-core`), so a Client's test reads what the step left.
        self.publish_seeded_gui_state();
        true
    }

    /// Adopt the Queue projection into the Queue Surface state (design D5),
    /// the consumption the TUI's sync pass runs once per pass, before the
    /// section that reads the Surface state builds.
    fn sync_queue_surface(&mut self) {
        let update = self.core.app_mut().queue_surface_projection();
        // The shown entry changed: drop the marks and the viewport before the
        // start-slot cursor lands (design D7 of `gui-named-queues`).
        if update.presentation_reset {
            self.queue.reset_presentation();
        }
        if let Some(slots) = update.slots {
            self.queue.list_mut().set_content(queue_media_rows(
                &slots,
                update.playback,
                update.pending_slot,
            ));
        } else if let Some((target, row)) = update.patch {
            self.queue.list_mut().patch_row(&target, row);
        }
        self.queue.set_cursor(&update.cursor);
        self.queue.set_link(update.link);
    }

    /// Push the Owner's request that this window host a video run's mpv core to
    /// the window (`add-gui-inline-video` design D7): the App hands the request
    /// out once, so a tick that stored none pushes nothing, and the window's
    /// reply names the run it answers.
    fn push_window_video_request(&mut self) {
        let Some(request) = self.core.app_mut().take_window_video_core_request() else {
            return;
        };
        (self.window_video)(request);
    }

    /// Push the Owner's request that this window come forward to the window
    /// (`add-gui-inline-video` design D19): the App hands the request out once,
    /// so a tick that stored none pushes nothing.
    fn push_focus_window_request(&mut self) {
        let Some(request) = self.core.app_mut().take_focus_window_request() else {
            return;
        };
        (self.focus_window)(request);
    }

    /// Run the per-tick prologue and send the batch of the sections this tick
    /// changed (design D2). The Queue Surface sync runs first, because the
    /// ledger's sections read what it adopts; the sink gets a batch only when
    /// the ledger has one.
    fn send_sections(&mut self) {
        self.sync_queue_surface();
        let batch = self.ledger.collect(SectionSources {
            core: &mut self.core,
            queue: &self.queue,
            now: Instant::now(),
        });
        let Some(batch) = batch else {
            return;
        };
        // The overlay the window now holds is the choice list a pointer press
        // resolves against (add-tauri-gui-client row 6.5).
        if let Some(overlay) = batch.overlay.as_ref() {
            self.painted.adopt(overlay.value.as_ref());
        }
        (self.sink)(batch);
    }
}

impl fmt::Debug for CoreThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CoreThread")
            .field("core", &self.core)
            .field("focus", &self.focus)
            .field("queue", &self.queue)
            .field("playback", &self.playback)
            .field("status_bar", &self.status_bar)
            .field("container_size", &self.container_size)
            .field("pending", &self.pending.len())
            .field("painted", &self.painted)
            .finish_non_exhaustive()
    }
}

//! The core thread's [`ClientTickHost`] (design D3): the drain phases and
//! the input phase `ClientCore::tick` drives each step. The first slice
//! mounts only the Queue, the Queue playback band, and the Status bar, so
//! most surfaces' drains stay no-ops while the App-owned halves apply.
//!
//! Each hook that reports work marks the gated sections its row of the mark
//! table names (`crate::sections::marks_for_hook`, design D3 rule 2). The
//! input phase marks them for the inputs of rule 1.

use std::time::Instant;

use bytes::Bytes;
use mbv_client_core::{
    App, ClientLifecycle, ClientTickHost, HomeEventDrain, PlayerEventDrain, TickOutcome,
};
use mbv_images::QUEUE_CARD_PLACEHOLDER_BYTES;
use mbv_ui_model::settings::PanelFocus;
use mbv_ui_msg::{KeyEvent, Msg, ServiceRequest};

use super::intents::{self, ResolvedCommand};
use super::{CoreInput, CoreThread, PinnedWindowRequest};
use crate::art::{ArtPath, ArtRequest, ArtResponse, parse_path};
use crate::bridge::intent::{
    GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListIntent, GuiPointerGesture, GuiSummaryIntent,
};
use crate::bridge::keys::KeyTarget;
use crate::gui_core::GuiSettingsCommand;
use crate::sections::{DrainHook, marks_for_hook};

/// Whether a pointer event marks the gated sections (design D3 rule 1): a
/// press or a right press. A gesture resolves on its press, and an outside
/// press dismisses an open overlay whether or not it lands on a region, so
/// every press marks. A release, a move, a drag, a wheel step, and a cancel
/// mark none.
/// Whether a pointer act marks the gated sections (design D3 rule 1): a press
/// or a right press, the two gestures an input marks. A wheel and a seek
/// change only the value the surface paints, exactly as a scroll or a scrub's
/// motion marks none.
fn pointer_act_marks_gated(gesture: GuiPointerGesture) -> bool {
    matches!(
        gesture,
        GuiPointerGesture::Press | GuiPointerGesture::Context
    )
}

impl CoreThread {
    /// Set the gated marks one hook's row names (design D3 rule 2).
    pub(super) fn mark_hook(&mut self, hook: DrainHook) {
        for section in marks_for_hook(hook) {
            self.ledger.mark(*section);
        }
    }

    /// Answer one art request (design D7 of `gui-change-driven-sections`):
    /// the path parses to one of the two forms, and the answer reads only
    /// the read-only cache query — never `queue_card_artwork` or
    /// `gui_library_artwork`, whose projections start fetches. A malformed
    /// path, an unknown key, or an empty cache entry answers `Missing`. The
    /// request sets no mark and no `input_received`: it changes no section
    /// the window paints.
    fn answer_art(&mut self, request: ArtRequest) {
        match parse_path(&request.path) {
            Some(ArtPath::Placeholder) => {
                (request.reply)(ArtResponse::Found {
                    mime: "image/webp",
                    bytes: Bytes::from_static(QUEUE_CARD_PLACEHOLDER_BYTES),
                    dimensions: None,
                });
            }
            Some(ArtPath::Card(key)) => {
                let response =
                    self.core
                        .gui_art_source(&key)
                        .map_or(ArtResponse::Missing, |source| ArtResponse::Found {
                            mime: source.mime,
                            dimensions: Some(source.dimensions),
                            // The cache's own handle: the answer hands it to the
                            // net stack with no image copy.
                            bytes: Bytes::from_owner(source.bytes),
                        });
                (request.reply)(response);
            }
            None => (request.reply)(ArtResponse::Missing),
        }
    }

    /// Take the collected inputs out and answer every art request first
    /// (design D7): an image load waits on nothing the input routing can
    /// delay it behind, and each answer sets no mark and no `input_received`.
    fn take_non_art_inputs(&mut self) -> Vec<CoreInput> {
        // The routing borrows the whole `self`, which the drain's field
        // borrow would conflict with, so the collected inputs leave first.
        let mut pending = std::mem::take(&mut self.pending);
        let mut routed = Vec::with_capacity(pending.len());
        for input in pending.drain(..) {
            match input {
                CoreInput::Art(request) => self.answer_art(request),
                input => routed.push(input),
            }
        }
        routed
    }

    /// Route one key chord through the shared router with the focused
    /// surface as the leaf (design D4), after the Panel-focus adapter sets
    /// that surface from the key's target (design D3 of
    /// `gui-pointer-target-interaction`). A routed quit ends the run.
    fn accept_key(&mut self, key: KeyEvent, target: KeyTarget, outcome: &mut TickOutcome) {
        outcome.input_received = true;
        self.ledger.mark_all_gated();
        if self.route_key(key, target) {
            outcome.quit_requested = true;
        }
    }

    /// Apply one neutral list act (design D7 of `gui-component-architecture`):
    /// the core resolves it against the frames the window painted and runs the
    /// resulting command exactly as the window's own `library` or `playlists`
    /// command runs today. An act the window owns (a pick, an open node, a menu
    /// position) resolves to nothing and changes no state.
    fn accept_list(&mut self, intent: &GuiListIntent, outcome: &mut TickOutcome) {
        outcome.input_received = true;
        self.ledger.mark_all_gated();
        let resolved = intents::resolve_list(
            &mut self.core,
            &mut self.queue,
            self.ledger.painted_frames(),
            intent,
        );
        match resolved {
            Some(ResolvedCommand::Library(command)) => {
                // The Library panel's command path (add-gui-library-panel
                // design D2): the Panel-focus adapter sets the Library focus
                // first, exactly as it does for the window's own `library`
                // command.
                self.apply_panel_focus(PanelFocus::Library);
                self.core.apply_gui_library_command(command);
            }
            Some(ResolvedCommand::Playlists(command)) => {
                self.core.apply_gui_playlists_command(command);
            }
            Some(ResolvedCommand::Queue(msg)) => {
                // The Queue's acts run the same App-side effects the pointer
                // path's messages run (design D7): the Surface state already
                // holds the selection, the menu's targets, or the viewport the
                // act set, so the message is the act's whole remaining work.
                self.core.handle_gui_surface_msg(msg);
            }
            None => {
                // A right-press whose Menu act resolves to no menu closes the
                // row menu the core still held (task 6.4 correction): the rows
                // that offer none — a display-only row, a Search row — must
                // not repaint the previous row's entries at the anchor point
                // the press opened.
                if matches!(intent.act, GuiListAct::Menu(_)) {
                    self.core.apply_gui_library_command(
                        crate::gui_core::GuiLibraryCommand::RowMenuClose,
                    );
                }
                tracing::debug!(
                    target: "gui_commands",
                    intent = ?intent,
                    "the list act runs no core command"
                );
            }
        }
    }

    /// Apply one neutral Hero act (design D7): the core resolves it against the
    /// Hero the window painted and runs the resulting command through the
    /// Library panel's own path, as the Hero's press handlers do today.
    fn accept_hero(&mut self, intent: &GuiHeroIntent, outcome: &mut TickOutcome) {
        outcome.input_received = true;
        self.ledger.mark_all_gated();
        if let Some(command) =
            intents::resolve_hero(&mut self.core, self.ledger.painted_frames(), intent)
        {
            self.apply_panel_focus(PanelFocus::Library);
            self.core.apply_gui_library_command(command);
        } else {
            // A Hero body's right-press whose Menu act resolves to no menu
            // closes the row menu the core still held, exactly as the list
            // level's does.
            if matches!(intent.act, GuiHeroAct::Body(GuiListAct::Menu(_), _)) {
                self.core
                    .apply_gui_library_command(crate::gui_core::GuiLibraryCommand::RowMenuClose);
            }
            tracing::debug!(
                target: "gui_commands",
                intent = ?intent,
                "the hero act runs no core command"
            );
        }
    }

    /// Apply one summary-panel act (design D1 of `library-summary-panel`): the
    /// core writes the shown destination's own tab, mode, Hide played, or
    /// rolling window, and the next Library section paints it. The act runs no
    /// Library command, so it only marks the sections a press marks.
    fn accept_summary(&mut self, intent: &GuiSummaryIntent, outcome: &mut TickOutcome) {
        outcome.input_received = true;
        self.ledger.mark_all_gated();
        intents::resolve_summary(&mut self.core, self.ledger.painted_frames(), intent);
    }

    /// Apply one Settings screen request (`add-gui-settings-screen` design
    /// D5): the App applies the semantic intent, and the sidebar drain below
    /// mirrors the screen's state onto the core `FocusStack`. The UI reset
    /// spans the App and this thread (design D10), so it runs here in one
    /// place.
    fn accept_settings(&mut self, command: GuiSettingsCommand, outcome: &mut TickOutcome) {
        outcome.input_received = true;
        self.ledger.mark_all_gated();
        if matches!(command, GuiSettingsCommand::ResetUiState) {
            self.reset_gui_ui_state();
        } else {
            self.core.apply_gui_settings_command(command);
        }
    }
}

impl ClientTickHost for CoreThread {
    fn app_mut(&mut self) -> &mut App {
        self.core.app_mut()
    }

    fn drain_startup_workers(&mut self) -> bool {
        // The GUI presents no Home panel; a completion's rebuilt Home content
        // lands in the App's stored Home content (row 6.1), where the Home
        // projection of row 6.2 reads it. A startup this drain reports starts
        // the playback-target discovery the
        // full Emby startup itself never starts (add-gui-library-panel design
        // D11), exactly as the deleted client fill did on its completion.
        let drain = self.core.app_mut().drain_startup_workers();
        if drain.emby_started {
            self.core.app_mut().start_playback_target_discovery();
        }
        // A landed catalog can complete the saved launch location's first
        // phase (add-gui-library-panel design D9).
        self.restore_launch_location();
        if drain.events {
            self.mark_hook(DrainHook::DrainStartupWorkers);
        }
        drain.events
    }

    fn reproject_audiobookshelf_content(&mut self) {
        // The first slice presents no Audiobookshelf surface; the App-side
        // drain already applied the event's semantics. The shared tick calls
        // this only after such a drain, so the call is the signal to mark.
        self.mark_hook(DrainHook::ReprojectAudiobookshelfContent);
    }

    fn drain_suspended_home_events(&mut self) -> bool {
        let mut had_events = false;
        loop {
            match self.core.app_mut().drain_home_event() {
                HomeEventDrain::Empty => break,
                HomeEventDrain::Consumed => {
                    had_events = true;
                }
                // The Owner's pinned-window requests, held on the suspended home
                // link while a peer is active, reach the window (design D12, D13).
                HomeEventDrain::Client(ClientLifecycle::TogglePinnedWindow) => {
                    (self.pin_toggle)(PinnedWindowRequest::Toggle);
                    had_events = true;
                }
                HomeEventDrain::Client(ClientLifecycle::SetPinnedWindow { pinned }) => {
                    (self.pin_toggle)(PinnedWindowRequest::Set(pinned));
                    had_events = true;
                }
            }
        }
        if had_events {
            self.mark_hook(DrainHook::DrainSuspendedHomeEvents);
        }
        had_events
    }

    fn drain_player_events(&mut self, input_received: &mut bool) -> bool {
        match self.core.app_mut().drain_player_event() {
            PlayerEventDrain::Empty => false,
            // The Owner's pinned-window toggle reaches the window (design D12):
            // the window calls the host while pinned and ignores it while unpinned.
            PlayerEventDrain::Client(ClientLifecycle::TogglePinnedWindow) => {
                *input_received = true;
                (self.pin_toggle)(PinnedWindowRequest::Toggle);
                false
            }
            PlayerEventDrain::Client(ClientLifecycle::SetPinnedWindow { pinned }) => {
                *input_received = true;
                (self.pin_toggle)(PinnedWindowRequest::Set(pinned));
                false
            }
            PlayerEventDrain::Handled { restart } => {
                // The snapshot adoption ran App-side; the next tick's Queue
                // sync re-projects the adopted state (design D5). The adopted
                // snapshot can change the gated sources, so it marks them.
                *input_received = true;
                self.mark_hook(DrainHook::DrainPlayerEvents);
                // A daemon loss raises its dialog request here, and a restart
                // ends the tick before the input phase drains requests.
                self.apply_pending_overlay_request(input_received);
                restart
            }
        }
    }

    fn drain_lib_events(&mut self) -> bool {
        // The App-owned half applies, including the fetched `Recently added`
        // rows the arm accepts into the App's store (row 6.2), so the GUI's
        // next tick reads them from the App like the TUI shell does. The GUI
        // keeps no library content state, so no surface re-projection joins
        // the drain. Its own library stores do keep state
        // (`decouple-client-core` design D4a (c)): every event applies its
        // collected effects through them after the event and before the next
        // one, from `GuiCore`'s own `GuiClientState`.
        let mut had_events = false;
        while self.core.drain_lib_event() {
            had_events = true;
        }
        if had_events {
            self.mark_hook(DrainHook::DrainLibEvents);
        }
        // A landed group list can complete the saved launch location's second
        // phase (add-gui-library-panel design D9).
        self.restore_launch_location();
        had_events
    }

    fn drain_client_events(&mut self) -> bool {
        // The GUI Library's Client-only fetches report here (design D5): each
        // result installs in `GuiClientState`'s own stores, exactly as the
        // shared library drain would have applied it, and the Library
        // section's next batch carries the change.
        let mut had_events = false;
        while self.core.drain_client_event() {
            had_events = true;
        }
        if had_events {
            self.mark_hook(DrainHook::DrainClientEvents);
        }
        had_events
    }

    fn drain_search_results(&mut self) -> bool {
        // The search worker's result lands in the App store this App-side drain
        // fills (add-gui-library-panel design D12, row 12.1), and the top bar's
        // search field paints the store's list frame. A landed result reports
        // changed so the next batch sends it.
        let landed = self.core.drain_gui_search_results();
        if landed {
            self.mark_hook(DrainHook::DrainSearchResults);
        }
        landed
    }

    fn tick_search_clock(&mut self, _now: Instant) -> Option<Msg> {
        // No search control holds a debounce deadline in the first slice.
        self.mark_hook(DrainHook::TickSearchClock);
        None
    }

    fn handle_service_request(&mut self, _request: ServiceRequest) {
        // Unreachable while `tick_search_clock` emits nothing: the search
        // debounce is the only Service request the core routes.
        self.mark_hook(DrainHook::HandleServiceRequest);
    }

    fn tick_inline_search_clock(&mut self, _now: Instant) -> bool {
        // The first slice presents no Inline Search control.
        self.mark_hook(DrainHook::TickInlineSearchClock);
        false
    }

    fn reproject_feed_content(&mut self) {
        // The first slice presents no feed surface. The shared tick calls this
        // only after a feed-tab refresh, so the call is the signal to mark.
        self.mark_hook(DrainHook::ReprojectFeedContent);
    }

    fn drain_feed_add_results(&mut self) -> bool {
        // The feed add this Client started from the Settings screen's Feeds
        // section (design D5, row 5.3) lands here: the App drain owns the
        // channel and the config write, and the section reads the subscription
        // list from the App. The GUI mounts no feed-manage component, so no
        // stage follows the outcome.
        let landed = !matches!(
            self.core.app_mut().drain_feed_add_results(),
            mbv_ui_model::feeds_manage::FeedAddDrain::Idle
        );
        if landed {
            self.mark_hook(DrainHook::DrainFeedAddResults);
        }
        landed
    }

    fn drain_card_image_completions(&mut self) -> bool {
        // The visual slot's artwork paints now (design D10): the slot's
        // fetches resolve through this drain, so a completion's decoded
        // image lands in the cache and the next batch carries it. The GUI
        // paints no TV workspace, so a Series key's re-push is the TUI's.
        let drained = self.core.app_mut().drain_card_image_completions().drained;
        if drained {
            self.mark_hook(DrainHook::DrainCardImageCompletions);
        }
        drained
    }

    fn drain_resize_responses(&mut self) -> bool {
        // The GUI issues no image resize request (the TUI's resize drag owns
        // them), so the response channel stays empty.
        self.mark_hook(DrainHook::DrainResizeResponses);
        false
    }

    fn drain_transport_events(&mut self) -> bool {
        // The ctrl transport commands change no gated source (design D3 rule
        // 2): the App-side drain feeds the compared sections only.
        self.mark_hook(DrainHook::DrainTransportEvents);
        self.core.app_mut().drain_transport_events()
    }

    fn drain_ws_events(&mut self) -> bool {
        let mut had_events = false;
        while self.core.app_mut().drain_ws_event() {
            had_events = true;
        }
        if had_events {
            self.mark_hook(DrainHook::DrainWsEvents);
        }
        had_events
    }

    fn drain_audiobookshelf_socket_events(&mut self) -> bool {
        let mut had_events = false;
        while self.core.app_mut().drain_audiobookshelf_socket_event() {
            had_events = true;
        }
        if had_events {
            self.mark_hook(DrainHook::DrainAudiobookshelfSocketEvents);
        }
        had_events
    }

    fn drain_idle_feed(&mut self) -> bool {
        // The GUI never initializes the idle feed; the App-side drain is a
        // no-op without one.
        let drained = self.core.app_mut().drain_idle_feed();
        if drained {
            self.mark_hook(DrainHook::DrainIdleFeed);
        }
        drained
    }

    fn run_periodic_maintenance(&mut self) {
        // The maintenance writes the held configuration, sends the websocket
        // keepalive, and starts the capability refresh. No gated section reads
        // these (design D3 rule 2).
        self.mark_hook(DrainHook::RunPeriodicMaintenance);
        self.core.app_mut().run_periodic_maintenance();
    }

    fn tick_input(&mut self, outcome: &mut TickOutcome) {
        for input in self.take_non_art_inputs() {
            match input {
                CoreInput::Wake => outcome.input_received = true,
                CoreInput::Key { key, target } => self.accept_key(key, target, outcome),
                CoreInput::PointerActivity => {
                    // A pointer event that names no target (a move, a release,
                    // a cancel, a leave, or a wheel) changes no section: its
                    // one effect is the silent prefix-mode disarm every
                    // pointer event applies, as the point path ran it before
                    // the window reported acts (design D6, task 6.1).
                    outcome.input_received = true;
                    self.core.app_mut().disarm_prefix_mode();
                }
                CoreInput::OutsidePress => {
                    // A press or right press the window root received and no
                    // control claimed: it marks the gated sections a press
                    // marks, disarms prefix mode, and closes the open overlay
                    // — the point path's outside press, run from the target
                    // the window named instead of a resolved point.
                    outcome.input_received = true;
                    self.ledger.mark_all_gated();
                    self.core.app_mut().disarm_prefix_mode();
                    self.core.dismiss_open_gui_overlay();
                }
                CoreInput::Library(command) => {
                    // The Library panel's request (add-gui-library-panel design
                    // D2): the App applies the semantic intent. The Panel-focus
                    // adapter sets the Library focus first (design D3 of
                    // `gui-pointer-target-interaction`): only the Library
                    // column can ask for these commands, and the item menu's
                    // Library gate then holds for the menu it asks for.
                    outcome.input_received = true;
                    self.ledger.mark_all_gated();
                    self.apply_panel_focus(PanelFocus::Library);
                    self.core.apply_gui_library_command(command);
                }
                CoreInput::Settings(command) => self.accept_settings(command, outcome),
                CoreInput::Playlists(command) => {
                    // The Playlists screen's request: the App applies the
                    // semantic intent, and the sections it marks rebuild.
                    outcome.input_received = true;
                    self.ledger.mark_all_gated();
                    self.core.apply_gui_playlists_command(command);
                }
                CoreInput::Snapcast(command) => {
                    // The Snapcast screen's request: the App applies the
                    // semantic intent, and the sections it marks rebuild.
                    outcome.input_received = true;
                    self.ledger.mark_all_gated();
                    self.core.apply_gui_snapcast_command(command);
                }
                CoreInput::Reader(command) => {
                    // The reader's request (change `add-opds-ebook-reader`,
                    // design D8): a reported position records against the book
                    // the reader has open, and a close drops it, so the
                    // reader section's next build carries the change.
                    outcome.input_received = true;
                    self.core.apply_gui_reader_command(command);
                }
                CoreInput::Pin(command) => {
                    // A pin request changes the toast stack or the held pin state,
                    // so it marks the gated sections like the other request arms.
                    outcome.input_received = true;
                    self.ledger.mark_all_gated();
                    self.core.apply_gui_pin_command(command);
                }
                CoreInput::List(intent) => self.accept_list(&intent, outcome),
                CoreInput::Hero(intent) => self.accept_hero(&intent, outcome),
                CoreInput::Summary(intent) => self.accept_summary(&intent, outcome),
                CoreInput::PointerAct(act) => {
                    // The pointer act (design D8, row 10.4): the component names
                    // the semantic target it painted and the gesture that
                    // landed on it, so the core resolves no point. The act
                    // marks the sections a press's point marks, and the
                    // daemon-lost dialog's quit choice ends the run as its key
                    // does.
                    outcome.input_received = true;
                    if pointer_act_marks_gated(act.gesture) {
                        self.ledger.mark_all_gated();
                    }
                    if self.route_pointer_act(act) {
                        outcome.quit_requested = true;
                    }
                }
                CoreInput::Layout(report) => {
                    // A `report_layout` applies the layout and marks no
                    // section: a section the layout moves changes through the
                    // ledger's compare, and a report that moves nothing sends
                    // nothing (design D4).
                    self.apply_layout(&report);
                }
                CoreInput::Sync => {
                    // A `sync` releases every section the window holds, so the
                    // collect after this tick re-sends each present section at
                    // its current revision (design D4). It marks nothing.
                    self.ledger.release_all();
                }
                CoreInput::Art(_) => {
                    // Unreachable here: every art request drained above, before
                    // this loop (design D7). The arm exists for exhaustiveness.
                }
                CoreInput::WindowVideoRoute { available } => {
                    // The window's availability (`add-gui-inline-video` design
                    // D7, D8): the App sends the offer, or its withdraw, when
                    // the setting and the Owner's capability allow it. No
                    // section paints it.
                    self.core.app_mut().set_window_video_route_offer(available);
                }
                CoreInput::WindowVideoCoreReply { run, result } => {
                    // The window's answer crosses back to the Owner
                    // (`add-gui-inline-video` design D7). No section paints
                    // it; a Client with no local Owner link drops it, as the
                    // App's `false` reports.
                    let answered = self.core.app_mut().reply_window_video_core(run, result);
                    if !answered {
                        tracing::debug!(
                            target: "gui_video",
                            run,
                            "no local Owner link; the route's reply drops"
                        );
                    }
                }
                CoreInput::Close => {
                    // The window closed (design D9): the run ends as a quit
                    // does, so the same edge runs — a no-op on the window
                    // that is already gone — and the run's exit boundary
                    // tears the shared state down before the App's drop
                    // releases the Client.
                    outcome.quit_requested = true;
                    break;
                }
            }
            // A request this input raised applies before the next input runs:
            // the App holds one pending request, so a later input's request
            // would replace it.
            self.apply_pending_overlay_request(&mut outcome.input_received);
        }
        // The Queue chooser's hand-off presents here, in the tick that raised
        // it (design D8 of `gui-named-queues`): the overlay is this Client's
        // presentation and the core leaves it for the Client, so a key chord,
        // a pointer press, and an Owner answer this tick drained all open the
        // name draft before the tick's frame builds. The step runs after the
        // input loop, because an Owner answer arrives on a tick that routes no
        // input at all.
        self.present_pending_overlay(&mut outcome.input_received);
        // The sidebar requests' drain (`add-gui-settings-screen` design D2):
        // once per tick, after input routing — a request the routing raised
        // drives the Settings screen this tick, and the Settings id's stack
        // membership follows the App's state.
        self.drain_pending_overlay(outcome);
    }
}

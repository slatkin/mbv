//! One step of the GUI core thread (design D4 and D5 of
//! `event-driven-core-mailbox`): the wait for work, the App's owner phase and
//! worker phase, the GUI's own reactions and drains, the due deadlines, the
//! input phase, and a section collect that runs only when the step moved
//! something.
//!
//! The input phase answers every art request first, then runs each routed
//! input in arrival order. The pending overlay requests and the sidebar drain
//! run
//! after them.

use std::time::Instant;

use bytes::Bytes;
use mbv_client_core::{ClientLifecycle, DeadlineReport, EventOrigin, EventReport};
use mbv_images::QUEUE_CARD_PLACEHOLDER_BYTES;
use mbv_ui_model::settings::PanelFocus;
use mbv_ui_msg::KeyEvent;

use super::intents::{self, ResolvedCommand};
use super::{CoreInput, CoreThread, PinnedWindowRequest, StepOutcome};
use crate::art::{ArtPath, ArtRequest, ArtResponse, parse_path};
use crate::bridge::intent::{
    GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListIntent, GuiPointerGesture, GuiSummaryIntent,
};
use crate::bridge::keys::KeyTarget;
use crate::gui_core::GuiSettingsCommand;
use crate::sections::{Section, marks_for_origin};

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
    /// One step (design D5 of `event-driven-core-mailbox`): wait for work, run
    /// the owner phase, then either stop at a restart or run the worker phase,
    /// the due deadlines, and the input phase. The step sends the batch of the
    /// sections it changed (design D2), and returns whether the loop continues.
    pub fn step(&mut self) -> bool {
        // A Client's test seeds through the `App` seams, which write the state
        // beside the `App` (row 8.1 of `decouple-client-core`), so the step
        // takes it before it reads anything: the sections it builds and the
        // batch it sends already carry the seed.
        self.take_seeded_gui_state();
        self.wait_for_work();
        let resumed = std::mem::take(&mut self.pending_restart);
        let mut report = EventReport::default();
        let mut outcome = StepOutcome::default();
        self.core.app_mut().collect_ready_events();
        self.core.app_mut().run_owner_phase(&mut report);
        self.react_after_owner_phase(&report, &mut outcome);
        let collect_due = if report.restart_requested() {
            // A restart (design D5 step 4) applies the marks of the origins
            // read so far, and the next step collects. No section goes out now.
            self.mark_report(&report);
            self.pending_restart = true;
            false
        } else {
            let requested = resumed || std::mem::take(&mut self.collect_forced);
            self.run_phases_after_owner(&mut report, &mut outcome) || requested
        };
        // Persist any change a step made to the launch location (selected
        // items, open accordion categories, sorts, layouts, collections, pin,
        // and the summary panel's mode, Hide played choice, and window) right
        // away so it survives crashes and restarts, not just clean exit.
        if outcome.state_changed {
            self.save_launch_location_if_changed();
        }
        // The Owner's request that this window host a video run's mpv core
        // reaches the window after the step that stored it
        // (`add-gui-inline-video` design D7): the App hands it out once, and
        // the window's answer crosses back on `CoreLink`.
        self.push_window_video_request();
        self.push_stop_video_route();
        // The Owner's request that this window come forward reaches the window
        // after the step that stored it (`add-gui-inline-video` design D19): the
        // App hands it out once, so two requests ahead of one drain are one
        // window that comes forward once.
        self.push_focus_window_request();
        // A step that re-attached the local Owner re-reports the held pinned fact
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
        if collect_due {
            self.send_sections();
        }
        // The step done, its state goes back beside the `App` (row 8.1 of
        // `decouple-client-core`), so a Client's test reads what the step left.
        self.publish_seeded_gui_state();
        true
    }

    /// Wait for work before a step (design D4). A step never waits when an event
    /// is already deferred, an input is queued, or a restart is pending. Else it
    /// waits until the App's next armed deadline, or for the next event when no
    /// deadline is armed. A test's non-blocking step skips the wait and reads
    /// the events the mailbox already holds.
    fn wait_for_work(&mut self) {
        if self.nonblocking_wait
            || self.pending_restart
            || !self.input.is_empty()
            || self.core.app().has_deferred_events()
        {
            return;
        }
        match self.core.app().next_deadline() {
            Some(at) => self.core.app_mut().wait_until(at),
            None => self.core.app_mut().wait_blocking(),
        }
    }

    /// The GUI's reactions after the owner phase (design D5 step 3): the
    /// playback-target discovery a successful Emby startup starts, the launch
    /// location's restore, the Owner's pinned-window requests, and the pending
    /// overlay request.
    fn react_after_owner_phase(&mut self, report: &EventReport, outcome: &mut StepOutcome) {
        if report.emby_started() {
            self.core.app_mut().start_playback_target_discovery();
        }
        self.restore_launch_location();
        for lifecycle in report.lifecycle_events() {
            match lifecycle {
                ClientLifecycle::TogglePinnedWindow => {
                    (self.pin_toggle)(PinnedWindowRequest::Toggle);
                }
                ClientLifecycle::SetPinnedWindow { pinned } => {
                    (self.pin_toggle)(PinnedWindowRequest::Set(*pinned));
                }
            }
        }
        self.apply_pending_overlay_request(&mut outcome.state_changed);
    }

    /// The steps after the owner phase (design D5 steps 5 to 9): the worker
    /// phase, the GUI's own fetch and search drains, the launch location's
    /// restore, the marks of the step's origins, the due deadlines, the input
    /// phase, and the volume mirror. Returns whether the step moved state that
    /// the collect must send.
    fn run_phases_after_owner(
        &mut self,
        report: &mut EventReport,
        outcome: &mut StepOutcome,
    ) -> bool {
        self.core.run_worker_phase(report);
        self.drain_client_fetches(report);
        self.drain_filesystem_mutation_notices(report);
        self.restore_launch_location();
        self.mark_report(report);
        let deadlines = self.core.app_mut().run_due_deadlines(Instant::now());
        let deadline_fired = self.react_to_deadlines(deadlines);
        let input_ran = self.run_input_phase(outcome);
        self.core.app_mut().finish_step(report, input_ran);
        let landed = !report.is_empty();
        outcome.state_changed |= landed || deadline_fired || input_ran;
        landed || deadline_fired || input_ran
    }

    /// Read every Client-only fetch result and every Search result the worker
    /// phase left (design D5 step 6), recording their origins in the report.
    fn drain_client_fetches(&mut self, report: &mut EventReport) {
        // The GUI Library's Client-only fetch results install in `GuiClientState`'s
        // own stores, exactly as the shared library drain applies a result, and
        // the Library section's next batch carries the change.
        while self.core.drain_client_event() {
            report.record(EventOrigin::ClientLibraryFetch);
        }
        // A landed search answer reaches the App's store this drain fills
        // (add-gui-library-panel design D12, row 12.1), and the top bar's
        // search field paints the store's list frame.
        while self.core.drain_gui_search_results() {
            report.record(EventOrigin::Search);
        }
    }

    /// Drain the completed Filesystem rename/Trash mutation notices the core
    /// recorded (change `filesystem-item-rename-delete`, task 4.4, design D6
    /// step 2) and reconcile the GUI's own state against each one: the cached
    /// group album rows, the picks a rename moves or a delete clears, and the
    /// stale list marks. The reconciliation runs whatever view is active, so
    /// a change that came from the Queue or Home still updates the Library.
    /// A notice that moved something records the Library origin, so the
    /// section collect repaints.
    fn drain_filesystem_mutation_notices(&mut self, report: &mut EventReport) {
        if self.core.drain_filesystem_mutation_notices() {
            report.record(EventOrigin::Library);
            self.ledger.mark(Section::Library);
            self.ledger.mark(Section::Marks);
        }
    }

    /// Apply the marks of every origin the report holds (design D6).
    fn mark_report(&mut self, report: &EventReport) {
        for origin in report.origins() {
            for section in marks_for_origin(*origin) {
                self.ledger.mark(*section);
            }
        }
    }

    /// Record that the step moved state and mark every gated section (design
    /// D3 rule 1): the pair every input that changes a section writes.
    fn mark_gated_change(&mut self, outcome: &mut StepOutcome) {
        outcome.state_changed = true;
        self.ledger.mark_all_gated();
    }

    /// React to the due deadlines (design D5 step 7): a navigation-idle opening
    /// or a due art retry queues the in-view row fetches and marks the Library
    /// section. Returns whether any deadline fired, so the collect runs to send
    /// the change a toast expiry makes.
    fn react_to_deadlines(&mut self, deadlines: DeadlineReport) -> bool {
        if deadlines.navigation_idle_opened || deadlines.art_retry_due {
            self.queue_library_row_fetches();
        }
        deadlines.navigation_idle_opened || deadlines.art_retry_due || deadlines.toast_expired
    }

    /// Queue the in-view row fetches and mark the Library section (design D7 of
    /// `gui-delineated-rows`): the idle pass and the interrupted-key retry both
    /// run it.
    fn queue_library_row_fetches(&mut self) {
        self.ledger.mark(Section::Library);
        self.core.gui_queue_in_view_row_fetches();
    }

    /// Run the input phase (design D5 step 8) and report whether an input ran
    /// that the collect must see. A layout report alone does not count: it
    /// changes no section the window paints (design D4).
    fn run_input_phase(&mut self, outcome: &mut StepOutcome) -> bool {
        let inputs = self.take_non_art_inputs();
        let input_ran = inputs
            .iter()
            .any(|input| !matches!(input, CoreInput::Layout(_)));
        for input in inputs {
            match input {
                CoreInput::Key { key, target } => self.accept_key(key, target, outcome),
                CoreInput::PointerActivity => {
                    // A pointer event that names no target (a move, a release,
                    // a cancel, a leave, or a wheel) changes no section: its
                    // one effect is the silent prefix-mode disarm every
                    // pointer event applies, as the point path ran it before
                    // the window reported acts (design D6, task 6.1).
                    outcome.state_changed = true;
                    self.core.app_mut().disarm_prefix_mode();
                }
                CoreInput::OutsidePress => {
                    // A press or right press the window root received and no
                    // control claimed: it marks the gated sections a press
                    // marks, disarms prefix mode, and closes the open overlay
                    // — the point path's outside press, run from the target
                    // the window named instead of a resolved point.
                    self.mark_gated_change(outcome);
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
                    self.mark_gated_change(outcome);
                    self.apply_panel_focus(PanelFocus::Library);
                    self.core.apply_gui_library_command(command);
                }
                CoreInput::Settings(command) => self.accept_settings(command, outcome),
                CoreInput::Playlists(command) => {
                    // The Playlists screen's request: the App applies the
                    // semantic intent, and the sections it marks rebuild.
                    self.mark_gated_change(outcome);
                    self.core.apply_gui_playlists_command(command);
                }
                CoreInput::Snapcast(command) => {
                    // The Snapcast screen's request: the App applies the
                    // semantic intent, and the sections it marks rebuild.
                    self.mark_gated_change(outcome);
                    self.core.apply_gui_snapcast_command(command);
                }
                CoreInput::Reader(command) => {
                    // The reader's request (change `add-opds-ebook-reader`,
                    // design D8): a reported position records against the book
                    // the reader has open, and a close drops it, so the reader
                    // section's next build carries the change. The Books Hero
                    // reads the same progress, so the Library section marks too
                    // (design D6 and D7 of `event-driven-core-mailbox`).
                    outcome.state_changed = true;
                    self.ledger.mark(Section::Reader);
                    self.ledger.mark(Section::Library);
                    self.core.apply_gui_reader_command(command);
                }
                CoreInput::Pin(command) => {
                    // A pin request changes the toast stack or the held pin state,
                    // so it marks the gated sections like the other request arms.
                    self.mark_gated_change(outcome);
                    self.core.apply_gui_pin_command(command);
                }
                CoreInput::List(intent) => self.accept_list(&intent, outcome),
                CoreInput::Hero(intent) => self.accept_hero(&intent, outcome),
                CoreInput::Summary(intent) => self.accept_summary(&intent, outcome),
                CoreInput::CommitFilesystemRename { request_id, name } => {
                    // The rename dialog's commit (design D5): the core
                    // validates the name and runs the rename, closes the
                    // dialog as a no-op, or keeps it open behind an error
                    // toast; the overlay and toast sections mark.
                    self.mark_gated_change(outcome);
                    self.core.commit_gui_filesystem_rename(request_id, name);
                }
                CoreInput::CancelFilesystemRename { request_id } => {
                    // The rename dialog's cancel (design D5): a matching
                    // request id closes the dialog, a stale one drops.
                    self.mark_gated_change(outcome);
                    self.core.cancel_gui_filesystem_rename(request_id);
                }
                CoreInput::PointerAct(act) => {
                    // The pointer act (design D8, row 10.4): the component names the
                    // semantic target it painted and the gesture that landed on it,
                    // so the core resolves no point. The act marks the sections a
                    // press's point marks, and the daemon-lost dialog's quit choice
                    // ends the run as its key does.
                    outcome.state_changed = true;
                    if pointer_act_marks_gated(act.gesture) {
                        self.ledger.mark_all_gated();
                    }
                    if self.route_pointer_act(act) {
                        outcome.quit_requested = true;
                    }
                }
                CoreInput::Layout(report) => {
                    // A `report_layout` applies the layout and marks no
                    // section: a report that moves nothing sends nothing (design
                    // D4). No section reads the Queue viewport height or the
                    // container size, so the step skips the collect for it.
                    self.apply_layout(&report);
                }
                CoreInput::Sync => {
                    // A `sync` releases every section the window holds, so the
                    // collect after this step re-sends each present section at
                    // its current revision (design D4). It marks nothing.
                    self.ledger.release_all();
                }
                CoreInput::Art(_) => {
                    // Unreachable here: every art request drained above, before
                    // this loop (design D7). The arm exists for exhaustiveness.
                }
                CoreInput::WindowVideoRoute { available } => {
                    // The window's availability (`add-gui-inline-video` design D7,
                    // D8): the App sends the offer, or its withdraw, when the
                    // setting and the Owner's capability allow it. No section
                    // paints it.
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
            self.apply_pending_overlay_request(&mut outcome.state_changed);
        }
        // The Queue chooser's hand-off presents here, in the step that raised
        // it (design D8 of `gui-named-queues`): the overlay is this Client's
        // presentation and the core leaves it for the Client, so a key chord,
        // a pointer press, and an Owner answer this step drained all open the
        // name draft before the step's frame builds. The step runs after the
        // input loop, because an Owner answer arrives on a step that routes no
        // input at all.
        self.present_pending_overlay(&mut outcome.state_changed);
        // The sidebar requests' drain (`add-gui-settings-screen` design D2):
        // once per step, after input routing — a request the routing raised
        // drives the Settings screen this step, and the Settings id's stack
        // membership follows the App's state.
        self.drain_pending_overlay(outcome);
        input_ran
    }

    /// Answer one art request (design D7 of `gui-change-driven-sections`):
    /// the path parses to one of the two forms, and the answer reads only
    /// the read-only cache query — never `queue_card_artwork` or
    /// `gui_library_artwork`, whose projections start fetches. A malformed
    /// path, an unknown key, or an empty cache entry answers `Missing`. The
    /// request sets no mark and no `state_changed`: it changes no section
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

    /// Take the queued inputs out and answer every art request first
    /// (design D7): an image load waits on nothing the input routing can
    /// delay it behind, and each answer sets no mark and no `state_changed`.
    fn take_non_art_inputs(&mut self) -> Vec<CoreInput> {
        // The routing borrows the whole `self`, which the drain's field
        // borrow would conflict with, so the queued inputs leave first.
        let mut pending = self.input.take_all();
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
    fn accept_key(&mut self, key: KeyEvent, target: KeyTarget, outcome: &mut StepOutcome) {
        self.mark_gated_change(outcome);
        if self.route_key(key, target) {
            outcome.quit_requested = true;
        }
    }

    /// Apply one neutral list act (design D7 of `gui-component-architecture`):
    /// the core resolves it against the frames the window painted and runs the
    /// resulting command exactly as the window's own `library` or `playlists`
    /// command runs today. An act the window owns (a pick, an open node, a menu
    /// position) resolves to nothing and changes no state.
    fn accept_list(&mut self, intent: &GuiListIntent, outcome: &mut StepOutcome) {
        self.mark_gated_change(outcome);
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
    fn accept_hero(&mut self, intent: &GuiHeroIntent, outcome: &mut StepOutcome) {
        self.mark_gated_change(outcome);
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
    fn accept_summary(&mut self, intent: &GuiSummaryIntent, outcome: &mut StepOutcome) {
        self.mark_gated_change(outcome);
        intents::resolve_summary(&mut self.core, self.ledger.painted_frames(), intent);
    }

    /// Apply one Settings screen request (`add-gui-settings-screen` design
    /// D5): the App applies the semantic intent, and the sidebar drain mirrors
    /// the screen's state onto the core `FocusStack`. The UI reset spans the
    /// App and this thread (design D10), so it runs here in one place.
    fn accept_settings(&mut self, command: GuiSettingsCommand, outcome: &mut StepOutcome) {
        self.mark_gated_change(outcome);
        if matches!(command, GuiSettingsCommand::ResetUiState) {
            self.reset_gui_ui_state();
        } else {
            self.core.apply_gui_settings_command(command);
        }
    }
}

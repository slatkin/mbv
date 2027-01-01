//! Public-API tests of the GUI core thread (`mbv_gui::core_thread`): the
//! step unit the run loop drives, over a mocked channel and a mocked section
//! sink (design D13 — no live Owner).
//!
//! The sink receives the section batches a tick sent (design D1). The
//! [`Held`] view merges them the way the window's stores do, so a test
//! reads what the window holds: a section a batch omits keeps its last value.
//!
//! The pointer half — the gestures a `CoreInput::Pointer` recognizes and
//! resolves against the reported regions — lives in
//! `core_thread/pointer.rs`. The inline `mod` makes the child files
//! resolve under `tests/core_thread/` (one binary per crate; no `mod.rs`).

use std::sync::mpsc::{self, TryRecvError};

use mbv_client_core::{
    App, WindowFocusRequest, WindowVideoCoreRequest, load_config,
    stub_app_with_local_daemon_events, stub_app_with_pending_settings_save,
    stub_app_with_playing_queue, stub_app_with_queue, stub_app_with_queue_and_cmd_rx,
};
use mbv_config::{TestStateDirGuard, gui_launch_state_path, load_gui_launch_state};
use mbv_emby::EmbyClient;
use mbv_gui::bridge::frame::GuiPanelToggles;
use mbv_gui::bridge::frame::chrome::{GuiStatusBar, GuiToasts};
use mbv_gui::bridge::frame::overlay::GuiOverlayFrame;
use mbv_gui::bridge::frame::playback::{GuiPlayhead, GuiQueuePlayback};
use mbv_gui::bridge::frame::queue::{GuiQueue, GuiQueueSummary, queue_list_id, queue_row_key};
use mbv_gui::bridge::frame::settings::GuiSettingsFrame;
use mbv_gui::bridge::intent::{GuiListAct, GuiListIntent, GuiPointerAct, GuiPointerGesture};
use mbv_gui::bridge::keys::KeyTarget;
use mbv_gui::bridge::layout::{LayoutReport, LayoutSize, ListId, ListRows, RegionTarget};
use mbv_gui::bridge::sections::{GuiSection, GuiSectionBatch};
use mbv_gui::core_thread::{
    CoreInput, CoreInputSender, CoreThread, FocusWindowSink, PinnedWindowRequest, PinnedWindowSink,
    QuitSink, SectionSink, StopVideoRouteSink, WindowVideoSink, core_input_channel,
};
use mbv_gui::gui_core::{GuiCore, GuiPinCommand};
use mbv_net::mock_http::MockHttp;
use mbv_queue::QueueSlotId;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};

mod core_thread {
    mod art;
    mod focus_window;
    mod home;
    mod keys;
    mod launch;
    mod library;
    mod overlay;
    mod pin;
    mod playhead;
    mod pointer;
    mod queue;
    mod sections;
    mod settings;
    mod video;
}

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
pub(crate) const TEST_URL: &str = "http://127.0.0.1:1";

/// A key press with no modifier held, as the translated `key` command
/// carries it.
fn key_press() -> CoreInput {
    queue_key(KeyEvent::new(Key::Char('n'), KeyModifiers::NONE))
}

/// One key chord with the Queue target, as the window sends it while the
/// pointer is over the Queue list box (design D2 of
/// `gui-pointer-target-interaction`).
pub(crate) fn queue_key(key: KeyEvent) -> CoreInput {
    CoreInput::Key {
        key,
        target: KeyTarget::Queue,
    }
}

/// A layout report for a window the window has not measured yet, as the
/// report on mount carries.
fn layout_report() -> CoreInput {
    CoreInput::Layout(LayoutReport {
        lists: vec![],
        container_size: LayoutSize::default(),
    })
}

/// A layout report the window measured: `capacity` whole queue rows and the
/// panel container's size, as a report carries for a measured window.
pub(crate) fn measured_layout(capacity: usize) -> CoreInput {
    CoreInput::Layout(LayoutReport {
        lists: vec![ListRows {
            list: ListId::Queue,
            whole_rows: capacity,
        }],
        container_size: LayoutSize {
            width: 800.0,
            height: 600.0,
        },
    })
}

/// One pointer act naming `target`, as the component that painted it reports
/// it (design D8).
pub(crate) fn pointer_act(target: RegionTarget, gesture: GuiPointerGesture) -> CoreInput {
    CoreInput::PointerAct(GuiPointerAct { target, gesture })
}

/// A press on `target`, as the component that painted it reports it.
pub(crate) fn press_act(target: RegionTarget) -> CoreInput {
    pointer_act(target, GuiPointerGesture::Press)
}

/// The QUEUE list's `Menu` act for `slot`: a right press on a queue row
/// arrives this way (design D7), because the list paints no row region and
/// names the row by its stable key.
pub(crate) fn menu_act(slot: u64) -> CoreInput {
    CoreInput::List(GuiListIntent::new(
        queue_list_id(),
        GuiListAct::Menu(queue_row_key(QueueSlotId::from_raw(slot))),
    ))
}

/// A press the window root received and no control claimed, as the root
/// reports it (design D8).
pub(crate) fn outside_press() -> CoreInput {
    CoreInput::OutsidePress
}

/// The sink sent no batch: the channel is empty while the core's sink sender
/// is still alive.
fn assert_no_batch(batches: &mpsc::Receiver<GuiSectionBatch>) {
    assert_eq!(batches.try_recv(), Err(TryRecvError::Empty));
}

/// One section's value from a batch's section field. A section that was never
/// sent names the missing section in the panic.
fn section_value<'a, T>(section: Option<&'a GuiSection<T>>, name: &str) -> &'a T {
    &section
        .unwrap_or_else(|| panic!("the window holds no {name} section"))
        .value
}

/// One optional section's value: a section that carries `null`, or a section
/// the window never received, reads as `None`.
fn optional_value<T>(section: Option<&GuiSection<Option<T>>>) -> Option<&T> {
    section.and_then(|section| section.value.as_ref())
}

/// What the window holds: every batch the core sent, merged the way the
/// window's stores merge them. A present section replaces the held one;
/// an absent section keeps it (design D1).
#[derive(Debug, Clone, Default)]
pub(crate) struct Held {
    batch: GuiSectionBatch,
}

impl Held {
    /// Merge one batch into the held sections.
    fn merge(&mut self, batch: GuiSectionBatch) {
        let held = &mut self.batch;
        held.theme = batch.theme.or(held.theme.take());
        held.queue = batch.queue.or(held.queue.take());
        held.summary = batch.summary.or(held.summary.take());
        held.panel = batch.panel.or(held.panel.take());
        held.overlay = batch.overlay.or(held.overlay.take());
        held.playback = batch.playback.or(held.playback.take());
        held.footer = batch.footer.or(held.footer.take());
        held.status = batch.status.or(held.status.take());
        held.toasts = batch.toasts.or(held.toasts.take());
        held.library = batch.library.or(held.library.take());
        held.row_menu = batch.row_menu.or(held.row_menu.take());
        held.search = batch.search.or(held.search.take());
        held.settings = batch.settings.or(held.settings.take());
        held.playhead = batch.playhead.or(held.playhead.take());
    }

    /// The panel section's value: the toggles and the UI-reset counter.
    pub(crate) fn panel(&self) -> &GuiPanelToggles {
        section_value(self.batch.panel.as_ref(), "panel")
    }

    /// The Queue section's value.
    pub(crate) fn queue(&self) -> &GuiQueue {
        section_value(self.batch.queue.as_ref(), "queue")
    }

    /// The queue summary section's value.
    pub(crate) fn summary(&self) -> &GuiQueueSummary {
        section_value(self.batch.summary.as_ref(), "summary")
    }

    /// The open overlay, `None` while none is open.
    pub(crate) fn overlay(&self) -> Option<&GuiOverlayFrame> {
        optional_value(self.batch.overlay.as_ref())
    }

    /// The transport band's section value.
    pub(crate) fn playback(&self) -> &GuiQueuePlayback {
        section_value(self.batch.playback.as_ref(), "playback")
    }

    /// The Status bar section's value.
    pub(crate) fn status(&self) -> &GuiStatusBar {
        section_value(self.batch.status.as_ref(), "status")
    }

    /// The Toasts section's value: every live toast the toast stack paints,
    /// oldest first.
    pub(crate) fn toasts(&self) -> &GuiToasts {
        section_value(self.batch.toasts.as_ref(), "toasts")
    }

    /// The Settings screen, `None` while the screen is closed.
    pub(crate) fn settings(&self) -> Option<&GuiSettingsFrame> {
        optional_value(self.batch.settings.as_ref())
    }

    /// The playhead section the window holds: the anchor and the revision it
    /// carries, `None` while no anchor was sent. A tick that sends no new
    /// anchor leaves both as they were.
    pub(crate) fn playhead_section(&self) -> Option<&GuiSection<GuiPlayhead>> {
        self.batch.playhead.as_ref()
    }
}

/// A core thread over a stub queue of `slots`: the sender for its channel,
/// the capture end of its section sink, and the input sender the window pushes
/// through. Its steps never wait, so a step with nothing queued is
/// non-blocking.
pub(crate) struct TestCore {
    /// The scratch state directory the construction read: the core thread
    /// reads the GUI launch state at construction, so a test without its own
    /// guard must not restore the real machine's saved location — the
    /// first-group rule would then start a fetch the test never scripted.
    /// `None` when the test pinned its own guard before building the core.
    _state_dir: Option<TestStateDirGuard>,
    pub(crate) core: CoreThread,
    pub(crate) tx: CoreInputSender,
    batches: mpsc::Receiver<GuiSectionBatch>,
    held: Held,
    quits: mpsc::Receiver<()>,
    /// The pinned-window toggles the core forwarded to the window.
    pub(crate) pin_toggles: mpsc::Receiver<PinnedWindowRequest>,
    /// The Owner's video route requests the core forwarded to the window.
    pub(crate) window_video: mpsc::Receiver<WindowVideoCoreRequest>,
    /// The Owner's requests that the window come forward, as the core
    /// forwarded them (design D19 of `add-gui-inline-video`).
    pub(crate) focus_window: mpsc::Receiver<WindowFocusRequest>,
}

impl TestCore {
    /// The next batch the core sent, merged into the window's held sections.
    /// Panics when the core sent none.
    pub(crate) fn next_batch(&mut self) -> GuiSectionBatch {
        let batch = self.batches.try_recv().expect("the core sent a batch");
        self.held.merge(batch.clone());
        batch
    }

    /// What the window holds after every batch the core has sent: the batches
    /// not yet read are merged first. A test that pumps steps between commands
    /// reads the state the last step left.
    pub(crate) fn held(&mut self) -> Held {
        while let Ok(batch) = self.batches.try_recv() {
            self.held.merge(batch);
        }
        self.held.clone()
    }
}

pub(crate) fn test_core(slots: usize) -> TestCore {
    test_core_with(stub_app_with_queue(slots))
}

/// The Emby client the GUI Music tests seed their library with (design D13):
/// built over the in-memory mock transport, so no request leaves the process.
pub(crate) fn test_emby_client(http: &MockHttp) -> EmbyClient {
    EmbyClient::new(mbv_client_core::Config {
        server_url: TEST_URL.into(),
        ..mbv_client_core::Config::default()
    })
    .with_test_agent(http.agent())
}

/// A core thread over a playing queue of `slots` slots, with the receiver of
/// the Owner commands its actions send.
pub(crate) fn playing_core_with_commands(
    slots: usize,
) -> (TestCore, mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    let (mut app, cmd_rx) = stub_app_with_queue_and_cmd_rx(slots);
    app.seed_playing_status_for_test(0, slots);
    (test_core_with(app), cmd_rx)
}

/// Whether the Owner received a pause request: the act the transport toggle
/// sends while a queue plays. The toggle shows no toast.
pub(crate) fn sent_pause(cmd_rx: &mpsc::Receiver<mbv_ctrl::CtrlCmd>) -> bool {
    cmd_rx.try_iter().any(|cmd| {
        matches!(
            cmd,
            mbv_ctrl::CtrlCmd::PlaybackIntent(intent)
                if intent.action == mbv_ctrl::PlaybackIntentAction::SetPaused { paused: true }
        )
    })
}

/// A core thread over a caller-built `App`, for the stubs the queue stub
/// does not cover.
pub(crate) fn test_core_with(app: App) -> TestCore {
    let (tx, queue) = core_input_channel(app.client_input_sender());
    let (batch_tx, batch_rx) = mpsc::channel();
    let sink: SectionSink = Box::new(move |batch| {
        let _ = batch_tx.send(batch);
    });
    let (quit_tx, quit_rx) = mpsc::channel();
    let quit: QuitSink = Box::new(move || {
        let _ = quit_tx.send(());
    });
    let (toggle_tx, toggle_rx) = mpsc::channel();
    let pin_toggle: PinnedWindowSink = Box::new(move |request| {
        let _ = toggle_tx.send(request);
    });
    let (video_tx, video_rx) = mpsc::channel();
    let window_video: WindowVideoSink = Box::new(move |request| {
        let _ = video_tx.send(request);
    });
    let (focus_tx, focus_rx) = mpsc::channel();
    let focus_window: FocusWindowSink = Box::new(move |request| {
        let _ = focus_tx.send(request);
    });
    // A test that pins its own guard keeps it: the guard installs only when
    // this thread has none, so an explicitly seeded launch state stands.
    let state_dir_ownership = TestStateDirGuard::new_if_unset();
    let stop_video_route: StopVideoRouteSink = Box::new(|| {});
    let mut core = CoreThread::new(
        GuiCore::new(app),
        queue,
        sink,
        quit,
        pin_toggle,
        window_video,
        focus_window,
        stop_video_route,
    );
    core.set_nonblocking_wait_for_test(true);
    // Every core-thread test audits its section marks (design D3): a clean
    // gated section must match its fresh build, so a missed mark fails here.
    core.set_section_audit_for_test(true);
    TestCore {
        _state_dir: state_dir_ownership,
        core,
        tx,
        batches: batch_rx,
        held: Held::default(),
        quits: quit_rx,
        pin_toggles: toggle_rx,
        window_video: video_rx,
        focus_window: focus_rx,
    }
}

/// The first step sends the queue rows the projection pushed (design D2): the
/// queue section is built on the first tick, whatever the input.
#[test]
fn the_first_batch_carries_the_queue_rows() {
    let mut test = test_core(2);
    test.tx.send(key_press()).unwrap();
    assert!(test.core.step());
    assert_eq!(test.held().queue().rows.len(), 2);
}

/// An idle step with nothing changed sends no batch (design D2): with no event,
/// no input, and no due deadline, the step skips the collect, so no section is
/// built or sent.
#[test]
fn an_idle_tick_with_nothing_changed_sends_no_batch() {
    let mut test = test_core(2);
    assert!(test.core.step());
    test.next_batch();

    assert!(test.core.step());
    assert_no_batch(&test.batches);
}

/// A layout report that moves nothing sends nothing (design D4): the report
/// applies the layout and marks no section, so an unchanged layout builds to
/// the values the window holds.
#[test]
fn a_layout_report_that_moves_nothing_sends_nothing() {
    let mut test = test_core(2);
    assert!(test.core.step());
    test.next_batch();

    test.tx.send(layout_report()).unwrap();
    assert!(test.core.step());
    assert_no_batch(&test.batches);
}

/// A restart step sends no batch, and the step after it sends the sections with
/// no new event (design D5 step 4, `event-driven-core-mailbox`): the restart
/// leaves the collect to the next step, so the snapshot it landed reaches the
/// window at once. The remote disconnect of a local daemon is the event that
/// restarts the step.
#[test]
fn a_restart_step_sends_no_batch_and_the_next_step_sends_the_sections() {
    let (app, events) = stub_app_with_local_daemon_events(2);
    events
        .send(mbv_ctrl::player::PlayerEvent::RemoteDisconnected(
            "the daemon went away".to_string(),
        ))
        .unwrap();
    let mut test = test_core_with(app);
    assert!(test.core.step());
    assert_no_batch(&test.batches);
    assert!(test.core.step());
    assert!(test.next_batch().queue.is_some());
}

/// The theme section rides the first batch and is not sent again while the
/// palette is unchanged (design D2's gated theme).
#[test]
fn the_theme_section_is_sent_once() {
    let mut test = test_core(2);
    assert!(test.core.step());
    assert!(test.next_batch().theme.is_some());

    assert!(test.core.step());
    assert_no_batch(&test.batches);
}

/// A reported capacity of 14 sets the paging stride (task row 2.4): a
/// `PageDown` moves the cursor one row short of the reported viewport, not to
/// the list's end. The stub numbers its slots from 1, so the thirteenth row
/// carries slot 14.
#[test]
fn a_reported_capacity_sets_the_paging_stride() {
    let mut test = test_core(20);
    test.tx.send(measured_layout(14)).unwrap();
    assert!(test.core.step());
    test.held();

    test.tx
        .send(queue_key(KeyEvent::new(Key::PageDown, KeyModifiers::NONE)))
        .unwrap();
    assert!(test.core.step());
    let held = test.held();
    assert_eq!(held.queue().cursor, Some(14));
}

/// A routed quit key fires the quit edge and ends the run (design D9): the
/// window closes through the quit edge. The
/// chord is a rebound `quit` binding: the GUI-only key context captures the
/// default `q` for the queue fold (add-tauri-gui-client row 6.2), so the
/// quit mechanism routes on a chord the context does not claim — the same
/// configured-`[keys]`-override path a user's rebind takes.
#[test]
fn a_routed_quit_key_fires_the_quit_edge_and_ends_the_run() {
    let mut test = test_core_with(mbv_client_core::stub_app_with_rebound_quit("Shift+Q"));
    test.tx
        .send(queue_key(KeyEvent::new(
            Key::Char('Q'),
            KeyModifiers::SHIFT,
        )))
        .unwrap();
    assert!(!test.core.step());
    test.quits.try_recv().expect("the quit edge fired");
}

/// The window's close ends the run (design D9): the close the window event
/// delivers is an input the core answers as a quit, so the worker stops and
/// the App's drop releases the Client — no sender drop can carry it, because
/// the App's mailbox keeps the queue's wake connected for the thread's whole life.
#[test]
fn a_window_close_ends_the_run() {
    let mut test = test_core(2);
    test.tx.send(CoreInput::Close).unwrap();
    assert!(!test.core.step());
    test.quits.try_recv().expect("the quit edge ran");
}

/// The run's exit boundary runs the shared Client exit teardown: a window
/// close flushes the pending settings save at the boundary. The stub arms
/// the save with a deadline far in the future, so only the boundary's flush
/// can have persisted it — the periodic maintenance the ticks run must not
/// win the race (the GUI exit persistence gap this wiring closes).
#[test]
fn the_window_close_flushes_the_pending_settings_save() {
    let _guard = TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_pending_settings_save());
    test.tx.send(CoreInput::Close).unwrap();
    test.core.run();
    test.quits.try_recv().expect("the quit edge fired");
    assert!(load_config().unwrap().consume_audio);
}

/// An announced Owner shutdown ends the run through the quit edge
/// (`daemon-disconnect-handling` "Clients exit cleanly on an announced
/// shutdown"): the announce's exit arm sets the run-loop quit signal the
/// TUI's `'outer` loop breaks on (`quit_requested`), and the GUI Client's
/// run takes the same orderly exit — one quit edge (the window closes),
/// and the run's exit boundary saves the GUI's launch location before the
/// teardown. The announce is injected on the stub Owner's event channel; no
/// live Owner, window, or timer runs.
///
/// Regression for the user report of 2026-11-08: an Owner exit left the GUI
/// window open, the run still ticking a dead Owner link.
#[test]
fn an_announced_owner_shutdown_ends_the_run_and_saves_the_launch_location() {
    let _guard = TestStateDirGuard::new();
    let (app, events) = stub_app_with_local_daemon_events(2);
    events
        .send(mbv_ctrl::player::PlayerEvent::DaemonShutdownAnnounced)
        .unwrap();
    let mut test = test_core_with(app);
    assert!(
        !gui_launch_state_path().exists(),
        "nothing writes the GUI launch location while the window is open"
    );
    test.tx
        .send(CoreInput::Pin(GuiPinCommand::Pinned(true)))
        .unwrap();

    test.core.run();

    test.quits.try_recv().expect("the quit edge fired");
    test.quits
        .try_recv()
        .expect_err("the run ended on one quit edge");
    assert!(
        gui_launch_state_path().exists(),
        "the run's exit boundary saved the GUI launch location"
    );
    let saved = load_gui_launch_state().expect("the saved GUI launch location loads");
    assert!(saved.pinned, "the accepted pin was saved at exit");
}

/// The visual slot's artwork rides the playback section when the image is
/// cached (design D7): the first batch carries the cached image's `mbv-art`
/// reference, and a tick that changes nothing sends no playback section.
#[test]
fn a_cached_artwork_rides_the_playback_section() {
    let mut app = stub_app_with_playing_queue(1);
    app.enable_card_images_for_test();
    app.seed_card_image_for_test(
        mbv_images::emby_queue_landscape_cache_key("id"),
        image::DynamicImage::new(4, 4, image::ColorType::Rgb8),
    );
    let mut test = test_core_with(app);
    assert!(test.core.step());
    match test.held().playback().artwork.clone() {
        Some(mbv_gui::art::GuiArtRef::Image { src }) => {
            assert_eq!(
                src,
                mbv_gui::art::art_url(&mbv_gui::art::card_path(
                    &mbv_images::emby_queue_landscape_cache_key("id")
                ))
            );
        }
        artwork => panic!("the window holds the cached artwork: {artwork:?}"),
    }
    assert!(test.core.step());
    assert_no_batch(&test.batches);
}

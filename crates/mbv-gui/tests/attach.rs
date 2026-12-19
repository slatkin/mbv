//! Public-API tests of the Owner attach campaign (`mbv_gui::attach`): each
//! attach outcome and the window state the campaign shows for it, and the
//! wait for a shutting-down Owner, over injected Owner steps (design D13: no
//! live Owner, no socket, no process, no wait).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use mbv_client_core::{App, OwnerState, exclusive_owner_refusal_text, stub_app_with_queue};
use mbv_gui::attach::{AttachCampaign, CampaignEnd, OwnerSteps, OwnerWait, ensure_owner};
use mbv_gui::bridge::frame::GuiAttachState;
use mbv_gui::bridge::keys::KeyTarget;
use mbv_gui::bridge::layout::{LayoutReport, LayoutSize};
use mbv_gui::bridge::sections::GuiSectionBatch;
use mbv_gui::core_thread::{CoreInput, SectionSink};
use mbv_gui::gui_core::GuiPinCommand;
use mbv_gui::sections::SentRevisions;
use mbv_remote_player::RemotePlayerError;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};

/// The refusal text the mock's probe refusal carries, as the campaign's
/// `refusal_text` step answers.
const MOCK_REFUSAL: &str = "the mock refusal text";

/// The still-shutting-down text, as the wait's deadline answers.
const STILL_SHUTTING_DOWN: &str = "the local owner is still shutting down; stop the Owner with the Tray's Quit item, or end the `mbv-owner` process.";

/// The attach outcome a case injects, as the campaign's steps report it.
#[derive(Debug, Clone, Copy)]
enum InjectedOutcome {
    /// The single-instance probe reports a live Owner that refuses
    /// connections.
    RefusingOwner,
    /// The attach fails: stay-alive is off and a Client is attached.
    ExclusiveOwner,
    /// The attach fails: the Owner is shutting down.
    OwnerShuttingDown,
    /// The attach fails with an unrelated error.
    OtherError,
}

/// The window-state kind the outcome shows, as the table matches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShownState {
    Refusal,
    ExclusiveRefusal,
    Waiting,
    Failed,
}

impl ShownState {
    /// Whether `state` carries this kind, whatever text it carries.
    fn matches(self, state: &GuiAttachState) -> bool {
        matches!(
            (self, state),
            (Self::Refusal, GuiAttachState::Refusal(_))
                | (Self::ExclusiveRefusal, GuiAttachState::ExclusiveRefusal(_))
                | (Self::Waiting, GuiAttachState::Waiting)
                | (Self::Failed, GuiAttachState::Failed(_))
        )
    }
}

/// The exclusive-owner refusal, as a live Owner with stay-alive off reports.
fn exclusive_error() -> RemotePlayerError {
    RemotePlayerError::exclusive_owner_for_test(4242)
}

/// The shutting-down refusal, as an Owner winding down reports.
fn shutting_down_error() -> RemotePlayerError {
    RemotePlayerError::owner_shutting_down_for_test()
}

/// An unrelated attach error, as a failed connection reports.
fn other_error() -> RemotePlayerError {
    RemotePlayerError::from(io::Error::new(
        io::ErrorKind::ConnectionRefused,
        "connection refused",
    ))
}

/// The injected Owner steps (design D13): every step returns the outcome its
/// test queued, so no Owner, socket, or process runs.
struct MockSteps {
    find_results: RefCell<VecDeque<io::Result<OwnerState>>>,
    attach_results: RefCell<VecDeque<Result<App, RemotePlayerError>>>,
    wait_ticks: RefCell<VecDeque<OwnerWait>>,
    starts: Cell<usize>,
    refusal: String,
}

impl OwnerSteps for MockSteps {
    fn find(&self) -> io::Result<OwnerState> {
        self.find_results
            .borrow_mut()
            .pop_front()
            .expect("a find outcome is queued")
    }

    fn start(&self, _program: &Path) -> Result<(), RemotePlayerError> {
        self.starts.set(self.starts.get() + 1);
        Ok(())
    }

    fn attach(&self, _program: &Path) -> Result<App, RemotePlayerError> {
        self.attach_results
            .borrow_mut()
            .pop_front()
            .expect("an attach outcome is queued")
    }

    fn wait_tick(&self) -> OwnerWait {
        self.wait_ticks
            .borrow_mut()
            .pop_front()
            .expect("a wait outcome is queued")
    }

    fn refusal_text(&self) -> String {
        self.refusal.clone()
    }
}

impl MockSteps {
    /// A mock whose probe reports a refusing Owner: the campaign parks before
    /// any attach, so no attach or wait outcome is queued.
    fn refusing_probe() -> Self {
        Self {
            find_results: RefCell::new(VecDeque::from([Ok(OwnerState::Refuse)])),
            attach_results: RefCell::new(VecDeque::new()),
            wait_ticks: RefCell::new(VecDeque::new()),
            starts: Cell::new(0),
            refusal: MOCK_REFUSAL.to_owned(),
        }
    }

    /// A mock whose probe reports a live Owner, whose attach fails with
    /// `errors` in order and then succeeds with a stub App, and whose wait
    /// polls return `ticks` in order.
    fn attach_fails(errors: Vec<RemotePlayerError>, ticks: Vec<OwnerWait>) -> Self {
        let mut attach_results: VecDeque<Result<App, RemotePlayerError>> =
            errors.into_iter().map(Err).collect();
        attach_results.push_back(Ok(stub_app_with_queue(0)));
        Self {
            find_results: RefCell::new(VecDeque::from([Ok(OwnerState::Attach)])),
            attach_results: RefCell::new(attach_results),
            wait_ticks: RefCell::new(VecDeque::from(ticks)),
            starts: Cell::new(0),
            refusal: MOCK_REFUSAL.to_owned(),
        }
    }

    /// A mock whose probe reports `state` and queues nothing else: the launch
    /// check never attaches or waits.
    fn probing(state: OwnerState) -> Self {
        Self {
            find_results: RefCell::new(VecDeque::from([Ok(state)])),
            attach_results: RefCell::new(VecDeque::new()),
            wait_ticks: RefCell::new(VecDeque::new()),
            starts: Cell::new(0),
            refusal: MOCK_REFUSAL.to_owned(),
        }
    }

    fn starts(&self) -> usize {
        self.starts.get()
    }
}

/// The mock a table case injects (design D9).
fn mock_for(outcome: InjectedOutcome) -> MockSteps {
    match outcome {
        InjectedOutcome::RefusingOwner => MockSteps::refusing_probe(),
        InjectedOutcome::ExclusiveOwner => MockSteps::attach_fails(vec![exclusive_error()], vec![]),
        InjectedOutcome::OwnerShuttingDown => {
            MockSteps::attach_fails(vec![shutting_down_error()], vec![OwnerWait::Exited])
        }
        InjectedOutcome::OtherError => MockSteps::attach_fails(vec![other_error()], vec![]),
    }
}

/// The harness a test drives: the frame capture. The channel's sender and
/// receiver travel separately, so a test delivers the window's close — the
/// input the runs end on — or the inputs a state answers.
struct Harness {
    sink: SectionSink,
    frames: mpsc::Receiver<GuiSectionBatch>,
}

impl Harness {
    /// A harness, its channel's sender, and its channel's receive end, which
    /// the campaign borrows.
    fn new() -> (Self, mpsc::Sender<CoreInput>, mpsc::Receiver<CoreInput>) {
        let (tx, rx) = mpsc::channel();
        let (frame_tx, frames) = mpsc::channel();
        let sink: SectionSink = Box::new(move |batch| {
            let _ = frame_tx.send(batch);
        });
        (Self { sink, frames }, tx, rx)
    }

    /// The attach states the campaign emitted, in order.
    fn attach_states(&self) -> Vec<GuiAttachState> {
        self.drain()
            .into_iter()
            .filter_map(|batch| batch.attach.and_then(|section| section.value))
            .collect()
    }

    /// The campaign emitted no slice frame: it never reaches the attached
    /// tick loop.
    fn assert_no_slice_frames(&self) {
        assert!(
            !self.drain().iter().any(|batch| batch.attach.is_none()),
            "the campaign sent a batch with no attach section"
        );
    }

    fn drain(&self) -> Vec<GuiSectionBatch> {
        std::iter::from_fn(|| self.frames.try_recv().ok()).collect()
    }
}

/// The campaign over the harness's sink, the channel's receive end, and the
/// injected steps. The wait's poll interval is zeroed, so a poll step never
/// blocks.
fn campaign<'a>(
    sink: &'a SectionSink,
    rx: &'a mpsc::Receiver<CoreInput>,
    steps: &'a dyn OwnerSteps,
) -> AttachCampaign<'a> {
    let mut campaign = AttachCampaign::new(rx, sink, steps);
    campaign.set_poll_interval_for_test(Duration::ZERO);
    campaign
}

/// A plain letter press with no modifier held, as the translated `key`
/// command carries it.
fn key_press(letter: char) -> CoreInput {
    CoreInput::Key {
        key: KeyEvent::new(Key::Char(letter), KeyModifiers::NONE),
        target: KeyTarget::None,
    }
}

/// The window's close, as the `main` window's `Destroyed` event delivers it
/// (design D9): the input the campaign's runs end on.
fn close_input() -> CoreInput {
    CoreInput::Close
}

/// A layout report the window measured, as a report on the attach screens
/// carries.
fn layout_report() -> CoreInput {
    CoreInput::Layout(LayoutReport {
        lists: vec![],
        container_size: LayoutSize {
            width: 800.0,
            height: 600.0,
        },
    })
}

/// Each attach outcome and the window state the campaign shows for it
/// (design D9, task row 2.6): one row per outcome.
#[rstest::rstest]
#[case::refuse(InjectedOutcome::RefusingOwner, ShownState::Refusal)]
#[case::exclusive(InjectedOutcome::ExclusiveOwner, ShownState::ExclusiveRefusal)]
#[case::shutting_down(InjectedOutcome::OwnerShuttingDown, ShownState::Waiting)]
#[case::other(InjectedOutcome::OtherError, ShownState::Failed)]
fn each_attach_outcome_shows_its_window_state(
    #[case] outcome: InjectedOutcome,
    #[case] expected: ShownState,
) {
    let (harness, tx, rx) = Harness::new();
    tx.send(close_input()).unwrap();
    let steps = mock_for(outcome);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let _outcome = campaign.run();
    let states = harness.attach_states();
    assert_eq!(states.len(), 1, "the outcome shows one state: {states:?}");
    assert!(expected.matches(&states[0]), "the outcome shows {states:?}");
    harness.assert_no_slice_frames();
}

/// The generic attach error's text is exact (design D9): the window shows
/// `failed to attach to Owner process: {error}` and nothing else.
#[test]
fn the_generic_attach_error_text_is_exact() {
    let expected = format!("failed to attach to Owner process: {}", other_error());
    let (harness, tx, rx) = Harness::new();
    tx.send(close_input()).unwrap();
    let steps = MockSteps::attach_fails(vec![other_error()], vec![]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let _outcome = campaign.run();
    assert_eq!(
        harness.attach_states(),
        vec![GuiAttachState::Failed(expected)]
    );
}

/// The launch check opens no window unless an Owner is there to attach to or
/// has just started (a launch with a corrupt configuration or an Owner that
/// would not start used to open a window stuck on "Attaching to the Owner
/// process").
#[rstest::rstest]
#[case::live_owner(OwnerState::Attach, Ok(()), 0)]
#[case::no_owner(OwnerState::Start, Ok(()), 1)]
#[case::refusing_owner(OwnerState::Refuse, Err(MOCK_REFUSAL.to_owned()), 0)]
fn the_launch_check_passes_only_with_an_owner_to_attach_to(
    #[case] found: OwnerState,
    #[case] expected: Result<(), String>,
    #[case] starts: usize,
) {
    let steps = MockSteps::probing(found);
    assert_eq!(ensure_owner(&steps), expected);
    assert_eq!(steps.starts(), starts);
}

/// The refusal text comes from the shared `refusal_text` step, byte for byte.
#[test]
fn the_refusal_text_is_carried_verbatim() {
    let (harness, tx, rx) = Harness::new();
    tx.send(close_input()).unwrap();
    let steps = MockSteps::refusing_probe();
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let _outcome = campaign.run();
    assert_eq!(
        harness.attach_states(),
        vec![GuiAttachState::Refusal(MOCK_REFUSAL.to_owned())]
    );
}

/// The exclusive refusal comes from the shared text the TUI Client gets,
/// byte for byte (spec `gui-client`: the same explanation a second TUI
/// Client gets).
#[test]
fn the_exclusive_refusal_uses_the_shared_text() {
    let expected = exclusive_owner_refusal_text(&exclusive_error());
    let (harness, tx, rx) = Harness::new();
    tx.send(close_input()).unwrap();
    let steps = MockSteps::attach_fails(vec![exclusive_error()], vec![]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let _outcome = campaign.run();
    assert_eq!(
        harness.attach_states(),
        vec![GuiAttachState::ExclusiveRefusal(expected)]
    );
}

/// The wind-down's attach cycle: a shutting-down Owner still accepts
/// connections, so the campaign attaches to it, the handshake refuses with
/// the shutting-down error again, and the campaign re-enters the wait until
/// the Owner exits — then it starts a new Owner and attaches (design D9).
#[test]
fn a_wind_down_attaches_repeatedly_until_the_owner_exits() {
    let (harness, _tx, rx) = Harness::new();
    let steps = MockSteps::attach_fails(
        vec![shutting_down_error(), shutting_down_error()],
        vec![OwnerWait::Attachable, OwnerWait::Exited],
    );
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let outcome = campaign.run();
    assert!(outcome.is_ok(), "the wind-down attached: {outcome:?}");
    // One new Owner: started only after the old one exited.
    assert_eq!(steps.starts(), 1);
    let states = harness.attach_states();
    assert_eq!(states.len(), 2);
    assert!(ShownState::Waiting.matches(&states[0]));
    assert!(ShownState::Waiting.matches(&states[1]));
}

/// A healthy Owner that another Client starts between the wait's polls is
/// attached to, not replaced (design D9, the TUI's run attaches to the
/// probe's state verbatim): the wait's probe reports it, the campaign
/// attaches to the existing Owner, and it starts no second Owner (the
/// regression for the false-timeout race the first attach campaign's
/// `StillRunning` mapping carried).
#[test]
fn a_healthy_owner_started_during_the_wait_is_attached_to() {
    let (harness, _tx, rx) = Harness::new();
    let steps = MockSteps::attach_fails(vec![shutting_down_error()], vec![OwnerWait::Attachable]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let outcome = campaign.run();
    assert!(outcome.is_ok(), "the healthy Owner attached: {outcome:?}");
    assert_eq!(steps.starts(), 0);
    let states = harness.attach_states();
    assert_eq!(states.len(), 1);
    assert!(ShownState::Waiting.matches(&states[0]));
}

/// A window close during the wait ends the campaign (design D9): the close
/// arrives as an input between the wait's paced reads.
#[test]
fn a_window_close_during_the_wait_ends_the_campaign() {
    let (harness, tx, rx) = Harness::new();
    tx.send(close_input()).unwrap();
    let steps = MockSteps::attach_fails(vec![shutting_down_error()], vec![OwnerWait::Attachable]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let outcome = campaign.run();
    assert!(matches!(outcome, Err(CampaignEnd::Closed)));
    let states = harness.attach_states();
    assert_eq!(states.len(), 1);
    assert!(ShownState::Waiting.matches(&states[0]));
}

/// A wait whose deadline passes shows the still-shutting-down state the TUI's
/// run answers a wait that outlives its deadline, after the waiting state it
/// shows first.
#[test]
fn a_wait_past_its_deadline_shows_the_still_shutting_down_state() {
    let (harness, tx, rx) = Harness::new();
    // The key keeps the close from ending the wait before its poll runs: the
    // wait reads it, ignores it, and its poll's deadline fires.
    tx.send(key_press('x')).unwrap();
    tx.send(close_input()).unwrap();
    let steps = MockSteps::attach_fails(vec![shutting_down_error()], vec![OwnerWait::TimedOut]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let _outcome = campaign.run();
    assert_eq!(
        harness.attach_states(),
        vec![
            GuiAttachState::Waiting,
            GuiAttachState::Failed(STILL_SHUTTING_DOWN.to_owned())
        ]
    );
}

/// The batch a state's frame carries, as the campaign sends it: the attach
/// section's state, or `None` when the batch carries no attach state.
fn state_of(batch: &GuiSectionBatch) -> Option<&GuiAttachState> {
    batch.attach.as_ref()?.value.as_ref()
}

/// A `sync` in a dead-end state re-sends the state and the theme (design D4):
/// the re-sent batch equals the first one, so the window keeps the same
/// revisions it held.
#[test]
fn a_sync_during_a_dead_end_re_sends_the_state_and_theme() {
    let (harness, tx, rx) = Harness::new();
    tx.send(CoreInput::Sync).unwrap();
    tx.send(close_input()).unwrap();
    let steps = MockSteps::refusing_probe();
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let outcome = campaign.run();
    assert!(matches!(outcome, Err(CampaignEnd::Closed)));
    let frames = harness.drain();
    assert_eq!(frames.len(), 2);
    assert!(frames[1].theme.is_some());
    assert!(ShownState::Refusal.matches(state_of(&frames[1]).unwrap()));
    assert_eq!(frames[1], frames[0]);
}

/// A layout report in a dead-end state sends nothing (design D4): the dead
/// end re-sends on `sync` only, so the report marks no section.
#[test]
fn a_layout_report_in_a_dead_end_sends_nothing() {
    let (harness, tx, rx) = Harness::new();
    tx.send(layout_report()).unwrap();
    tx.send(close_input()).unwrap();
    let steps = MockSteps::refusing_probe();
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let _outcome = campaign.run();
    assert_eq!(harness.drain().len(), 1);
}

/// The waiting state answers `sync` with its state and the theme (design D4):
/// the re-sent batch equals the first one, and the wait then ends attached.
#[test]
fn the_waiting_state_answers_sync_with_its_state_and_theme() {
    let (harness, tx, rx) = Harness::new();
    tx.send(CoreInput::Sync).unwrap();
    let steps = MockSteps::attach_fails(vec![shutting_down_error()], vec![OwnerWait::Exited]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let outcome = campaign.run();
    assert!(outcome.is_ok(), "the wait attached: {outcome:?}");
    let frames = harness.drain();
    assert_eq!(frames.len(), 2);
    assert!(frames[1].theme.is_some());
    assert!(ShownState::Waiting.matches(state_of(&frames[1]).unwrap()));
    assert_eq!(frames[1], frames[0]);
}

/// A startup pin fact the window sends before the attach is held by the
/// campaign rather than dropped (row 12.5 of `add-gui-pin-window`), so the
/// attached core can apply the actual pinned state.
#[test]
fn a_pin_fact_sent_before_the_attach_is_held_for_the_attached_core() {
    let (harness, tx, rx) = Harness::new();
    tx.send(CoreInput::Pin(GuiPinCommand::Pinned(true)))
        .unwrap();
    let steps = MockSteps::attach_fails(vec![shutting_down_error()], vec![OwnerWait::Exited]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let outcome = campaign.run();
    assert!(outcome.is_ok(), "the wait attached: {outcome:?}");
    assert_eq!(campaign.pinned_fact(), Some(true));
}

/// The campaign's revisions carry to the attached core (design D4): the
/// campaign's theme revision steps once for the palette it sent, and the
/// attach revision steps once for each state it showed.
#[test]
fn the_campaign_reports_the_revisions_it_sent() {
    let (harness, _tx, rx) = Harness::new();
    let steps = MockSteps::attach_fails(vec![shutting_down_error()], vec![OwnerWait::Exited]);
    let mut campaign = campaign(&harness.sink, &rx, &steps);
    let outcome = campaign.run();
    assert!(outcome.is_ok(), "the wait attached: {outcome:?}");
    assert_eq!(
        campaign.sent_revisions(),
        SentRevisions {
            attach: 1,
            theme: 1,
        }
    );
}

//! Public-API tests of the Owner attach campaign (`mbv_gui::attach`): the `Ok`
//! or report text each attach outcome returns, and the wait for a
//! shutting-down Owner, over injected Owner steps (`gui-attach-before-window`
//! design D3; design D13: no live Owner, no socket, no process, no wait).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::time::Duration;

use mbv_client_core::{App, OwnerState, exclusive_owner_refusal_text, stub_app_with_queue};
use mbv_gui::attach::{AttachCampaign, AttachFailure, OwnerSteps, OwnerWait};
use mbv_remote_player::RemotePlayerError;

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
    /// The attach fails with an unrelated error.
    OtherAttachError,
    /// The attach fails because the Owner winds down, and the next poll sees
    /// it exit.
    ShuttingDownThenExited,
    /// The attach fails because the Owner winds down, and the wait passes its
    /// deadline while the Owner still runs.
    WaitPastItsDeadline,
    /// The probe reports no Owner, and the Owner program does not start.
    StartFailure,
    /// The single-instance probe itself fails.
    ProbeFailure,
}

/// What the campaign returned, as the table matches it.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// The campaign attached: an `App`.
    Attached,
    /// The campaign ended with the report text, byte for byte.
    Failed(String),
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

/// The error a start that never ran reports.
fn start_error() -> RemotePlayerError {
    RemotePlayerError::from(io::Error::new(
        io::ErrorKind::NotFound,
        "no such file or directory",
    ))
}

/// The error a failed single-instance probe reports.
fn probe_error() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "permission denied")
}

/// The injected Owner steps (design D13): every step returns the outcome its
/// test queued, so no Owner, socket, or process runs.
struct MockSteps {
    find_results: RefCell<VecDeque<io::Result<OwnerState>>>,
    start_results: RefCell<VecDeque<Result<(), RemotePlayerError>>>,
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
        self.start_results
            .borrow_mut()
            .pop_front()
            .expect("a start outcome is queued")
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
    /// A mock whose steps answer the queued outcomes in order. A step a case
    /// never reaches stays empty.
    fn new(
        find_results: Vec<io::Result<OwnerState>>,
        start_results: Vec<Result<(), RemotePlayerError>>,
        attach_results: Vec<Result<App, RemotePlayerError>>,
        wait_ticks: Vec<OwnerWait>,
    ) -> Self {
        Self {
            find_results: RefCell::new(VecDeque::from(find_results)),
            start_results: RefCell::new(VecDeque::from(start_results)),
            attach_results: RefCell::new(VecDeque::from(attach_results)),
            wait_ticks: RefCell::new(VecDeque::from(wait_ticks)),
            starts: Cell::new(0),
            refusal: MOCK_REFUSAL.to_owned(),
        }
    }

    fn starts(&self) -> usize {
        self.starts.get()
    }
}

/// The mock a table case injects (design D3, D9).
fn mock_for(outcome: InjectedOutcome) -> MockSteps {
    match outcome {
        InjectedOutcome::RefusingOwner => {
            MockSteps::new(vec![Ok(OwnerState::Refuse)], vec![], vec![], vec![])
        }
        InjectedOutcome::ExclusiveOwner => MockSteps::new(
            vec![Ok(OwnerState::Attach)],
            vec![],
            vec![Err(exclusive_error())],
            vec![],
        ),
        InjectedOutcome::OtherAttachError => MockSteps::new(
            vec![Ok(OwnerState::Attach)],
            vec![],
            vec![Err(other_error())],
            vec![],
        ),
        InjectedOutcome::ShuttingDownThenExited => MockSteps::new(
            vec![Ok(OwnerState::Attach)],
            vec![Ok(())],
            vec![Err(shutting_down_error()), Ok(stub_app_with_queue(0))],
            vec![OwnerWait::Exited],
        ),
        InjectedOutcome::WaitPastItsDeadline => MockSteps::new(
            vec![Ok(OwnerState::Attach)],
            vec![],
            vec![Err(shutting_down_error())],
            vec![OwnerWait::TimedOut],
        ),
        InjectedOutcome::StartFailure => MockSteps::new(
            vec![Ok(OwnerState::Start)],
            vec![Err(start_error())],
            vec![],
            vec![],
        ),
        InjectedOutcome::ProbeFailure => {
            MockSteps::new(vec![Err(probe_error())], vec![], vec![], vec![])
        }
    }
}

/// The campaign over the injected steps, with the wait's poll interval zeroed
/// so no test sleeps.
fn campaign(steps: &dyn OwnerSteps) -> AttachCampaign<'_> {
    let mut campaign = AttachCampaign::new(steps);
    campaign.set_poll_interval_for_test(Duration::ZERO);
    campaign
}

/// What the campaign returned, with the text of a failure.
fn outcome_of(result: Result<App, AttachFailure>) -> Outcome {
    match result {
        Ok(_app) => Outcome::Attached,
        Err(failure) => Outcome::Failed(failure.to_string()),
    }
}

/// Each attach outcome and what the campaign returns for it (design D3): `Ok`
/// with the `App`, or the report text the launch prints, byte for byte.
#[rstest::rstest]
#[case::refusing_owner(
    InjectedOutcome::RefusingOwner,
    Outcome::Failed(MOCK_REFUSAL.to_owned())
)]
#[case::exclusive_owner(
    InjectedOutcome::ExclusiveOwner,
    Outcome::Failed(exclusive_owner_refusal_text(&exclusive_error()))
)]
#[case::other_attach_error(
    InjectedOutcome::OtherAttachError,
    Outcome::Failed(format!("failed to attach to Owner process: {}", other_error()))
)]
#[case::shutting_down_then_exited(InjectedOutcome::ShuttingDownThenExited, Outcome::Attached)]
#[case::wait_past_its_deadline(
    InjectedOutcome::WaitPastItsDeadline,
    Outcome::Failed(STILL_SHUTTING_DOWN.to_owned())
)]
#[case::start_failure(
    InjectedOutcome::StartFailure,
    Outcome::Failed(format!("failed to start Owner process: {}", start_error()))
)]
#[case::probe_failure(
    InjectedOutcome::ProbeFailure,
    Outcome::Failed(format!("single-instance check failed: {}", probe_error()))
)]
fn each_attach_outcome_returns_ok_or_its_report(
    #[case] outcome: InjectedOutcome,
    #[case] expected: Outcome,
) {
    let steps = mock_for(outcome);
    assert_eq!(outcome_of(campaign(&steps).run()), expected);
}

/// The wind-down's attach cycle: a shutting-down Owner still accepts
/// connections, so the campaign attaches to it, the handshake refuses with
/// the shutting-down error again, and the campaign re-enters the wait until
/// the Owner exits — then it starts a new Owner and attaches (design D9).
#[test]
fn a_wind_down_attaches_repeatedly_until_the_owner_exits() {
    let steps = MockSteps::new(
        vec![Ok(OwnerState::Attach)],
        vec![Ok(())],
        vec![
            Err(shutting_down_error()),
            Err(shutting_down_error()),
            Ok(stub_app_with_queue(0)),
        ],
        vec![OwnerWait::Attachable, OwnerWait::Exited],
    );
    let outcome = campaign(&steps).run();
    assert!(outcome.is_ok(), "the wind-down attached: {outcome:?}");
    // One new Owner: started only after the old one exited.
    assert_eq!(steps.starts(), 1);
}

/// A healthy Owner that another Client starts between the wait's polls is
/// attached to, not replaced (design D9, the TUI's run attaches to the
/// probe's state verbatim): the wait's probe reports it, the campaign
/// attaches to the existing Owner, and it starts no second Owner (the
/// regression for the false-timeout race the first attach campaign's
/// `StillRunning` mapping carried).
#[test]
fn a_healthy_owner_started_during_the_wait_is_attached_to() {
    let steps = MockSteps::new(
        vec![Ok(OwnerState::Attach)],
        vec![],
        vec![Err(shutting_down_error()), Ok(stub_app_with_queue(0))],
        vec![OwnerWait::Attachable],
    );
    let outcome = campaign(&steps).run();
    assert!(outcome.is_ok(), "the healthy Owner attached: {outcome:?}");
    assert_eq!(steps.starts(), 0);
}

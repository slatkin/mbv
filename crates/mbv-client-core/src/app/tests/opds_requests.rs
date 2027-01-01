//! The seam that holds OPDS worker jobs so a test answers them in its own order
//! (change `add-opds-ebook-reader`, review fix for PR #1166, finding 5): nothing
//! runs on a thread and nothing waits, so which answer commits is decided by the
//! request serial alone — exactly the rule the production drain applies.

use std::sync::{Arc, Mutex};

use crate::app::App;
use crate::app::LibEvent;
use crate::app::dispatch::opds::worker::{OpdsJob, OpdsReply, OpdsRequest, run_opds_job, settle};
use mbv_opds::OpdsError;

/// The jobs one test's seam holds, oldest first, with the channel each one's
/// completion rides.
pub type HeldOpdsRequests = Arc<Mutex<Vec<(OpdsJob, crate::app::inbox::FamilySender<LibEvent>)>>>;

/// Hold every OPDS job this App issues from now on.
pub fn hold_opds_requests(app: &mut App) -> HeldOpdsRequests {
    let held: HeldOpdsRequests = Arc::new(Mutex::new(Vec::new()));
    let queue = Arc::clone(&held);
    app.opds_runtime.worker = Box::new(move |job, tx| {
        queue
            .lock()
            .expect("the held requests are reachable")
            .push((job, tx));
    });
    held
}

/// How many jobs the seam holds now.
#[must_use]
pub fn held_opds_requests(held: &HeldOpdsRequests) -> usize {
    held.lock().expect("the held requests are reachable").len()
}

/// Answer the held jobs in the order they were issued, each one applied before
/// the next answers, as a server that answers each request in turn.
pub fn answer_opds_requests(app: &mut App, held: &HeldOpdsRequests) {
    answer(app, take(held).into_iter());
}

/// Answer the held jobs newest first: the answer of a request the user has
/// already left arrives after the one that replaced it, which is the ordering
/// the serial fence must survive.
pub fn answer_opds_requests_late(app: &mut App, held: &HeldOpdsRequests) {
    answer(app, take(held).into_iter().rev());
}

/// Take the jobs the seam holds, leaving it empty for the next intent.
fn take(held: &HeldOpdsRequests) -> Vec<(OpdsJob, crate::app::inbox::FamilySender<LibEvent>)> {
    std::mem::take(&mut *held.lock().expect("the held requests are reachable"))
}

/// Answer every job of `jobs`, in the order given, and apply each answer through
/// the Client's drain as it lands.
fn answer(
    app: &mut App,
    jobs: impl Iterator<Item = (OpdsJob, crate::app::inbox::FamilySender<LibEvent>)>,
) {
    for (job, tx) in jobs {
        let _ = tx.send(LibEvent::Opds(Box::new(run_opds_job(&job))));
        while app.drain_lib_event() {}
    }
}

/// Contract (change `add-opds-ebook-reader`, review fix for PR #1166, finding
/// 5): a job that panics answers its own request with an error instead of dying
/// silently, so the mark the request holds retires and the failure reaches the
/// user. The release profile unwinds, so the panic is caught rather than
/// aborting the process.
#[test]
fn a_job_that_panics_still_answers_its_request() {
    let asked = OpdsRequest::Page { url: String::new() };

    let reply = settle(&asked, || panic!("the worker died"));

    assert!(
        matches!(reply, OpdsReply::Page(Err(OpdsError::Worker { .. }))),
        "the request answers with its own error instead of none, got {reply:?}"
    );
}

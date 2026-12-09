//! The scrobble verdict and reporter: what a Subsonic track reports, and when.

use super::{PlaybackEnd, ScrobbleReporter, ScrobbleSink, subsonic_occurrence_completed};
use crate::ActiveItemLifecycle;
use mbv_queue::{QueueItem, SubsonicQueueItem};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

/// One Subsonic track of 100 seconds: the length its completion verdict
/// measures against.
fn track() -> SubsonicQueueItem {
    SubsonicQueueItem {
        library_id: "library".into(),
        group_id: "group".into(),
        album_id: "album".into(),
        track_id: "track".into(),
        title: "Track".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_secs: 100,
        cover_id: None,
        suffix: Some("flac".into()),
    }
}

fn subsonic() -> QueueItem {
    QueueItem::Subsonic(Box::new(track()))
}

/// A whole owner context, pointing at a closed local port: the test that only
/// inspects the lifecycle's shape never waits on it.
fn subsonic_context() -> crate::SubsonicPlayerContext {
    crate::SubsonicPlayerContext::new(
        mbv_core::service_runtime::SetupGeneration::new(3),
        mbv_config::SubsonicSetup::new("http://127.0.0.1:1", "alice"),
        mbv_subsonic::SubsonicAuth::Password("secret".into()),
        None,
    )
    .expect("a complete setup builds a Subsonic context")
}

/// A recording scrobble sink: every report reaches the test in order, and
/// `fail` makes each one answer an error.
struct FakeSink {
    reports: Mutex<mpsc::Sender<(String, bool)>>,
    fail: bool,
}

impl ScrobbleSink for FakeSink {
    fn scrobble(
        &self,
        track_id: &str,
        submission: bool,
    ) -> Result<(), mbv_subsonic::SubsonicError> {
        let reports = self
            .reports
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reports
            .send((track_id.to_owned(), submission))
            .expect("the test receives every report");
        if self.fail {
            return Err(mbv_subsonic::SubsonicError::Unreachable);
        }
        Ok(())
    }
}

fn reporter(fail: bool) -> (ScrobbleReporter, mpsc::Receiver<(String, bool)>) {
    let (reports, received) = mpsc::channel();
    let sink = Arc::new(FakeSink {
        reports: Mutex::new(reports),
        fail,
    });
    let reporter =
        ScrobbleReporter::with_sink(sink, &track(), None).expect("the scrobble worker starts");
    (reporter, received)
}

/// A sink that answers every report with a rejected credential.
struct RejectedSink;

impl ScrobbleSink for RejectedSink {
    fn scrobble(
        &self,
        _track_id: &str,
        _submission: bool,
    ) -> Result<(), mbv_subsonic::SubsonicError> {
        Err(mbv_subsonic::SubsonicError::CredentialRejected)
    }
}

/// Contract: a rejected credential reaches the rejection hook, which the
/// packaged owner uses to report it (design D5a of `mbvd-queue-credentials`).
#[test]
fn a_rejected_scrobble_reaches_the_rejection_hook() {
    let (hook_tx, hook_rx) = mpsc::channel::<()>();
    let hook: crate::ScrobbleRejectionHook = Arc::new(move || {
        let _ = hook_tx.send(());
    });
    let mut reporter = ScrobbleReporter::with_sink(Arc::new(RejectedSink), &track(), Some(hook))
        .expect("the scrobble worker starts");

    reporter.start();

    hook_rx.recv().expect("the rejection reaches the hook");
}

fn played(position_seconds: i64) -> i64 {
    position_seconds * mbv_emby_model::TICKS_PER_SECOND
}

/// Contract: a Subsonic occurrence completes at the end of its file or at 95%
/// of its length, and nowhere else (design D11).
#[rstest::rstest]
#[case::natural_end(PlaybackEnd::EndOfFile, 12.0, 100.0, true)]
#[case::end_of_unknown_length(PlaybackEnd::EndOfFile, 0.0, 0.0, true)]
#[case::stopped_at_95_percent(PlaybackEnd::Interrupted, 95.0, 100.0, true)]
#[case::stopped_below_95_percent(PlaybackEnd::Interrupted, 94.9, 100.0, false)]
#[case::skipped_early(PlaybackEnd::Interrupted, 3.0, 100.0, false)]
#[case::no_reported_length(PlaybackEnd::Interrupted, 0.0, 0.0, false)]
fn subsonic_completion_needs_its_end_of_file_or_95_percent(
    #[case] end: PlaybackEnd,
    #[case] last_position_seconds: f64,
    #[case] duration_seconds: f64,
    #[case] completed: bool,
) {
    assert_eq!(
        subsonic_occurrence_completed(end, last_position_seconds, duration_seconds),
        completed
    );
}

/// Contract: a track reports its start, then one submission when mpv reached
/// the end of its file (design D11).
#[test]
fn a_track_reports_its_start_and_its_natural_end() {
    let (mut reporter, reports) = reporter(false);
    reporter.start();
    reporter.close(played(10), PlaybackEnd::EndOfFile);

    assert_eq!(reports.recv().unwrap(), ("track".to_owned(), false));
    assert_eq!(reports.recv().unwrap(), ("track".to_owned(), true));
}

/// Contract: the advance and the shutdown of one occurrence close through one
/// verdict, so the same facts submit from either path (design D11).
#[test]
fn the_advance_and_the_shutdown_close_a_played_track_the_same_way() {
    let (advanced, advanced_reports) = reporter(false);
    let (shut_down, shutdown_reports) = reporter(false);
    let mut advanced = ActiveItemLifecycle::Subsonic(Box::new(advanced));
    let mut shut_down = ActiveItemLifecycle::Subsonic(Box::new(shut_down));

    advanced.close(played(95), PlaybackEnd::Interrupted);
    shut_down.close(played(95), PlaybackEnd::Interrupted);

    assert_eq!(advanced_reports.recv().unwrap(), ("track".to_owned(), true));
    assert_eq!(shutdown_reports.recv().unwrap(), ("track".to_owned(), true));
}

/// Contract: a track skipped before it completes sends no submission (design
/// D11).
#[test]
fn an_early_skip_sends_no_submission() {
    let (mut reporter, reports) = reporter(false);
    reporter.start();
    reporter.close(played(30), PlaybackEnd::Interrupted);

    assert_eq!(reports.recv().unwrap(), ("track".to_owned(), false));
    assert!(
        reports.try_recv().is_err(),
        "a skip before completion submits nothing"
    );
}

/// Contract: a failed report is logged and changes nothing about playback: the
/// close still ends the lifecycle and stays idempotent (design D11).
#[test]
fn a_failed_report_leaves_playback_alone() {
    let (failing, reports) = reporter(true);
    let mut active = ActiveItemLifecycle::Subsonic(Box::new(failing));
    let now = Instant::now();
    active.observe(now, true);
    active.sync(played(5), now, true);
    active.close(played(95), PlaybackEnd::EndOfFile);

    assert!(matches!(active, ActiveItemLifecycle::None));
    active.close(0, PlaybackEnd::Interrupted);
    assert!(matches!(active, ActiveItemLifecycle::None));
    assert_eq!(
        reports.recv().unwrap(),
        ("track".to_owned(), true),
        "the failure came from a report that was attempted"
    );
}

/// Contract: a track reports only through an owner context, and its lifecycle
/// starts the now-playing report when it is built (design D11).
#[test]
fn a_track_gets_its_lifecycle_only_with_an_owner_context() {
    assert!(matches!(
        ActiveItemLifecycle::for_item(&subsonic(), None, None),
        ActiveItemLifecycle::None
    ));
    let context = subsonic_context();
    assert!(matches!(
        ActiveItemLifecycle::for_item(&subsonic(), None, Some(&context)),
        ActiveItemLifecycle::Subsonic(_)
    ));
}

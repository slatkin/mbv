//! The deadline contracts of `App::next_deadline` and `App::run_due_deadlines`:
//! an armed timer is reported until a pass handles it, and an idle App arms
//! none. Every instant is injected, so no test sleeps.

use super::*;
use crate::app::tests::make_app_stub;
use mbv_opds::KosyncProgress;
use mbv_ui_model::toast::ToastSeverity;

/// A stub App whose start-up navigation opening is already handed out, so that
/// opening is not a pending timer. Returns the App and the pass instant.
fn settled_app() -> (App, Instant) {
    let mut app = make_app_stub();
    let now = Instant::now();
    app.run_due_deadlines(now);
    (app, now)
}

fn upload_body() -> KosyncProgress {
    KosyncProgress {
        document: "document".into(),
        progress: "mbv:page:1".into(),
        percentage: 0.5,
        device: "mbv".into(),
        device_id: "device".into(),
        timestamp: 0,
    }
}

#[test]
fn next_deadline_is_the_earliest_armed_timer() {
    let (mut app, now) = settled_app();
    app.toasts.push("saved".into(), ToastSeverity::Neutral, now);
    let save_at = now + Duration::from_millis(500);
    app.settings_save_at = Some(save_at);

    assert_eq!(app.next_deadline(), Some(save_at));
}

#[test]
fn next_deadline_is_none_when_idle() {
    let (app, _now) = settled_app();

    assert_eq!(app.next_deadline(), None);
}

#[test]
fn an_opds_upload_arms_no_deadline_without_a_committed_client() {
    let (mut app, now) = settled_app();
    app.opds_library.uploads.enqueue(upload_body(), now);

    assert_eq!(app.next_deadline(), None);
}

#[test]
fn a_pass_past_every_timer_leaves_none_due() {
    let (mut app, now) = settled_app();
    app.stamp_navigation();
    app.toasts.push("saved".into(), ToastSeverity::Neutral, now);
    let later = now + Duration::from_secs(3600);

    let report = app.run_due_deadlines(later);

    assert!(report.toast_expired);
    assert!(app.next_deadline().is_none_or(|at| at > later));
}

#[test]
fn a_navigation_stamp_reports_the_next_opening() {
    let (mut app, now) = settled_app();
    app.stamp_navigation();

    let report = app.run_due_deadlines(now + Duration::from_secs(1));

    assert!(report.navigation_idle_opened);
}

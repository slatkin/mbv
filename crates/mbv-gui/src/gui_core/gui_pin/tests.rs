//! The re-report decision (`gui-pin-window` D12): a pinned fact is re-sent on a
//! new local Owner connection, and no other state re-sends it.

use rstest::rstest;

use super::pinned_report_due;

/// A pinned fact re-reports only after the window reported its pin and a local
/// connection opened since the last report, because the Owner keeps the fact
/// with one connection. The saved seed before the window's fact reports nothing.
#[rstest]
#[case::pinned_on_the_reported_connection(true, true, 3, 3, false)]
#[case::pinned_after_a_new_local_connection(true, true, 3, 4, true)]
#[case::unpinned_after_a_new_local_connection(false, true, 3, 4, false)]
#[case::seeded_pin_before_the_window_fact(true, false, 0, 1, false)]
fn a_pinned_fact_re_reports_only_on_a_new_local_connection(
    #[case] pinned: bool,
    #[case] window_reported: bool,
    #[case] reported: u64,
    #[case] connections: u64,
    #[case] due: bool,
) {
    assert_eq!(
        pinned_report_due(pinned, window_reported, reported, connections),
        due
    );
}

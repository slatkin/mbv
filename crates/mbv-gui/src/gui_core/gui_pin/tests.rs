//! The re-report decision (`gui-pin-window` D12): a pinned fact is re-sent on a
//! new local Owner connection, and no other state re-sends it.

use rstest::rstest;

use super::pinned_report_due;

/// A pinned fact re-reports only when a local connection opened since the last
/// report, because the Owner keeps the fact with one connection.
#[rstest]
#[case::pinned_on_the_reported_connection(true, 3, 3, false)]
#[case::pinned_after_a_new_local_connection(true, 3, 4, true)]
#[case::unpinned_after_a_new_local_connection(false, 3, 4, false)]
fn a_pinned_fact_re_reports_only_on_a_new_local_connection(
    #[case] pinned: bool,
    #[case] reported: u64,
    #[case] connections: u64,
    #[case] due: bool,
) {
    assert_eq!(pinned_report_due(pinned, reported, connections), due);
}

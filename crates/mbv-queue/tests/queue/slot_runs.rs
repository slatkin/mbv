//! The slot-run rule (design D14 of `gui-native-drag-and-drop`): one edit lands
//! several slots before an anchor or at the tail, and its inverse restores the
//! order in one edit.

use super::*;

/// The slot identity a label names, so a case reads as the spec's `A`, `B`, ...
fn slot(label: &str) -> QueueSlotId {
    let raw = match label {
        "A" => 0,
        "B" => 1,
        "C" => 2,
        "D" => 3,
        "E" => 4,
        // Never in the test queues: a slot the move names but the queue lost.
        "Z" => 25,
        other => panic!("no test label {other}"),
    };
    QueueSlotId::from_raw(raw)
}

fn slots(labels: &[&str]) -> Vec<QueueSlotId> {
    labels.iter().copied().map(slot).collect()
}

fn run(labels: &[&str], before: Option<&str>) -> SlotRun {
    SlotRun {
        slots: slots(labels),
        before: before.map(slot),
    }
}

/// The contract: `apply_slot_runs` lands each run's slots, in run order,
/// directly before its anchor or at the tail, keeps every other slot's relative
/// order, and rejects a move it cannot apply whole.
#[rstest::rstest]
#[case::one_run_before_an_anchor(
    vec!["A", "B", "C", "D", "E"],
    vec![(vec!["B", "E"], Some("A"))],
    Ok(vec!["B", "E", "A", "C", "D"])
)]
#[case::a_tail_run(
    vec!["A", "B", "C", "D"],
    vec![(vec!["A", "B"], None)],
    Ok(vec!["C", "D", "A", "B"])
)]
#[case::several_runs(
    vec!["B", "E", "A", "C", "D"],
    vec![(vec!["B"], Some("C")), (vec!["E"], None)],
    Ok(vec!["A", "B", "C", "D", "E"])
)]
#[case::a_missing_slot(
    vec!["A", "B", "C"],
    vec![(vec!["Z"], Some("A"))],
    Err(SlotRunError::Missing(slot("Z")))
)]
#[case::a_missing_anchor(
    vec!["A", "B", "C"],
    vec![(vec!["B"], Some("Z"))],
    Err(SlotRunError::Missing(slot("Z")))
)]
#[case::a_duplicate_slot(
    vec!["A", "B", "C", "D"],
    vec![(vec!["B"], Some("A")), (vec!["B"], Some("C"))],
    Err(SlotRunError::Duplicate(slot("B")))
)]
#[case::a_moved_anchor(
    vec!["A", "B", "C"],
    vec![(vec!["B", "C"], Some("B"))],
    Err(SlotRunError::AnchorMoved(slot("B")))
)]
fn apply_slot_runs_lands_the_runs_or_rejects_the_whole_move(
    #[case] order: Vec<&str>,
    #[case] runs: Vec<(Vec<&str>, Option<&str>)>,
    #[case] expected: Result<Vec<&str>, SlotRunError>,
) {
    let order = slots(&order);
    let runs: Vec<SlotRun> = runs
        .iter()
        .map(|(labels, before)| run(labels, *before))
        .collect();

    let actual = apply_slot_runs(&order, &runs);
    assert_eq!(actual, expected.map(|labels| slots(&labels)));
}

/// The contract: the inverse of a slot-run move is one move of maximal runs,
/// each anchored on the slot that followed it, and applying it restores the
/// order (`unified-playback-queue` "Undo a group move").
#[test]
fn inverse_slot_runs_restores_the_order_after_a_group_move() {
    let before = slots(&["A", "B", "C", "D", "E"]);
    let moved = slots(&["B", "E"]);

    let after = apply_slot_runs(&before, &[run(&["B", "E"], Some("A"))]).unwrap();
    assert_eq!(after, slots(&["B", "E", "A", "C", "D"]));

    let undo = inverse_slot_runs(&before, &moved);
    assert_eq!(undo, vec![run(&["B"], Some("C")), run(&["E"], None)]);
    assert_eq!(apply_slot_runs(&after, &undo).unwrap(), before);
}

//! Tests of the destination pick (design D5 of `one-owner-for-marks-picks`):
//! one test owns the rule every destination reads its pick through — the
//! stored value resolves while the painted list carries it, and resolves again
//! when the row returns, because no prune clears the store.

use super::Pick;

/// A stored pick resolves only while `listed` accepts it, and resolves again
/// once the row is listed again (design D5: a pick hidden by a filter returns
/// with its row).
#[test]
fn a_stored_pick_resolves_only_while_the_list_carries_it() {
    let mut pick = Pick::default();
    pick.set("row-2".to_owned());

    assert_eq!(
        pick.resolve(|picked| picked == "row-1").map(String::as_str),
        None,
        "a pick the list does not carry resolves to none"
    );
    assert_eq!(
        pick.resolve(|picked| picked == "row-2").map(String::as_str),
        Some("row-2"),
        "the row is back, so the pick resolves again"
    );
    assert_eq!(
        pick.saved().map(String::as_str),
        Some("row-2"),
        "a prune hides the pick without clearing the store"
    );
}

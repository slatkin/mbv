use super::*;

/// Contract: a listener serves at most `max` connections at once, and a closed
/// connection frees its slot for the next peer.
#[test]
fn refuses_past_max_and_frees_slot_on_drop() {
    let limit = ConnectionLimit::new(2);
    let first = limit.try_acquire();
    let _second = limit.try_acquire();

    assert!(limit.try_acquire().is_none());
    drop(first);
    assert!(limit.try_acquire().is_some());
}

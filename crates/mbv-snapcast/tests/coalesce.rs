//! The slider coalescing machine: one request in flight and one pending
//! value per key, so a drag never queues a backlog and its last value lands.

use mbv_snapcast::Coalesced;

#[test]
fn drag_faster_than_the_answers_sends_only_the_last_value() {
    let mut coalesced = Coalesced::new();
    assert_eq!(coalesced.submit("c1", 10), Some(10));
    assert_eq!(coalesced.submit("c1", 20), None);
    assert_eq!(coalesced.submit("c1", 30), None);
    assert_eq!(coalesced.responded(&"c1"), Some(30));
    assert_eq!(coalesced.responded(&"c1"), None);
}

#[test]
fn drag_ending_on_the_inflight_value_sends_nothing_further() {
    let mut coalesced = Coalesced::new();
    assert_eq!(coalesced.submit("c1", 10), Some(10));
    assert_eq!(coalesced.submit("c1", 20), None);
    assert_eq!(coalesced.submit("c1", 10), None);
    assert_eq!(coalesced.responded(&"c1"), None);
}

#[test]
fn each_key_coalesces_on_its_own() {
    let mut coalesced = Coalesced::new();
    assert_eq!(coalesced.submit("c1", 10), Some(10));
    assert_eq!(coalesced.submit("c2", 50), Some(50));
    assert_eq!(coalesced.submit("c1", 20), None);
    assert_eq!(coalesced.responded(&"c2"), None);
    assert_eq!(coalesced.responded(&"c1"), Some(20));
}

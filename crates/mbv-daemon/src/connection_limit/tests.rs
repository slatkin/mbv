use super::*;

/// One peer address of the test's LAN.
fn peer(octet: u8) -> IpAddr {
    IpAddr::from([192, 168, 0, octet])
}

/// Contract: a listener serves at most `max` connections at once, and a closed
/// connection frees its slot for the next peer.
#[test]
fn refuses_past_max_and_frees_slot_on_drop() {
    let limit = ConnectionLimit::new(2, 2);
    let first = limit.try_acquire(peer(1));
    let _second = limit.try_acquire(peer(2));

    assert!(limit.try_acquire(peer(3)).is_none());
    drop(first);
    assert!(limit.try_acquire(peer(3)).is_some());
}

/// Contract: spec `ctrl-protocol` "TCP listener is at its connection limit" —
/// one peer address holds at most [`MAX_TCP_CTRL_CONNECTIONS_PER_PEER`] slots,
/// so no single LAN address takes the whole cap from the rest of the LAN
/// (commit 9aa66707d).
#[test]
fn one_peer_address_cannot_take_the_whole_cap() {
    let limit = ConnectionLimit::new(MAX_TCP_CTRL_CONNECTIONS, MAX_TCP_CTRL_CONNECTIONS_PER_PEER);
    let _held: Vec<_> = (0..MAX_TCP_CTRL_CONNECTIONS_PER_PEER)
        .map(|_| {
            limit
                .try_acquire(peer(1))
                .expect("a slot below the peer cap")
        })
        .collect();

    assert!(limit.try_acquire(peer(1)).is_none());
    assert!(limit.try_acquire(peer(2)).is_some());
}

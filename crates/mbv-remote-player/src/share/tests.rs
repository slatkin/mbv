//! The address a Filesystem share names (change `add-filesystem-service`,
//! task 9.1, design D10).

use std::net::{IpAddr, Ipv4Addr};

use crate::connect_stub_daemon_pair;

/// Contract (design D10 of `add-filesystem-service`, spec
/// `filesystem-playback` *A Client shares Filesystem tracks before it sends
/// them elsewhere*): a control link names the address this machine reaches its
/// owner from, so a Unix link answers the loopback address — that owner is on
/// this machine but may run as another user.
#[test]
fn local_ip_names_the_address_of_the_control_link() {
    let (remote, _events, daemon) = connect_stub_daemon_pair().expect("an in-memory link pair");

    assert_eq!(remote.local_ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));

    remote.disconnect();
    daemon
        .join()
        .expect("the stand-in owner ends with the link");
}

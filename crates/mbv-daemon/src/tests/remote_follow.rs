//! What the Owner follows, and who may change it (owner-publishes-remote-mpris
//! design D5): `FollowRemoteOwner` reaches the Local entry's follow hook from a
//! local connection only, so a network peer cannot make the Owner open
//! connections.

use super::r#loop::test_loop_with_queue;
use super::*;

const ENDPOINT: &str = "tcp://10.42.0.9:7877";

/// The endpoints the Owner told its follow hook about.
type Followed = Arc<Mutex<Vec<Option<String>>>>;

/// Installs a recording follow hook on `event_loop` in place of the Local
/// entry's real one, and returns the record.
fn record_follow_hook(event_loop: &mut DaemonLoop) -> Followed {
    let followed: Followed = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&followed);
    event_loop.follow_remote = Some(Box::new(move |endpoint| {
        recorded.lock().unwrap().push(endpoint);
    }));
    followed
}

/// Connects one ctrl peer over `transport`.
fn connect_over(event_loop: &DaemonLoop, transport: CtrlTransport) -> crate::CtrlClientId {
    let (tx, _rx) = mpsc::channel();
    event_loop.ctrl_clients.lock().unwrap().connect_with_role(
        tx,
        transport,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities::default(),
        crate::ctrl::CtrlConnectionRole::Client,
    )
}

/// Contract: owner-publishes-remote-mpris design D5 — only a local connection
/// changes what the Owner follows; the same command over TCP is ignored and
/// opens no connection.
#[rstest]
#[case::local(CtrlTransport::Local, &[Some(ENDPOINT.to_string())])]
#[case::tcp(CtrlTransport::Tcp, &[])]
fn only_a_local_connection_changes_what_the_owner_follows(
    #[case] transport: CtrlTransport,
    #[case] expected: &[Option<String>],
) {
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let followed = record_follow_hook(&mut t.event_loop);
    let client = connect_over(&t.event_loop, transport);

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::FollowRemoteOwner {
            endpoint: Some(ENDPOINT.to_string()),
        },
        client,
        mpsc::channel().0,
    ));

    assert_eq!(followed.lock().unwrap().as_slice(), expected);
}

//! Socket-pair contracts of the IPC session (design D9). The peer is the other
//! end of a `UnixStream::pair()`, so no mpv process runs.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use serde_json::json;

use super::{HostKind, IpcSession};
use crate::mpv_error::MpvError;
use crate::mpv_event::{MpvEvent, MpvFailure, PropertyValue};
use crate::mpv_session::Mpv;
use crate::mpv_session::spawn::RunHost;

fn session_with_peer() -> (IpcSession, UnixStream) {
    hosted_session_with_peer(HostKind::Child)
}

fn hosted_session_with_peer(host: HostKind) -> (IpcSession, UnixStream) {
    let (ours, peer) = UnixStream::pair().expect("socket pair");
    let session = IpcSession::with_host(ours, host).expect("session over a socket pair");
    (session, peer)
}

fn send(peer: &mut UnixStream, lines: &str) {
    peer.write_all(lines.as_bytes()).expect("peer write");
}

#[test]
fn event_before_reply_is_queued_in_order() {
    let (mut session, mut peer) = session_with_peer();
    send(
        &mut peer,
        "{\"event\":\"playback-restart\"}\n\
         {\"event\":\"property-change\",\"id\":1,\"name\":\"pause\",\"data\":false}\n\
         {\"request_id\":1,\"error\":\"success\",\"data\":42}\n",
    );

    let data = session.request(&["get_property", "time-pos"], Duration::ZERO);

    assert_eq!(data.expect("reply data"), json!(42));
    assert!(matches!(
        session.next_event(),
        Some(MpvEvent::PlaybackRestart)
    ));
    assert!(matches!(
        session.next_event(),
        Some(MpvEvent::PropertyChange { ref name, value: PropertyValue::Flag(false) })
            if name == "pause"
    ));
    assert!(session.next_event().is_none());
}

#[test]
fn reply_that_never_comes_is_a_timeout() {
    let (mut session, _peer) = session_with_peer();

    let result = session.request(&["get_property", "time-pos"], Duration::ZERO);

    assert!(matches!(result, Err(MpvError::Timeout)));
}

// Design D3: a request that does not come within its timeout is a fault. The
// wrapper records the hang and the next `next_event` reports the child as a
// process exit, so the run ends through the process-exit teardown (S8) rather
// than polling a silent socket forever.
#[test]
fn timed_out_request_makes_next_event_a_process_exit() {
    let (ours, _peer) = UnixStream::pair().expect("socket pair");
    let session = IpcSession::from_stream(ours).expect("session over a socket pair");
    let mpv = Mpv::for_test(session);

    assert!(matches!(
        mpv.command("get_property", &["time-pos"]),
        Err(MpvError::Timeout)
    ));
    assert!(matches!(
        mpv.next_event(),
        Some(MpvEvent::Failed(MpvFailure::ProcessExited))
    ));
}

// Design D3 and S8: a `quit` request that times out is the child on its way
// out, so its end is a normal `Shutdown`, not a process-exit crash.
#[test]
fn timed_out_quit_request_is_a_shutdown() {
    let (mut session, _peer) = session_with_peer();

    assert!(matches!(
        session.request(&["quit"], Duration::ZERO),
        Err(MpvError::Timeout)
    ));
    assert!(matches!(session.next_event(), Some(MpvEvent::Shutdown)));
}

// S8: mpv closes the socket after a quit and sends no shutdown event, so a
// close after a requested quit is a shutdown, reported once. The peer closes
// with the quit line unread, so the kernel resets the socket, and the session
// reads that reset as the close.
#[test]
fn s8_close_after_quit_is_shutdown_once() {
    let (mut session, mut peer) = session_with_peer();
    send(&mut peer, "{\"request_id\":1,\"error\":\"success\"}\n");
    session
        .request(&["quit"], Duration::ZERO)
        .expect("quit reply");
    drop(peer);

    assert!(matches!(session.next_event(), Some(MpvEvent::Shutdown)));
    assert!(session.next_event().is_none());
}

// S8: the socket closes with no quit requested, so the child process exited
// on its own and the run fails.
#[test]
fn s8_close_without_quit_is_process_exited() {
    let (mut session, peer) = session_with_peer();
    drop(peer);

    assert!(matches!(
        session.next_event(),
        Some(MpvEvent::Failed(MpvFailure::ProcessExited))
    ));
}

// Design D4: the window host owns no process, so its socket closing with no
// quit requested is the run's normal stop, reported once, not a process exit.
#[test]
fn window_host_close_without_quit_is_shutdown_once() {
    let (mut session, peer) = hosted_session_with_peer(HostKind::Window);
    drop(peer);

    assert!(matches!(session.next_event(), Some(MpvEvent::Shutdown)));
    assert!(session.next_event().is_none());
}

// Design D2: a host that outlives the run ends with it, so the run tells the
// window's core to quit. A child host needs no line here: its process dies
// with the session (design D5).
#[test]
fn the_run_end_tells_a_window_host_to_quit() {
    let (ours, mut peer) = UnixStream::pair().expect("socket pair");
    let mpv = Mpv::from_host((RunHost::Window, ours)).expect("window host");

    mpv.end_host();
    // Closing our end bounds the peer's read: the line the run wrote, then
    // end-of-file.
    drop(mpv);

    let mut written = String::new();
    peer.read_to_string(&mut written).expect("peer read");

    assert!(
        written.contains("\"command\":[\"quit\"]"),
        "the run tells its window host to quit: {written}"
    );
}

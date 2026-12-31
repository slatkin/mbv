//! The projection a Subsonic queue plays through. A track carries no direct
//! mpv URL: its stream request is built from the owner's setup when its slot
//! becomes active, so a run holding one plays through the active-file
//! projection instead of being rejected at submission (U7 review P1).

use super::*;
use std::io::Write;
use std::sync::Mutex;

/// An mpv session over a socket pair whose peer has already answered the
/// run's first `count` requests with success (design D9): the run's commands
/// land normally, with no live mpv child and no wait. The returned stream is
/// the peer end; the caller keeps it alive for as long as the run commands.
fn mpv_answering_success(count: u64) -> (Mpv, std::os::unix::net::UnixStream) {
    use std::fmt::Write as _;

    let (ours, mut peer) = std::os::unix::net::UnixStream::pair().expect("socket pair");
    let replies = (1..=count).fold(String::new(), |mut replies, id| {
        let _ = writeln!(
            replies,
            "{{\"request_id\":{id},\"error\":\"success\",\"data\":null}}"
        );
        replies
    });
    peer.write_all(replies.as_bytes()).expect("peer write");
    let mpv =
        Mpv::for_test(crate::mpv_session::ipc::IpcSession::from_stream(ours).expect("session"));
    (mpv, peer)
}

fn subsonic_context() -> SubsonicPlayerContext {
    SubsonicPlayerContext::new(
        mbv_core::service_runtime::SetupGeneration::new(9),
        mbv_config::SubsonicSetup::new("https://music.example", "user"),
        mbv_subsonic::SubsonicAuth::Password("subsonic-secret".into()),
        None,
    )
    .expect("a complete Subsonic setup")
}

/// A Subsonic queue submitted into a live Emby playlist run is accepted: the
/// run installs the active-file projection and prepares the start track's
/// stream there, instead of rejecting the submission for having no direct
/// mpv URL (U7 review P1).
#[test]
fn a_subsonic_submission_into_a_live_playlist_run_installs_the_active_file_projection() {
    let (mut session, status, events, http) = make_queue_session_for_pos_tests_with_mock(0);
    session.contexts = ServiceContexts::new(
        Arc::new(Mutex::new(None)),
        Arc::new(Mutex::new(Some(subsonic_context()))),
        Arc::new(Mutex::new(Vec::new())),
    );
    // The outgoing Emby item's stop report, then the progress worker's own.
    for _ in 0..4 {
        http.respond(200, "");
    }
    let (mpv, _peer) = mpv_answering_success(8);
    let mut progress = noop_progress();

    session.handle_command(
        PlayerCommand::SubmitQueue {
            items: owner_paired(vec![subsonic_item("track-1"), subsonic_item("track-2")]),
            start_idx: 0,
            start_position_secs: None,
        },
        &mpv,
        &mut progress,
    );

    assert!(
        session.run_lifecycle.is_active_file(),
        "a Subsonic queue plays through the active-file projection"
    );
    assert_eq!(
        session.queue_len(),
        2,
        "the submitted queue replaced the run's"
    );
    assert!(
        session
            .queue
            .slots()
            .iter()
            .all(|slot| slot.item.is_subsonic()),
        "the run's queue holds the submitted tracks"
    );
    let url = session
        .prepared_source
        .as_ref()
        .expect("the start slot prepared a source")
        .url
        .clone();
    assert!(
        url.contains("/rest/stream.view") && url.contains("track-1"),
        "the start slot streams its own track: {url}"
    );
    assert!(
        !events
            .try_iter()
            .any(|event| matches!(event, PlayerEvent::CommandRejected(_))),
        "the submission must not be rejected"
    );
    assert!(status.lock().unwrap().active);
}

/// Regression (2026-12-31 report: playing to a remote mbvd server after a
/// paused session produced no audio until stop+play): replacing the queue
/// through the active-file projection into a reused live run must unpause mpv,
/// matching the playlist replacement and active-file jump paths.
#[test]
fn active_file_queue_replacement_unpauses_reused_run() {
    use std::io::Read;

    let (mut session, _status, _events, http) = make_queue_session_for_pos_tests_with_mock(0);
    session.contexts = ServiceContexts::new(
        Arc::new(Mutex::new(None)),
        Arc::new(Mutex::new(Some(subsonic_context()))),
        Arc::new(Mutex::new(Vec::new())),
    );
    for _ in 0..4 {
        http.respond(200, "");
    }
    let (mpv, mut peer) = mpv_answering_success(8);
    let mut progress = noop_progress();

    session.handle_command(
        PlayerCommand::SubmitQueue {
            items: owner_paired(vec![subsonic_item("track-1")]),
            start_idx: 0,
            start_position_secs: None,
        },
        &mpv,
        &mut progress,
    );
    drop(mpv);

    let mut sent = String::new();
    peer.read_to_string(&mut sent).expect("read peer IPC");
    assert!(
        sent.contains(r#"["set_property","pause",false]"#),
        "active-file queue replacement must unpause mpv; sent IPC:\n{sent}"
    );
}

/// A Subsonic append into a live Emby playlist run is accepted: the run
/// promotes the current item to the active-file projection and appends the
/// tracks there, instead of rejecting the append for having no direct mpv URL
/// (U7 review P1).
#[test]
fn a_subsonic_append_into_a_live_playlist_run_promotes_to_the_active_file_projection() {
    let (mut session, _status, events, http) = make_queue_session_for_pos_tests_with_mock(0);
    for _ in 0..4 {
        http.respond(200, "");
    }
    let before = session.queue_len();
    let (mpv, _peer) = mpv_answering_success(8);
    let mut progress = noop_progress();

    session.handle_command(
        PlayerCommand::QueueAppend {
            items: owner_paired(vec![subsonic_item("track-1"), subsonic_item("track-2")]),
        },
        &mpv,
        &mut progress,
    );

    assert!(
        session.run_lifecycle.is_active_file(),
        "an append of activation-prepared items promotes the run"
    );
    assert_eq!(
        session.queue_len(),
        before + 2,
        "both appended tracks joined the run's queue"
    );
    assert!(
        !events
            .try_iter()
            .any(|event| matches!(event, PlayerEvent::CommandRejected(_))),
        "the append must not be rejected"
    );
}

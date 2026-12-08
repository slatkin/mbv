//! What the packaged owner does when a Service explicitly rejects the
//! credential it presented (change `mbvd-queue-credentials`, design D5a).

use super::super::cast_playback::drained_events;
use super::*;

/// A queue item of `kind`.
fn queue_item_of(kind: mbv_queue::ServiceKind) -> QueueItem {
    match kind {
        mbv_queue::ServiceKind::Emby => emby_qi("movie", "Video", "Movie"),
        mbv_queue::ServiceKind::Audiobookshelf => abs_qi("li_1", "ep_1"),
        mbv_queue::ServiceKind::Subsonic => subsonic_qi("track"),
    }
}

/// A Queue credential of `kind`, for the fixture account.
fn credential_of(kind: mbv_queue::ServiceKind) -> mbv_ctrl::QueueCredential {
    match kind {
        mbv_queue::ServiceKind::Emby => emby_credential("https://emby.test", "u1", "held-token"),
        mbv_queue::ServiceKind::Audiobookshelf => abs_credential("https://abs.test", "held-key"),
        mbv_queue::ServiceKind::Subsonic => {
            subsonic_credential("https://music.test", "alice", "held-token")
        }
    }
}

/// Whether the owner holds a Queue credential for `kind`.
fn holds(t: &TestLoop, kind: mbv_queue::ServiceKind) -> bool {
    t.event_loop.owner.queue_credentials.holds(kind)
}

/// Whether the owner runs the Service runtime of `kind`.
fn runtime_present(t: &TestLoop, kind: mbv_queue::ServiceKind) -> bool {
    match kind {
        mbv_queue::ServiceKind::Emby => t.event_loop.emby_runtime.is_some(),
        mbv_queue::ServiceKind::Audiobookshelf => t.event_loop.audiobookshelf_runtime.is_some(),
        mbv_queue::ServiceKind::Subsonic => t.event_loop.subsonic_runtime.is_some(),
    }
}

/// Contract: spec `packaged-queue-credentials` — *A rejected Service credential
/// is reported clearly* (scenario *GUI signs out of Emby during playback*, and
/// its Audiobookshelf and Subsonic counterparts).
#[rstest]
#[case::emby(
    mbv_queue::ServiceKind::Emby,
    mbv_queue::ServiceKind::Subsonic,
    "the Emby credential is no longer valid"
)]
#[case::audiobookshelf(
    mbv_queue::ServiceKind::Audiobookshelf,
    mbv_queue::ServiceKind::Subsonic,
    "the Audiobookshelf credential is no longer valid"
)]
#[case::subsonic(
    mbv_queue::ServiceKind::Subsonic,
    mbv_queue::ServiceKind::Emby,
    "the Subsonic credential is no longer valid"
)]
fn a_rejected_credential_is_reported_and_loses_only_its_own_runtime(
    #[case] kind: mbv_queue::ServiceKind,
    #[case] other: mbv_queue::ServiceKind,
    #[case] report: &str,
) {
    let (mut t, client_id, client_rx) = packaged_loop(Vec::new(), 0);
    let _edit = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![queue_item_of(kind), queue_item_of(other)],
            vec![credential_of(kind), credential_of(other)],
        ),
    );
    assert!(
        runtime_present(&t, kind) && runtime_present(&t, other),
        "each kind's runtime follows its credential"
    );

    t.event_loop
        .handle_event(DaemonEvent::ServiceCredentialRejected(kind));

    assert!(
        drained_events(&client_rx)
            .iter()
            .any(|event| matches!(event, CtrlEvent::CommandRejected(reason) if reason == report)),
        "the Client is told that the {kind:?} credential is no longer valid"
    );
    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        2,
        "the queue keeps every slot"
    );
    assert!(
        !runtime_present(&t, kind) && !holds(&t, kind),
        "the rejected credential and its runtime go, so its items need a new edit"
    );
    assert!(
        runtime_present(&t, other) && holds(&t, other),
        "another kind keeps its credential and runtime"
    );
}

/// Contract: design D5a — a Subsonic credential rejection during local playback
/// reaches the owner. The route the daemon installs on its player carries the
/// hook that reports the kind to the loop, so the packaged owner drops the
/// runtime instead of logging the rejection only.
#[test]
fn the_installed_local_subsonic_route_reports_a_rejected_credential() {
    let (merged_tx, merged_rx) = mpsc::channel();
    let player = cold_player();
    let runtime = crate::SubsonicOwnerContext {
        setup: mbv_config::SubsonicSetup::new("https://music.test", "alice"),
        auth: mbv_subsonic::SubsonicAuth::Token {
            token: "held-token".into(),
            salt: "held-salt".into(),
        },
        generation: SetupGeneration::new(1),
    };
    crate::install_daemon_subsonic_context(&player, Some(&runtime), &merged_tx);

    let hook = player
        .subsonic_rejection_hook()
        .expect("the installed route reports a rejected credential");
    hook();

    assert!(
        matches!(
            merged_rx.try_recv(),
            Ok(DaemonEvent::ServiceCredentialRejected(
                mbv_queue::ServiceKind::Subsonic
            ))
        ),
        "the local route reports the rejection to the loop"
    );
}

/// Contract: only an explicit authentication rejection is a rejected
/// credential; a transient Emby failure keeps it (design D5a).
#[rstest]
#[case::authentication_rejected(mbv_emby::EmbyFailureClass::AuthenticationRejected, true)]
#[case::unavailable(mbv_emby::EmbyFailureClass::Unavailable, false)]
fn only_an_authentication_failure_counts_as_a_rejection(
    #[case] class: mbv_emby::EmbyFailureClass,
    #[case] rejected: bool,
) {
    let error = mbv_emby::EmbyError::from(mbv_emby::EmbyFailure {
        class,
        message: "lookup failed".to_string(),
    });

    assert_eq!(
        crate::queue_credentials::is_emby_rejection(&crate::DaemonLibError::from(error)),
        rejected
    );
}

use super::*;
use mbv_config::TestStateDirGuard;
use mbv_net::mock_http::MockHttp;
use mbv_subsonic::{SubsonicClient, SubsonicError};

/// The password the Subsonic tests authenticate with and commit. It reaches no
/// assertion except the ones that require its presence in the secret file.
const SUBSONIC_PASSWORD: &str = "sesame";

/// The two servers the tests commit. An `http` scheme keeps every request inside
/// the mock transport: an `https` request would need a TLS handshake the mock
/// cannot answer.
const SERVER_A: &str = "http://127.0.0.1:1";
const SERVER_B: &str = "http://127.0.0.1:2";

/// A `ping` answer of a supported server, as gonic sends it.
const PING_OK: &str = r#"{
    "subsonic-response": {"status": "ok", "version": "1.16.1", "type": "gonic"}
}"#;

/// A `ping` answer that rejects the credential with error code 40.
const PING_WRONG_CREDENTIALS: &str = r#"{
    "subsonic-response": {
        "status": "failed",
        "version": "1.16.1",
        "error": {"code": 40, "message": "Wrong username or password."}
    }
}"#;

/// The client of one mock transport answering every request with `status` and
/// `body`. Nothing leaves the process: the transport is in memory.
fn subsonic_client_answering(
    status: u16,
    body: &str,
    server_url: &str,
    username: &str,
) -> SubsonicClient {
    let http = MockHttp::new();
    http.respond(status, body);
    SubsonicClient::new(server_url, username, SUBSONIC_PASSWORD)
        .expect("the candidate's values build a client")
        .with_test_agent(http.agent())
}

/// The Subsonic slot of `track_id`.
fn subsonic_slot(track_id: &str) -> mbv_queue::QueueItem {
    mbv_queue::QueueItem::Subsonic(Box::new(mbv_queue::SubsonicQueueItem {
        library_id: "folder-1".into(),
        group_id: String::new(),
        album_id: "album-1".into(),
        track_id: track_id.into(),
        title: "Track".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_secs: 120,
        cover_id: None,
        suffix: Some("flac".into()),
    }))
}

/// A Feed slot: a queue item that belongs to another Service, so a replacement
/// can be shown to keep it.
fn feed_slot(guid: &str) -> mbv_queue::QueueItem {
    mbv_queue::QueueItem::Feed(mbv_queue::FeedEntry {
        guid: guid.into(),
        title: "Episode".into(),
        enclosure_url: None,
        link: None,
        mime_type: None,
        duration_ticks: None,
        pub_date_secs: None,
        feed_kind: None,
        feed_id: None,
        position_ticks: 0,
        played: false,
    })
}

/// A persisted queue of `items`, as a previous session left it.
fn queue_of(items: Vec<mbv_queue::QueueItem>) -> mbv_queue::QueueState {
    mbv_queue::QueueState {
        source: mbv_queue::QueueSource::Unknown,
        items,
        cursor: 0,
        last_played_content_id: None,
        last_played_item_id: None,
        last_played_completed: false,
        positions: std::collections::HashMap::new(),
    }
}

/// The committed revision of the Subsonic setup on disk, if any.
fn committed_subsonic_revision() -> Option<u64> {
    config::load_config()
        .expect("the owner configuration loads")
        .subsonic_setup
        .map(|setup| setup.revision)
}

/// Contract (spec `mbvd-service-administration` *mbvd connect installs Subsonic
/// locally*): a candidate that passes `ping` commits its setup and its password.
#[test]
fn a_valid_subsonic_candidate_commits_the_setup_and_its_password() {
    let _state_dir = TestStateDirGuard::new();
    let client = subsonic_client_answering(200, PING_OK, SERVER_A, "ada");

    let revision = validate_and_commit_subsonic(&client, SUBSONIC_PASSWORD)
        .expect("a validated candidate commits");

    assert_eq!(revision, 1);
    let setup = config::load_config()
        .expect("the owner configuration loads")
        .subsonic_setup
        .expect("the setup persists");
    assert_eq!(setup.server_url, SERVER_A);
    assert_eq!(setup.username, "ada");
    assert_eq!(setup.revision, 1);
    assert_eq!(
        config::load_service_secret(mbv_queue::ServiceKind::Subsonic),
        Some(SUBSONIC_PASSWORD.into())
    );
}

/// Contract (spec *Candidate is rejected or unreachable*): a rejected candidate
/// reports a classified failure, persists nothing, and keeps the working setup.
#[test]
fn a_rejected_subsonic_candidate_leaves_the_committed_setup_unchanged() {
    let _state_dir = TestStateDirGuard::new();
    config::persist_subsonic_setup_and_secret(
        &mbv_config::SubsonicSetup::new(SERVER_A, "ada"),
        "old-secret",
    )
    .expect("the working setup");
    let rejected = subsonic_client_answering(200, PING_WRONG_CREDENTIALS, SERVER_A, "ada");

    let error = validate_and_commit_subsonic(&rejected, "new-secret").unwrap_err();

    assert_eq!(error.to_string(), "mbvd: Subsonic authentication rejected");
    assert_eq!(exit_code_for_error(&error), 1);
    assert_eq!(committed_subsonic_revision(), Some(1));
    assert_eq!(
        config::load_service_secret(mbv_queue::ServiceKind::Subsonic),
        Some("old-secret".into())
    );
}

/// Contract (spec *Different server replaces the setup*): the queue state the
/// previous setup owned goes before the commit; another Service's slots stay.
#[test]
fn a_different_server_replacement_clears_the_subsonic_queue_state() {
    let _state_dir = TestStateDirGuard::new();
    config::persist_subsonic_setup_and_secret(
        &mbv_config::SubsonicSetup::new(SERVER_A, "ada"),
        "old-secret",
    )
    .expect("the previous setup");
    config::save_queue_state(&queue_of(vec![
        feed_slot("entry-1"),
        subsonic_slot("track-1"),
    ]))
    .expect("the previous queue");
    let client = subsonic_client_answering(200, PING_OK, SERVER_B, "alan");

    let revision = validate_and_commit_subsonic(&client, "new-secret")
        .expect("a validated replacement commits");

    assert_eq!(revision, 2);
    let setup = config::load_config()
        .expect("the owner configuration loads")
        .subsonic_setup
        .expect("the replacement persists");
    assert_eq!(setup.server_url, SERVER_B);
    assert_eq!(setup.username, "alan");
    assert_eq!(
        config::load_service_secret(mbv_queue::ServiceKind::Subsonic),
        Some("new-secret".into())
    );
    let items = config::load_queue_state()
        .expect("the queue state persists")
        .items;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id(), "entry-1");
}

/// Contract: every Subsonic failure reports a classified diagnostic, and no
/// message carries a candidate value.
#[test]
fn subsonic_diagnostics_classify_rejection_malformed_and_unreachable() {
    assert_eq!(
        classified_subsonic_error(&SubsonicError::CredentialRejected),
        "mbvd: Subsonic authentication rejected"
    );
    assert_eq!(
        classified_subsonic_error(&SubsonicError::Malformed {
            detail: "the Subsonic server URL is empty".into()
        }),
        "mbvd: malformed Subsonic response: the Subsonic server URL is empty"
    );
    assert_eq!(
        classified_subsonic_error(&SubsonicError::Unreachable),
        "mbvd: Subsonic server unavailable or returned an invalid response"
    );
}

#[test]
fn log_level_flag_accepts_supported_values_and_rejects_invalid_values() {
    for (value, expected) in [
        ("error", "error"),
        ("warn", "warn"),
        ("info", "info"),
        ("debug", "debug"),
        ("trace", "trace"),
        ("info,player=debug", "info,player=debug"),
    ] {
        assert_eq!(
            parse_action(&["--log-level".into(), value.into()]).unwrap(),
            Action::Serve {
                audio_only: false,
                log_level: applog::LogSpec::parse(expected).expect("valid spec"),
            }
        );
    }
    parse_action(&["--log-level".into(), "info,player=".into()]).unwrap_err();
    parse_action(&["--log-level".into(), "loud".into()]).unwrap_err();
    parse_action(&["--log-level".into()]).unwrap_err();
}

#[test]
fn service_administration_selectors_are_parsed_and_validated() {
    assert_eq!(
        parse_action(&["--connect".into(), "emby".into()]).unwrap(),
        Action::ConnectEmby
    );
    assert_eq!(
        parse_action(&["--connect".into(), "abs".into()]).unwrap(),
        Action::ConnectAbs
    );
    assert_eq!(
        parse_action(&["--connect".into(), "subsonic".into()]).unwrap(),
        Action::ConnectSubsonic
    );
    assert_eq!(
        parse_action(&["--disconnect".into(), "abs".into()]).unwrap(),
        Action::DisconnectAbs
    );
    for args in [
        vec!["--connect".into()],
        vec!["--connect".into(), "audiobookshelf".into()],
        vec!["--disconnect".into()],
        vec!["--disconnect".into(), "emby".into()],
        vec!["--connect".into(), "emby".into(), "--quit".into()],
        vec!["--connect".into(), "emby".into(), "--audio-only".into()],
        vec!["--connect".into(), "abs".into(), "--audio-only".into()],
        vec!["--connect".into(), "subsonic".into(), "--audio-only".into()],
        vec!["--connect".into(), "subsonic".into(), "--quit".into()],
        vec![
            "--connect".into(),
            "subsonic".into(),
            "--disconnect".into(),
            "abs".into(),
        ],
        vec!["--disconnect".into(), "abs".into(), "--quit".into()],
    ] {
        assert!(
            parse_action(&args).is_err(),
            "accepted invalid args: {args:?}"
        );
    }
}

#[test]
fn connect_diagnostics_redact_candidate_and_remote_material() {
    use mbv_emby::{EmbyError, EmbyFailure, EmbyFailureClass};

    let raw =
        "401 username=alice password=hunter2 token=secret-token user_id=user-7 {\"raw\":true}";
    let error = EmbyError::from(EmbyFailure {
        class: EmbyFailureClass::AuthenticationRejected,
        message: raw.into(),
    });
    let diagnostic = DaemonError::from(error).to_string();
    assert_eq!(diagnostic, "mbvd: Emby authentication rejected");
    for secret in ["alice", "hunter2", "secret-token", "user-7", "raw"] {
        assert!(!diagnostic.contains(secret), "diagnostic leaked {secret}");
    }
}

#[test]
fn abs_diagnostics_classify_auth_rejection_and_other_failures() {
    use mbv_audiobookshelf::AudiobookshelfFailureClass;

    let auth = classified_abs_error(&mbv_audiobookshelf::AudiobookshelfError::from_class(
        AudiobookshelfFailureClass::AuthenticationRejected,
    ));
    assert_eq!(auth, "mbvd: Audiobookshelf authentication rejected");

    // One representative of the single fallback branch: every non-auth class
    // maps to the same message (Persistence included, added with its kind).
    let other = classified_abs_error(&mbv_audiobookshelf::AudiobookshelfError::from_class(
        AudiobookshelfFailureClass::Persistence,
    ));
    assert_eq!(
        other,
        "mbvd: Audiobookshelf server unavailable or returned an invalid response"
    );
}

#[test]
fn connect_emby_rejects_non_interactive_terminal_without_touching_state() {
    if interactive_terminal() {
        return;
    }
    let error = connect_emby().unwrap_err();
    assert!(error.is_usage_error());
    assert_eq!(
        error.to_string(),
        "mbvd: --connect emby requires an interactive terminal"
    );
}

#[test]
fn connect_abs_rejects_non_interactive_terminal_without_touching_state() {
    // In the test harness stdin/stdout are not terminals, so the command
    // rejects up front. Guard on interactivity so this never hangs if a
    // developer runs the suite from a real TTY.
    if interactive_terminal() {
        return;
    }
    let error = connect_abs().unwrap_err();
    assert!(error.is_usage_error());
    assert_eq!(
        error.to_string(),
        "mbvd: --connect abs requires an interactive terminal"
    );
}

/// Contract (spec `mbvd-service-administration` *mbvd connect installs Subsonic
/// locally*): a non-interactive invocation exits `2` without changing state.
#[test]
fn connect_subsonic_rejects_non_interactive_terminal_without_touching_state() {
    // In the test harness stdin/stdout are not terminals, so the command
    // rejects up front. Guard on interactivity so this never hangs if a
    // developer runs the suite from a real TTY.
    if interactive_terminal() {
        return;
    }
    let error = connect_subsonic().unwrap_err();
    assert_eq!(
        error.to_string(),
        "mbvd: --connect subsonic requires an interactive terminal"
    );
    assert_eq!(exit_code_for_error(&error), 2);
}

#[test]
fn disconnect_abs_rejects_non_interactive_terminal_without_touching_state() {
    if interactive_terminal() {
        return;
    }
    let error = disconnect_abs().unwrap_err();
    assert!(error.is_usage_error());
    assert_eq!(
        error.to_string(),
        "mbvd: --disconnect abs requires an interactive terminal"
    );
}

#[test]
fn reconcile_outcome_distinguishes_applied_rejected_and_unrelated_events() {
    use mbv_ctrl::{CtrlEvent, ServiceSetupRejection};

    assert!(matches!(
        reconcile_event_outcome(&CtrlEvent::ServiceSetupApplied {
            kind: mbv_queue::ServiceKind::Emby,
            revision: 1,
        }),
        Some(Ok(()))
    ));
    let rejected = reconcile_event_outcome(&CtrlEvent::ServiceSetupRejected {
        kind: mbv_queue::ServiceKind::Emby,
        revision: 1,
        reason: ServiceSetupRejection::RevisionMismatch,
    })
    .unwrap()
    .unwrap_err();
    assert!(rejected.is_restart_required());
    assert_eq!(
        rejected.to_string(),
        "mbvd: restart required (live setup rejected: RevisionMismatch)"
    );
    assert!(
        reconcile_event_outcome(&CtrlEvent::StatusOnly(
            mbv_ctrl::player::PlayerStatus::default()
        ))
        .is_none()
    );
}

fn assert_exit_code(error: &DaemonError, message: &str, code: i32) {
    assert_eq!(error.to_string(), message);
    assert_eq!(
        error.kind_name(),
        match code {
            3 => "mbvd.restart_required",
            2 => "mbvd.usage",
            _ => "mbvd.failure",
        }
    );
    assert_eq!(exit_code_for_error(error), code);
}

#[test]
fn exit_codes_derive_from_kinds_and_preserve_matched_messages() {
    assert_exit_code(
        &DaemonError::restart_required("mbvd: restart required (ctrl unavailable)"),
        "mbvd: restart required (ctrl unavailable)",
        3,
    );
    assert_exit_code(
        &DaemonError::failure("mbvd: Emby authentication rejected"),
        "mbvd: Emby authentication rejected",
        1,
    );
    assert_exit_code(
        &DaemonError::usage("mbvd: requires an interactive terminal"),
        "mbvd: requires an interactive terminal",
        2,
    );
    assert_exit_code(
        &DaemonError::usage("mbvd: unsupported Service; supported Services: emby, abs, subsonic"),
        "mbvd: unsupported Service; supported Services: emby, abs, subsonic",
        2,
    );
    assert_exit_code(
        &DaemonError::restart_required(
            "mbvd: restart required (live setup rejected); the running process may retain the deleted key in memory",
        ),
        "mbvd: restart required (live setup rejected); the running process may retain the deleted key in memory",
        3,
    );
    assert_exit_code(
        &DaemonError::failure("mbvd: Audiobookshelf authentication rejected"),
        "mbvd: Audiobookshelf authentication rejected",
        1,
    );
    assert_exit_code(
        &DaemonError::usage("mbvd: unsupported Service; supported Services: abs"),
        "mbvd: unsupported Service; supported Services: abs",
        2,
    );
    assert_exit_code(
        &DaemonError::usage("mbvd: --disconnect abs requires an interactive terminal"),
        "mbvd: --disconnect abs requires an interactive terminal",
        2,
    );
    assert_exit_code(
        &DaemonError::restart_required(
            "mbvd: restart required (live setup rejected: RevisionMismatch)",
        ),
        "mbvd: restart required (live setup rejected: RevisionMismatch)",
        3,
    );
}

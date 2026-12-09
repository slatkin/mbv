use super::*;
use crate::reconcile::{
    reconcile_event_outcome, send_reconcile_request, wait_for_reconcile_outcome,
};
use mbv_config::TestStateDirGuard;
use mbv_net::mock_http::MockHttp;
use rstest::rstest;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;

/// The two servers the commit tests install. An `http` scheme keeps every
/// request inside the mock transport: an `https` one would need a TLS handshake
/// the mock cannot answer.
const SERVER_A: &str = "http://127.0.0.1:1";
const SERVER_B: &str = "http://127.0.0.1:2";

/// The exchange a validated candidate produces, built without a live server.
fn exchange(
    server_url: &str,
    user_id: &str,
    username: &str,
    token: &str,
) -> mbv_emby::EmbyCredentialExchange {
    mbv_emby::EmbyCredentialExchange {
        server_url: server_url.into(),
        user_id: user_id.into(),
        username: username.into(),
        token: token.into(),
    }
}

/// The committed revision of the Emby setup on disk, if any.
fn committed_emby_revision() -> Option<u64> {
    config::load_config()
        .expect("the owner configuration loads")
        .emby_setup
        .map(|setup| setup.revision)
}

/// The Emby setup the owner configuration holds, if any.
fn committed_emby_setup() -> Option<config::EmbySetup> {
    config::load_config()
        .expect("the owner configuration loads")
        .emby_setup
}

/// `parse_action` over borrowed arguments, with the usage message as the error.
fn parse_args(args: &[&str]) -> Result<Action, String> {
    let owned = args
        .iter()
        .map(|arg| (*arg).to_string())
        .collect::<Vec<_>>();
    parse_action(&owned).map_err(|error| error.to_string())
}

/// The ctrl command of the next line of `reader`.
fn read_ctrl_command(reader: &mut BufReader<UnixStream>) -> mbv_ctrl::CtrlCmd {
    let mut line = String::new();
    reader.read_line(&mut line).expect("a ctrl line arrives");
    serde_json::from_str(&line).expect("the line holds a ctrl command")
}

/// Contract (spec `mbvd-service-administration` *mbvd connect is an interactive
/// exclusive action*, scenarios *Unsupported Service is requested* and
/// *Conflicting action selectors*): `--connect emby` is the only accepted
/// administration selector; every other Service, a missing Service, a removal,
/// and any other action selector are usage errors.
#[rstest]
#[case::connect_emby(&["--connect", "emby"], Ok(Action::ConnectEmby))]
#[case::unsupported_abs(
    &["--connect", "abs"],
    Err("mbvd: unsupported Service; supported Services: emby".into())
)]
#[case::unsupported_subsonic(
    &["--connect", "subsonic"],
    Err("mbvd: unsupported Service; supported Services: emby".into())
)]
#[case::missing_service(
    &["--connect"],
    Err("mbvd: --connect requires a Service (supported: emby)".into())
)]
#[case::removal_is_unknown(
    &["--disconnect", "abs"],
    Err("mbvd: unknown argument \"--disconnect\"".into())
)]
#[case::with_quit(
    &["--connect", "emby", "--quit"],
    Err("mbvd: action selectors are mutually exclusive".into())
)]
#[case::with_daemon_selector(
    &["--connect", "emby", "--audio-only"],
    Err("mbvd: service administration cannot be combined with daemon selectors".into())
)]
fn mbvd_connect_emby_is_the_only_accepted_administration_selector(
    #[case] args: &[&str],
    #[case] expected: Result<Action, String>,
) {
    assert_eq!(parse_args(args), expected);
}

/// Contract (spec *Connect diagnostics do not disclose Service credentials*):
/// the emitted diagnostic is the classified failure for both failure classes,
/// and no candidate or remote material reaches it.
#[test]
fn connect_diagnostics_redact_candidate_and_remote_material() {
    use mbv_emby::{EmbyError, EmbyFailure, EmbyFailureClass};

    let raw =
        "401 username=alice password=hunter2 token=secret-token user_id=user-7 {\"raw\":true}";
    let rejected = DaemonError::from(EmbyError::from(EmbyFailure {
        class: EmbyFailureClass::AuthenticationRejected,
        message: raw.into(),
    }));
    let unavailable = DaemonError::from(EmbyError::from(EmbyFailure {
        class: EmbyFailureClass::Unavailable,
        message: raw.into(),
    }));

    assert_eq!(rejected.to_string(), "mbvd: Emby authentication rejected");
    assert_eq!(
        unavailable.to_string(),
        "mbvd: Emby server unavailable or returned an invalid authentication response"
    );
    assert!(!rejected.to_string().contains("hunter2"));
    assert!(!unavailable.to_string().contains("user-7"));
}

/// Contract (spec *mbvd connect is an interactive exclusive action*, scenario
/// *Non-interactive invocation*): a non-interactive invocation is a usage error
/// and changes no state.
#[test]
fn connect_emby_rejects_non_interactive_terminal_without_touching_state() {
    // In the test harness stdin/stdout are not terminals, so the command
    // rejects up front. Guard on interactivity so this never hangs if a
    // developer runs the suite from a real TTY.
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

/// Contract (spec *mbvd connect runs as the daemon's user*, scenario
/// *Administrator runs connect as root*): an effective uid of 0 is a usage
/// error (exit 2) whose message names the command to rerun under the daemon's
/// user; any other uid passes the check. The uid is injected, so no test
/// depends on the uid that runs the suite.
#[rstest]
#[case::root_refused(0, false)]
#[case::daemon_user_accepted(1000, true)]
fn refuse_root_only_refuses_an_effective_uid_of_zero(
    #[case] effective_uid: u32,
    #[case] accepted: bool,
) {
    let outcome = refuse_root(effective_uid);
    assert_eq!(outcome.is_ok(), accepted);
    let Err(error) = outcome else {
        return;
    };
    assert!(error.is_usage_error());
    assert_eq!(exit_code_for_error(&error), 2);
    assert!(
        error
            .to_string()
            .contains("sudo -u mbvd mbvd --connect emby")
    );
    assert!(error.to_string().contains("readable by the mbvd daemon"));
}

/// Contract (spec *Candidate setup validates before commit*, scenario
/// *Candidate validates*): a validated candidate commits the setup at its first
/// revision with the identity the server returned, and its token as the Emby
/// Service secret.
#[test]
fn a_valid_emby_candidate_commits_the_setup_and_its_secret() {
    let _state_dir = TestStateDirGuard::new();

    let setup = commit_emby_setup(None, exchange(SERVER_A, "user-a", "ada", "token-a"))
        .expect("a validated candidate commits");

    assert_eq!(setup.revision, 1);
    let persisted = committed_emby_setup().expect("the setup persists");
    assert_eq!(persisted.server_url, SERVER_A);
    assert_eq!(persisted.user_id, "user-a");
    assert_eq!(persisted.revision, 1);
    assert!(
        persisted.username.is_empty(),
        "the entered username stays transient"
    );
    assert_eq!(
        config::load_service_secret(mbv_queue::ServiceKind::Emby),
        Some("token-a".into())
    );
}

/// Contract (spec *Repair and replacement use the same command*, scenario
/// *Different Emby server validates*): a candidate naming a different server
/// replaces the committed setup at the next revision. The owner-state clearing
/// that goes with it belongs to `mbv-config` (`emby_admin` tests).
#[test]
fn a_different_server_emby_candidate_replaces_the_setup_at_the_next_revision() {
    let _state_dir = TestStateDirGuard::new();
    let installed = commit_emby_setup(None, exchange(SERVER_A, "user-a", "ada", "token-a"))
        .expect("the previous setup");

    let replacement = commit_emby_setup(
        Some(&installed),
        exchange(SERVER_B, "user-b", "alan", "token-b"),
    )
    .expect("a validated replacement commits");

    assert_eq!(replacement.revision, 2);
    let persisted = committed_emby_setup().expect("the replacement persists");
    assert_eq!(persisted.server_url, SERVER_B);
    assert_eq!(persisted.revision, 2);
    assert_eq!(
        config::load_service_secret(mbv_queue::ServiceKind::Emby),
        Some("token-b".into())
    );
}

/// Contract (spec *Candidate setup validates before commit*, scenario
/// *Candidate is rejected or unreachable*): a rejected candidate reports the
/// classified failure and leaves the committed setup and secret unchanged.
#[test]
fn a_rejected_emby_candidate_leaves_the_committed_setup_unchanged() {
    let _state_dir = TestStateDirGuard::new();
    commit_emby_setup(None, exchange(SERVER_A, "user-a", "ada", "token-a"))
        .expect("the installed setup");
    let http = MockHttp::new();
    http.respond(401, "");
    let client = mbv_emby::EmbyClient::new(config::Config::default()).with_test_agent(http.agent());

    let error = exchange_emby_credentials(&client, SERVER_B, "alan", "sesame").unwrap_err();

    assert_eq!(error.to_string(), "mbvd: Emby authentication rejected");
    assert_eq!(exit_code_for_error(&error), 1);
    assert_eq!(committed_emby_revision(), Some(1));
    assert_eq!(
        config::load_service_secret(mbv_queue::ServiceKind::Emby),
        Some("token-a".into())
    );
}

/// Contract (spec *Running owner reconciles from persisted state*): the
/// reconcile names only the Emby kind and the committed revision, and the
/// owner's acknowledgement resolves it.
#[test]
fn emby_reconcile_requests_the_committed_revision_and_accepts_the_acknowledgement() {
    let (mut administration, mut owner) = UnixStream::pair().expect("a socket pair");
    let mut owner_reader = BufReader::new(owner.try_clone().expect("a socket clone"));
    let administration_reader = BufReader::new(administration.try_clone().expect("a clone"));

    send_reconcile_request(&mut administration, mbv_queue::ServiceKind::Emby, 7)
        .expect("the reconcile request sends");

    let hello = read_ctrl_command(&mut owner_reader);
    assert!(matches!(hello, mbv_ctrl::CtrlCmd::Hello(_)));
    let request = read_ctrl_command(&mut owner_reader);
    assert!(matches!(
        request,
        mbv_ctrl::CtrlCmd::ApplyServiceSetup {
            kind: mbv_queue::ServiceKind::Emby,
            revision: 7,
        }
    ));

    let acknowledgement = serde_json::to_string(&mbv_ctrl::CtrlEvent::ServiceSetupApplied {
        kind: mbv_queue::ServiceKind::Emby,
        revision: 7,
    })
    .expect("the acknowledgement serializes");
    writeln!(owner, "{acknowledgement}").expect("the acknowledgement sends");

    wait_for_reconcile_outcome(administration_reader)
        .expect("the acknowledgement resolves the reconcile");
}

/// Contract (spec *Running owner reconciles from persisted state*, scenario
/// *Live reconciliation is unavailable or rejected*): an applied event
/// resolves, a rejection reports restart required, and an unrelated event does
/// not resolve the reconcile.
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
        &DaemonError::failure("mbvd: a daemon is already running"),
        "mbvd: a daemon is already running",
        1,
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
        &DaemonError::usage("mbvd: unsupported Service; supported Services: emby"),
        "mbvd: unsupported Service; supported Services: emby",
        2,
    );
    assert_exit_code(
        &DaemonError::restart_required("mbvd: restart required (ctrl unavailable)"),
        "mbvd: restart required (ctrl unavailable)",
        3,
    );
    assert_exit_code(
        &DaemonError::restart_required(
            "mbvd: restart required (live setup rejected: RevisionMismatch)",
        ),
        "mbvd: restart required (live setup rejected: RevisionMismatch)",
        3,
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

use super::*;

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

/// Contract (design D11): `mbvd` has no Service administration action, so an
/// old selector arrives as an unknown argument.
#[test]
fn connect_selector_is_an_unknown_argument() {
    let error = parse_action(&["--connect".into(), "emby".into()]).unwrap_err();

    assert!(error.is_usage_error());
    assert_eq!(error.to_string(), "mbvd: unknown argument \"--connect\"");
}

fn assert_exit_code(error: &DaemonError, message: &str, code: i32) {
    assert_eq!(error.to_string(), message);
    assert_eq!(
        error.kind_name(),
        match code {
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
        &DaemonError::usage("mbvd: requires an interactive terminal"),
        "mbvd: requires an interactive terminal",
        2,
    );
}

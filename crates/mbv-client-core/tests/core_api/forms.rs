//! The shared required-field check's contracts (change
//! `per-source-settings-pages`, design D11, spec `gui-settings-screen` *A
//! submit checks the required fields*): one check refuses the first empty
//! required field in paint order, and one rule table declares each Settings
//! form field.

use mbv_client_core::forms::{EMBY_SETUP_RULES, FormRefusal, SNAPCAST_SETUP_RULES, check_required};
use rstest::rstest;

/// The Emby form's three fields: the server URL, the username, the password.
fn emby(server_url: &str, username: &str, password: &str) -> [String; 3] {
    [server_url, username, password].map(str::to_owned)
}

/// The check's answer over the Emby rules: an empty required field, a saved
/// credential that covers the password, the changed connection that removes
/// that cover, and the first refused field in paint order.
#[rstest]
#[case::a_full_form_passes(emby("https://emby.example", "ada", "secret"), false, Ok(()))]
#[case::a_saved_credential_covers_the_password(
    emby("https://emby.example", "ada", ""),
    true,
    Ok(())
)]
#[case::an_empty_required_field_is_refused(
    emby("", "ada", "secret"),
    true,
    Err(FormRefusal::at("serverUrl", "Server URL is required"))
)]
#[case::a_changed_connection_demands_the_password(
    emby("https://emby.example", "ada", ""),
    false,
    Err(FormRefusal::at("password", "Password is required"))
)]
#[case::the_first_refused_field_wins(
    emby("", "", ""),
    false,
    Err(FormRefusal::at("serverUrl", "Server URL is required"))
)]
#[case::a_blank_value_is_empty(
    emby("   ", "ada", "secret"),
    true,
    Err(FormRefusal::at("serverUrl", "Server URL is required"))
)]
fn the_check_refuses_the_first_empty_required_field(
    #[case] values: [String; 3],
    #[case] saved: bool,
    #[case] expected: Result<(), FormRefusal>,
) {
    assert_eq!(check_required(&EMBY_SETUP_RULES, &values, saved), expected);
}

/// Contract: the Snapcast form's three certificate paths are optional, so
/// only the host and the port are refused.
#[test]
fn an_empty_optional_field_is_not_refused() {
    let values = ["music.local", "1780", "", "", ""].map(str::to_owned);
    assert_eq!(
        check_required(&SNAPCAST_SETUP_RULES, &values, false),
        Ok(())
    );
}

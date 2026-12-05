//! The Snapcast setup form's TLS contracts (change `add-snapcast-wss`, spec
//! `snapcast-tls`), owned by the core: the one form parse Save and Test share,
//! and the completion that saves the validated TLS and shows it back in the
//! form.

use std::path::PathBuf;

use rstest::rstest;

use super::*;
use crate::app::dispatch::session::snapcast_setup_input::{
    CA_FILE_FIELD, CERT_FILE_FIELD, HOST_FIELD, KEY_FILE_FIELD, PORT_FIELD, parse_setup_form,
};

/// The five form fields: host, port, CA file, certificate, key.
fn fields(host: &str, port: &str, ca: &str, cert: &str, key: &str) -> [String; 5] {
    [host, port, ca, cert, key].map(str::to_owned)
}

/// TLS options with only a CA file.
fn ca_only(ca_file: &str) -> mbv_config::SnapcastTls {
    mbv_config::SnapcastTls {
        ca_file: Some(PathBuf::from(ca_file)),
        client_cert: None,
    }
}

/// The accepted forms: the host's scheme selects TLS.
#[rstest]
#[case::wss_host_is_tls(
    fields("wss://music.local", "1788", "", "", ""),
    1788,
    Some(mbv_config::SnapcastTls::default())
)]
#[case::ws_host_is_plaintext(fields("ws://music.local/", "1780", "", "", ""), 1780, None)]
#[case::wss_host_with_a_ca_file(
    fields("wss://music.local", "8443", "/etc/snapcast/ca.pem", "", ""),
    8443,
    Some(ca_only("/etc/snapcast/ca.pem"))
)]
fn the_form_parse_reads_the_scheme_and_the_port(
    #[case] form: [String; 5],
    #[case] port: u16,
    #[case] tls: Option<mbv_config::SnapcastTls>,
) {
    let input = parse_setup_form(&form).expect("the form parses");
    assert_eq!(input.host, "music.local");
    assert_eq!(input.port, port);
    assert_eq!(input.tls, tls);
}

/// The refused forms, each naming the field the focus moves to.
#[rstest]
#[case::unknown_scheme(fields("https://music.local", "1780", "", "", ""), HOST_FIELD)]
#[case::empty_port(fields("music.local", "", "", "", ""), PORT_FIELD)]
#[case::relative_path(
    fields("wss://music.local", "1788", "certs/ca.pem", "", ""),
    CA_FILE_FIELD
)]
#[case::certificate_without_key(
    fields("wss://music.local", "1788", "", "/etc/snapcast/c.crt", ""),
    KEY_FILE_FIELD
)]
#[case::key_without_certificate(
    fields("wss://music.local", "1788", "", "", "/etc/snapcast/c.key"),
    CERT_FILE_FIELD
)]
#[case::paths_without_tls(
    fields("music.local", "1780", "/etc/snapcast/ca.pem", "", ""),
    CA_FILE_FIELD
)]
fn the_form_parse_refuses_a_bad_value(#[case] form: [String; 5], #[case] field: usize) {
    let refusal = parse_setup_form(&form).expect_err("the form is refused");
    assert_eq!(refusal.field, field);
}

/// TLS is a fact of the server being saved: the completion saves the
/// validated TLS, and the form shows the saved TLS host with its `wss://`
/// prefix and the CA path.
#[test]
fn a_tls_completion_saves_tls_and_the_form_shows_it() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app, "wss://music.local");

    app.apply_snapcast_setup_completion_without_network(SnapcastSetupCompletion {
        generation,
        previous_state: ServiceState::NotConfigured,
        result: Ok(SnapcastValidatedCandidate {
            host: "music.local".into(),
            port: 1788,
            tls: Some(ca_only("/etc/snapcast/ca.pem")),
        }),
    });
    app.cancel_snapcast_setup();

    let saved = mbv_config::committed_snapcast_setup().unwrap().unwrap();
    assert_eq!(saved.tls, Some(ca_only("/etc/snapcast/ca.pem")));
    let draft = app.snapcast_setup_draft().expect("the form stays mounted");
    assert_eq!(
        draft.fields,
        fields("wss://music.local", "1788", "/etc/snapcast/ca.pem", "", "")
    );
}

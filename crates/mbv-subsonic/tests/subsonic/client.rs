use super::*;
use mbv_net::mock_http::MockHttp;

/// The server URL and account the tests authenticate as. The password reaches
/// no assertion except the ones that require its absence.
const SERVER_URL: &str = "http://127.0.0.1:1";

/// The password the tests authenticate with; [`token`] hashes it beside a fresh
/// salt, so it must never appear on the wire.
const PASSWORD: &str = "sesame";

/// A `ping` answer of a supported server, as gonic sends it.
const PING_OK: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "type": "gonic",
        "serverVersion": "v0.23.0"
    }
}"#;

/// A `ping` answer of a server older than the API floor.
const PING_TOO_OLD: &str = r#"{
    "subsonic-response": {"status": "ok", "version": "1.12.0"}
}"#;

/// A `ping` answer that rejects the credential with error code 40.
const PING_WRONG_CREDENTIALS: &str = r#"{
    "subsonic-response": {
        "status": "failed",
        "version": "1.16.1",
        "error": {"code": 40, "message": "Wrong username or password."}
    }
}"#;

/// A `getIndexes` answer with two sections of one folder each.
const INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "index": [
                {"name": "A", "artist": [{"id": "11", "name": "A Band", "albumCount": 2}]},
                {"name": "B", "artist": [{"id": "12", "name": "B Band", "albumCount": 0}]}
            ]
        }
    }
}"#;

/// The client of one mock transport, answering with `body` at `status`.
fn client_answering(status: u16, body: &str) -> (MockHttp, SubsonicClient) {
    let http = MockHttp::new();
    let agent = http.agent();
    http.respond(status, body);
    let client = SubsonicClient::new(
        SERVER_URL,
        "reader",
        &SubsonicAuth::Password(PASSWORD.into()),
    )
    .unwrap_or_else(|error| panic!("the client must build: {error}"))
    .with_test_agent(agent);
    (http, client)
}

#[test]
fn validate_setup_bounded_takes_a_server_at_the_version_floor() {
    let (_http, client) = client_answering(200, PING_OK);

    let setup = client
        .validate_setup_bounded(SubsonicClient::REQUEST_HARD_BOUND)
        .unwrap_or_else(|error| panic!("the setup must validate: {error}"));

    assert_eq!(setup.server_url, SERVER_URL);
    assert_eq!(setup.username, "reader");
    assert_eq!(setup.revision, 1);
}

#[test]
fn validate_setup_bounded_rejects_a_wrong_credential() {
    let (_http, client) = client_answering(200, PING_WRONG_CREDENTIALS);

    let error = client
        .validate_setup_bounded(SubsonicClient::REQUEST_HARD_BOUND)
        .unwrap_err();

    assert_eq!(error, SubsonicError::CredentialRejected);
}

#[test]
fn validate_setup_bounded_reports_an_older_api_version() {
    let (_http, client) = client_answering(200, PING_TOO_OLD);

    let error = client
        .validate_setup_bounded(SubsonicClient::REQUEST_HARD_BOUND)
        .unwrap_err();

    assert_eq!(
        error,
        SubsonicError::UnsupportedVersion {
            version: "1.12.0".to_string()
        }
    );
}

#[test]
fn a_body_over_the_limit_fails_as_malformed() {
    let over_limit = format!(
        r#"{{"subsonic-response":{{"status":"ok","version":"1.16.1","musicFolders":{{"musicFolder":[]}},"padding":"{padding}"}}}}"#,
        padding = "x".repeat(body_limit())
    );
    let (_http, client) = client_answering(200, &over_limit);

    let error = client.music_folders().unwrap_err();

    assert!(
        matches!(error, SubsonicError::Malformed { .. }),
        "expected a malformed response, got {error:?}"
    );
}

/// The client's body cap as a length this test can build a body of.
fn body_limit() -> usize {
    usize::try_from(SubsonicClient::MAX_BODY_BYTES).unwrap_or(usize::MAX)
}

#[test]
fn a_scrobble_request_reports_a_start_without_the_password() {
    let (http, client) = client_answering(200, PING_OK);

    client
        .scrobble("track-1", false)
        .unwrap_or_else(|error| panic!("the report must be sent: {error}"));

    let request = &http.requests()[0];
    assert!(request.contains("/rest/scrobble.view?"));
    assert!(request.contains("id=track-1"));
    assert!(request.contains("submission=false"));
    assert!(request.contains("t="));
    assert!(request.contains("s="));
    assert!(!request.contains(PASSWORD));
}

#[test]
fn root_children_flattens_the_index_sections_in_order() {
    let (_http, client) = client_answering(200, INDEXES);

    let children = client
        .root_children("1")
        .unwrap_or_else(|error| panic!("the listing must answer: {error}"));

    let ids: Vec<&str> = children.iter().map(|child| child.id.as_str()).collect();
    assert_eq!(ids, ["11", "12"]);
}

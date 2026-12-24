use super::*;
use mbv_net::mock_http::MockHttp;
use rstest::rstest;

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

/// A `search2` answer with one hit of each kind, in the folder view.
const SEARCH_RESULT2: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "searchResult2": {
            "artist": [{"id": "3", "name": "ABBA"}],
            "album": [{"id": "al-1", "parent": "ar-1", "title": "Arrival"}],
            "song": [{"id": "tr-1", "parent": "al-1", "title": "Dancing Queen"}]
        }
    }
}"#;

/// A `search2` answer that carries the empty payload.
const SEARCH_RESULT2_EMPTY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "searchResult2": {}
    }
}"#;

/// A `search2` answer that leaves the payload out entirely.
const SEARCH_RESULT2_ABSENT: &str = r#"{
    "subsonic-response": {"status": "ok", "version": "1.16.1"}
}"#;

/// A `search2` answer of a server that rejects the credential.
const SEARCH_WRONG_CREDENTIALS: &str = r#"{
    "subsonic-response": {
        "status": "failed",
        "version": "1.16.1",
        "error": {"code": 40, "message": "Wrong username or password."}
    }
}"#;

/// A `search2` answer of a server that reports another protocol error.
const SEARCH_MISSING_PARAMETER: &str = r#"{
    "subsonic-response": {
        "status": "failed",
        "version": "1.16.1",
        "error": {"code": 10, "message": "Required parameter is missing"}
    }
}"#;

/// A `getMusicDirectory` answer of a folder that names the folder holding it.
const DIRECTORY_WITH_PARENT: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {"id": "al-1", "parent": "ar-1", "child": []}
    }
}"#;

/// A `getMusicDirectory` answer of a folder no other folder holds.
const DIRECTORY_WITHOUT_PARENT: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {"id": "1", "child": []}
    }
}"#;

/// A `getAlbum` answer whose tags name the album artist and its full credit, as
/// gonic sends them for a compilation.
const ALBUM_TAGS: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "album": {
            "id": "al-1",
            "name": "Hits",
            "artist": "Various",
            "displayArtist": "Various Artists",
            "songCount": 24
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

/// The `search2` request names the query and the count of each kind of hit, and
/// names the Music folder only when the caller gave one. The client never calls
/// `search3`.
#[rstest]
#[case::in_one_folder(Some("1"), true)]
#[case::across_the_library(None, false)]
fn a_search2_request_carries_the_counts_and_the_music_folder(
    #[case] music_folder_id: Option<&str>,
    #[case] names_the_folder: bool,
) {
    let (http, client) = client_answering(200, SEARCH_RESULT2);

    client
        .search2("abba", music_folder_id, 5, 10, 20)
        .unwrap_or_else(|error| panic!("the search must answer: {error}"));

    let request = &http.requests()[0];
    assert!(request.contains("/rest/search2.view?"));
    assert!(request.contains("query=abba"));
    assert!(request.contains("artistCount=5"));
    assert!(request.contains("albumCount=10"));
    assert!(request.contains("songCount=20"));
    assert_eq!(request.contains("musicFolderId=1"), names_the_folder);
    assert!(!request.contains("search3"));
    assert!(!request.contains(PASSWORD));
}

/// `search2` answers with the hits it found, and an answer that sends an empty
/// payload or none at all is no match rather than a malformed one.
#[rstest]
#[case::hits(SEARCH_RESULT2, 1)]
#[case::empty_payload(SEARCH_RESULT2_EMPTY, 0)]
#[case::absent_payload(SEARCH_RESULT2_ABSENT, 0)]
fn search2_answers_with_the_songs_it_found(#[case] fixture: &str, #[case] songs: usize) {
    let (_http, client) = client_answering(200, fixture);

    let search = client
        .search2("abba", None, 1, 1, 10)
        .unwrap_or_else(|error| panic!("the search must answer: {error}"));

    assert_eq!(search.song.len(), songs);
}

/// A failed `search2` classifies by its error code: 40 is the credential
/// rejection that sets Needs authentication, and every other code is a server
/// error that keeps the code and the server's message.
#[rstest]
#[case::wrong_credentials(SEARCH_WRONG_CREDENTIALS, SubsonicError::CredentialRejected)]
#[case::server_error(
    SEARCH_MISSING_PARAMETER,
    SubsonicError::ServerError { code: 10, message: "Required parameter is missing".to_string() }
)]
fn a_failed_search2_classifies_by_its_error_code(
    #[case] fixture: &str,
    #[case] expected: SubsonicError,
) {
    let (_http, client) = client_answering(200, fixture);

    let error = client
        .search2("abba", None, 1, 1, 10)
        .expect_err("a failed answer is an error");

    assert_eq!(error, expected);
}

/// `album_artist` asks `getAlbum` for one folder and answers the album artist
/// its tags name, with the credential on the wire as its token and salt and never
/// the password.
#[test]
fn album_artist_reads_the_tags_of_one_folder() {
    let (http, client) = client_answering(200, ALBUM_TAGS);

    let artist = client
        .album_artist("al-1")
        .unwrap_or_else(|error| panic!("the tags must answer: {error}"));

    assert_eq!(artist.as_deref(), Some("Various Artists"));
    let request = &http.requests()[0];
    assert!(request.contains("/rest/getAlbum.view?"));
    assert!(request.contains("id=al-1"));
    assert!(!request.contains(PASSWORD));
}

/// `directory_parent` asks `getMusicDirectory` for one folder and answers the
/// folder that holds it, or none for a folder at the library root.
#[rstest]
#[case::in_a_group(DIRECTORY_WITH_PARENT, "al-1", Some("ar-1"))]
#[case::at_the_root(DIRECTORY_WITHOUT_PARENT, "1", None)]
fn directory_parent_reads_the_folder_it_sits_in(
    #[case] fixture: &str,
    #[case] id: &str,
    #[case] expected: Option<&str>,
) {
    let (http, client) = client_answering(200, fixture);

    let parent = client
        .directory_parent(id)
        .unwrap_or_else(|error| panic!("the directory must answer: {error}"));

    assert_eq!(parent.as_deref(), expected);
    let request = &http.requests()[0];
    assert!(request.contains("/rest/getMusicDirectory.view?"));
    assert!(request.contains(&format!("id={id}")));
}

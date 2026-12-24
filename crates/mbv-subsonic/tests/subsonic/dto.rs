use super::*;
use rstest::rstest;

/// A `ping` answer, as gonic sends it: the status, the API version, and the
/// `OpenSubsonic` tags mbv does not read.
const PING: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "type": "gonic",
        "serverVersion": "v0.23.0",
        "openSubsonic": true
    }
}"#;

/// A `getMusicFolders` answer under the `musicFolders` tag. gonic sends the
/// folder id as a number.
const MUSIC_FOLDERS: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "musicFolders": {
            "musicFolder": [
                {"id": 1, "name": "Music"},
                {"id": 2, "name": "Audiobooks"}
            ]
        }
    }
}"#;

/// A `getIndexes` answer under the `indexes` tag: one section, one artist
/// folder, and the `ignoredArticles` tag mbv does not read.
const INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "ignoredArticles": "The El La",
            "index": [
                {
                    "name": "A",
                    "artist": [
                        {"id": "ar-1", "name": "ABBA", "albumCount": 2, "coverArt": "ar-1"}
                    ]
                }
            ]
        }
    }
}"#;

/// A `getMusicDirectory` answer under the `directory` tag: one album folder with
/// no cover of its own, and one track.
const DIRECTORY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "ar-1",
            "name": "ABBA",
            "child": [
                {"id": "al-1", "parent": "ar-1", "isDir": true, "title": "Arrival"},
                {
                    "id": "tr-1",
                    "parent": "al-1",
                    "isDir": false,
                    "title": "Dancing Queen",
                    "artist": "ABBA",
                    "album": "Arrival",
                    "albumId": "al-1",
                    "track": 1,
                    "discNumber": 1,
                    "duration": 231,
                    "coverArt": "al-1",
                    "suffix": "flac",
                    "year": 1976
                }
            ]
        }
    }
}"#;

/// A failed answer that carries the wrong-credential code.
const WRONG_CREDENTIALS: &str = r#"{
    "subsonic-response": {
        "status": "failed",
        "version": "1.16.1",
        "error": {"code": 40, "message": "Wrong username or password"}
    }
}"#;

/// A failed answer that carries another protocol error code.
const MISSING_PARAMETER: &str = r#"{
    "subsonic-response": {
        "status": "failed",
        "version": "1.16.1",
        "error": {"code": 10, "message": "Required parameter is missing"}
    }
}"#;

/// The body a login portal or a proxy answers with instead of the envelope.
const LOGIN_PAGE: &str = "<html><body>Sign in</body></html>";

/// A `getAlbum` answer whose tags carry `artist` and `displayArtist`, beside the
/// tags mbv does not read.
fn album_tags(artist: &str, display_artist: &str) -> String {
    format!(
        r#"{{"subsonic-response":{{"status":"ok","version":"1.16.1","album":{{"id":"al-1","name":"Hits","artist":"{artist}","displayArtist":"{display_artist}","songCount":24}}}}}}"#
    )
}

/// A `getMusicDirectory` answer whose folder names the folder that holds it as
/// text.
const DIRECTORY_WITH_TEXT_PARENT: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {"id": "al-1", "parent": "ar-1", "name": "Arrival", "child": []}
    }
}"#;

/// A `getMusicDirectory` answer whose folder names its parent as the number a
/// Music folder id arrives as.
const DIRECTORY_WITH_NUMERIC_PARENT: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {"id": "al-1", "parent": 7, "name": "Arrival", "child": []}
    }
}"#;

/// A `search2` answer in the folder view: an artist folder, an album folder
/// that names its parent, and a track that carries the ID3 `albumId` mbv does
/// not read.
const SEARCH_RESULT2: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "searchResult2": {
            "artist": [{"id": 3, "name": "ABBA"}],
            "album": [
                {
                    "id": "al-1",
                    "parent": "ar-1",
                    "title": "Arrival",
                    "album": "Arrival",
                    "artist": "ABBA"
                }
            ],
            "song": [
                {
                    "id": "tr-1",
                    "parent": "al-1",
                    "title": "Dancing Queen",
                    "album": "Arrival",
                    "artist": "ABBA",
                    "albumId": "al-1"
                }
            ]
        }
    }
}"#;

/// A `search2` answer that matched nothing: the server sends the empty payload.
const SEARCH_RESULT2_EMPTY: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "searchResult2": {}
    }
}"#;

fn parse(fixture: &str) -> Response {
    parse_response(fixture.as_bytes()).expect("the fixture is a response envelope")
}

fn music_folders() -> Vec<MusicFolder> {
    parse(MUSIC_FOLDERS)
        .music_folders
        .expect("the musicFolders payload")
        .music_folder
}

fn indexes() -> Indexes {
    parse(INDEXES).indexes.expect("the indexes payload")
}

fn directory_children() -> Vec<DirectoryChild> {
    parse(DIRECTORY)
        .directory
        .expect("the directory payload")
        .child
}

/// A `ping` answer carries the status and the API version the setup validation
/// reads, and the tags mbv does not name do not stop the parse.
#[test]
fn ping_parses_status_and_version() {
    let response = parse(PING);
    assert_eq!(response.status, "ok");
    assert_eq!(response.version.as_deref(), Some("1.16.1"));
    assert_eq!(response.error, None);
}

/// `getMusicFolders` lists the server's libraries, and a numeric folder id
/// becomes the text mbv keys by and puts in a query.
#[test]
fn get_music_folders_reads_the_folder_list() {
    let folders = music_folders();
    let ids: Vec<&str> = folders.iter().map(|folder| folder.id.as_str()).collect();
    assert_eq!(ids, ["1", "2"]);
    assert_eq!(folders[0].name.as_deref(), Some("Music"));
}

/// `getIndexes` holds the sections, and each section the artist folders the
/// group level lists, with the album count that tells a group from an album.
#[test]
fn get_indexes_reads_the_index_entries() {
    let section = indexes().index.into_iter().next().expect("one section");
    let entry = section.artist.into_iter().next().expect("one folder");
    assert_eq!(entry.id, "ar-1");
    assert_eq!(entry.name.as_deref(), Some("ABBA"));
    assert_eq!(entry.album_count, Some(2));
    assert_eq!(entry.cover_art.as_deref(), Some("ar-1"));
}

/// `getMusicDirectory` splits its children on `isDir`: a folder to list, then a
/// track with its disc, position, length, and file extension.
#[test]
fn get_music_directory_reads_the_folder_and_the_track() {
    let children = directory_children();
    let folder = &children[0];
    let track = &children[1];
    assert!(folder.is_dir);
    assert_eq!(folder.title.as_deref(), Some("Arrival"));
    assert!(!track.is_dir);
    assert_eq!(track.title.as_deref(), Some("Dancing Queen"));
    assert_eq!(track.artist.as_deref(), Some("ABBA"));
    assert_eq!(track.track, Some(1));
    assert_eq!(track.disc_number, Some(1));
    assert_eq!(track.duration, Some(231));
    assert_eq!(track.suffix.as_deref(), Some("flac"));
}

/// A folder child carries no cover id, so its row asks for no image.
#[test]
fn a_child_with_no_cover_art_has_none() {
    let folder = directory_children().into_iter().next().expect("one child");
    assert_eq!(folder.cover_art, None);
}

/// A directory names the folder that holds it as text or as a number; either
/// becomes the id the walk up from a search hit passes to `getMusicDirectory`.
#[rstest]
#[case::text(DIRECTORY_WITH_TEXT_PARENT, Some("ar-1"))]
#[case::number(DIRECTORY_WITH_NUMERIC_PARENT, Some("7"))]
fn a_directory_parent_reads_a_text_or_numeric_id(
    #[case] fixture: &str,
    #[case] expected: Option<&str>,
) {
    let directory = parse(fixture).directory.expect("the directory payload");
    assert_eq!(directory.parent.as_deref(), expected);
}

/// A `getAlbum` answer names the album artist of one folder: the `OpenSubsonic`
/// `displayArtist` credit wins, a blank credit leaves the `artist` tag, and two
/// blank tags name nobody so the album keeps its own fallback.
#[rstest]
#[case::display_artist("Various", "Various Artists", Some("Various Artists"))]
#[case::blank_display_artist("Various", " ", Some("Various"))]
#[case::neither("", "", None)]
fn get_album_reads_the_album_artist(
    #[case] artist: &str,
    #[case] display_artist: &str,
    #[case] expected: Option<&str>,
) {
    let album = parse(&album_tags(artist, display_artist))
        .album
        .expect("the album payload");
    assert_eq!(album.album_artist(), expected);
}

/// `search2` reads the folder view's hits: a numeric artist id becomes text, and
/// an album and a track each name the folder they sit in.
#[test]
fn search2_reads_the_folder_view_hits() {
    let search = parse(SEARCH_RESULT2)
        .search_result2
        .expect("the searchResult2 payload");
    assert_eq!(search.artist[0].id, "3");
    assert_eq!(search.artist[0].name.as_deref(), Some("ABBA"));
    assert_eq!(search.album[0].id, "al-1");
    assert_eq!(search.album[0].parent.as_deref(), Some("ar-1"));
    assert_eq!(search.song[0].title.as_deref(), Some("Dancing Queen"));
    assert_eq!(search.song[0].parent.as_deref(), Some("al-1"));
}

/// A search that matched nothing parses as the empty payload, not as a malformed
/// answer.
#[test]
fn an_empty_search_result_is_no_match() {
    let search = parse(SEARCH_RESULT2_EMPTY)
        .search_result2
        .expect("the searchResult2 payload");
    assert_eq!(search, SearchResult2::default());
}

/// A failed answer classifies by its error code: 40 is the credential
/// rejection that sets Needs authentication, and every other code is a server
/// error that keeps the code and the server's message.
#[rstest]
#[case::wrong_credentials(WRONG_CREDENTIALS, SubsonicError::CredentialRejected)]
#[case::server_error(
    MISSING_PARAMETER,
    SubsonicError::ServerError { code: 10, message: "Required parameter is missing".to_string() }
)]
fn a_failed_answer_classifies_by_its_error_code(
    #[case] fixture: &str,
    #[case] expected: SubsonicError,
) {
    assert_eq!(parse_response(fixture.as_bytes()), Err(expected));
}

/// A body that is not the envelope is a malformed response, not a server error
/// and not an unreachable one.
#[test]
fn a_body_that_is_not_the_envelope_is_malformed() {
    assert!(matches!(
        parse_response(LOGIN_PAGE.as_bytes()),
        Err(SubsonicError::Malformed { .. })
    ));
}

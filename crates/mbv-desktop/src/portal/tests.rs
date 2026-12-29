//! Tests for the folder picker's answer (spec `filesystem-service` *The user
//! adds a folder with the desktop folder picker*, change
//! `add-filesystem-service` task 7.3, design D9).
//!
//! Nothing here touches D-Bus: the response mapping, the URI decode, and the
//! request path a handle token derives take plain values, so no test asks a
//! portal for a folder.

use std::path::PathBuf;

use rstest::rstest;

use super::{PortalError, decode_file_uri, picked_folder, request_path};

// Response 0 carries the picked folder as a `file://` URI, response 1 is the
// user's cancel, and any other response is the portal's own failure — 2 is what
// a portal without a working backend answers.
#[rstest]
#[case::picked(0, vec!["file:///home/slatkin/Music"], Ok(Some("/home/slatkin/Music")))]
#[case::cancelled(1, vec!["file:///home/slatkin/Music"], Ok(None))]
#[case::failed(2, vec![], Err(PortalError::Refused(2)))]
#[case::picked_without_a_uri(0, vec![], Err(PortalError::NoUri))]
fn the_response_names_the_picked_folder(
    #[case] response: u32,
    #[case] uris: Vec<&str>,
    #[case] expected: Result<Option<&str>, PortalError>,
) {
    let uris: Vec<String> = uris.into_iter().map(ToOwned::to_owned).collect();
    let expected = expected.map(|picked| picked.map(PathBuf::from));

    assert_eq!(picked_folder(response, &uris), expected);
}

// A `file://` URI answer carries the path the file system holds, so one escaped
// character is the character it names, not part of the folder's name.
#[rstest]
#[case::plain("file:///home/slatkin/Music", "/home/slatkin/Music")]
#[case::escaped_space("file:///home/slatkin/My%20Music", "/home/slatkin/My Music")]
#[case::escaped_unicode(
    "file:///home/slatkin/Musik/%C3%9Cmlaute",
    "/home/slatkin/Musik/Ümlaute"
)]
fn a_file_uri_decodes_to_the_path_it_names(#[case] uri: &str, #[case] path: &str) {
    assert_eq!(decode_file_uri(uri), Ok(PathBuf::from(path)));
}

// The portal answers a `file://` URI: a URI of another scheme, and one that
// names no absolute path, is an answer the picker cannot add as a folder.
#[rstest]
#[case::not_a_file_uri("https://example.invalid/Music")]
#[case::relative("file://music")]
fn a_uri_that_names_no_local_path_is_refused(#[case] uri: &str) {
    assert_eq!(
        decode_file_uri(uri),
        Err(PortalError::NotAFileUri(uri.to_owned()))
    );
}

// The portal's Request convention names the answer's object after the caller's
// unique bus name — without its leading `:`, each `.` as `_` — and the handle
// token the call carries, so the picker subscribes to a path it knows before it
// asks and a fast answer is not lost (design D9).
#[rstest]
#[case::first_connection(
    ":1.42",
    "mbv_12_7",
    "/org/freedesktop/portal/desktop/request/1_42/mbv_12_7"
)]
#[case::later_connection(
    ":1.1234",
    "mbv_12_9",
    "/org/freedesktop/portal/desktop/request/1_1234/mbv_12_9"
)]
fn the_answer_arrives_on_the_path_the_token_derives(
    #[case] sender: &str,
    #[case] handle_token: &str,
    #[case] expected: &str,
) {
    assert_eq!(request_path(sender, handle_token), expected);
}

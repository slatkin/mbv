//! The share listener answers only the bytes of a shared track's token, with
//! byte ranges, on the address its share URL names (change
//! `add-filesystem-service` row 5.3, design D7).
//!
//! Every listener a case binds is on `127.0.0.1`, at the port the system picked,
//! and every socket wait is bounded, so a case that cannot be answered fails
//! instead of hanging.

use mbv_daemon::ShareRegistry;
use rstest::rstest;

use crate::filesystem_share::scratch::{self};

/// Contract: spec `filesystem-playback` *The share listener serves only the
/// bytes of shared tracks* — a range request answers that range, with the file's
/// content type and the size it sits in (row 5.3, design D7).
#[test]
fn a_range_request_answers_that_range() {
    let root = scratch::dir("a_range_request_answers_that_range");
    let library = scratch::files(&root, 1024);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let listener = scratch::listen(&mut registry, &library);
    let answer = listener.get_range(listener.path(), "bytes=100-199");
    assert_eq!(answer.status, 206);
    assert_eq!(answer.header("Content-Type"), Some("audio/flac"));
    assert_eq!(answer.header("Accept-Ranges"), Some("bytes"));
    assert_eq!(answer.header("Content-Range"), Some("bytes 100-199/1024"));
    let track = scratch::ramp(1024);
    assert_eq!(answer.body, &track[100..200]);
}

/// Contract: spec `filesystem-playback` *The share listener serves only the
/// bytes of shared tracks* — a token the Owner never minted and a path that is
/// no token both answer 404, with no file bytes (row 5.3, design D7). Each case
/// names its own scratch directory, so the two never build over each other.
#[rstest]
#[case(
    "/fs/00000000000000000000000000000000",
    "a_token_the_owner_never_minted_answers_404"
)]
#[case("/Artist/Album/cover.jpg", "a_path_that_is_no_token_answers_404")]
fn a_request_that_names_no_token_answers_404(#[case] path: &str, #[case] name: &str) {
    let root = scratch::dir(name);
    let library = scratch::files(&root, 0);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let listener = scratch::listen(&mut registry, &library);
    let answer = listener.get(path);
    assert_eq!(answer.status, 404);
    assert!(answer.body.is_empty(), "not found sends no body bytes");
}

/// Contract: spec `filesystem-playback` *One player does not read its answer* —
/// an answer is written off the listener thread, so a body a paused player never
/// reads does not hold the next request (row 5.3, design D7).
#[test]
fn a_second_request_is_answered_while_the_first_body_is_unread() {
    let root = scratch::dir("a_second_request_is_answered_while_the_first_body_is_unread");
    // Larger than the socket buffers, so the unread body leaves its answer
    // thread blocked in the write.
    let library = scratch::files(&root, 8 * 1024 * 1024);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let listener = scratch::listen(&mut registry, &library);
    let paused = listener.open(listener.path());
    assert_eq!(paused.status(), 200);
    let answer = listener.get_range(listener.path(), "bytes=0-15");
    assert_eq!(answer.status, 206);
    let track = scratch::ramp(16);
    assert_eq!(answer.body, track);
}

/// Contract: spec `filesystem-playback` *The share listener serves only the
/// bytes of shared tracks* — a file replaced by a symlink after its share
/// answers 404, never the bytes of the file outside its folder (row 5.3, design
/// D7).
#[test]
fn a_track_replaced_by_a_symlink_answers_404() {
    let root = scratch::dir("a_track_replaced_by_a_symlink_answers_404");
    let library = scratch::files(&root, 1024);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let listener = scratch::listen(&mut registry, &library);
    scratch::replace_track_with_link(&root, &library);
    let answer = listener.get(listener.path());
    assert_eq!(answer.status, 404);
    assert!(answer.body.is_empty(), "not found sends no body bytes");
}

/// Contract: design D7 — a body of 32768 bytes or more goes out with a
/// `Content-Length` rather than chunked, because each file answer raises
/// `tiny_http`'s chunked threshold (row 5.3).
#[test]
fn a_full_answer_above_the_chunked_threshold_carries_its_length() {
    let root = scratch::dir("a_full_answer_above_the_chunked_threshold_carries_its_length");
    let library = scratch::files(&root, 40_000);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let listener = scratch::listen(&mut registry, &library);
    let answer = listener.get(listener.path());
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("Content-Length"), Some("40000"));
    assert_eq!(answer.body.len(), 40_000);
}

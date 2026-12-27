//! Contract tests for the `KOSync` client and the `KOReader` partial-MD5 checksum:
//! the sample-offset vectors, the availability probe, and the progress get and
//! put calls. Every request goes over `MockHttp`: no test reaches a server.

use std::path::{Path, PathBuf};

use mbv_net::mock_http::MockHttp;
use mbv_opds::{
    KosyncPlace, KosyncProgress, KosyncStatus, OpdsClient, koreader_partial_md5, kosync_place,
};
use rstest::rstest;

use super::client::{BASIC_USER_SECRET, authorization_value};
use super::{error_kind, remove_dir, temp_dir};

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
const TEST_URL: &str = "http://127.0.0.1:1";

/// The MD5 of an empty input: what an empty file samples.
const EMPTY_MD5: &str = "d41d8cd98f00b204e9800998ecf8427e";

fn mock_client() -> (OpdsClient, MockHttp) {
    let http = MockHttp::new();
    let agent = http.agent();
    let client =
        OpdsClient::new(&format!("{TEST_URL}/opds"), "user", "secret").with_test_agent(agent);
    (client, http)
}

/// The `KOReader` sample pattern: byte `i` is `i % 251`, so a sample read at
/// the wrong offset, or at the wrong length, changes the digest.
fn pattern(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| u8::try_from(i % 251).unwrap_or_default())
        .collect()
}

/// A file holding `bytes` in `dir`, for one hashing vector.
fn book(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("the fixture file is written");
    path
}

#[test]
fn an_empty_file_hashes_to_the_empty_digest() {
    let dir = temp_dir("md5-empty");
    let path = book(&dir, "empty.epub", b"");

    assert_eq!(
        koreader_partial_md5(&path).expect("the file hashes"),
        EMPTY_MD5
    );
    remove_dir(&dir);
}

#[test]
fn a_file_shorter_than_one_sample_hashes_whole() {
    let dir = temp_dir("md5-short");
    let path = book(&dir, "short.epub", b"KOReader partial MD5 sample");

    assert_eq!(
        koreader_partial_md5(&path).expect("the file hashes"),
        "7f543351b12d4a38fd32f7a2b9cfa8b4"
    );
    remove_dir(&dir);
}

#[rstest]
#[case::one_sample(1024, "9ee0a0e0c0bc0f1ff29d663d1fdf0743")]
#[case::two_samples(2 * 1024, "1544ef7a46131a30cf328f55979db73d")]
#[case::five_mebibytes(5 * 1024 * 1024, "94c784935ab8dda597646e9bc916bbad")]
fn the_power_of_four_offsets_are_sampled(#[case] len: usize, #[case] expected: &str) {
    let dir = temp_dir(&format!("md5-offsets-{len}"));
    let path = book(&dir, "sample.epub", &pattern(len));

    assert_eq!(
        koreader_partial_md5(&path).expect("the file hashes"),
        expected
    );
    remove_dir(&dir);
}

#[rstest]
#[case(200, KosyncStatus::Available)]
#[case(401, KosyncStatus::Unavailable)]
#[case(404, KosyncStatus::Unavailable)]
#[case(503, KosyncStatus::Unavailable)]
fn the_probe_reports_availability(#[case] status: u16, #[case] expected: KosyncStatus) {
    let (client, http) = mock_client();
    http.respond(status, "");

    assert_eq!(client.probe_kosync(), expected);
    assert!(http.requests()[0].starts_with("GET /kosync/users/auth HTTP/1.1"));
}

#[test]
fn progress_is_read_for_a_document() {
    let (client, http) = mock_client();
    http.respond(
        200,
        r#"{"document":"9e107d9d","progress":"mbv:page:7","percentage":0.5,"device":"mbv","device_id":"dev","timestamp":42}"#,
    );

    let progress = client.get_progress("9e107d9d").expect("the record is read");

    assert_eq!(
        progress,
        Some(KosyncProgress {
            document: "9e107d9d".to_owned(),
            progress: "mbv:page:7".to_owned(),
            percentage: 0.5,
            device: "mbv".to_owned(),
            device_id: "dev".to_owned(),
            timestamp: 42,
        })
    );
    assert!(http.requests()[0].starts_with("GET /kosync/syncs/progress/9e107d9d HTTP/1.1"));
    assert_eq!(
        authorization_value(&http.requests()[0]),
        Some(BASIC_USER_SECRET)
    );
}

#[test]
fn an_unknown_document_has_no_progress() {
    let (client, http) = mock_client();
    http.respond(404, "");

    assert_eq!(
        client.get_progress("9e107d9d").expect("the lookup answers"),
        None
    );
}

/// Contract (change `add-opds-ebook-reader`, design D8; fix for PR #1166): a
/// record's `progress` token names the place another reader spells in its own
/// form — a crengine `XPointer`'s document and a page book's page, both counted
/// from one — and a token this build reads no place from names none, so its
/// percentage answers for it instead.
#[test]
fn a_record_names_the_place_its_token_spells() {
    assert_eq!(
        kosync_place("/body/DocFragment[12]/body/p[3]/text().0"),
        KosyncPlace::Chapter {
            spine_idx: 11,
            scroll_fraction: 0.0
        }
    );
    assert_eq!(kosync_place("7"), KosyncPlace::Page(6));
    assert_eq!(kosync_place("mbv:epub:5:3500"), KosyncPlace::Unnamed);
    assert_eq!(kosync_place("koreader:chapter-3"), KosyncPlace::Unnamed);
    assert_eq!(kosync_place(""), KosyncPlace::Unnamed);
}

#[test]
fn progress_is_uploaded_as_json() {
    let (client, http) = mock_client();
    http.respond(200, "{}");
    let progress = KosyncProgress {
        document: "9e107d9d".to_owned(),
        progress: "mbv:epub:5:3500".to_owned(),
        percentage: 0.42,
        device: "mbv".to_owned(),
        device_id: "dev".to_owned(),
        timestamp: 42,
    };

    client
        .put_progress(&progress)
        .expect("the record is stored");

    let request = &http.requests()[0];
    assert!(request.starts_with("PUT /kosync/syncs/progress HTTP/1.1"));
    assert!(request.contains(r#""document":"9e107d9d""#));
    assert!(request.contains(r#""progress":"mbv:epub:5:3500""#));
    assert!(request.contains(r#""percentage":0.42"#));
    assert_eq!(
        authorization_value(&http.requests()[0]),
        Some(BASIC_USER_SECRET)
    );
}

#[rstest]
#[case(400, "http")]
#[case(401, "unauthorized")]
#[case(404, "not found")]
#[case(503, "service unavailable")]
fn a_rejected_upload_is_classified(#[case] status: u16, #[case] expected: &str) {
    let (client, http) = mock_client();
    http.respond(status, "");
    let progress = KosyncProgress {
        document: "9e107d9d".to_owned(),
        progress: "mbv:page:7".to_owned(),
        percentage: 0.5,
        device: "mbv".to_owned(),
        device_id: "dev".to_owned(),
        timestamp: 42,
    };

    let error = client
        .put_progress(&progress)
        .expect_err("the upload fails");

    assert_eq!(error_kind(&error), expected);
}

/// The record the redirected-upload tests store.
fn stored_progress() -> KosyncProgress {
    KosyncProgress {
        document: "9e107d9d".to_owned(),
        progress: "mbv:epub:5:3500".to_owned(),
        percentage: 0.42,
        device: "mbv".to_owned(),
        device_id: "dev".to_owned(),
        timestamp: 42,
    }
}

/// PR #1166 review: ureq refuses a body-bearing method on a 307 or 308, so this
/// client follows the redirect itself and resends the write with its method
/// and its body instead of failing it.
#[rstest]
#[case(307)]
#[case(308)]
fn a_redirected_upload_is_resent_as_a_put(#[case] status: u16) {
    let (client, http) = mock_client();
    http.respond_redirect(status, "/kosync/syncs/progress");
    http.respond(200, "{}");

    client
        .put_progress(&stored_progress())
        .expect("the upload is resent");

    let resent = &http.requests()[1];
    assert!(resent.starts_with("PUT /kosync/syncs/progress HTTP/1.1"));
    assert!(resent.contains(r#""document":"9e107d9d""#));
}

/// PR #1166 review: ureq turns a 301, 302, or 303 into a GET, which would drop
/// the body, so this client reports the redirect instead of losing the write.
#[rstest]
#[case(301)]
#[case(302)]
#[case(303)]
fn an_upload_is_not_turned_into_a_get(#[case] status: u16) {
    let (client, http) = mock_client();
    http.respond_redirect(status, "/kosync/syncs/progress");
    http.respond(200, "{}");

    let error = client
        .put_progress(&stored_progress())
        .expect_err("the upload fails");

    assert_eq!(error_kind(&error), "http");
    assert_eq!(http.request_count(), 1);
}

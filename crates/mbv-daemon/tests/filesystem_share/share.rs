//! `ShareRegistry::share` answers a share URL for a readable audio file of a
//! current folder of the enabled Service, and refuses every other path with a
//! reason (design D7).

use std::path::Path;

use mbv_daemon::{ShareError, ShareRefusalReason, ShareRegistry};
use mbv_queue::FilesystemShare;
use rstest::rstest;

use crate::filesystem_share::scratch::{
    self, ARTWORK_FILE, ESCAPING_LINK, OUTSIDE_FILE, TRACK_PATH,
};

/// One case: the registry the case shares through, and the path its request
/// names.
struct Case {
    /// The scratch directory name, one per case.
    name: &'static str,
    /// Whether the registry holds the case's library as one of its folders.
    holds_folder: bool,
    /// Whether the Filesystem Service is enabled.
    enabled: bool,
    /// The path the request names.
    path: TrackPath,
}

/// The path a case's request names.
enum TrackPath {
    /// The audio track inside the library.
    Track,
    /// The file beside the library, climbed to with `..`.
    Climbing,
    /// The file beside the library, through a symlink inside it.
    Escaping,
    /// The album's artwork inside the library.
    Artwork,
}

impl TrackPath {
    /// The request's `path` text, resolved against the case's library.
    fn text(&self) -> String {
        match self {
            Self::Track => String::from(TRACK_PATH),
            Self::Climbing => format!("../{OUTSIDE_FILE}"),
            Self::Escaping => String::from(ESCAPING_LINK),
            Self::Artwork => String::from(ARTWORK_FILE),
        }
    }
}

impl Case {
    /// The registry the case shares through: the case's flag, holding the
    /// library folder when the case says so.
    fn registry(&self, library: &Path) -> ShareRegistry {
        let folders = if self.holds_folder {
            vec![library.to_path_buf()]
        } else {
            Vec::new()
        };
        ShareRegistry::new(folders, self.enabled)
    }
}

/// Contract: spec `filesystem-playback` *Only the local Owner shares and only
/// over its Unix socket* — the Owner shares only a readable audio file inside a
/// folder of its enabled Filesystem Service, and refuses any other path with a
/// reason and no token.
#[rstest]
#[case(
    Case {
        name: "a_climbing_path_out_of_the_folder_is_refused",
        holds_folder: true,
        enabled: true,
        path: TrackPath::Climbing,
    },
    ShareRefusalReason::OutsideLibrary
)]
#[case(
    Case {
        name: "a_symlink_out_of_the_folder_is_refused",
        holds_folder: true,
        enabled: true,
        path: TrackPath::Escaping,
    },
    ShareRefusalReason::OutsideLibrary
)]
#[case(
    Case {
        name: "a_track_of_a_folder_the_owner_does_not_hold_is_refused",
        holds_folder: false,
        enabled: true,
        path: TrackPath::Track,
    },
    ShareRefusalReason::LibraryNotAdded
)]
#[case(
    Case {
        name: "a_disabled_service_shares_nothing",
        holds_folder: true,
        enabled: false,
        path: TrackPath::Track,
    },
    ShareRefusalReason::ServiceDisabled
)]
#[case(
    Case {
        name: "an_artwork_file_is_refused",
        holds_folder: true,
        enabled: true,
        path: TrackPath::Artwork,
    },
    ShareRefusalReason::NotAudioFile
)]
fn share_refuses_a_track_it_may_not_serve(#[case] case: Case, #[case] reason: ShareRefusalReason) {
    let root = scratch::dir(case.name);
    let library = scratch::files(&root, 0);
    let mut registry = case.registry(&library);
    let result = registry.share(
        &[scratch::track(&library, &case.path.text())],
        scratch::LOOPBACK,
    );
    assert_eq!(refused_reason(result), reason);
}

/// The reason `result` was refused; a case panics when the request was served
/// or its listener could not bind instead.
fn refused_reason(result: Result<Vec<FilesystemShare>, ShareError>) -> ShareRefusalReason {
    match result {
        Err(ShareError::Refused(refusal)) => refusal.reason,
        Err(ShareError::ListenerUnavailable(error)) => {
            panic!("a refused share should bind no listener: {error}")
        }
        Ok(shares) => panic!("a refused share should answer no URL: {shares:?}"),
    }
}

/// Contract: design D7 and row 5.2 — a path already shared reuses its token, so
/// a second share of one track answers the same share URL.
#[test]
fn a_second_share_of_one_file_keeps_its_token() {
    let root = scratch::dir("a_second_share_of_one_file_keeps_its_token");
    let library = scratch::files(&root, 0);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let track = scratch::track(&library, TRACK_PATH);
    let first = registry
        .share(std::slice::from_ref(&track), scratch::LOOPBACK)
        .expect("the first share of one track");
    let second = registry
        .share(&[track], scratch::LOOPBACK)
        .expect("the second share of the same track");
    assert_eq!(first, second);
}

/// Contract: design D7 and row 5.2 — a token is 16 random bytes in hex, so the
/// share URL's last path segment is 32 lower-case hexadecimal characters.
#[test]
fn a_share_token_is_32_hex_characters() {
    let root = scratch::dir("a_share_token_is_32_hex_characters");
    let library = scratch::files(&root, 0);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let shares = registry
        .share(&[scratch::track(&library, TRACK_PATH)], scratch::LOOPBACK)
        .expect("the folder's track shares");
    let url = &shares.first().expect("one track answered one share").url;
    let token = url
        .rsplit_once('/')
        .expect("a share URL ends in its token")
        .1;
    assert!(
        token.len() == 32
            && token
                .chars()
                .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase()),
        "the token is 32 lower-case hex characters: {token}"
    );
}

/// Contract: spec `filesystem-playback` *The share listener serves only the
/// bytes of shared tracks* — a share line names its count and its address, and
/// never a token or a share URL (row 5.5, design D7).
#[test]
fn a_share_logs_its_count_and_address_and_no_token() {
    let root = scratch::dir("a_share_logs_its_count_and_address_and_no_token");
    let library = scratch::files(&root, 0);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    // `tracing` caches a callsite's interest for the whole process. A case that
    // first logs this event while the capture below is the only subscriber
    // cached it as uninteresting, and the capture then saw no line. Sharing once
    // first registers the callsite before the capture installs its subscriber.
    registry
        .share(&[scratch::track(&library, TRACK_PATH)], scratch::LOOPBACK)
        .expect("the folder's track shares before the capture");
    let url_slot = std::cell::RefCell::new(None);
    let lines = mbv_core::applog::test_support::capture_log_lines(|| {
        let shares = registry
            .share(&[scratch::track(&library, TRACK_PATH)], scratch::LOOPBACK)
            .expect("the folder's track shares");
        *url_slot.borrow_mut() = shares.first().map(|share| share.url.clone());
    });
    let url = url_slot
        .into_inner()
        .expect("the track the case shared answers one URL");
    let token = url
        .rsplit_once('/')
        .expect("a share URL ends in its token")
        .1;
    let logged: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("event=filesystem.share.shared"))
        .collect();
    let line = logged
        .first()
        .unwrap_or_else(|| panic!("no share line in {lines:?}"));
    assert!(
        !line.contains(token),
        "the share line carries no token: {line}"
    );
    assert!(line.contains("shares=1"), "{line}");
    assert!(line.contains("addr=127.0.0.1"), "{line}");
}

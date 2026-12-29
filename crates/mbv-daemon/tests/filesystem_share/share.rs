//! `ShareRegistry::share` answers a token for a readable audio file of a current
//! folder of the enabled Service, and refuses every other path with a reason
//! (design D7).

use std::path::Path;

use mbv_daemon::{ShareRefusalReason, ShareRegistry};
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
    let library = scratch::files(&root);
    let mut registry = case.registry(&library);
    let result = registry.share(&[scratch::track(&library, &case.path.text())]);
    assert_eq!(result.map_err(|refusal| refusal.reason), Err(reason));
}

/// Contract: design D7 and row 5.2 — a path already shared reuses its token, so
/// a second share of one track answers the token it already has.
#[test]
fn a_second_share_of_one_file_keeps_its_token() {
    let root = scratch::dir("a_second_share_of_one_file_keeps_its_token");
    let library = scratch::files(&root);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let track = scratch::track(&library, TRACK_PATH);
    let first = registry
        .share(std::slice::from_ref(&track))
        .expect("the first share of one track");
    let second = registry
        .share(&[track])
        .expect("the second share of the same track");
    assert_eq!(first, second);
}

/// Contract: design D7 and row 5.2 — a token is 16 random bytes in hex, so 32
/// lower-case hexadecimal characters.
#[test]
fn a_share_token_is_32_hex_characters() {
    let root = scratch::dir("a_share_token_is_32_hex_characters");
    let library = scratch::files(&root);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    let shares = registry
        .share(&[scratch::track(&library, TRACK_PATH)])
        .expect("the folder's track shares");
    let token = shares.first().expect("one track answered one share");
    assert!(
        token.len() == 32
            && token
                .chars()
                .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase()),
        "the token is 32 lower-case hex characters: {token}"
    );
}

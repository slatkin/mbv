//! `album_cover` prefers a folder image, then the first track's embedded picture.

use std::path::{Path, PathBuf};

use lofty::picture::PictureType;

use mbv_filesystem::{Cover, album_cover, embedded_picture};
use rstest::rstest;

use crate::filesystem::{fixtures, scratch};

/// The album folder one case builds.
struct Fixture {
    /// The scratch directory name, one per case.
    name: &'static str,
    /// The cover image the folder holds, when it holds one.
    image: Option<&'static str>,
    /// Whether the first track carries an embedded picture.
    embedded: bool,
}

impl Fixture {
    /// Write the case's files into `album_dir`, and return the first track.
    fn write(&self, album_dir: &Path) -> PathBuf {
        if let Some(image) = self.image {
            fixtures::image(album_dir, image);
        }
        let first_track = album_dir.join("01 First Track.wav");
        fixtures::tagged_wav(&first_track, |tag| {
            if self.embedded {
                fixtures::cover_front_picture(tag);
            }
        });
        first_track
    }
}

/// The cover one case expects.
enum Expected {
    /// The named image file in the album folder.
    Image(&'static str),
    /// The first track's own path.
    Embedded,
    /// No cover at all.
    None,
}

impl Expected {
    /// The cover this expectation names, for `album_dir` and `first_track`.
    fn cover(self, album_dir: &Path, first_track: &Path) -> Option<Cover> {
        match self {
            Self::Image(name) => Some(Cover::File(album_dir.join(name))),
            Self::Embedded => Some(Cover::Embedded(first_track.to_path_buf())),
            Self::None => None,
        }
    }
}

#[rstest]
#[case(
    Fixture {
        name: "the_folder_image_wins_over_the_embedded_picture",
        image: Some("Cover.JPG"),
        embedded: true,
    },
    Expected::Image("Cover.JPG")
)]
#[case(
    Fixture {
        name: "the_embedded_picture_answers_without_a_folder_image",
        image: None,
        embedded: true,
    },
    Expected::Embedded
)]
#[case(
    Fixture {
        name: "an_album_with_neither_has_no_cover",
        image: None,
        embedded: false,
    },
    Expected::None
)]
fn the_folder_image_wins_over_the_embedded_picture(
    #[case] fixture: Fixture,
    #[case] expected: Expected,
) {
    let album_dir = scratch::dir(fixture.name);
    let first_track = fixture.write(&album_dir);

    assert_eq!(
        album_cover(&album_dir, Some(&first_track)),
        expected.cover(&album_dir, &first_track)
    );
}

/// Contract (change `add-filesystem-service`, design D1, D4): the loader reads
/// the `CoverFront` picture first and the first picture otherwise, whatever
/// order the tag holds them in — a track that tags a back cover first still
/// answers its front cover. Each case names its own scratch directory, so the
/// two never build over each other.
#[rstest]
#[case::cover_front_first(
    "the_cover_front_picture_answers_wherever_it_sits",
    PictureType::CoverFront,
    true
)]
#[case::the_first_picture_without_a_front_cover(
    "the_first_picture_answers_without_a_front_cover",
    PictureType::CoverBack,
    false
)]
fn the_loader_reads_the_cover_front_picture_first(
    #[case] name: &str,
    #[case] second: PictureType,
    #[case] front_second: bool,
) {
    let album_dir = scratch::dir(name);
    let track = album_dir.join("01 First Track.wav");
    let (first, last) = if front_second {
        (PictureType::CoverBack, second)
    } else {
        (second, PictureType::CoverBack)
    };
    fixtures::tagged_wav(&track, |tag| {
        fixtures::picture(tag, first, FIRST_PICTURE);
        fixtures::picture(tag, last, SECOND_PICTURE);
    });

    let picture = embedded_picture(&track).expect("the track carries a picture");

    let expected = if front_second {
        SECOND_PICTURE
    } else {
        FIRST_PICTURE
    };
    assert_eq!(
        picture, expected,
        "the front cover wins, and the first picture answers without one"
    );
}

/// The two pictures the loader's test writes: the `CoverFront` one second in one
/// case, first in the other.
const FIRST_PICTURE: &[u8] = b"first picture bytes";
const SECOND_PICTURE: &[u8] = b"second picture bytes";

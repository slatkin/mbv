//! `album_cover` prefers a folder image, then the first track's embedded picture.

use std::path::{Path, PathBuf};

use mbv_filesystem::{Cover, album_cover};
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

//! An album's cover image: a folder image first, then the first track's
//! embedded picture.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;

use crate::list_folder;

/// The file stems that name a cover image, in the order they win.
const COVER_STEMS: [&str; 3] = ["cover", "folder", "front"];

/// The image extensions a cover image takes.
const COVER_EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "png"];

/// Where an album's cover image is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cover {
    /// An image file in the album folder.
    File(PathBuf),
    /// The picture embedded in the album's first track.
    Embedded(PathBuf),
}

impl Cover {
    /// The path the loader reads: the image file, or the track whose tags carry
    /// the picture. The cache key is built from it.
    #[must_use]
    pub fn path(&self) -> &Path {
        match self {
            Self::File(path) | Self::Embedded(path) => path,
        }
    }
}

/// The cover image of an album folder, or the picture in its first track.
///
/// A folder image is a file whose stem is `cover`, `folder`, or `front`, in
/// that order, in any letter case, with the extension `jpg`, `jpeg`, or `png`.
/// When the folder holds no image, a picture in the tags of `first_track`
/// answers instead. Its picture type does not change the answer, because the
/// path is all that comes back.
///
/// Only the path comes back, so no image byte is read until the loader asks.
#[must_use]
pub fn album_cover(album_dir: &Path, first_track: Option<&Path>) -> Option<Cover> {
    folder_cover(album_dir).or_else(|| first_track.and_then(embedded_cover))
}

/// The cover image file the folder holds, in stem order.
fn folder_cover(album_dir: &Path) -> Option<Cover> {
    let mut entries = list_folder(album_dir).ok()?;
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    let image = COVER_STEMS.iter().find_map(|stem| {
        entries
            .iter()
            .find(|entry| !entry.is_dir && is_cover_image(&entry.name, stem))
    })?;
    Some(Cover::File(image.path.clone()))
}

/// Whether `name` is a cover image with the stem `stem`, in any letter case.
fn is_cover_image(name: &OsStr, stem: &str) -> bool {
    let path = Path::new(name);
    let (Some(candidate), Some(extension)) = (path.file_stem(), path.extension()) else {
        return false;
    };
    candidate.eq_ignore_ascii_case(stem)
        && COVER_EXTENSIONS
            .iter()
            .any(|image| extension.eq_ignore_ascii_case(image))
}

/// The track's own path, when its tags carry a picture.
fn embedded_cover(track: &Path) -> Option<Cover> {
    let tagged = lofty::read_from_path(track).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    if tag.pictures().is_empty() {
        return None;
    }
    Some(Cover::Embedded(track.to_path_buf()))
}

/// The bytes of the picture embedded in `track`'s tags: the `CoverFront`
/// picture first, then the tag's first picture.
///
/// [`Cover::Embedded`] carries the track's path alone, so the picture the loader
/// takes is chosen here, once: a track that tags a back cover before its front
/// cover still answers its front cover, and a track with no front cover answers
/// whatever picture it holds. A read failure and a tag with no picture answer
/// `None`.
#[must_use]
pub fn embedded_picture(track: &Path) -> Option<Vec<u8>> {
    let tagged = lofty::read_from_path(track).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pictures = tag.pictures();
    let picture = pictures
        .iter()
        .find(|picture| picture.pic_type() == PictureType::CoverFront)
        .or_else(|| pictures.first())?;
    Some(picture.data().to_vec())
}

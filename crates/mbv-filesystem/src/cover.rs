//! An album's cover image: a folder image first, then the first track's
//! embedded picture.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use lofty::file::TaggedFileExt;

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

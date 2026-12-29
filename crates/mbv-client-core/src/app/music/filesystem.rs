//! The Filesystem Music reads (change `add-filesystem-service`, design D4): the
//! three folder reads a Music destination makes, each through the App's read
//! seam so a worker thread owns the disk and no test touches a path.
//!
//! An id is the row's own absolute path. `mbv-filesystem` answers ids relative
//! to the library root, which is enough inside one library; a `MusicKey` names a
//! row across every library, so the mapping here qualifies each id before the
//! row leaves the read. A row whose path is not valid UTF-8 has no id and is
//! left out, as the folder mapping leaves it out.

use crate::app::state::service_setup::FilesystemMusicReads;
use mbv_filesystem::FilesystemError;
use mbv_music_model::{MusicAlbum, MusicGroup, MusicTrack};
use std::path::Path;

/// The absolute text id of `id` under `root`, or `None` when the path is not
/// valid UTF-8.
fn abs_id(root: &Path, id: &str) -> Option<String> {
    root.join(id).to_str().map(ToOwned::to_owned)
}

/// The group rows of the library folder `root`, in the shape `levels` names.
///
/// # Errors
///
/// [`FilesystemError`] from reading the library folder itself.
pub(in crate::app) fn music_groups(
    reads: &FilesystemMusicReads,
    root: &Path,
    levels: &[String],
) -> Result<Vec<MusicGroup>, FilesystemError> {
    let rows = (reads.groups)(root, levels)?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let id = abs_id(root, &row.id)?;
            Some(MusicGroup { id, ..row })
        })
        .collect())
}

/// The album rows of the group folder `dir` (the library folder itself in the
/// album-only shape).
///
/// # Errors
///
/// [`FilesystemError`] from reading `dir`.
pub(in crate::app) fn music_albums(
    reads: &FilesystemMusicReads,
    root: &Path,
    dir: &Path,
) -> Result<Vec<MusicAlbum>, FilesystemError> {
    let rows = (reads.albums)(root, dir)?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let id = abs_id(root, &row.id)?;
            Some(MusicAlbum { id, ..row })
        })
        .collect())
}

/// The track rows of the album folder `album`, in disc and then track order.
/// `album` is the row's own absolute path, so the read names the folder it
/// lists; `root` stays the library folder the read re-keys against.
///
/// # Errors
///
/// [`FilesystemError`] from reading `album` itself.
pub(in crate::app) fn album_tracks(
    reads: &FilesystemMusicReads,
    root: &Path,
    album: &str,
) -> Result<Vec<MusicTrack>, FilesystemError> {
    let rows = (reads.tracks)(root, &root.join(album))?;
    let Some(album_id) = abs_id(root, album) else {
        return Ok(Vec::new());
    };
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let id = abs_id(root, &row.id)?;
            Some(MusicTrack {
                id,
                album_id: album_id.clone(),
                ..row
            })
        })
        .collect())
}

/// This machine's Filesystem label (change `add-filesystem-service`, design D4,
/// D5), read once per process: every Filesystem queue item carries the origin
/// that minted it, and the row art compares an item's origin with this label on
/// each paint, so the machine-id read must not run there.
#[must_use]
pub fn this_machine() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| mbv_filesystem::this_machine().as_str().to_owned())
}

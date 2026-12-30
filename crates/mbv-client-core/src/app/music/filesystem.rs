//! The Filesystem Music reads (change `add-filesystem-service`, design D4): the
//! three folder reads a Music destination makes, each through the App's read
//! seam so a worker thread owns the disk and no test touches a path.
//!
//! An id is the row's own absolute path. `mbv-filesystem` answers ids relative
//! to the library root, which is enough inside one library; a `MusicKey` names a
//! row across every library, so the mapping here qualifies each id before the
//! row leaves the read. A row whose path is not valid UTF-8 has no id and is
//! left out, as the folder mapping leaves it out.

use crate::app::music::fetch::{MAX_LEVEL_ALBUM_LISTINGS, fetch_bounded};
use crate::app::state::service_setup::FilesystemMusicReads;
use mbv_filesystem::FilesystemError;
use mbv_music_model::{MusicAlbum, MusicGroup, MusicTrack};
use mbv_queue::{FilesystemQueueItem, QueueItem};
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
    mbv_filesystem::this_machine_str()
}

/// The queue block one Filesystem play or enqueue reads (change
/// `add-filesystem-service`, task 8.6, design D11): the albums' tracks as this
/// machine's queue items, in the caller's album order and then in disc and
/// track order, and where a named track starts.
#[derive(Debug)]
pub struct QueueBlock {
    /// The block's items, in queue order and unshuffled, so the caller alone
    /// decides the order the queue takes.
    pub(in crate::app) items: Vec<QueueItem>,
    /// The slot the target's named track sits at, or `None` when the target
    /// named none, or named one the album folders no longer hold.
    pub(in crate::app) start_idx: Option<usize>,
    /// Whether the caller named one track rather than albums: the play then
    /// keeps album order, so no shuffle reorders it (design D12).
    pub(in crate::app) names_track: bool,
}

/// Build the queue block of `albums`, in the caller's album order (change
/// `add-filesystem-service`, task 8.6, design D11).
///
/// One album folder is listed with one disc level, which is what
/// [`album_tracks`] reads, so a multi-disc album's tracks follow their disc
/// tags. `start_track` is the absolute path of a row id: an item's `path` is
/// relative to the library and a row id is that path qualified, so both name
/// the same track.
///
/// # Errors
///
/// [`FilesystemError`] from reading an album folder. The whole block fails, so
/// a play never starts on a partial album.
pub(in crate::app) fn queue_block(
    reads: &FilesystemMusicReads,
    root: &Path,
    library: &str,
    origin: &str,
    albums: &[String],
    start_track: Option<&str>,
) -> Result<QueueBlock, FilesystemError> {
    let album_rows = fetch_bounded(albums, MAX_LEVEL_ALBUM_LISTINGS, |album| {
        queue_items(reads, root, library, origin, album)
    });
    let mut items = Vec::new();
    let mut start_idx = None;
    for rows in album_rows {
        let rows = rows?;
        if let Some(track_id) = start_track
            && let Some(offset) = rows
                .iter()
                .position(|row| is_track(root, &row.path, track_id))
        {
            start_idx = Some(items.len() + offset);
        }
        items.extend(
            rows.into_iter()
                .map(|row| QueueItem::Filesystem(Box::new(row))),
        );
    }
    if start_track.is_some() && start_idx.is_none() {
        tracing::info!(
            name: "music.filesystem_track.missing",
            target: "music",
            library,
            albums = ?albums,
            "the album folders do not hold the named track, so the block names no start slot"
        );
    }
    Ok(QueueBlock {
        items,
        start_idx,
        names_track: start_track.is_some(),
    })
}

/// One directory's immediate sub-folders, audio tracks (with ids qualified to
/// absolute paths), and resolved cover image for plain folder view (change
/// `add-filesystem-service`, task 8.9).
///
/// # Errors
///
/// [`FilesystemError`] from reading `dir`.
pub(in crate::app) fn folder_entries(
    reads: &FilesystemMusicReads,
    root: &Path,
    dir: &Path,
) -> Result<(mbv_filesystem::FolderListing, Option<mbv_filesystem::Cover>), FilesystemError> {
    let raw = (reads.folder_entries)(root, dir)?;
    let folders = raw
        .folders
        .into_iter()
        .filter_map(|branch| {
            let id = abs_id(root, &branch.id)?;
            Some(mbv_filesystem::FolderBranch {
                id,
                name: branch.name,
            })
        })
        .collect();
    let dir_id = dir.to_str().unwrap_or_default().to_owned();
    let tracks: Vec<MusicTrack> = raw
        .tracks
        .into_iter()
        .filter_map(|track| {
            let id = abs_id(root, &track.id)?;
            Some(MusicTrack {
                id,
                album_id: dir_id.clone(),
                ..track
            })
        })
        .collect();
    let first_track = tracks.first().map(|track| Path::new(&track.id));
    let cover = (reads.covers)(dir, first_track);
    Ok((mbv_filesystem::FolderListing { folders, tracks }, cover))
}

/// Build the queue block for a folder branch in plain folder view by
/// recursively collecting audio tracks under `dir` in tree order (change
/// `add-filesystem-service`, task 8.10).
///
/// # Errors
///
/// [`FilesystemError`] from reading `dir`.
pub(in crate::app) fn folder_queue_block(
    reads: &FilesystemMusicReads,
    root: &Path,
    library: &str,
    origin: &str,
    dir: &Path,
    start_track: Option<&str>,
) -> Result<QueueBlock, FilesystemError> {
    let rows = (reads.folder_tracks)(root, dir)?;
    let mut items = Vec::with_capacity(rows.len());
    let mut start_idx = None;
    for row in rows {
        if start_idx.is_none()
            && let Some(track_id) = start_track
            && is_track(root, &row.id, track_id)
        {
            start_idx = Some(items.len());
        }
        let album = Path::new(&row.album_id)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let extension = extension(&row.id);
        items.push(QueueItem::Filesystem(Box::new(FilesystemQueueItem {
            origin: origin.to_owned(),
            library: library.to_owned(),
            path: row.id,
            title: row.title,
            artist: row.artist,
            album,
            duration_secs: (row.duration_secs > 0).then_some(row.duration_secs),
            extension,
            share: None,
        })));
    }
    Ok(QueueBlock {
        items,
        start_idx,
        names_track: start_track.is_some(),
    })
}

/// The queue items of one album folder: its tracks in disc and track order, each
/// an item of `origin` with no share, so the machine that holds the file plays
/// it from its own disk (design D5).
///
/// # Errors
///
/// [`FilesystemError`] from reading `album`.
fn queue_items(
    reads: &FilesystemMusicReads,
    root: &Path,
    library: &str,
    origin: &str,
    album: &str,
) -> Result<Vec<FilesystemQueueItem>, FilesystemError> {
    let album_name = Path::new(album)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned();
    let rows = (reads.tracks)(root, &root.join(album))?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let extension = extension(&row.id);
            FilesystemQueueItem {
                origin: origin.to_owned(),
                library: library.to_owned(),
                path: row.id,
                title: row.title,
                artist: row.artist,
                album: album_name.clone(),
                // A folder read reports no length as zero, and a queued item
                // reports a length the file gave or none at all.
                duration_secs: (row.duration_secs > 0).then_some(row.duration_secs),
                extension,
                share: None,
            }
        })
        .collect())
}

/// Whether the item's library-relative `path` is the row id `track_id`, which
/// is that path qualified with the library folder.
fn is_track(root: &Path, path: &str, track_id: &str) -> bool {
    root.join(path).to_str() == Some(track_id)
}

/// The lower-case file extension of the track `path`, which the Cast output
/// maps to the receiver's content type.
fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default()
}

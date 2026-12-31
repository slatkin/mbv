//! The mapping of a library's folders to the Service-neutral Music rows.
//!
//! It holds the group, album, and track rows of the folder view, the
//! no-sub-folder group rule, the disc sub-folders of an album, and the order the
//! rows are listed in (design D1).
//!
//! A group or album row is a sub-folder of the level above it, and a track row
//! is an audio file of an album folder (spec `filesystem-music-library`,
//! *Albums, groups, and tracks come from folders*). Every id is the row's path
//! relative to the library root with `/` between its components, so a Filesystem
//! id never takes the shape of a Service's own ids (design D1). An id is text,
//! so an entry whose name is not valid UTF-8 has no row.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use mbv_music_model::{MusicAlbum, MusicGroup, MusicTrack};

use crate::audio::is_audio;
use crate::error::FilesystemError;
use crate::folder::{Entry, list_folder};
use crate::track::read_track;

/// The group rows of the library at `root`.
///
/// `levels` is the `[filesystem.music] levels` list. `["album"]` is the
/// album-only shape, whose folders are the albums of one implicit group, so it
/// answers no group row; any other list is the group shape, as the parser
/// answers for an unsupported one (spec *The folder shape comes from the
/// Filesystem levels setting*). The album-only shape's implicit group is the
/// library folder itself, which is no sub-folder of the level above it, so the
/// caller that browses it names that row.
///
/// At the group level a folder that holds no sub-folder is not a group: it has
/// no album to open, so it is left out.
///
/// A group folder that cannot be read is logged and left out, so one unreadable
/// folder does not fail the listing of the others.
///
/// # Errors
///
/// [`FilesystemError`] from reading the library folder itself.
pub fn music_groups(root: &Path, levels: &[String]) -> Result<Vec<MusicGroup>, FilesystemError> {
    if is_album_only(levels) {
        return Ok(Vec::new());
    }
    let mut groups = Vec::new();
    for entry in sub_folders(root)? {
        let Some((id, name)) = text_entry(root, &entry) else {
            continue;
        };
        let sub_folder_count = match list_folder(&entry.path) {
            Ok(entries) => entries.into_iter().filter(|child| child.is_dir).count(),
            Err(error) => {
                tracing::warn!(
                    name: "filesystem.music.group.read_failed",
                    target: "filesystem",
                    path = %entry.path.display(),
                    error = %error,
                    "reading a group's folders failed; leaving the group out"
                );
                continue;
            }
        };
        if sub_folder_count == 0 {
            continue;
        }
        groups.push(MusicGroup {
            id,
            name,
            child_count: Some(count(sub_folder_count)),
        });
    }
    Ok(groups)
}

/// The album rows of the sub-folders of `dir`.
///
/// One group folder's sub-folders are its albums, and so are the library root's
/// in the album-only shape. A row carries the folder's name and no artist, no
/// year, and no cover id: one directory read names no album artist, and the
/// artwork site reads the folder's image and then the embedded picture of the
/// first track ([`crate::album_cover`]).
///
/// # Errors
///
/// [`FilesystemError`] from reading `dir`.
pub fn music_albums(root: &Path, dir: &Path) -> Result<Vec<MusicAlbum>, FilesystemError> {
    let albums = sub_folders(dir)?
        .into_iter()
        .filter_map(|entry| text_entry(root, &entry))
        .map(|(id, name)| MusicAlbum {
            id,
            name,
            artist: String::new(),
            artist_refs: Vec::new(),
            year: 0,
            child_count: None,
            cover_id: None,
        })
        .collect();
    Ok(albums)
}

/// The tracks of the album folder `album`, in disc and then track order.
///
/// The album's tracks are the audio files of `album` itself and of its
/// immediate sub-folders, which are its disc folders: one level, never more. A
/// track's disc is its own disc tag, and a track with no tag takes the position
/// of the folder that holds it, the album folder first. Tracks with no track
/// number follow the numbered tracks of their disc, in file name order (spec
/// *Track facts come from the file tags*).
///
/// A disc folder that cannot be read is logged and its tracks left out, so one
/// unreadable disc does not discard the other discs.
///
/// # Errors
///
/// [`FilesystemError`] from reading `album` itself.
pub fn album_tracks(root: &Path, album: &Path) -> Result<Vec<MusicTrack>, FilesystemError> {
    let Some(album_id) = id(root, album) else {
        log_not_text(album);
        return Ok(Vec::new());
    };
    let mut files = Vec::new();
    let mut discs = Vec::new();
    for entry in list_folder(album)? {
        if entry.is_dir {
            discs.push(entry);
        } else if is_audio(&entry.path) {
            files.push(entry);
        }
    }
    discs.sort_by(|left, right| left.name.cmp(&right.name));
    let mut rows = Vec::new();
    push_rows(&mut rows, root, &album_id, 0, files);
    for (position, disc) in discs.into_iter().enumerate() {
        let folder_disc = count(position.saturating_add(1));
        match audio_files(&disc.path) {
            Ok(files) => push_rows(&mut rows, root, &album_id, folder_disc, files),
            Err(error) => tracing::warn!(
                name: "filesystem.music.disc.read_failed",
                target: "filesystem",
                path = %disc.path.display(),
                error = %error,
                "reading a disc folder failed; leaving its tracks out"
            ),
        }
    }
    rows.sort_by(|left, right| left.key().cmp(&right.key()));
    Ok(rows.into_iter().map(|row| row.track).collect())
}

/// One sub-folder branch in plain folder view (spec `filesystem-music-library`,
/// *Plain folder view shows folders as top-level branches in the tree*).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderBranch {
    /// Path relative to the library root, with `/` separators.
    pub id: String,
    /// Folder display name (the last path component).
    pub name: String,
}

/// Immediate contents of one directory in plain folder view: sorted non-hidden
/// sub-folders and sorted immediate audio tracks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderListing {
    /// Immediate sub-folders in name order.
    pub folders: Vec<FolderBranch>,
    /// Immediate audio tracks in disc, track number, and file name order.
    pub tracks: Vec<MusicTrack>,
}

/// List one folder's immediate non-hidden sub-folders and audio tracks without
/// recursing (change `add-filesystem-service`, design D1).
///
/// # Errors
///
/// [`FilesystemError`] from reading `dir`.
pub fn folder_entries(root: &Path, dir: &Path) -> Result<FolderListing, FilesystemError> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in list_folder(dir)? {
        if entry.is_dir {
            dirs.push(entry);
        } else if is_audio(&entry.path) {
            files.push(entry);
        }
    }
    dirs.sort_by(|left, right| left.name.cmp(&right.name));
    let folders = dirs
        .iter()
        .filter_map(|entry| text_entry(root, entry))
        .map(|(id, name)| FolderBranch { id, name })
        .collect();
    let folder_id = id(root, dir).unwrap_or_default();
    let mut rows = Vec::new();
    push_rows(&mut rows, root, &folder_id, 0, files);
    rows.sort_by(|left, right| left.key().cmp(&right.key()));
    let tracks = rows.into_iter().map(|row| row.track).collect();
    Ok(FolderListing { folders, tracks })
}

/// Recursively collect all audio tracks under `dir` in tree order (immediate
/// tracks followed by each sub-folder's tracks in name order), tracking
/// canonical directory paths so symlink loops terminate without repeating
/// tracks (change `add-filesystem-service`, design D1).
///
/// # Errors
///
/// [`FilesystemError`] from reading `dir` itself. An unreadable nested
/// sub-folder is logged and skipped so the remaining sub-folders still play.
pub fn folder_tracks(root: &Path, dir: &Path) -> Result<Vec<MusicTrack>, FilesystemError> {
    let mut visited = HashSet::new();
    let mut tracks = Vec::new();
    collect_folder_tracks(root, dir, &mut visited, &mut tracks)?;
    Ok(tracks)
}

fn collect_folder_tracks(
    root: &Path,
    dir: &Path,
    visited: &mut HashSet<PathBuf>,
    out: &mut Vec<MusicTrack>,
) -> Result<(), FilesystemError> {
    let key = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !visited.insert(key) {
        return Ok(());
    }
    let listing = folder_entries(root, dir)?;
    out.extend(listing.tracks);
    for folder in listing.folders {
        let child = root.join(&folder.id);
        if let Err(error) = collect_folder_tracks(root, &child, visited, out) {
            tracing::warn!(
                name: "filesystem.music.folder.read_failed",
                target: "filesystem",
                path = %child.display(),
                error = %error,
                "reading a nested folder failed; skipping it"
            );
        }
    }
    Ok(())
}

/// Push the track rows of the audio files `files`, whose disc is `folder_disc`
/// when a file's tags name none.
fn push_rows(
    rows: &mut Vec<Row>,
    root: &Path,
    album_id: &str,
    folder_disc: u32,
    files: Vec<Entry>,
) {
    rows.extend(
        files
            .into_iter()
            .filter_map(|entry| row(root, album_id, folder_disc, &entry)),
    );
}

/// The track row of one audio file of `folder`, whose disc is `folder_disc`
/// when the file's tags name none, or `None` when the file has no text id.
fn row(root: &Path, album_id: &str, folder_disc: u32, entry: &Entry) -> Option<Row> {
    let (id, name) = text_entry(root, entry)?;
    let facts = read_track(&entry.path);
    let number = facts.track;
    Some(Row {
        unnumbered: number.is_none(),
        name,
        track: MusicTrack {
            id,
            title: facts.title,
            album_id: album_id.to_owned(),
            disc: facts.disc.unwrap_or(folder_disc),
            number: number.unwrap_or(0),
            duration_secs: facts.duration.map_or(0, |duration| duration.as_secs()),
            artist: facts.artist.unwrap_or_default(),
        },
    })
}

/// One track row, with the parts its album sorts it by.
struct Row {
    /// Whether the file's tags name no track number, so the row follows the
    /// numbered rows of its disc.
    unnumbered: bool,
    /// The file name, the order of the unnumbered rows of one disc.
    name: String,
    /// The row itself.
    track: MusicTrack,
}

impl Row {
    /// The order of an album's rows: disc, then the numbered rows before the
    /// unnumbered ones, then the track number, then the file name.
    fn key(&self) -> (u32, bool, u32, &str) {
        (
            self.track.disc,
            self.unnumbered,
            self.track.number,
            self.name.as_str(),
        )
    }
}

/// The sub-folders of `dir`, in file name order.
///
/// One directory read promises no order, so the folders of a level and the disc
/// folders of an album follow the names the user sees.
fn sub_folders(dir: &Path) -> Result<Vec<Entry>, FilesystemError> {
    let mut entries: Vec<Entry> = list_folder(dir)?
        .into_iter()
        .filter(|entry| entry.is_dir)
        .collect();
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(entries)
}

/// The audio files of `dir`, as [`is_audio`] judges them by extension alone.
fn audio_files(dir: &Path) -> Result<Vec<Entry>, FilesystemError> {
    Ok(list_folder(dir)?
        .into_iter()
        .filter(|entry| !entry.is_dir && is_audio(&entry.path))
        .collect())
}

/// Whether `levels` names the album-only shape, `["album"]`.
fn is_album_only(levels: &[String]) -> bool {
    matches!(levels, [only] if only == "album")
}

/// The id of `path`: its text relative to the library root, with `/` between
/// the components, or `None` when a component is not valid UTF-8. A path
/// outside the root answers its own text.
fn id(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_str().map(ToOwned::to_owned))
        .collect::<Option<Vec<String>>>()
        .map(|components| components.join("/"))
}

/// The id and name of `entry`, or `None` when a name on its path is not valid
/// UTF-8: an id is text (design D1), so the entry has no row.
fn text_entry(root: &Path, entry: &Entry) -> Option<(String, String)> {
    if let (Some(id), Some(name)) = (id(root, &entry.path), entry.name.to_str()) {
        Some((id, name.to_owned()))
    } else {
        log_not_text(&entry.path);
        None
    }
}

/// Log one entry that is left out because its name is not valid UTF-8.
fn log_not_text(path: &Path) {
    tracing::warn!(
        name: "filesystem.music.name_not_utf8",
        target: "filesystem",
        path = %path.display(),
        "a name is not valid UTF-8; leaving the entry out"
    );
}

/// One count as a row's `u32`, saturating where a folder holds more than one.
fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

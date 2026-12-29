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
//! id never takes the shape of a Service's own ids (design D1).

use std::ffi::{OsStr, OsString};
use std::path::Path;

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
/// # Errors
///
/// [`FilesystemError`] from reading the library folder or one of its folders.
pub fn music_groups(root: &Path, levels: &[String]) -> Result<Vec<MusicGroup>, FilesystemError> {
    if is_album_only(levels) {
        return Ok(Vec::new());
    }
    let mut groups = Vec::new();
    for entry in sub_folders(root)? {
        let albums = sub_folders(&entry.path)?;
        if albums.is_empty() {
            continue;
        }
        groups.push(MusicGroup {
            id: id(root, &entry.path),
            name: entry.name.to_string_lossy().into_owned(),
            child_count: Some(count(albums.len())),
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
        .map(|entry| MusicAlbum {
            id: id(root, &entry.path),
            name: entry.name.to_string_lossy().into_owned(),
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
/// # Errors
///
/// [`FilesystemError`] from reading `album` or one of its disc folders.
pub fn album_tracks(root: &Path, album: &Path) -> Result<Vec<MusicTrack>, FilesystemError> {
    let album_id = id(root, album);
    let folders = std::iter::once(album.to_path_buf())
        .chain(sub_folders(album)?.into_iter().map(|entry| entry.path));
    let mut rows = Vec::new();
    for (position, folder) in folders.enumerate() {
        for entry in audio_files(&folder)? {
            rows.push(row(root, &album_id, count(position), entry));
        }
    }
    rows.sort_by(|left, right| left.key().cmp(&right.key()));
    Ok(rows.into_iter().map(|row| row.track).collect())
}

/// The track row of one audio file of `folder`, whose disc is `folder_disc`
/// when the file's tags name none.
fn row(root: &Path, album_id: &str, folder_disc: u32, entry: Entry) -> Row {
    let facts = read_track(&entry.path);
    let number = facts.track;
    Row {
        unnumbered: number.is_none(),
        name: entry.name,
        track: MusicTrack {
            id: id(root, &entry.path),
            title: facts.title,
            album_id: album_id.to_owned(),
            disc: facts.disc.unwrap_or(folder_disc),
            number: number.unwrap_or(0),
            duration_secs: facts.duration.map_or(0, |duration| duration.as_secs()),
            artist: facts.artist.unwrap_or_default(),
        },
    }
}

/// One track row, with the parts its album sorts it by.
struct Row {
    /// Whether the file's tags name no track number, so the row follows the
    /// numbered rows of its disc.
    unnumbered: bool,
    /// The file name, the order of the unnumbered rows of one disc.
    name: OsString,
    /// The row itself.
    track: MusicTrack,
}

impl Row {
    /// The order of an album's rows: disc, then the numbered rows before the
    /// unnumbered ones, then the track number, then the file name.
    fn key(&self) -> (u32, bool, u32, &OsStr) {
        (
            self.track.disc,
            self.unnumbered,
            self.track.number,
            &self.name,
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
/// the components. A path outside the root answers its own text.
fn id(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<String>>()
        .join("/")
}

/// One count as a row's `u32`, saturating where a folder holds more than one.
fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

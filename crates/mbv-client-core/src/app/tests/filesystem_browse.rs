//! The Filesystem Music browse reads (change `add-filesystem-service`, task
//! 8.2): the rows a failed album refresh keeps. The artist vote the level fill
//! resolves lives in `app::music::tests::filesystem`.
//!
//! Every read runs through the App's `FilesystemMusicReads` seam, so these tests
//! answer with the rows they name and no test reads a path.

use super::filesystem_startup::app_with_folders;
use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::app_struct::FilesystemMusic;
use crate::app::state::service_setup::FilesystemMusicReads;
use mbv_filesystem::FilesystemError;
use mbv_music_model::MusicService;
use mbv_music_model::{MusicAlbum, MusicGroup, MusicKey, MusicLibraryRef, MusicTrack};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// The one readable folder these tests browse.
const ROOT: &str = "/music";

/// The library identity of [`ROOT`].
fn library() -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: ROOT.to_owned(),
    }
}

/// One track row naming `artist`, as the folder mapping answers it.
fn track_row(id: &str, artist: &str) -> MusicTrack {
    MusicTrack {
        id: id.to_owned(),
        title: id.to_owned(),
        album_id: String::new(),
        disc: 1,
        number: 1,
        duration_secs: 0,
        artist: artist.to_owned(),
    }
}

/// Contract (spec `filesystem-music-library` *Refresh rereads the shown
/// content*): a failed album reread keeps the rows the cache holds, so a
/// refresh never blanks a painted tracklist.
#[test]
fn a_failed_refresh_keeps_the_held_track_rows() {
    let mut app = app_with_folders(&[ROOT], &[true]);
    let answers = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&answers);
    app.filesystem_music = FilesystemMusic::new(FilesystemMusicReads {
        groups: Arc::new(|_root: &Path, _levels: &[String]| Ok(Vec::new())),
        albums: Arc::new(|_root: &Path, _dir: &Path| Ok(Vec::<MusicAlbum>::new())),
        tracks: Arc::new(move |_root: &Path, _album: &Path| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                return Ok(vec![track_row("one", "De La Soul")]);
            }
            Err(FilesystemError::NotFound)
        }),
        covers: Arc::new(|_album: &Path, _first_track: Option<&Path>| None),
        ..FilesystemMusicReads::nothing()
    });
    let album = format!("{ROOT}/First Album");
    let key = MusicKey {
        service: MusicService::Filesystem,
        id: album.clone(),
    };

    app.music_fetch_album_tracks(&library(), &album);
    land_music_event(&mut app);
    assert_eq!(
        app.music_album_tracks(&key).len(),
        1,
        "the first read lands its rows"
    );

    app.music_refetch_album_tracks(&library(), &album);
    land_music_event(&mut app);

    let held = app.music_album_tracks(&key);
    assert_eq!(held.len(), 1, "the failed reread keeps the rows it held");
    assert_eq!(held[0].title, "one", "the held row is the one it read");
    assert!(
        app.music_album_landed(&key),
        "the album still counts as landed after a failed reread"
    );
    assert_eq!(
        app.newest_toast_text(),
        "Refresh failed",
        "the failed refresh reports itself with a toast"
    );
    assert_eq!(
        app.newest_toast_severity(),
        ToastSeverity::Error,
        "the refresh failure toast is an error toast"
    );
}

/// Contract (spec `filesystem-music-library` *Refresh rereads the shown
/// content*; PR 1174 review): a failed group reread started by Refresh keeps
/// the group rows the cache holds and reports the failure with an error toast.
#[test]
fn a_failed_group_refresh_keeps_the_held_groups_and_flashes() {
    let mut app = app_with_folders(&[ROOT], &[true]);
    let answers = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&answers);
    app.filesystem_music = FilesystemMusic::new(FilesystemMusicReads {
        groups: Arc::new(move |_root: &Path, _levels: &[String]| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                return Ok(vec![MusicGroup {
                    id: format!("{ROOT}/Rock"),
                    name: "Rock".to_owned(),
                    child_count: None,
                }]);
            }
            Err(FilesystemError::NotFound)
        }),
        albums: Arc::new(|_root: &Path, _dir: &Path| Ok(Vec::<MusicAlbum>::new())),
        tracks: Arc::new(|_root: &Path, _album: &Path| Ok(Vec::<MusicTrack>::new())),
        covers: Arc::new(|_album: &Path, _first_track: Option<&Path>| None),
        ..FilesystemMusicReads::nothing()
    });

    app.music_fetch_groups(&library());
    land_music_event(&mut app);
    assert_eq!(
        app.filesystem_music.groups(ROOT).map(<[MusicGroup]>::len),
        Some(1),
        "the first read lands its groups"
    );

    app.music_refetch_groups(&library());
    land_music_event(&mut app);

    let held = app
        .filesystem_music
        .groups(ROOT)
        .expect("the failed reread keeps the groups it held");
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].name, "Rock");
    assert_eq!(app.newest_toast_text(), "Refresh failed");
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
}

/// Contract (spec `filesystem-music-library` *Refresh rereads the shown
/// content*; change `add-filesystem-service`, design D4): a failed album read
/// is not retried by the next frame, so a hard failure never re-reads on every
/// paint, and a refresh of the album clears the failure and reads again.
#[test]
fn a_failed_album_read_is_not_retried_until_its_refresh() {
    let mut app = app_with_folders(&[ROOT], &[true]);
    app.filesystem_music = FilesystemMusic::new(FilesystemMusicReads {
        groups: Arc::new(|_root: &Path, _levels: &[String]| Ok(Vec::new())),
        albums: Arc::new(|_root: &Path, _dir: &Path| Ok(Vec::<MusicAlbum>::new())),
        tracks: Arc::new(|_root: &Path, _album: &Path| Err(FilesystemError::NotFound)),
        covers: Arc::new(|_album: &Path, _first_track: Option<&Path>| None),
        ..FilesystemMusicReads::nothing()
    });
    let album = format!("{ROOT}/First Album");

    app.music_fetch_album_tracks(&library(), &album);
    land_music_event(&mut app);
    assert!(
        app.newest_toast_text().is_empty(),
        "a failed first read flashes no refresh toast"
    );
    app.music_fetch_album_tracks(&library(), &album);
    assert!(
        !app.filesystem_music.is_loading(&album),
        "the frame after a failed read starts no second read"
    );

    app.music_refetch_album_tracks(&library(), &album);
    assert!(
        app.filesystem_music.is_loading(&album),
        "the refresh clears the failure and reads the folder again"
    );
}

/// Land the one Filesystem read the worker sent on the shared library channel.
fn land_music_event(app: &mut App) {
    let event = app
        .channels
        .lib_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the read lands on the shared library channel");
    app.handle_lib_event(event, None);
}

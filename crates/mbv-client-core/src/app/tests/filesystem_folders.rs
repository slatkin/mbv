//! The Filesystem folder add and remove intents (change
//! `add-filesystem-service`, task 7.4, design D3): the pick the shell answers,
//! the duplicate it drops, the save with the revision raised, the folder reread,
//! and the Home the removed folder's tab becomes.
//!
//! Nothing here touches a disk: the folder read is the mocked seam the startup
//! tests install, and the configuration is written into the test's own state
//! directory.

use super::filesystem_startup::app_with_folders;
use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::music::music_level_key;
use crate::app::state::app_struct::LevelFillState;
use crate::forms::LAYOUT_ALBUM_ONLY;
use mbv_config::Service;
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::{MusicLibraryRef, MusicService};
use mbv_queue::ServiceKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::mpsc::TryRecvError;

/// Replace the local-Owner signal seam with one that records each revision it
/// carries, so no stubbed path reaches a real Owner's control socket.
fn record_owner_signals(app: &mut App) -> mpsc::Receiver<u64> {
    let (tx, rx) = mpsc::channel();
    app.filesystem_setup_signal = Box::new(move |revision| {
        tx.send(revision)
            .expect("the test holds the signal receiver");
        Ok(())
    });
    rx
}

/// Turn `app`'s Filesystem Service off, so the edits below arrive on a stale
/// page: its Add, Remove, and Library layout pick paint inactive.
fn disable_filesystem_service(app: &mut App) {
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Filesystem, false);
}

/// The saved Library layout of `app`'s `[filesystem.music]` table.
fn saved_levels(app: &App) -> Vec<String> {
    app.config.lock().unwrap().filesystem.music.levels.clone()
}

/// The saved folder list of `app`.
fn saved_folders(app: &App) -> Vec<PathBuf> {
    app.config.lock().unwrap().filesystem.folders.clone()
}

/// The saved revision of `app`'s `[filesystem]` table.
fn saved_revision(app: &App) -> u64 {
    app.config.lock().unwrap().filesystem.revision
}

/// Contract (spec `filesystem-service` *The user adds a folder with the desktop
/// folder picker*, change `add-filesystem-service` task 7.4, design D3): the
/// picked folder is saved with the revision raised, its status is read at once,
/// and the local Owner is told on the revision just written.
#[test]
fn a_picked_folder_is_saved_and_reread() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&[], &[true]);
    let signals = record_owner_signals(&mut app);

    app.add_filesystem_folder(Some(PathBuf::from("/music")));

    assert_eq!(saved_folders(&app), vec![PathBuf::from("/music")]);
    assert_eq!(saved_revision(&app), 1);
    assert!(
        app.setup.filesystem_folder_rx.is_some(),
        "adding a folder reads the list again"
    );
    assert_eq!(signals.try_recv(), Ok(1));
    app.drain_startup_workers();
    assert_eq!(app.filesystem_runtime.gate.state, ServiceState::Ready);
}

/// Contract (spec `filesystem-service` *The user adds a folder with the desktop
/// folder picker*, scenario *The folder is already added*, change
/// `add-filesystem-service` task 7.4, design D3): the same folder picked again
/// changes nothing — one trailing `/` is trimmed before the comparison — so
/// nothing is saved, read, or signalled.
#[test]
fn a_duplicate_pick_changes_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    let signals = record_owner_signals(&mut app);

    app.add_filesystem_folder(Some(PathBuf::from("/music/")));

    assert_eq!(saved_folders(&app), vec![PathBuf::from("/music")]);
    assert_eq!(saved_revision(&app), 0);
    assert!(app.setup.filesystem_folder_rx.is_none());
    assert_eq!(signals.try_recv(), Err(TryRecvError::Empty));
}

/// Contract (spec `filesystem-service` *The user adds a folder with the desktop
/// folder picker*, scenario *The user cancels the picker*, change
/// `add-filesystem-service` task 7.4, design D3): a cancelled pick answers no
/// path, and the folder list, the revision, the read, and the Owner signal stay
/// as they were.
#[test]
fn a_cancelled_pick_changes_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    let signals = record_owner_signals(&mut app);

    app.add_filesystem_folder(None);

    assert_eq!(saved_folders(&app), vec![PathBuf::from("/music")]);
    assert_eq!(saved_revision(&app), 0);
    assert!(app.setup.filesystem_folder_rx.is_none());
    assert_eq!(signals.try_recv(), Err(TryRecvError::Empty));
}

/// Contract (spec `filesystem-service` *The user removes a folder from the
/// Filesystem page*, change `add-filesystem-service` task 7.4, design D3):
/// removing the folder whose tab is selected leaves Home selected, saves the
/// remaining folder with the revision raised, and tells the local Owner, so no
/// destination outlives the folder it browsed.
#[test]
fn removing_the_selected_folder_normalizes_to_home() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music", "/other"], &[true, true]);
    let signals = record_owner_signals(&mut app);
    app.tab = TabSelection::library(ServiceKind::Filesystem, 0);

    app.remove_filesystem_folder(Path::new("/music"));

    assert_eq!(app.tab, TabSelection::Home);
    assert_eq!(saved_folders(&app), vec![PathBuf::from("/other")]);
    assert_eq!(saved_revision(&app), 1);
    assert_eq!(signals.try_recv(), Ok(1));
}

/// Contract (spec `service-browse-dispatch`; change `add-filesystem-service`,
/// design D4; PR 1174 review): a Filesystem tab is addressed by its index among
/// the readable folders, so removing an unreadable folder configured before the
/// selected one keeps the selected folder's tab selected.
#[test]
fn removing_an_unreadable_folder_keeps_the_selected_folder_tab() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music", "/other"], &[false, true]);
    app.start_filesystem_folder_read();
    app.drain_startup_workers();
    let _signals = record_owner_signals(&mut app);
    app.tab = TabSelection::library(ServiceKind::Filesystem, 0);

    app.remove_filesystem_folder(Path::new("/music"));

    assert_eq!(app.tab, TabSelection::library(ServiceKind::Filesystem, 0));
}

/// Contract (spec `filesystem-service` *The user removes a folder from the
/// Filesystem page*; change `add-filesystem-service`, design D3): a removed
/// folder takes its Music state with it — the album-only shape a Client applied
/// to it and the level fills the Service held — so the shape cannot carry onto
/// the same path added again and no fill of the replaced list stays `Loading`,
/// as a Subsonic catalog clear leaves none.
#[test]
fn removing_a_folder_drops_the_music_state_it_held() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music", "/other"], &[true, true]);
    let _signals = record_owner_signals(&mut app);
    let library = MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: "/music".to_owned(),
    };
    app.set_library_music_album_only(&library);
    app.album_artist_levels.insert(
        music_level_key(&library, "/music"),
        LevelFillState::Loading { orphan_risk: false },
    );

    app.remove_filesystem_folder(Path::new("/music"));

    assert!(
        app.album_only_music_libraries.is_empty(),
        "the removed folder keeps no album-only shape"
    );
    assert!(
        app.album_artist_levels.is_empty(),
        "the level fill of the list it replaced ends"
    );
}

/// Contract (spec `filesystem-music-library` *The folder shape comes from the
/// Filesystem levels setting*; change `add-filesystem-service`, design D2): a
/// Layout pick changes the shape the folder reads took, so the rows and the
/// level fills of the shape it replaced go with it, as a Subsonic layout write
/// clears its listings.
#[test]
fn a_layout_pick_drops_the_rows_and_fills_of_the_old_shape() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    let library = MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: "/music".to_owned(),
    };
    app.filesystem_music
        .store_groups("/music".to_owned(), Vec::new());
    app.album_artist_levels.insert(
        music_level_key(&library, "/music/group"),
        LevelFillState::Loading { orphan_risk: false },
    );

    app.commit_filesystem_layout(LAYOUT_ALBUM_ONLY);

    assert_eq!(
        saved_levels(&app),
        crate::forms::levels_for_layout(LAYOUT_ALBUM_ONLY),
        "the pick writes the layout it names"
    );
    assert!(
        !app.filesystem_music.groups_landed("/music"),
        "the group rows of the old shape go"
    );
    assert!(
        app.album_artist_levels.is_empty(),
        "the level fills of the old shape end"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's settings*, scenario *Disabled Filesystem page*, change
/// `add-filesystem-service`): an Add whose pick answers while the Filesystem
/// Service is disabled saves nothing, reads no folder, and signals no Owner.
#[test]
fn an_add_while_filesystem_is_disabled_changes_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    let signals = record_owner_signals(&mut app);
    disable_filesystem_service(&mut app);

    app.add_filesystem_folder(Some(PathBuf::from("/other")));

    assert_eq!(saved_folders(&app), vec![PathBuf::from("/music")]);
    assert_eq!(saved_revision(&app), 0);
    assert!(app.setup.filesystem_folder_rx.is_none());
    assert_eq!(signals.try_recv(), Err(TryRecvError::Empty));
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's settings*, scenario *Disabled Filesystem page*, change
/// `add-filesystem-service`): a Remove while the Filesystem Service is disabled
/// keeps the folder, its tab, the revision, and the Owner signal.
#[test]
fn a_remove_while_filesystem_is_disabled_changes_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music", "/other"], &[true, true]);
    let signals = record_owner_signals(&mut app);
    app.tab = TabSelection::library(ServiceKind::Filesystem, 0);
    disable_filesystem_service(&mut app);

    app.remove_filesystem_folder(Path::new("/music"));

    assert_eq!(app.tab, TabSelection::library(ServiceKind::Filesystem, 0));
    assert_eq!(
        saved_folders(&app),
        vec![PathBuf::from("/music"), PathBuf::from("/other")]
    );
    assert_eq!(saved_revision(&app), 0);
    assert!(app.setup.filesystem_folder_rx.is_none());
    assert_eq!(signals.try_recv(), Err(TryRecvError::Empty));
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's settings*, scenario *Disabled Filesystem page*, change
/// `add-filesystem-service`): a Library layout pick while the Filesystem Service
/// is disabled writes no level.
#[test]
fn a_layout_pick_while_filesystem_is_disabled_changes_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    disable_filesystem_service(&mut app);

    app.commit_filesystem_layout(LAYOUT_ALBUM_ONLY);

    assert_eq!(
        saved_levels(&app),
        vec!["group".to_owned(), "album".to_owned()]
    );
}

/// Contract (spec `filesystem-music-library`, change `add-filesystem-service`;
/// PR 1174 review): a Filesystem Refresh ends the level fill of each level the
/// destination shows and requests it again, so an album added since the last
/// read gets its artist, track count, and cover without a restart. The shown
/// level is Filled before the Refresh and Loading after it.
#[test]
fn a_filesystem_refresh_requests_the_fill_of_the_level_it_shows_again() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    app.start_filesystem_folder_read();
    app.drain_startup_workers();
    let library = MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: "/music".to_owned(),
    };
    app.set_library_music_album_only(&library);
    app.tab = TabSelection::library(ServiceKind::Filesystem, 0);
    app.album_artist_levels.insert(
        music_level_key(&library, "/music"),
        LevelFillState::Filled { orphan_risk: false },
    );

    app.refresh_current_view(false);

    assert!(
        matches!(
            app.album_artist_levels
                .get(&music_level_key(&library, "/music")),
            Some(LevelFillState::Loading { .. })
        ),
        "the Refresh requests the shown level's fill again"
    );
}

/// Contract (spec `filesystem-music-library`, change `add-filesystem-service`;
/// PR 1174 review): a Filesystem Refresh drops the in-memory image entry of each
/// cover of a shown level, so a replaced cover.jpg paints after Refresh without
/// a restart.
#[test]
fn a_filesystem_refresh_drops_the_image_entry_of_a_shown_cover() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    app.start_filesystem_folder_read();
    app.drain_startup_workers();
    app.set_library_music_album_only(&MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: "/music".to_owned(),
    });
    app.tab = TabSelection::library(ServiceKind::Filesystem, 0);
    let cover = "/music/Album/cover.jpg";
    let key = mbv_images::filesystem_cover_cache_key(cover, mbv_images::FILESYSTEM_ROW_COVER_SIZE);
    app.filesystem_music.store_covers(vec![(
        "/music/Album".to_owned(),
        Some(mbv_filesystem::Cover::File(PathBuf::from(cover))),
    )]);
    app.images.insert_image(
        key.clone(),
        mbv_images::CachedImage {
            img: None,
            source: None,
            cover_box: None,
            applied_logo_key: None,
        },
    );
    assert!(
        app.images.is_cached(&key),
        "the shown cover is cached before the Refresh"
    );

    app.refresh_current_view(false);

    assert!(
        !app.images.is_cached(&key),
        "the Refresh drops the cached cover, so a replaced file paints"
    );
}

//! The Filesystem Service's runtime (change `add-filesystem-service`, tasks 7.1
//! and 7.2): the state its folders and enabled flag give, the folder read the
//! launch and every enable issue, and the local-Owner signal a toggle sends.

use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::{
    FilesystemFolderCompletion, FilesystemFolderReceiver,
};
use crate::app::music::music_level_key;
use crate::app::state::app_struct::{LevelFillAction, LevelFillState};
use crate::app::state::service_runtime::{FilesystemRuntime, FolderStatus};
use mbv_config::Service;
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::{MusicKey, MusicLibraryRef, MusicService};
use mbv_queue::ServiceKind;
use std::path::PathBuf;

/// Replace the folder read seam with an answer that reads nothing: each folder
/// it is handed is reported readable as `readable` says, in the same order.
fn mock_folder_read(app: &mut App, readable: Vec<bool>) {
    app.filesystem_folder_read = Box::new(move |folders: Vec<PathBuf>, generation| {
        let folders = folders
            .into_iter()
            .zip(readable.clone())
            .map(|(path, readable)| FolderStatus { path, readable })
            .collect();
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(FilesystemFolderCompletion {
            generation,
            folders,
        })
        .expect("the test holds the read's receiver");
        FilesystemFolderReceiver { generation, rx }
    });
}

/// A stub holding `folders`, whose runtime has read none of them yet, with a
/// mocked read that reports each folder readable as `readable` says.
pub(super) fn app_with_folders(folders: &[&str], readable: &[bool]) -> App {
    let mut app = make_app_stub();
    let paths: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
    app.config.lock().unwrap().filesystem.folders = paths.clone();
    app.filesystem_runtime = FilesystemRuntime::new(paths, true);
    mock_folder_read(&mut app, readable.to_vec());
    app
}

/// Contract (spec `filesystem-service` *The Filesystem Service state follows its
/// folders*, change `add-filesystem-service` task 7.1): the state follows the
/// answer of the folders' own reads, so no folder is Not configured, one
/// readable folder of two is Ready, and folders none of which is readable are
/// Unavailable.
#[rstest::rstest]
#[case::no_folder(vec![], vec![], ServiceState::NotConfigured)]
#[case::one_of_two_readable(
    vec!["/music", "/mnt/absent"],
    vec![true, false],
    ServiceState::Ready
)]
#[case::none_readable(vec!["/mnt/absent"], vec![false], ServiceState::Unavailable)]
fn the_state_follows_the_readable_folders(
    #[case] folders: Vec<&str>,
    #[case] readable: Vec<bool>,
    #[case] state: ServiceState,
) {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&folders, &readable);

    app.start_filesystem_folder_read();
    app.drain_startup_workers();

    assert_eq!(app.filesystem_runtime.gate.state, state);
}

/// Contract (spec `service-enablement` *The Enable toggle changes the Service's
/// runtime state at once*, change `add-filesystem-service` design D3): enabling
/// Filesystem reads its folders again, and that read's answer is the state the
/// Service reports.
#[test]
fn enabling_filesystem_reads_its_folders() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Filesystem, false);
    app.filesystem_runtime.stop();
    assert_eq!(app.filesystem_runtime.gate.state, ServiceState::Disabled);

    app.set_service_enabled(Service::Filesystem, true);

    assert!(
        app.setup.filesystem_folder_rx.is_some(),
        "enabling the Service reads its folders again"
    );
    app.drain_startup_workers();
    assert_eq!(app.filesystem_runtime.gate.state, ServiceState::Ready);
}

/// Contract (spec `service-enablement` *The Enable toggle changes the Service's
/// runtime state at once*, change `add-filesystem-service` design D3 and D8):
/// turning Filesystem off stops its runtime and signals the local Owner on the
/// committed record's own revision, so the Owner closes its share listeners,
/// and the folder list stays for re-enabling.
#[test]
fn disabling_filesystem_signals_the_committed_revision() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    app.config.lock().unwrap().filesystem.revision = 4;
    let (tx, rx) = std::sync::mpsc::channel();
    app.filesystem_setup_signal = Box::new(move |revision| {
        tx.send(revision)
            .expect("the test holds the signal receiver");
        Ok(())
    });
    app.filesystem_runtime.gate.state = ServiceState::Ready;

    app.set_service_enabled(Service::Filesystem, false);

    assert_eq!(app.filesystem_runtime.gate.state, ServiceState::Disabled);
    assert_eq!(rx.try_recv(), Ok(4));
    assert_eq!(
        app.config.lock().unwrap().filesystem.folders,
        vec![PathBuf::from("/music")],
        "the folder list stays with the Service turned off"
    );
}

/// Contract (PR 1174 review; spec `service-enablement` *Disabled Filesystem at
/// start*, change `add-filesystem-service` design D3 and D4): while the
/// Filesystem Service is off, its readable folders read as none, so its tabs,
/// the tab count, and the destinations go away; a Filesystem tab that was
/// selected falls back to Home, and the listings the core held are dropped.
/// Turning it on again answers from the same folder list at once.
#[test]
fn pr_1174_review_disabled_filesystem_tabs_leave_and_return() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_folders(&["/music"], &[true]);
    app.start_filesystem_folder_read();
    app.drain_startup_workers();
    app.filesystem_setup_signal = Box::new(|_revision| Ok(()));
    app.filesystem_music
        .store_groups("/music".to_owned(), Vec::new());
    // PR 1174 review: a Filesystem level marked Filled, one left Loading by an
    // in-flight fill, and a Subsonic level that the disable must not touch.
    let filled = music_level_key(&filesystem_library(), "/music/Filled");
    let loading = music_level_key(&filesystem_library(), "/music/Loading");
    let subsonic = MusicKey {
        service: MusicService::Subsonic,
        id: "/music/Filled".to_owned(),
    };
    app.album_artist_levels.insert(
        filled.clone(),
        LevelFillState::Filled { orphan_risk: false },
    );
    app.album_artist_levels.insert(
        loading.clone(),
        LevelFillState::Loading { orphan_risk: false },
    );
    app.album_artist_levels.insert(
        subsonic.clone(),
        LevelFillState::Filled { orphan_risk: false },
    );
    app.tab = mbv_ui_model::tab_selection::TabSelection::library(ServiceKind::Filesystem, 0);
    assert_eq!(app.filesystem_music_folder_count(), 1);

    app.set_service_enabled(Service::Filesystem, false);

    assert_eq!(app.filesystem_music_folder_count(), 0);
    assert_eq!(app.filesystem_music_folder_paths(), Vec::<String>::new());
    assert_eq!(
        app.active_tab(),
        mbv_ui_model::tab_selection::TabSelection::Home
    );
    assert!(app.filesystem_music.groups("/music").is_none());
    assert!(!app.album_artist_levels.contains_key(&filled));
    assert!(!app.album_artist_levels.contains_key(&loading));
    assert!(
        app.album_artist_levels.contains_key(&subsonic),
        "a disabled Filesystem Service touches no Subsonic level"
    );

    app.set_service_enabled(Service::Filesystem, true);

    assert_eq!(
        app.filesystem_music_folder_paths(),
        vec!["/music".to_owned()]
    );
    assert!(
        matches!(
            LevelFillState::action_for(app.album_artist_levels.get(&filled)),
            LevelFillAction::Request
        ),
        "a re-enabled level is requested again, not skipped as Filled"
    );
    assert!(
        matches!(
            LevelFillState::action_for(app.album_artist_levels.get(&loading)),
            LevelFillAction::Request
        ),
        "a level left Loading by a fill that was in flight is requested again"
    );
}

/// The Filesystem library ref the level-fill keys of these tests name.
fn filesystem_library() -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: "/music".to_owned(),
    }
}

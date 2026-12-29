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
use crate::forms::LAYOUT_ALBUM_ONLY;
use mbv_config::Service;
use mbv_core::service_runtime::ServiceState;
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

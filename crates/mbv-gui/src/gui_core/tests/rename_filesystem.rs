//! The window-modal Filesystem rename dialog (change
//! `filesystem-item-rename-delete`, task 3.1, design D5): the open and its
//! modal exclusivity, the commit validation (the unchanged-name close, the
//! invalid-name refusal that keeps the dialog open, the valid dispatch), the
//! Esc and cancel answers, and the stale request id ignore.

use mbv_ui_model::confirm::ConfirmModal;
use mbv_ui_model::daemon_lost::DaemonLostModal;
use mbv_ui_model::filesystem::{FilesystemEntryKind, FilesystemItemTarget};
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};
use rstest::rstest;

use super::*;
use crate::gui_core::gui_client_state::GuiOverlay;

/// The one readable folder these tests resolve against.
const ROOT: &str = "/library/music";

/// A file target inside [`ROOT`].
fn file_target(name: &str) -> FilesystemItemTarget {
    FilesystemItemTarget {
        library: ROOT.to_owned(),
        path: format!("{ROOT}/{name}"),
        kind: FilesystemEntryKind::File,
    }
}

/// A stub core whose Filesystem Service holds [`ROOT`] readable, so a valid
/// commit's eligibility re-check passes and the rename worker runs.
fn core_with_root() -> GuiCore {
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    GuiCore::new(app)
}

/// The open rename dialog's request id and target.
fn open_rename(core: &GuiCore) -> (u64, FilesystemItemTarget) {
    match &core.gui.overlay {
        Some(GuiOverlay::RenameFilesystem { request_id, target }) => (*request_id, target.clone()),
        other => panic!("expected the rename dialog, got {other:?}"),
    }
}

/// The shared confirmation modal a exclusivity test presents.
fn confirm_modal() -> ConfirmModal {
    ConfirmModal::two_button(
        "Clear the queue?".to_string(),
        "Clear",
        "Cancel",
        ConfirmAction::ClearQueue,
    )
}

/// The daemon-lost recovery dialog an exclusivity test presents.
fn daemon_lost_modal() -> DaemonLostModal {
    DaemonLostModal {
        last_playing_title: None,
        daemon_log_path: String::new(),
        restart_error: None,
    }
}

// Contract (task 3.1, design D5): the open holds the target under a fresh
// request id, a cancel naming the open id closes the dialog, and the next
// open mints a new id, so the closed dialog's answers name no open dialog.
#[test]
fn open_holds_the_target_under_a_fresh_request_id() {
    let mut core = core_with_root();

    core.open_gui_rename_filesystem(file_target("one.flac"));

    let (first_id, target) = open_rename(&core);
    assert_eq!(first_id, 1);
    assert_eq!(target, file_target("one.flac"));

    core.cancel_gui_filesystem_rename(first_id);
    assert!(core.gui.overlay.is_none(), "the cancel closes the dialog");

    core.open_gui_rename_filesystem(file_target("two.flac"));
    let (second_id, _) = open_rename(&core);
    assert_ne!(first_id, second_id, "each open mints a fresh request id");
}

// Contract (task 3.1, design D5): the projection carries the target's own
// facts — a file edits its stem under the "Rename file" heading and keeps
// its extension as the read-only suffix, a folder edits its whole name under
// "Rename folder" and carries no suffix.
#[rstest]
#[case::file(
    FilesystemEntryKind::File,
    "one.flac",
    "Rename file",
    "one",
    Some(".flac")
)]
#[case::directory(FilesystemEntryKind::Directory, "Jazz", "Rename folder", "Jazz", None)]
fn open_projects_the_target_facts(
    #[case] kind: FilesystemEntryKind,
    #[case] name: &str,
    #[case] heading: &str,
    #[case] initial_name: &str,
    #[case] extension: Option<&str>,
) {
    let mut core = core_with_root();
    core.open_gui_rename_filesystem(FilesystemItemTarget {
        library: ROOT.to_owned(),
        path: format!("{ROOT}/{name}"),
        kind,
    });

    let playback = core.app.queue_playback_projection();
    let Some(GuiOverlayProjection::RenameFilesystem {
        request_id,
        heading: projected_heading,
        initial_name: projected_name,
        extension: projected_extension,
    }) = core.gui_overlay_projection(&playback)
    else {
        panic!("the rename dialog projects");
    };
    assert_eq!(request_id, 1);
    assert_eq!(projected_heading, heading);
    assert_eq!(projected_name, initial_name);
    assert_eq!(projected_extension.as_deref(), extension);
}

// Contract (task 3.1, design D5): an unchanged name closes the dialog
// without touching disk — no toast, no rename worker event.
#[test]
fn an_unchanged_name_closes_the_dialog_without_touching_disk() {
    let mut core = core_with_root();
    core.open_gui_rename_filesystem(file_target("one.flac"));
    let (request_id, _) = open_rename(&core);

    core.commit_gui_filesystem_rename(request_id, "one".to_string());

    assert!(
        core.gui.overlay.is_none(),
        "the unchanged name closes the dialog"
    );
    assert_eq!(core.app.newest_toast_text(), "", "no toast fires");
    assert!(
        core.app.try_recv_lib_event().is_none(),
        "no rename worker ran"
    );
}

// Contract (task 3.1, design D5): a name that is blank, holds a separator,
// or is `.` / `..` flashes the error toast and keeps the dialog open on the
// same target, so the user can correct it; no rename worker runs.
#[rstest]
#[case::empty("")]
#[case::whitespace_only("   ")]
#[case::forward_slash("a/b")]
#[case::dot(".")]
#[case::dot_dot("..")]
fn an_invalid_name_is_refused_and_the_dialog_stays_open(#[case] name: &str) {
    let mut core = core_with_root();
    core.open_gui_rename_filesystem(file_target("one.flac"));
    let (request_id, target) = open_rename(&core);

    core.commit_gui_filesystem_rename(request_id, name.to_string());

    let (open_id, open_target) = open_rename(&core);
    assert_eq!(open_id, request_id, "the dialog stays open");
    assert_eq!(open_target, target, "the dialog keeps its target");
    assert_eq!(core.app.newest_toast_text(), "Invalid name");
    assert_eq!(core.app.newest_toast_severity(), ToastSeverity::Error);
    assert!(
        core.app.try_recv_lib_event().is_none(),
        "no rename worker ran"
    );
}

// Contract (task 3.1, design D5): any other name closes the dialog and runs
// the App's rename worker, whose event lands on the shared library channel
// carrying the held target.
#[test]
fn a_valid_name_closes_the_dialog_and_dispatches_the_rename() {
    let mut core = core_with_root();
    core.open_gui_rename_filesystem(file_target("one.flac"));
    let (request_id, _) = open_rename(&core);

    core.commit_gui_filesystem_rename(request_id, "two".to_string());

    assert!(
        core.gui.overlay.is_none(),
        "the valid name closes the dialog"
    );
    let event = core
        .app
        .recv_lib_event_within_for_test(Duration::from_secs(5))
        .expect("the rename worker lands its event");
    let LibEvent::Music(MusicEvent::FilesystemRenamed { target, .. }) = event else {
        panic!("expected the rename event, got {event:?}");
    };
    assert_eq!(target, file_target("one.flac"));
}

// Contract (task 3.1, design D5): Esc dismisses the dialog through the
// overlay's own key rules, routed like every other overlay chord.
#[test]
fn esc_dismisses_the_dialog() {
    let mut core = core_with_root();
    core.app
        .set_client_capabilities_for_test(transport_client_capabilities());
    core.open_gui_rename_filesystem(file_target("one.flac"));

    let quit = core.route_gui_input(KeyEvent::new(Key::Esc, KeyModifiers::NONE), None);

    assert!(!quit);
    assert!(core.gui.overlay.is_none(), "Esc dismisses the dialog");
}

// Contract (task 3.1, design D5): an answer naming a closed dialog's
// request id drops — a stale commit renames nothing and leaves a later
// dialog open, and a stale cancel leaves it open too.
#[test]
fn an_answer_naming_a_stale_request_id_drops() {
    let mut core = core_with_root();
    core.open_gui_rename_filesystem(file_target("one.flac"));
    let (stale_id, _) = open_rename(&core);
    core.cancel_gui_filesystem_rename(stale_id);
    core.open_gui_rename_filesystem(file_target("two.flac"));
    let (live_id, live_target) = open_rename(&core);

    core.commit_gui_filesystem_rename(stale_id, "renamed".to_string());

    let (open_id, open_target) = open_rename(&core);
    assert_eq!(open_id, live_id, "the stale commit leaves the dialog open");
    assert_eq!(open_target, live_target);
    assert_eq!(core.app.newest_toast_text(), "");
    assert!(
        core.app.try_recv_lib_event().is_none(),
        "the stale commit renames nothing"
    );

    core.cancel_gui_filesystem_rename(stale_id);
    assert_eq!(
        open_rename(&core).0,
        live_id,
        "the stale cancel leaves the dialog open"
    );
}

// Contract (task 3.1, design D5): a held modal keeps its slot against the
// rename open — the daemon-lost dialog blocks every other input until a
// choice runs, and the shared confirmation holds an action a silent replace
// would drop unanswered.
#[test]
fn a_held_modal_keeps_its_slot_against_the_rename_open() {
    let mut core = core_with_root();
    core.present_gui_daemon_lost(daemon_lost_modal());

    core.open_gui_rename_filesystem(file_target("one.flac"));
    assert!(
        matches!(core.gui.overlay, Some(GuiOverlay::DaemonLost(_))),
        "the daemon-lost dialog keeps its slot"
    );

    core.present_gui_confirm(confirm_modal());
    core.open_gui_rename_filesystem(file_target("one.flac"));
    assert!(
        matches!(core.gui.overlay, Some(GuiOverlay::Confirm(_))),
        "the confirmation keeps its slot"
    );
}

// Contract (task 3.1, design D5): opening a mandatory modal or the shared
// confirmation replaces the open rename dialog.
#[test]
fn a_modal_presented_over_the_rename_replaces_it() {
    let mut core = core_with_root();
    core.open_gui_rename_filesystem(file_target("one.flac"));

    core.present_gui_confirm(confirm_modal());
    assert!(
        matches!(core.gui.overlay, Some(GuiOverlay::Confirm(_))),
        "the confirmation replaces the rename dialog"
    );

    core.dismiss_gui_confirm();
    core.open_gui_rename_filesystem(file_target("one.flac"));
    core.present_gui_daemon_lost(daemon_lost_modal());
    assert!(
        matches!(core.gui.overlay, Some(GuiOverlay::DaemonLost(_))),
        "the daemon-lost dialog replaces the rename dialog"
    );
}

// Contract (task 3.1, design D5): the rename open replaces an open row
// menu — the menu a Rename entry was chosen from does not stay up beneath
// the dialog.
#[test]
fn the_rename_open_replaces_an_open_row_menu() {
    let mut core = core_with_root();
    core.app
        .adopt_playing_queue_emby_items_for_test(make_items(2), 0);
    let row = core
        .app
        .displayed_queue()
        .slot_id_at(0)
        .expect("row 0 has a slot");
    core.open_gui_row_menu(&[row]);
    assert!(matches!(core.gui.overlay, Some(GuiOverlay::RowMenu(_))));

    core.open_gui_rename_filesystem(file_target("one.flac"));

    let (_, target) = open_rename(&core);
    assert_eq!(target, file_target("one.flac"));
}

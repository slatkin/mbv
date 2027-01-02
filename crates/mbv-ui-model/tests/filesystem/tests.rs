//! The Filesystem item target vocabulary (change
//! `filesystem-item-rename-delete`, task 2.1): name and extension extraction
//! per entry kind, and the rename/delete context actions' shuffle and bulk
//! classification.

use mbv_ui_model::context_menu::{ContextAction, is_bulk_action};
use mbv_ui_model::filesystem::{FilesystemEntryKind, FilesystemItemTarget};
use rstest::rstest;

fn target(path: &str, kind: FilesystemEntryKind) -> FilesystemItemTarget {
    FilesystemItemTarget {
        library: "/music".into(),
        path: path.into(),
        kind,
    }
}

fn file_target(path: &str) -> FilesystemItemTarget {
    target(path, FilesystemEntryKind::File)
}

/// A file's editable name is its stem and keeps no extension; a sub-folder's
/// editable name is its whole name, dots included, and never has an
/// extension. The display name is the full file name for both kinds.
#[rstest]
#[case::file_with_extension(
    file_target("/music/De La Soul/First Album/1-01 One.flac"),
    "1-01 One",
    Some("flac"),
    "1-01 One.flac"
)]
#[case::file_without_extension(file_target("/music/README"), "README", None, "README")]
#[case::directory(
    target("/music/De La Soul/First Album", FilesystemEntryKind::Directory),
    "First Album",
    None,
    "First Album"
)]
#[case::directory_with_dot(
    target("/music/De La Soul/First.Album", FilesystemEntryKind::Directory),
    "First.Album",
    None,
    "First.Album"
)]
fn name_and_extension_follow_the_entry_kind(
    #[case] target: FilesystemItemTarget,
    #[case] editable_name: &str,
    #[case] extension: Option<&str>,
    #[case] display_name: &str,
) {
    assert_eq!(target.editable_name(), editable_name);
    assert_eq!(target.extension().as_deref(), extension);
    assert_eq!(target.display_name(), display_name);
}

/// A Filesystem delete is a bulk action only when it carries more than one
/// target; a rename names one item and is never bulk.
#[rstest]
#[case::delete_single(
    ContextAction::FilesystemDelete(vec![file_target("/music/a.flac")]),
    false,
)]
#[case::delete_multiple(
    ContextAction::FilesystemDelete(vec![
        file_target("/music/a.flac"),
        file_target("/music/b.flac"),
    ]),
    true,
)]
#[case::rename(ContextAction::FilesystemRename(file_target("/music/a.flac")), false)]
fn bulk_classification(#[case] action: ContextAction, #[case] expected: bool) {
    assert_eq!(is_bulk_action(Some(&action)), expected);
}

/// Neither Filesystem action shuffles, so a row's hover Shuffle control
/// never finds them.
#[rstest]
#[case::rename(ContextAction::FilesystemRename(file_target("/music/a.flac")))]
#[case::delete(ContextAction::FilesystemDelete(vec![file_target("/music/a.flac")]))]
fn filesystem_actions_are_not_shuffle(#[case] action: ContextAction) {
    assert!(!action.is_shuffle());
}

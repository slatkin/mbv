//! Public-API tests for the disk-mutation contract (`src/mutate.rs`): a target
//! must be strictly inside its own library and contain no added root; a rename
//! moves the row path itself (a symlink, not its target) and keeps the
//! configured root prefix; a Trash batch validates atomically, then deletes
//! each outermost path without stopping at a failure.
//!
//! All fixtures live under the target scratch path; the Trash backend is
//! always the injected `delete_fn` fake, never the real OS Trash.

use std::fs;
use std::path::{Path, PathBuf};
use std::slice::from_ref;

use mbv_filesystem::{
    FilesystemError, LibraryEntry, TrashBatchOutcome, rename_entry, trash_entries_with,
    verify_strictly_inside,
};
use rstest::rstest;

use crate::filesystem::scratch;

/// The entry for `path` as listed under `library`.
fn entry(library: &Path, path: &Path) -> LibraryEntry {
    LibraryEntry {
        library: library.to_path_buf(),
        path: path.to_path_buf(),
    }
}

/// Write `content` at `path`.
fn write_file(path: &Path, content: &[u8]) {
    fs::write(path, content).expect("write the fixture file");
}

/// Create the directory at `path`, including any missing parents.
fn make_dir(path: &Path) {
    fs::create_dir_all(path).expect("create the fixture directory");
}

/// A library `root/lib` holding one track `root/lib/track.flac`.
fn library_with_track(root: &Path) -> (PathBuf, PathBuf) {
    let library = root.join("lib");
    make_dir(&library);
    let track = library.join("track.flac");
    write_file(&track, b"track bytes");
    (library, track)
}

/// A symlink at `link` pointing at `target`.
#[cfg(unix)]
fn symlink(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("create the fixture symlink");
}

#[test]
fn refuses_the_library_root_as_its_own_target() {
    let root = scratch::dir("refuses_the_library_root_as_its_own_target");
    let library = root.join("lib");
    make_dir(&library);
    let entry = entry(&library, &library);

    assert_eq!(
        verify_strictly_inside(from_ref(&library), &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

#[test]
fn refuses_a_target_that_is_a_nested_added_root() {
    let root = scratch::dir("refuses_a_target_that_is_a_nested_added_root");
    let library = root.join("lib");
    let nested = library.join("nested");
    make_dir(&nested);
    let entry = entry(&library, &nested);
    let added = vec![library.clone(), nested.clone()];

    assert_eq!(
        verify_strictly_inside(&added, &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

#[test]
fn refuses_a_target_that_contains_an_added_root() {
    let root = scratch::dir("refuses_a_target_that_contains_an_added_root");
    let library = root.join("lib");
    let folder = library.join("media");
    let added_root = folder.join("added");
    make_dir(&added_root);
    let entry = entry(&library, &folder);
    let added = vec![library.clone(), added_root];

    assert_eq!(
        verify_strictly_inside(&added, &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

#[test]
fn refuses_a_path_outside_the_library() {
    let root = scratch::dir("refuses_a_path_outside_the_library");
    let (library, _) = library_with_track(&root);
    let outside = root.join("outside");
    make_dir(&outside);
    let foreign = outside.join("track.flac");
    write_file(&foreign, b"foreign bytes");
    let entry = entry(&library, &foreign);

    assert_eq!(
        verify_strictly_inside(from_ref(&library), &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

#[cfg(unix)]
#[test]
fn refuses_a_symlink_escaping_the_library() {
    let root = scratch::dir("refuses_a_symlink_escaping_the_library");
    let (library, _) = library_with_track(&root);
    let outside = root.join("outside");
    make_dir(&outside);
    let foreign = outside.join("track.flac");
    write_file(&foreign, b"foreign bytes");
    let link = library.join("link.flac");
    symlink(&foreign, &link);
    let entry = entry(&library, &link);

    assert_eq!(
        verify_strictly_inside(from_ref(&library), &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

#[cfg(unix)]
#[test]
fn refuses_a_symlink_into_another_added_library() {
    let root = scratch::dir("refuses_a_symlink_into_another_added_library");
    let library_a = root.join("a");
    let library_b = root.join("b");
    make_dir(&library_a);
    make_dir(&library_b);
    let track_b = library_b.join("track.flac");
    write_file(&track_b, b"b bytes");
    let link = library_a.join("link.flac");
    symlink(&track_b, &link);
    let entry = entry(&library_a, &link);
    let added = vec![library_a.clone(), library_b.clone()];

    assert_eq!(
        verify_strictly_inside(&added, &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

#[cfg(unix)]
#[test]
fn renames_a_dangling_symlink_itself() {
    let root = scratch::dir("renames_a_dangling_symlink_itself");
    let (library, _) = library_with_track(&root);
    let link = library.join("dangling.flac");
    symlink(&library.join("missing.flac"), &link);
    let entry = entry(&library, &link);

    let dest =
        rename_entry(from_ref(&library), &entry, "renamed").expect("rename the dangling link");

    let expected = library.join("renamed.flac");
    assert_eq!(dest, expected);
    assert!(
        fs::symlink_metadata(&expected)
            .expect("the renamed link exists")
            .file_type()
            .is_symlink()
    );
    assert!(
        fs::symlink_metadata(&link).is_err(),
        "the old link path is gone"
    );
}

#[cfg(unix)]
#[test]
fn trashes_a_dangling_symlink_itself() {
    let root = scratch::dir("trashes_a_dangling_symlink_itself");
    let (library, _) = library_with_track(&root);
    let link = library.join("dangling.flac");
    symlink(&library.join("missing.flac"), &link);
    let entry = entry(&library, &link);
    let mut calls: Vec<PathBuf> = Vec::new();

    let outcome = trash_entries_with(from_ref(&library), &[entry], |path| {
        calls.push(path.to_path_buf());
        fs::remove_file(path).map_err(FilesystemError::from)
    })
    .expect("trash the dangling link");

    assert_eq!(calls, vec![link.clone()]);
    assert_eq!(
        outcome,
        TrashBatchOutcome {
            trashed: vec![link.clone()],
            failed: vec![],
        }
    );
    assert!(
        fs::symlink_metadata(&link).is_err(),
        "the link itself is gone"
    );
}

#[cfg(unix)]
#[test]
fn renames_a_symlink_not_its_target() {
    let root = scratch::dir("renames_a_symlink_not_its_target");
    let (library, track) = library_with_track(&root);
    let link = library.join("link.flac");
    symlink(&track, &link);
    let entry = entry(&library, &link);

    let dest = rename_entry(from_ref(&library), &entry, "renamed").expect("rename the link");

    let expected = library.join("renamed.flac");
    assert_eq!(dest, expected);
    assert!(
        fs::symlink_metadata(&expected)
            .expect("the renamed link exists")
            .file_type()
            .is_symlink(),
        "the rename moved the link itself"
    );
    assert_eq!(
        fs::read(&expected).expect("read through the renamed link"),
        b"track bytes"
    );
    assert_eq!(
        fs::read(&track).expect("the target stays at its own path"),
        b"track bytes"
    );
    assert!(
        fs::symlink_metadata(&link).is_err(),
        "the old link path is gone"
    );
}

#[cfg(unix)]
#[test]
fn trashes_a_symlink_not_its_target() {
    let root = scratch::dir("trashes_a_symlink_not_its_target");
    let (library, track) = library_with_track(&root);
    let link = library.join("link.flac");
    symlink(&track, &link);
    let entry = entry(&library, &link);
    let mut calls: Vec<PathBuf> = Vec::new();

    let outcome = trash_entries_with(from_ref(&library), &[entry], |path| {
        calls.push(path.to_path_buf());
        fs::remove_file(path).map_err(FilesystemError::from)
    })
    .expect("trash the link");

    assert_eq!(calls, vec![link.clone()], "the delete gets the link path");
    assert_eq!(outcome.trashed, vec![link.clone()]);
    assert!(fs::symlink_metadata(&link).is_err(), "the link is gone");
    assert_eq!(
        fs::read(&track).expect("the target is intact"),
        b"track bytes"
    );
}

#[cfg(unix)]
#[test]
fn rename_preserves_the_configured_root_prefix_through_a_symlink() {
    let root = scratch::dir("rename_preserves_the_configured_root_prefix_through_a_symlink");
    let real = root.join("real");
    make_dir(&real);
    let track = real.join("track.flac");
    write_file(&track, b"track bytes");
    let configured = root.join("configured");
    symlink(&real, &configured);
    let entry = entry(&configured, &configured.join("track.flac"));

    let dest = rename_entry(from_ref(&configured), &entry, "renamed")
        .expect("rename via the symlinked root");

    assert_eq!(dest, configured.join("renamed.flac"));
    assert_eq!(
        fs::read(real.join("renamed.flac")).expect("the renamed file on disk"),
        b"track bytes"
    );
    assert!(
        fs::symlink_metadata(&track).is_err(),
        "the original path is gone"
    );
}

#[cfg(unix)]
#[test]
fn trash_preserves_the_configured_root_prefix_through_a_symlink() {
    let root = scratch::dir("trash_preserves_the_configured_root_prefix_through_a_symlink");
    let real = root.join("real");
    make_dir(&real);
    let track = real.join("track.flac");
    write_file(&track, b"track bytes");
    let configured = root.join("configured");
    symlink(&real, &configured);
    let row_path = configured.join("track.flac");
    let entry = entry(&configured, &row_path);
    let mut calls: Vec<PathBuf> = Vec::new();

    let outcome = trash_entries_with(from_ref(&configured), &[entry], |path| {
        calls.push(path.to_path_buf());
        Ok(())
    })
    .expect("trash via the symlinked root");

    assert_eq!(calls, vec![row_path.clone()]);
    assert_eq!(outcome.trashed, vec![row_path]);
}

#[test]
fn rename_preserves_the_extension_and_the_file_bytes() {
    let root = scratch::dir("rename_preserves_the_extension_and_the_file_bytes");
    let (library, track) = library_with_track(&root);
    let entry = entry(&library, &track);

    let dest = rename_entry(from_ref(&library), &entry, "renamed").expect("rename the track");

    assert_eq!(dest, library.join("renamed.flac"));
    assert_eq!(
        fs::read(&dest).expect("read the renamed track"),
        b"track bytes"
    );
    assert!(
        fs::symlink_metadata(&track).is_err(),
        "the original path is gone"
    );
}

#[test]
fn renames_a_directory() {
    let root = scratch::dir("renames_a_directory");
    let library = root.join("lib");
    let album = library.join("album");
    make_dir(&album);
    write_file(&album.join("track.flac"), b"track bytes");
    let entry = entry(&library, &album);

    let dest = rename_entry(from_ref(&library), &entry, "renamed").expect("rename the album");

    assert_eq!(dest, library.join("renamed"));
    assert!(dest.is_dir(), "the destination is a directory");
    assert_eq!(
        fs::read(dest.join("track.flac")).expect("the contents moved with the directory"),
        b"track bytes"
    );
    assert!(
        fs::symlink_metadata(&album).is_err(),
        "the original path is gone"
    );
}

#[test]
fn rename_with_the_unchanged_name_is_a_no_op() {
    let root = scratch::dir("rename_with_the_unchanged_name_is_a_no_op");
    let (library, track) = library_with_track(&root);
    let entry = entry(&library, &track);

    let dest = rename_entry(from_ref(&library), &entry, "track").expect("the no-op rename");

    assert_eq!(dest, track, "the original path is returned");
    assert_eq!(
        fs::read(&track).expect("the file is untouched"),
        b"track bytes"
    );
}

/// Contract (change `filesystem-item-rename-delete`): a name that is empty,
/// whitespace, holds a separator or NUL, or is `.` / `..` is refused before
/// any disk access. Each case names its own scratch directory.
#[rstest]
#[case::empty("rejects_invalid_names_empty", "")]
#[case::whitespace_only("rejects_invalid_names_whitespace_only", "   ")]
#[case::forward_slash("rejects_invalid_names_forward_slash", "a/b")]
#[case::backslash("rejects_invalid_names_backslash", "a\\b")]
#[case::nul("rejects_invalid_names_nul", "a\0b")]
#[case::dot("rejects_invalid_names_dot", ".")]
#[case::dot_dot("rejects_invalid_names_dot_dot", "..")]
fn rejects_invalid_names(#[case] name: &str, #[case] new_name: &str) {
    let root = scratch::dir(name);
    let (library, track) = library_with_track(&root);
    let entry = entry(&library, &track);

    assert_eq!(
        rename_entry(from_ref(&library), &entry, new_name),
        Err(FilesystemError::InvalidName)
    );
}

#[test]
fn refuses_a_rename_collision() {
    let root = scratch::dir("refuses_a_rename_collision");
    let (library, track) = library_with_track(&root);
    let taken = library.join("taken.flac");
    write_file(&taken, b"taken bytes");
    let entry = entry(&library, &track);

    assert_eq!(
        rename_entry(from_ref(&library), &entry, "taken"),
        Err(FilesystemError::AlreadyExists)
    );
    assert_eq!(
        fs::read(&track).expect("the source is untouched"),
        b"track bytes"
    );
    assert_eq!(
        fs::read(&taken).expect("the destination is untouched"),
        b"taken bytes"
    );
}

#[test]
fn trash_refuses_the_whole_batch_before_any_delete() {
    let root = scratch::dir("trash_refuses_the_whole_batch_before_any_delete");
    let (library, track) = library_with_track(&root);
    let outside = root.join("outside");
    make_dir(&outside);
    let foreign = outside.join("track.flac");
    write_file(&foreign, b"foreign bytes");
    let entries = vec![entry(&library, &track), entry(&library, &foreign)];
    let mut calls: Vec<PathBuf> = Vec::new();

    let result = trash_entries_with(from_ref(&library), &entries, |path| {
        calls.push(path.to_path_buf());
        Ok(())
    });

    assert_eq!(result, Err(FilesystemError::OutsideLibrary));
    assert!(calls.is_empty(), "no delete ran before the refusal");
}

#[test]
fn trash_deduplicates_a_nested_folder_and_its_child() {
    let root = scratch::dir("trash_deduplicates_a_nested_folder_and_its_child");
    let library = root.join("lib");
    let album = library.join("album");
    make_dir(&album);
    let track = album.join("track.flac");
    write_file(&track, b"track bytes");
    // The child is listed first: the dedup sorts, it does not trust row order.
    let entries = vec![entry(&library, &track), entry(&library, &album)];
    let mut calls: Vec<PathBuf> = Vec::new();

    let outcome = trash_entries_with(from_ref(&library), &entries, |path| {
        calls.push(path.to_path_buf());
        Ok(())
    })
    .expect("trash the batch");

    assert_eq!(
        calls,
        vec![album.clone()],
        "only the outermost path is deleted"
    );
    assert_eq!(
        outcome,
        TrashBatchOutcome {
            trashed: vec![album.clone()],
            failed: vec![],
        }
    );
}

#[test]
fn trash_reports_partial_failure() {
    let root = scratch::dir("trash_reports_partial_failure");
    let library = root.join("lib");
    make_dir(&library);
    let a = library.join("a.flac");
    let b = library.join("b.flac");
    let c = library.join("c.flac");
    write_file(&a, b"a");
    write_file(&b, b"b");
    write_file(&c, b"c");
    let entries = vec![
        entry(&library, &a),
        entry(&library, &b),
        entry(&library, &c),
    ];
    let mut calls: Vec<PathBuf> = Vec::new();

    let outcome = trash_entries_with(from_ref(&library), &entries, |path| {
        calls.push(path.to_path_buf());
        if path == b.as_path() {
            Err(FilesystemError::TrashFailed("disk full".to_owned()))
        } else {
            Ok(())
        }
    })
    .expect("the batch completes despite one failure");

    assert_eq!(
        calls,
        vec![a.clone(), b.clone(), c.clone()],
        "every path was attempted"
    );
    assert_eq!(
        outcome,
        TrashBatchOutcome {
            trashed: vec![a.clone(), c.clone()],
            failed: vec![(
                b.clone(),
                FilesystemError::TrashFailed("disk full".to_owned())
            )],
        }
    );
}

// Contract (PR 1178 review, item 3): a dangling symlink added as a library
// folder cannot be canonicalized, so the canonical added-folder list misses
// it; the raw added-folder check in the dangling-symlink branch still refuses
// a target that is that added folder, even when targeted from a parent
// library.
#[cfg(unix)]
#[test]
fn refuses_a_dangling_symlink_added_folder_targeted_from_a_parent_library() {
    let root =
        scratch::dir("refuses_a_dangling_symlink_added_folder_targeted_from_a_parent_library");
    let parent = root.join("parent");
    make_dir(&parent);
    let dangling = parent.join("dangling");
    symlink(&parent.join("missing"), &dangling);
    // The dangling symlink is itself an added folder; the parent library
    // targets it.
    let added = vec![parent.clone(), dangling.clone()];
    let entry = entry(&parent, &dangling);

    assert_eq!(
        verify_strictly_inside(&added, &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

// Contract (PR 1178 review, item 6): a relative library or target path is
// refused up front, because it resolves against the process CWD rather than
// naming a path inside any library.
#[test]
fn refuses_a_relative_library_path() {
    let root = scratch::dir("refuses_a_relative_library_path");
    let (library, track) = library_with_track(&root);
    let relative_library = PathBuf::from("relative/lib");
    let entry = entry(&relative_library, &track);

    assert_eq!(
        verify_strictly_inside(from_ref(&library), &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

#[test]
fn refuses_a_relative_target_path() {
    let root = scratch::dir("refuses_a_relative_target_path");
    let (library, _) = library_with_track(&root);
    let entry = entry(&library, Path::new("relative/track.flac"));

    assert_eq!(
        verify_strictly_inside(from_ref(&library), &entry),
        Err(FilesystemError::OutsideLibrary)
    );
}

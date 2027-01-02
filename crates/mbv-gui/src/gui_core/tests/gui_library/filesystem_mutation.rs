//! Tests of the GUI state reconciliation when a Filesystem rename or Trash
//! mutation lands (change `filesystem-item-rename-delete`, task 4.4, design
//! D6 step 2): a rename moves the Folders selection and the Grouped picks to
//! the new path, a delete clears them, the affected grouped album rows are
//! dropped or refetched, a renamed picked album keeps its Hero and tracklist,
//! and stale list marks are cleared.

use std::path::PathBuf;

use super::filesystem_common::{ROOT, SUBFOLDER, dest};
use super::*;
use crate::gui_core::gui_library::Pick;
use crate::gui_core::gui_library::filesystem_folders::FilesystemFolderPick;
use crate::gui_core::gui_library::filesystem_mutation::reconcile_filesystem_mutation;
use mbv_client_core::state::events::FilesystemMutationNotice;
use mbv_music_model::{MusicKey, MusicService};
use mbv_ui_model::music_grouping::ArtistKey;

const ALBUM: &str = "/library/music/Jazz/Kind of Blue";
const TRACK: &str = "/library/music/Jazz/Kind of Blue/blue-in-green.flac";
const RENAMED_SUBFOLDER: &str = "/library/music/Bop";
const RENAMED_ALBUM: &str = "/library/music/Bop/Kind of Blue";
const RENAMED_TRACK: &str = "/library/music/Bop/Kind of Blue/blue-in-green.flac";

/// A stub `App` whose Filesystem Service holds [`ROOT`] readable.
fn app_with_root() -> App {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    app
}

/// One album row as the grouped store lands it.
fn album(id: &str, name: &str) -> MusicAlbum {
    MusicAlbum {
        id: id.to_owned(),
        name: name.to_owned(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    }
}

/// A rename notice moving `old` to `new` under [`ROOT`].
fn rename_notice(old: &str, new: &str) -> FilesystemMutationNotice {
    FilesystemMutationNotice {
        libraries: vec![ROOT.to_owned()],
        deleted: Vec::new(),
        renamed: Some((PathBuf::from(old), PathBuf::from(new))),
    }
}

/// A delete notice removing `paths` under [`ROOT`].
fn delete_notice(paths: &[&str]) -> FilesystemMutationNotice {
    FilesystemMutationNotice {
        libraries: vec![ROOT.to_owned()],
        deleted: paths.iter().map(PathBuf::from).collect(),
        renamed: None,
    }
}

// Contract (task 4.4, design D6 step 2): a rename rewrites the Folders view
// selection's directory and track to the new path prefix, so the picked row
// follows the item the user renamed.
#[test]
fn rename_moves_the_folders_selection() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        core.gui.filesystem_folder_selected.insert(
            dest(),
            FilesystemFolderPick {
                library_idx: 0,
                dir: SUBFOLDER.to_owned(),
                track_id: Some(TRACK.to_owned()),
            },
        );

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &rename_notice(SUBFOLDER, RENAMED_SUBFOLDER),
        );

        assert!(changed, "the rename moved the selection");
        let pick = core
            .gui
            .filesystem_folder_selected
            .get(&dest())
            .expect("the selection survives the rename");
        assert_eq!(pick.dir, RENAMED_SUBFOLDER);
        assert_eq!(pick.track_id.as_deref(), Some(RENAMED_TRACK));
    });
}

// Contract (task 4.4, design D6 step 2): a rename that touches no picked path
// leaves the Folders selection alone and reports no change.
#[test]
fn rename_leaves_an_unaffected_folders_selection() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        core.gui.filesystem_folder_selected.insert(
            dest(),
            FilesystemFolderPick {
                library_idx: 0,
                dir: "/library/music/Rock".to_owned(),
                track_id: None,
            },
        );

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &rename_notice(SUBFOLDER, RENAMED_SUBFOLDER),
        );

        assert!(!changed, "no pick moved");
        let pick = core
            .gui
            .filesystem_folder_selected
            .get(&dest())
            .expect("the selection is untouched");
        assert_eq!(pick.dir, "/library/music/Rock");
    });
}

// Contract (task 4.4, design D6 step 2): a delete clears the Folders view
// selection at or under a deleted path, so the Hero takes its usual fallback.
#[test]
fn delete_clears_the_folders_selection() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        core.gui.filesystem_folder_selected.insert(
            dest(),
            FilesystemFolderPick {
                library_idx: 0,
                dir: SUBFOLDER.to_owned(),
                track_id: Some(TRACK.to_owned()),
            },
        );

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &delete_notice(&[SUBFOLDER]),
        );

        assert!(changed, "the delete cleared the selection");
        assert!(
            !core.gui.filesystem_folder_selected.contains_key(&dest()),
            "the picked folder is gone"
        );
    });
}

// Contract (task 4.4, design D6 step 2): a delete of one track clears a
// Folders selection that picked that track, even when the picked directory
// itself survives.
#[test]
fn delete_clears_a_folders_track_pick() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        core.gui.filesystem_folder_selected.insert(
            dest(),
            FilesystemFolderPick {
                library_idx: 0,
                dir: ALBUM.to_owned(),
                track_id: Some(TRACK.to_owned()),
            },
        );

        let changed =
            reconcile_filesystem_mutation(&mut core.app, &mut core.gui, &delete_notice(&[TRACK]));

        assert!(changed, "the delete cleared the track pick");
        assert!(
            !core.gui.filesystem_folder_selected.contains_key(&dest()),
            "the picked track is gone"
        );
    });
}

// Contract (task 4.4, design D6 step 2): a rename moves the Grouped view's
// kept album to the new path and loads its tracks there, so the Hero and
// tracklist follow the renamed album instead of losing the selection.
#[test]
fn rename_moves_the_kept_album_and_loads_its_tracks() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        core.gui
            .music_kept_albums
            .entry(dest())
            .or_default()
            .set(ALBUM.to_owned());

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &rename_notice(SUBFOLDER, RENAMED_SUBFOLDER),
        );

        assert!(changed, "the rename moved the kept album");
        let pick = core
            .gui
            .music_kept_albums
            .get(&dest())
            .and_then(|pick| pick.saved())
            .expect("the kept album survives the rename");
        assert_eq!(pick, RENAMED_ALBUM);
        // The moved album's tracks load under the new path, so the Hero
        // tracklist fills without the user pressing the album again.
        let key = MusicKey {
            service: MusicService::Filesystem,
            id: RENAMED_ALBUM.to_owned(),
        };
        assert!(
            core.app.music_album_tracks_loading(&key),
            "the renamed album's track load started"
        );
    });
}

// Contract (task 4.4, design D6 step 2): a delete clears the Grouped view's
// kept album at or under a deleted path, so the Hero takes its usual fallback.
#[test]
fn delete_clears_the_kept_album() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        core.gui
            .music_kept_albums
            .entry(dest())
            .or_default()
            .set(ALBUM.to_owned());

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &delete_notice(&[SUBFOLDER]),
        );

        assert!(changed, "the delete cleared the kept album");
        assert!(
            core.gui
                .music_kept_albums
                .get(&dest())
                .and_then(|pick| pick.saved())
                .is_none(),
            "the kept album is gone"
        );
    });
}

// Contract (task 4.4, design D6 step 2): a rename moves the artist page's
// collection and the open collection to the new path prefix.
#[test]
fn rename_moves_the_artist_page_and_open_collection() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        let mut page_pick = Pick::default();
        page_pick.set(GuiMusicArtistPagePick {
            collection: SUBFOLDER.to_owned(),
            artist_key: ArtistKey::Fallback("miles-davis".to_owned()),
        });
        core.gui.music_artist_pages.insert(dest(), page_pick);
        core.gui
            .music_open_collections
            .insert(dest(), SUBFOLDER.to_owned());

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &rename_notice(SUBFOLDER, RENAMED_SUBFOLDER),
        );

        assert!(changed, "the rename moved the artist page and collection");
        let page = core
            .gui
            .music_artist_pages
            .get(&dest())
            .and_then(|pick| pick.saved())
            .expect("the artist page survives the rename");
        assert_eq!(page.collection, RENAMED_SUBFOLDER);
        assert_eq!(
            core.gui
                .music_open_collections
                .get(&dest())
                .map(String::as_str),
            Some(RENAMED_SUBFOLDER)
        );
    });
}

// Contract (task 4.4, design D6 step 2): a delete clears the artist page and
// the open collection at or under a deleted path.
#[test]
fn delete_clears_the_artist_page_and_open_collection() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        let mut page_pick = Pick::default();
        page_pick.set(GuiMusicArtistPagePick {
            collection: SUBFOLDER.to_owned(),
            artist_key: ArtistKey::Fallback("miles-davis".to_owned()),
        });
        core.gui.music_artist_pages.insert(dest(), page_pick);
        core.gui
            .music_open_collections
            .insert(dest(), SUBFOLDER.to_owned());

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &delete_notice(&[SUBFOLDER]),
        );

        assert!(changed, "the delete cleared the artist page and collection");
        assert!(
            core.gui
                .music_artist_pages
                .get(&dest())
                .and_then(|pick| pick.saved())
                .is_none(),
            "the artist page is gone"
        );
        assert!(
            !core.gui.music_open_collections.contains_key(&dest()),
            "the open collection is gone"
        );
    });
}

// Contract (task 4.4, design D6 step 2): the grouped album rows at or under a
// changed path are dropped, and the rows whose group key is an ancestor of
// one are refetched, so the Grouped view refreshes what the mutation touched.
#[test]
fn mutation_drops_and_refetches_the_affected_group_albums() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        // The renamed group folder's own row goes; the library root's row,
        // whose key is an ancestor of the changed path, refetches.
        core.gui.music_albums.entry(dest()).or_default().insert(
            SUBFOLDER.to_owned(),
            GuiGroupAlbums::Loaded(vec![album(ALBUM, "Kind of Blue")]),
        );
        core.gui.music_albums.entry(dest()).or_default().insert(
            ROOT.to_owned(),
            GuiGroupAlbums::Loaded(vec![album(ALBUM, "Kind of Blue")]),
        );
        // An unrelated group's row stays untouched.
        core.gui.music_albums.entry(dest()).or_default().insert(
            "/library/music/Rock".to_owned(),
            GuiGroupAlbums::Loaded(vec![album(
                "/library/music/Rock/A Love Supreme",
                "A Love Supreme",
            )]),
        );

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &rename_notice(SUBFOLDER, RENAMED_SUBFOLDER),
        );

        assert!(changed, "the grouped album rows changed");
        let groups = core
            .gui
            .music_albums
            .get(&dest())
            .expect("the destination keeps its store");
        assert!(
            !groups.contains_key(SUBFOLDER),
            "the renamed group's row is dropped"
        );
        assert!(
            groups.contains_key("/library/music/Rock"),
            "the unrelated group's row stays"
        );
    });
}

// Contract (task 4.4, design D6 step 2): a delete drops the grouped album rows
// at or under a deleted path.
#[test]
fn delete_drops_the_affected_group_albums() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        core.gui.music_albums.entry(dest()).or_default().insert(
            SUBFOLDER.to_owned(),
            GuiGroupAlbums::Loaded(vec![album(ALBUM, "Kind of Blue")]),
        );

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &delete_notice(&[SUBFOLDER]),
        );

        assert!(changed, "the delete dropped the group's row");
        let groups = core
            .gui
            .music_albums
            .get(&dest())
            .expect("the destination keeps its store");
        assert!(
            !groups.contains_key(SUBFOLDER),
            "the deleted group's row is gone"
        );
    });
}

// Contract (task 4.4, design D6 step 2): stale list marks of rows the mutation
// removed or moved are cleared, so no bulk act targets a row that is gone.
#[test]
fn mutation_clears_stale_list_marks() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        let list = crate::bridge::frame::list::GuiListId::new("library");
        let stale = crate::bridge::frame::list::GuiRowKey::new(format!("fsfolder:0:{SUBFOLDER}"));
        let fresh =
            crate::bridge::frame::list::GuiRowKey::new("fsfolder:0:/library/music/Rock".to_owned());
        core.gui
            .list_marks
            .set(&list, &[stale.clone(), fresh.clone()], &[stale, fresh]);

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &delete_notice(&[SUBFOLDER]),
        );

        assert!(changed, "the stale mark was cleared");
        let marks: Vec<_> = core
            .gui
            .list_marks
            .lists()
            .flat_map(|(_, marks)| marks.to_vec())
            .collect();
        assert_eq!(marks.len(), 1, "only the unaffected mark survives");
        assert!(
            !marks[0].as_str().contains(SUBFOLDER),
            "the deleted row's mark is gone"
        );
    });
}

// Contract (PR 1178 review, item 1): stale-mark clearing matches path
// components, not substrings, so deleting a directory does not clear a
// sibling directory whose name extends it (`/music/a` vs `/music/ab`), and
// deleting a track does not clear a sibling track whose name extends it;
// real marks at or under the changed path are still cleared across every
// row key format.
#[test]
fn stale_mark_clearing_respects_path_boundaries() {
    let mut app = app_with_root();
    with_stub_gui(&mut app, |core| {
        let list_id = crate::bridge::frame::list::GuiListId::new("library");

        // ── Directory delete: `/library/music/Jazz` ──
        // Cleared: the folder row at the deleted path, a row under it, the
        // collection row, and an album row inside the collection.
        let stale_folder =
            crate::bridge::frame::list::GuiRowKey::new(format!("fsfolder:0:{SUBFOLDER}"));
        let stale_under = crate::bridge::frame::list::GuiRowKey::new(format!("fsfolder:0:{ALBUM}"));
        let stale_collection =
            crate::bridge::frame::list::GuiRowKey::new(format!("collection:{SUBFOLDER}"));
        let stale_album = crate::bridge::frame::list::GuiRowKey::new(format!(
            "collection:{SUBFOLDER}/album:{ALBUM}"
        ));
        // Survives: the sibling directory `{SUBFOLDER}x` a substring match
        // would wrongly clear.
        let sibling_folder =
            crate::bridge::frame::list::GuiRowKey::new(format!("fsfolder:0:{SUBFOLDER}x"));

        core.gui.list_marks.set(
            &list_id,
            &[
                stale_folder.clone(),
                stale_under.clone(),
                stale_collection.clone(),
                stale_album.clone(),
                sibling_folder.clone(),
            ],
            &[
                stale_folder,
                stale_under,
                stale_collection,
                stale_album,
                sibling_folder.clone(),
            ],
        );

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &delete_notice(&[SUBFOLDER]),
        );

        assert!(changed, "the stale marks were cleared");
        let marks: Vec<_> = core
            .gui
            .list_marks
            .lists()
            .flat_map(|(_, marks)| marks.to_vec())
            .collect();
        assert_eq!(
            marks.len(),
            1,
            "only the sibling directory mark survives the directory delete"
        );
        assert!(
            marks.contains(&sibling_folder),
            "the sibling directory mark survives"
        );

        // ── Track delete: `{TRACK}` ──
        // Cleared: the track row at the deleted path.
        let stale_track =
            crate::bridge::frame::list::GuiRowKey::new(format!("fstrack:0:{ALBUM}|{TRACK}"));
        // Survives: the sibling track `{TRACK} 2.flac` a substring match
        // would wrongly clear.
        let sibling_track =
            crate::bridge::frame::list::GuiRowKey::new(format!("fstrack:0:{ALBUM}|{TRACK} 2.flac"));

        core.gui.list_marks.set(
            &list_id,
            &[stale_track.clone(), sibling_track.clone()],
            &[stale_track, sibling_track.clone()],
        );

        let changed =
            reconcile_filesystem_mutation(&mut core.app, &mut core.gui, &delete_notice(&[TRACK]));

        assert!(changed, "the stale track mark was cleared");
        let marks: Vec<_> = core
            .gui
            .list_marks
            .lists()
            .flat_map(|(_, marks)| marks.to_vec())
            .collect();
        assert_eq!(
            marks.len(),
            1,
            "only the sibling track mark survives the track delete"
        );
        assert!(
            marks.contains(&sibling_track),
            "the sibling track mark survives"
        );
    });
}

// Contract (task 4.4, design D6 step 2): the drain on `GuiCore` takes the
// notices the core recorded, reconciles each one, and reports whether
// anything moved so the step marks the sections that repaint.
#[test]
fn the_gui_core_drain_reconciles_and_reports_the_change() {
    let mut app = app_with_root();
    app.push_filesystem_mutation_notice_for_test(rename_notice(SUBFOLDER, RENAMED_SUBFOLDER));
    let mut core = GuiCore::new(app);
    core.gui.filesystem_folder_selected.insert(
        dest(),
        FilesystemFolderPick {
            library_idx: 0,
            dir: SUBFOLDER.to_owned(),
            track_id: None,
        },
    );

    assert!(
        core.drain_filesystem_mutation_notices(),
        "the drain reports the selection moved"
    );
    let pick = core
        .gui
        .filesystem_folder_selected
        .get(&dest())
        .expect("the selection survives the rename");
    assert_eq!(pick.dir, RENAMED_SUBFOLDER);

    // The notices are taken, so a second drain moves nothing.
    assert!(
        !core.drain_filesystem_mutation_notices(),
        "the drain took every notice"
    );
}

// Contract (task 4.4, design D6 step 2): a drain with no notices pending
// changes nothing and reports no change.
#[test]
fn the_gui_core_drain_with_no_notices_changes_nothing() {
    let app = app_with_root();
    let mut core = GuiCore::new(app);
    assert!(!core.drain_filesystem_mutation_notices());
}

// Contract (task 4.4, design D6 step 2): a rename of a picked track inside an
// album folder rewrites the track id under the new album path, so the Folders
// Hero tracklist follows the renamed file.
#[test]
fn rename_moves_a_picked_track_within_its_album() {
    let mut app = app_with_root();
    let new_track = "/library/music/Jazz/Kind of Blue/so-what.flac";
    with_stub_gui(&mut app, |core| {
        core.gui.filesystem_folder_selected.insert(
            dest(),
            FilesystemFolderPick {
                library_idx: 0,
                dir: ALBUM.to_owned(),
                track_id: Some(TRACK.to_owned()),
            },
        );

        let changed = reconcile_filesystem_mutation(
            &mut core.app,
            &mut core.gui,
            &rename_notice(TRACK, new_track),
        );

        assert!(changed, "the rename moved the track pick");
        let pick = core
            .gui
            .filesystem_folder_selected
            .get(&dest())
            .expect("the selection survives the rename");
        assert_eq!(pick.dir, ALBUM, "the directory is unchanged");
        assert_eq!(pick.track_id.as_deref(), Some(new_track));
    });
}

//! GUI state reconciliation when a Filesystem rename or Trash mutation lands
//! (change `filesystem-item-rename-delete`, task 4.4, design D6 step 2).
//!
//! The core records a `FilesystemMutationNotice` when a rename or Trash
//! completes; the GUI drains it in the same step, after the Client fetch
//! events, and reconciles its own picks, open collections, cached group album
//! rows, and list marks against it. The change can come from any view —
//! Folders, Grouped, the Queue, or Home — so the reconciliation runs whatever
//! view is active.

use std::path::{Path, PathBuf};

use mbv_client_core::App;
use mbv_client_core::state::events::FilesystemMutationNotice;
use mbv_music_model::MusicService;

use super::store;
use super::tabs::MusicDestination;
use crate::gui_core::gui_client_state::GuiClientState;

/// Whether `path` sits at or under `root`, path-component-wise.
fn at_or_under(path: &str, root: &Path) -> bool {
    Path::new(path).starts_with(root)
}

/// Rewrite `path` from the `old` prefix to the `new` prefix, answering the
/// rewritten path, or `None` when `path` does not start with `old`. An empty
/// suffix — `path` is `old` itself — answers `new` without a trailing
/// separator.
fn rewrite_prefix(path: &str, old: &Path, new: &Path) -> Option<String> {
    let suffix = Path::new(path).strip_prefix(old).ok()?;
    if suffix.as_os_str().is_empty() {
        return Some(new.to_string_lossy().into_owned());
    }
    Some(new.join(suffix).to_string_lossy().into_owned())
}

/// Reconcile the GUI's own state against one completed Filesystem mutation
/// (design D6 step 2). Answers whether anything changed, so the step marks
/// the sections that repaint.
pub(crate) fn reconcile_filesystem_mutation(
    app: &mut App,
    gui: &mut GuiClientState,
    notice: &FilesystemMutationNotice,
) -> bool {
    let mut changed = false;

    // Every path the mutation changed: the deleted paths and the old path of
    // a rename. The new path of a rename is not "changed" for removal
    // purposes — nothing was cached under it yet.
    let mut changed_paths: Vec<PathBuf> = notice.deleted.clone();
    if let Some((old, _)) = &notice.renamed {
        changed_paths.push(old.clone());
    }

    // Grouped album rows: drop the entries at or under a changed path, and
    // refetch the ones whose group key is an ancestor of one.
    changed |= reconcile_music_albums(app, gui, &changed_paths);

    // A rename moves the picks; a delete clears them.
    if let Some((old, new)) = &notice.renamed {
        changed |= move_picks_for_rename(app, gui, notice, old, new);
    }
    if !notice.deleted.is_empty() {
        changed |= clear_picks_for_delete(gui, &notice.deleted);
    }

    // Clear the list marks of rows the mutation removed or moved.
    changed |= clear_stale_marks(gui, &changed_paths);

    changed
}

/// The Grouped album rows reconciliation (design D6 step 2): remove each
/// `music_albums` entry whose group key is at or under a changed path, and
/// refetch each remaining entry whose group key is an ancestor of one. Only
/// Filesystem destinations carry path-keyed groups; every other Service's
/// entries stay untouched. Answers whether anything changed.
fn reconcile_music_albums(
    app: &mut App,
    gui: &mut GuiClientState,
    changed_paths: &[PathBuf],
) -> bool {
    let mut changed = false;
    let destinations: Vec<MusicDestination> = gui.music_albums.keys().copied().collect();
    for dest in destinations {
        if dest.service != MusicService::Filesystem {
            continue;
        }
        let Some(groups) = gui.music_albums.get_mut(&dest) else {
            continue;
        };
        // Remove the entries at or under a changed path.
        let before = groups.len();
        groups.retain(|key, _| {
            !changed_paths
                .iter()
                .any(|changed| at_or_under(key, changed))
        });
        if groups.len() != before {
            changed = true;
        }
        // Refetch the entries whose group key is an ancestor of a changed
        // path: their album list held a row the mutation moved or removed.
        let ancestors: Vec<String> = groups
            .keys()
            .filter(|key| {
                changed_paths
                    .iter()
                    .any(|changed| changed.starts_with(Path::new(key)))
            })
            .cloned()
            .collect();
        for key in ancestors {
            store::refetch_group_albums(app, gui, dest, &key);
            changed = true;
        }
    }
    changed
}

/// The rename half of the picks reconciliation (design D6 step 2): rewrite
/// the old path to the new path in the Folders selection, the kept album,
/// the artist page's collection, and the open collection, and load the moved
/// album pick's tracks under the new path. Answers whether anything changed.
fn move_picks_for_rename(
    app: &mut App,
    gui: &mut GuiClientState,
    notice: &FilesystemMutationNotice,
    old: &Path,
    new: &Path,
) -> bool {
    let mut changed = false;

    // The Folders view selection: the picked directory and track.
    for pick in gui.filesystem_folder_selected.values_mut() {
        if let Some(dir) = rewrite_prefix(&pick.dir, old, new) {
            pick.dir = dir;
            changed = true;
        }
        if let Some(track_id) = &pick.track_id
            && let Some(track) = rewrite_prefix(track_id, old, new)
        {
            pick.track_id = Some(track);
            changed = true;
        }
    }

    // The Grouped view kept album: the Hero's pick. A moved pick keeps its
    // Hero and tracklist, so the tracks load under the new path.
    let destinations: Vec<MusicDestination> = gui.music_kept_albums.keys().copied().collect();
    for dest in destinations {
        if dest.service != MusicService::Filesystem {
            continue;
        }
        let Some(pick) = gui.music_kept_albums.get_mut(&dest) else {
            continue;
        };
        let Some(album_id) = pick.saved().cloned() else {
            continue;
        };
        let Some(new_album) = rewrite_prefix(&album_id, old, new) else {
            continue;
        };
        pick.set(new_album.clone());
        changed = true;
        // Load the moved album's tracks under the new path, through the
        // notice's library that holds it: `load_music_album_tracks` cannot
        // find the owner of a path no list holds yet.
        for library_path in &notice.libraries {
            if !at_or_under(&new_album, Path::new(library_path)) {
                continue;
            }
            let Some(lib_idx) = app.filesystem_music_folder_index_of(library_path) else {
                continue;
            };
            let Some(library) = app.filesystem_music_library_ref(lib_idx) else {
                continue;
            };
            app.music_fetch_album_tracks(&library, &new_album);
            break;
        }
    }

    // The artist page's collection.
    for pick in gui.music_artist_pages.values_mut() {
        if let Some(saved) = pick.saved().cloned()
            && let Some(collection) = rewrite_prefix(&saved.collection, old, new)
        {
            pick.set(super::music::GuiMusicArtistPagePick {
                collection,
                artist_key: saved.artist_key,
            });
            changed = true;
        }
    }

    // The open collection.
    for collection in gui.music_open_collections.values_mut() {
        if let Some(rewritten) = rewrite_prefix(collection, old, new) {
            *collection = rewritten;
            changed = true;
        }
    }

    changed
}

/// The delete half of the picks reconciliation (design D6 step 2): clear the
/// picks at or under a deleted path, so the Hero takes its usual fallback.
/// Answers whether anything changed.
fn clear_picks_for_delete(gui: &mut GuiClientState, deleted: &[PathBuf]) -> bool {
    let mut changed = false;

    // The Folders view selection.
    gui.filesystem_folder_selected.retain(|_, pick| {
        let dir_gone = deleted.iter().any(|path| at_or_under(&pick.dir, path));
        let track_gone = pick
            .track_id
            .as_deref()
            .is_some_and(|track| deleted.iter().any(|path| at_or_under(track, path)));
        let keep = !dir_gone && !track_gone;
        if !keep {
            changed = true;
        }
        keep
    });

    // The Grouped view kept album.
    gui.music_kept_albums.retain(|dest, pick| {
        if dest.service != MusicService::Filesystem {
            return true;
        }
        let gone = pick
            .saved()
            .is_some_and(|album_id| deleted.iter().any(|path| at_or_under(album_id, path)));
        if gone {
            changed = true;
        }
        !gone
    });

    // The artist page.
    gui.music_artist_pages.retain(|dest, pick| {
        if dest.service != MusicService::Filesystem {
            return true;
        }
        let gone = pick.saved().is_some_and(|saved| {
            deleted
                .iter()
                .any(|path| at_or_under(&saved.collection, path))
        });
        if gone {
            changed = true;
        }
        !gone
    });

    // The open collection.
    gui.music_open_collections.retain(|dest, collection| {
        if dest.service != MusicService::Filesystem {
            return true;
        }
        let gone = deleted.iter().any(|path| at_or_under(collection, path));
        if gone {
            changed = true;
        }
        !gone
    });

    changed
}

/// Every path a list row key embeds, across the row key formats that name
/// Filesystem paths: the Folders view's `fsfolder:`/`fstrack:` keys and the
/// grouped view's `collection:`/`album:`/`track:` keys (PR 1178 review,
/// item 1). Component-wise matching against these paths replaces substring
/// matching, so a sibling prefix (`/music/ab` vs `/music/a`) never collides.
fn key_embedded_paths(key: &str) -> Vec<&str> {
    // Folders view: `fsfolder:{idx}:{dir}`.
    if let Some(rest) = key.strip_prefix(super::filesystem_folders::FOLDER_PREFIX) {
        return rest
            .split_once(':')
            .map(|(_, dir)| vec![dir])
            .unwrap_or_default();
    }
    // Folders view: `fstrack:{idx}:{dir}|{track_id}`.
    if let Some(rest) = key.strip_prefix(super::filesystem_folders::TRACK_PREFIX) {
        return rest
            .split_once(':')
            .map(|(_, tail)| {
                let (dir, track_id) = tail.split_once('|').unwrap_or((tail, ""));
                if track_id.is_empty() {
                    vec![dir]
                } else {
                    vec![dir, track_id]
                }
            })
            .unwrap_or_default();
    }
    // Grouped view and plain keys: split the collection key from the row id,
    // then strip the row id's own prefix.
    let (collection_key, row_id) = super::music::row_in_collection(key);
    let mut paths = Vec::new();
    if !collection_key.is_empty() {
        paths.push(collection_key);
    } else if row_id == key && key.starts_with("collection:") {
        // A bare collection row `collection:{path}` with no inner row id:
        // `row_in_collection` found no split, so the whole rest is the path.
        paths.push(&key["collection:".len()..]);
        return paths;
    }
    // Strip the row id's own prefix; a `letter:` row names no path, and
    // anything else without a recognized prefix is itself a path (a plain
    // track path key).
    let row_path = ["album:", "track:", "artist:service:", "artist:fallback:"]
        .iter()
        .find_map(|prefix| row_id.strip_prefix(prefix))
        .unwrap_or(row_id);
    if !row_path.starts_with("letter:") && !row_path.is_empty() {
        paths.push(row_path);
    }
    paths
}

/// Clear the list marks of rows the mutation removed or moved (design D6
/// step 2): a marked row whose key embeds a changed path is stale, because
/// the row it named is gone or now paints under a different key. Answers
/// whether anything changed.
fn clear_stale_marks(gui: &mut GuiClientState, changed_paths: &[PathBuf]) -> bool {
    gui.list_marks.retain(|key| {
        let embedded = key_embedded_paths(key.as_str());
        !changed_paths
            .iter()
            .any(|changed| embedded.iter().any(|path| at_or_under(path, changed)))
    })
}

# Design

## Context

See `proposal.md` for motivation and scope, and the delta specs (`filesystem-item-management`, `filesystem-music-library`, `context-menu`) for observable behavior requirements.

Today, `crates/mbv-filesystem` is read-only: it lists directories, reads audio metadata via `lofty`, resolves album covers, and verifies canonical path containment for local playback and HTTP sharing (`play_target_in_canonical`). In `mbv-client-core`, `FilesystemMusic` caches grouped listings (`groups`, `albums`, `track_counts`, `covers`) and plain-folder listings (`folder_listings`), populated off the core thread through the `FilesystemMusicReads` seam. In `mbv-gui`:
- Filesystem destinations default to **Folders** view (`gui_library/filesystem_folders.rs`), which currently ignores `GuiListAct::Menu` and emits an empty Hero `menu`.
- **Grouped** view (`gui_library/music/{neutral,resolve}.rs`, `gui_library/item_menu.rs`) builds `Play`/`Shuffle`/`Enqueue` context menus for albums and tracks, ignores `GuiListAct::Menu` on `Collection` rows, and filters Hero More-actions from the album's row menu.
- The **Queue** panel (`gui_client_state/row_menu.rs`) builds a single-row menu for each `QueueItem` with `Play now`, `Find in Library`, `Shuffle`, `Remove from queue`, and `Clear queue`.
- The **Home** screen (`gui_library/item_menu.rs`) resolves `QueueItem` rows through `GuiLibraryMenuRow::Home`, currently returning `None` for `QueueItem::Filesystem`.
- Inline `GuiRowRole::Field` rename rows are only supported in `LibraryTreeView` (used by Playlists), not in flat Hero tracklists, Home, or the Queue panel.

## Goals / Non-Goals

**Goals:**
- Provide one authoritative disk-mutation and containment-enforcement boundary in `crates/mbv-filesystem`.
- Provide one off-frame worker seam in `mbv-client-core` so neither rename nor Trash ever blocks the core or UI thread, and every unit test stays hermetic without touching real OS Trash or disk state.
- Provide one window-modal Rename overlay and reuse the existing `ConfirmModal` so Rename and Delete behave identically from Folders view, Grouped view, Hero tracklists, Hero More-actions, Queue, and Home.
- Refresh affected Filesystem caches and open GUI views immediately on completion without mutating any Bound queue.

**Non-Goals:**
- Modifying embedded audio tags (ID3, Vorbis, MP4, etc.).
- Modifying or removing added library root folders (managed solely in Settings without disk deletion).
- Falling back to permanent file/directory unlinking when the FreeDesktop Trash backend fails.
- Removing or rewriting slots in local or remote Player owner queues after disk rename or delete.
- Adding row hover action buttons or new configurable keybind actions beyond the existing context-menu trigger.

## Decisions

### D1: Dependency choice and disk-mutation seam in `crates/mbv-filesystem`

- **Dependency**: Add `trash` to `[workspace.dependencies]`, and to `crates/mbv-filesystem/Cargo.toml` under `[target.'cfg(not(target_os = "android"))'.dependencies]`. `trash` has no Android backend and does not compile there, and the Android app links `mbv-filesystem` through `mbv-daemon`. Gate the whole `mutate` module and its re-exports with `#[cfg(not(target_os = "android"))]`; only `mbv-client-core` uses them, and Android does not link that crate:
  ```toml
  trash = { version = "5.4.2", default-features = false, features = ["freedesktop", "jiff"] }
  ```
  `5.4.2` is the final release (2026-12-13, MIT license, MSRV `1.87.0` within workspace MSRV `1.96`). Its author has marked the crate unmaintained and plans no more fixes; that is an accepted risk (see Risks). Using `default-features = false` with `["freedesktop", "jiff"]` keeps the crate purely synchronous (no `portal`/`zbus`/`tokio` edge) and implements the FreeDesktop Trash specification (XDG trash directories, mount-point `.Trash-$UID`, `.trashinfo` metadata, atomic collision suffixes). `trash::delete` canonicalizes only the parent of a path, so a symlink is moved as the symlink.
  - *Alternative considered*: Hand-rolling FreeDesktop Trash (`$XDG_DATA_HOME/Trash` + per-mount `.Trash-$UID` + `.trashinfo` URL encoding + cross-device fallback). Rejected because mount-point trash resolution and `.trashinfo` collision atomicity are subtle edge cases already solved by `trash`.
  - *Alternative considered*: `trash2` `5.8.0`, a fork by another publisher with the same API. Rejected because it was first published on 2026-12-26 and has no track record, and the author of `trash` does not name it as a successor.

- **Domain errors**: Extend `FilesystemError` in `crates/mbv-filesystem/src/error.rs` with domain variants (no `anyhow`/`thiserror`):
  - `InvalidName` (empty/whitespace-only, contains `/` or `\0`, or equals `.` / `..`)
  - `AlreadyExists` (destination path already exists on rename)
  - `OutsideLibrary` (target equals library root canonicalizes outside every provided library root, or contains a provided library root)
  - `TrashFailed(String)` (error returned by `trash::delete`)

- **Containment & mutation module** (`crates/mbv-filesystem/src/mutate.rs`, re-exported from `lib.rs`):
  - One target type, so a batch can hold items of several libraries:
    ```rust
    pub struct LibraryEntry {
        /// The added folder whose list shows the item.
        pub library: PathBuf,
        /// The item's original row path.
        pub path: PathBuf,
    }
    ```
  - Containment rule `verify_strictly_inside(added_folders: &[PathBuf], entry: &LibraryEntry) -> Result<(), FilesystemError>`. `added_folders` is **every** added Filesystem folder, readable or not. Each refusal is `Err(FilesystemError::OutsideLibrary)`:
    1. Refuse an `entry.path` with a `..` component. Canonicalize `entry.library`, the parent of `entry.path`, and `entry.path` itself.
    2. The canonical parent must be `entry.library` or inside it, and the canonical target must be strictly inside `entry.library`. Check only the item's own library: a link from library A into library B would otherwise change B while only A refreshes.
    3. Refuse when any canonical added folder is equal to the canonical target or inside it (`added.starts_with(&canonical_target)`). Settings accepts nested added folders (it refuses only an identical path), so with `/music` and `/music/jazz` both added, `/music/jazz` passes step 2 and only this check protects it. An added folder that does not exist cannot be canonicalized and is skipped, because nothing is there to move.
    A dangling symlink (`symlink_metadata` says symlink, `canonicalize` answers `NotFound`) needs only the parent check, because the operation moves the link itself. mbv lists such a link as a file, so the user must be able to remove it.
  - Use canonical paths **only** for the containment check — never pass the canonicalized target to `fs::rename`, `trash::delete`, or nested-path deduplication, and never return canonical paths to callers. Operating on and returning the original row paths preserves the configured library-root prefix (even when an added folder is reached through a symlink) and ensures a symlink pointing to another item inside a library renames or trashes the symlink itself rather than its target.
  - Rename function `rename_entry(added_folders: &[PathBuf], entry: &LibraryEntry, new_name: &str) -> Result<PathBuf, FilesystemError>`:
    1. Validate `new_name` (reject if `new_name.trim().is_empty()`, contains `'/'`, `'\\'`, `'\0'`, or equals `"."` or `".."`). Return `Err(FilesystemError::InvalidName)`.
    2. Run `verify_strictly_inside(added_folders, entry)`; `target` below is `entry.path`.
    3. Determine whether `target` is a file or directory via `fs::metadata(target)` (following symlinks as folder listing does, so a symlink to an audio file preserves its own extension on `target`, while a symlink to a folder keeps full-name semantics). A dangling symlink is a file.
    4. For a file, preserve `target.extension()`: assemble `format!("{new_name}.{ext}")` if an extension exists, else `new_name.to_owned()`. For a directory, use `new_name.to_owned()`.
    5. Compute `dest = target.with_file_name(&final_name)`. If `dest == target`, return `Ok(target.to_path_buf())` (no-op).
    6. Check collision: `fs::symlink_metadata(&dest).is_ok()` (catches existing files, directories, and dangling symlinks) — if it already exists, return `Err(FilesystemError::AlreadyExists)`.
    7. Execute `fs::rename(target, &dest)?` and return `Ok(dest)`.
  - Structured batch outcome and Trash function:
    ```rust
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrashBatchOutcome {
        /// Original row paths successfully moved to Trash.
        pub trashed: Vec<PathBuf>,
        /// Original row paths that failed to move to Trash, paired with each error.
        pub failed: Vec<(PathBuf, FilesystemError)>,
    }
    ```
    `trash_entries(added_folders: &[PathBuf], entries: &[LibraryEntry]) -> Result<TrashBatchOutcome, FilesystemError>` (and testable `trash_entries_with` seam accepting a `FnMut(&Path) -> Result<(), FilesystemError>`):
    1. Validate every target with `verify_strictly_inside` up front so a batch containing an out-of-bounds path returns `Err(err)` atomically before moving anything.
    2. Deduplicate nested paths on the **original row paths**: sort targets by path component depth (shortest first) and skip any target that `starts_with` an already-kept ancestor target (prevents spurious `NotFound` when multi-selecting both a folder and tracks inside it).
    3. Attempt `trash::delete(&path)` on **every** outermost original path without stopping early on the first error, recording successes in `outcome.trashed` and errors (`FilesystemError::TrashFailed(e.to_string())`) in `outcome.failed`, and return `Ok(outcome)`.

### D2: Shared target identity and single eligibility boundary

Define a neutral target struct in `mbv-ui-model` (e.g., `crates/mbv-ui-model/src/filesystem.rs` or in `context_menu.rs`):
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesystemEntryKind {
    File,
    Directory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesystemItemTarget {
    /// Absolute path of the added Filesystem library folder containing this item.
    pub library: String,
    /// Absolute path of the file or sub-folder on disk.
    pub path: String,
    /// Whether this target is an audio file or a sub-folder.
    pub kind: FilesystemEntryKind,
}
```
Helper methods on `FilesystemItemTarget`:
- `editable_name(&self) -> String`: for `File`, `Path::new(&self.path).file_stem()` as UTF-8; for `Directory`, `Path::new(&self.path).file_name()` as UTF-8.
- `extension(&self) -> Option<String>`: for `File`, `Path::new(&self.path).extension()` as UTF-8; `None` for `Directory`.
- `display_name(&self) -> String`: `Path::new(&self.path).file_name()` as UTF-8 (fallback to `self.path`).

Single eligibility gate on `App` (`crates/mbv-client-core`):
- `App::filesystem_item_target(&self, library: &str, abs_path: &str, kind: FilesystemEntryKind) -> Option<FilesystemItemTarget>`:
  - Requires Filesystem Service enabled (`self.config.service_enabled(Service::Filesystem)`).
  - Requires `library` to match a currently readable added Filesystem folder (`self.filesystem_music_folder_index_of(library).is_some()`).
  - Requires `Path::new(abs_path)` to be strictly inside `Path::new(library)` (`abs != root && abs.starts_with(root)` and no `..` component).
  - Requires that no added Filesystem folder, readable or not, is equal to `abs_path` or inside it (`!added.starts_with(abs)` for each folder in the added-folder list), so a nested added folder and each parent folder that contains one offer no Rename or Delete.
- `App::filesystem_item_target_for_queue_item(&self, item: &FilesystemQueueItem) -> Option<FilesystemItemTarget>`:
  - Requires `item.origin == filesystem::this_machine()`.
  - Joins `Path::new(&item.library)` with relative `item.path` (rejecting any absolute/`..` component), then delegates to `self.filesystem_item_target(&item.library, &joined, FilesystemEntryKind::File)`.

Every list surface (Folders view, Grouped view, Queue panel, Home screen, Library multi-selection) calls these two methods to decide whether Rename/Delete appear. That guarantees uniform eligibility and exclusion rules everywhere:
- Added library root folders fail `abs != root` -> excluded.
- A sub-folder that is, or contains, another added folder fails the added-folder check -> excluded.
- Synthesized Grouped Artist rows never construct a `FilesystemItemTarget` -> excluded.
- Remote/shared tracks fail `item.origin == this_machine()` -> excluded.
- Disabled Service or removed folder fails the Service/folder check -> excluded.

### D3: Off-frame worker execution and hermetic test seam in `mbv-client-core`

Extend `FilesystemMusicReads` (or add a companion `FilesystemDiskOps` field inside `FilesystemMusic`) with two injectable closures:
- `rename: Arc<dyn Fn(&[PathBuf], &LibraryEntry, &str) -> Result<PathBuf, FilesystemError> + Send + Sync>`
- `trash: Arc<dyn Fn(&[PathBuf], &[LibraryEntry]) -> Result<TrashBatchOutcome, FilesystemError> + Send + Sync>`

`FilesystemMusicReads::disk()` wires them to `mbv_filesystem::rename_entry` and `mbv_filesystem::trash_entries`. `FilesystemMusicReads::nothing()` wires no-op/stub closures so unit tests never touch real disk or OS Trash.

Add `App` methods and events:
- `App::request_delete_filesystem_items(&mut self, targets: Vec<FilesystemItemTarget>)`:
  - Re-validates eligibility of targets; if empty, does nothing.
  - Deduplicates nested paths for display count.
  - Calls `self.ask_confirm(ConfirmModal::two_button(message, "Move to Trash", "Cancel", ConfirmAction::DeleteFilesystemItems(targets)))`.
- `App::apply_confirm_action` handles `ConfirmAction::DeleteFilesystemItems(targets)` on `Key::Enter`:
  - Re-runs `App::filesystem_item_target` for every target and gathers every added folder, readable or not (`added_folders`). If any target is no longer eligible, flashes an error toast and returns without spawning.
  - Spawns a worker thread running `(reads.trash)(&added_folders, &entries)` and sending `LibEvent::Music(MusicEvent::FilesystemDeleted { generation, targets, result })`.
- `App::spawn_rename_filesystem_item(&mut self, target: FilesystemItemTarget, new_name: String)`:
  - Performs lightweight name validation (empty/separator/`.`/`..`) and no-op check (`new_name == target.editable_name()`) right away so invalid drafts give immediate feedback, then re-runs `App::filesystem_item_target` (an error toast on refusal), gathers `added_folders`, and spawns a worker thread running `(reads.rename)(&added_folders, &entry, &new_name)` and sending `LibEvent::Music(MusicEvent::FilesystemRenamed { generation, target, result })`.
- **Reads that overlap a disk change.** A folder read that starts before the change and lands after it would paint the old rows, and the refetch of D6 starts nothing while that read is in flight. `FilesystemMusic` holds per-library change counters, `Arc<Mutex<HashMap<PathBuf, u64>>>`, and one bounded helper that each Filesystem list read worker uses (groups, group albums, album tracks, folder entries, level fill):
  1. Note that library's counter, then read the disk without holding the lock.
  2. Lock the counters. If that library's counter is unchanged (or the retry bound is reached), send the result while the lock is held. If it changed, release the lock and read again.

  The rename and trash workers lock and increase the counters of every added folder containing a changed path only after a successful disk operation (when something actually moved) and before they send their own event. All these events pass through the App's one ordered channel, so a result from before the change always lands before the operation's event, and each later result is fresh, while reads of unrelated libraries are undisturbed. The early return of a refetch is then correct, because the read in flight answers fresh rows. Play and enqueue reads do not use the helper.
- On landing (`MusicEvent::FilesystemDeleted` / `MusicEvent::FilesystemRenamed`):
  - Guard with `self.filesystem_runtime.accepts(generation)`.
  - For `FilesystemRenamed`: on `Err(err)`, log structured warning and flash an error toast; on `Ok(new_path)`, run D6 cache invalidation, refresh, and GUI reconciliation for the affected library root.
  - For `FilesystemDeleted`:
    - On `Err(err)` (pre-move containment/validation failure): nothing moved on disk; log structured warning and flash an error toast.
    - On `Ok(outcome)`: if `!outcome.trashed.is_empty()`, run D6 cache invalidation, refresh, and GUI reconciliation for every trashed path (even when `outcome.failed` is non-empty, so trashed items never stay stale on screen). If `!outcome.failed.is_empty()`, log structured warnings and flash an error toast reporting the failure(s); otherwise flash a brief info toast confirming the move to Trash. Existing Bound queue slots are untouched in all cases.

### D4: Context menu integration across every list

1. **`ContextAction` additions** (`crates/mbv-ui-model/src/context_menu.rs`):
   - `FilesystemRename(FilesystemItemTarget)`
   - `FilesystemDelete(Vec<FilesystemItemTarget>)`
   - Update `ContextAction::is_shuffle` (`false`) and `is_bulk_action` (`true` for `FilesystemDelete` when `targets.len() > 1`).

2. **Folders view** (`crates/mbv-gui/src/gui_core/gui_library/filesystem_folders.rs`, `item_menu.rs`, `item_actions.rs`):
   - Add `GuiLibraryMenuRow::FilesystemFolder { dest: MusicDestination, member_idx: usize, dir: String, track_id: Option<String> }` and `GuiLibraryMenuTarget::FilesystemFolder { dest, library_root: String, dir: String, track_id: Option<String> }`.
   - Handle `GuiListAct::Menu(key)` in `filesystem_folders::resolve` (for tree folder rows and tree track rows) and in `filesystem_folders::resolve_hero` (for Hero tracklist rows), returning `GuiLibraryCommand::row_menu(...)`.
   - Build entries in `item_menu.rs`:
     - Folder row: `Play All`, `Shuffle`, `Enqueue`, plus (when `app.filesystem_item_target(&library_root, &dir, Directory)` is `Some(target)`) `Rename` and `Delete`.
     - Track row: `Play`, `Enqueue`, plus (when `app.filesystem_item_target(&library_root, &track_id, File)` is `Some(target)`) `Rename` and `Delete`.
   - Populate `hero.menu` in `filesystem_folders::hero_frame` by filtering `HERO_BUTTON_LABELS` (`Play`, `Play All`, `Shuffle`, `Enqueue`) out of the selected folder's menu entries — so selecting a sub-folder shows `Rename` and `Delete` in Hero More-actions, while selecting a library root shows none. Handle `GuiHeroAct::MenuEntry(index)` in `filesystem_folders::resolve_hero`.

3. **Grouped view** (`crates/mbv-gui/src/gui_core/gui_library/music/resolve.rs`, `item_menu.rs`):
   - In `music/resolve.rs`: when `GuiListAct::Menu(key)` hits a `Collection` row (`collection_row_of(key.as_str())`) on a Filesystem destination, emit `GuiLibraryCommand::row_menu(GuiLibraryMenuRow::FilesystemFolder { dest, member_idx, dir: collection_key, track_id: None })` (using the member folder that owns `collection_key`, which is an absolute path; `collection_row_of` and `row_in_collection` read such keys since the row key fix that precedes this change; when aggregated, `collection_key == library_root`, so `filesystem_item_target` returns `None` and the menu offers `Play All`, `Shuffle`, `Enqueue` without Rename/Delete; when non-aggregated `["group", "album"]`, `collection_key` is a group sub-folder strictly inside the root, so `Rename` and `Delete` appear!).
   - In `item_menu.rs` (`music_entries` / `single_menu_entries` for `GuiLibraryMenuTarget::Music`): when `dest.service == MusicService::Filesystem`, resolve `MusicRowTarget::Album(album_id)` -> `Directory` and `MusicRowTarget::Track { track_id, .. }` -> `File` via `App::filesystem_item_target`, with the library of the member that `music_row_destination(app, gui, dest, target)` answers and not `dest`'s own library: an aggregate's `dest` names only its first folder, so each other folder's rows would lose the entries. `single_menu_entries` and `gui_library_menu` therefore take `gui` too. Append `Rename` and `Delete` after `Enqueue`. Leave `MusicRowTarget::Artist(_)` untouched (no Rename/Delete).
   - Because `music/neutral.rs`'s `hero_menu` already builds from `core.gui_library_menu(dest, &MusicRowTarget::Album(..))` and filters out `HERO_BUTTON_LABELS`, the Album Hero's More-actions menu automatically gains `Rename` and `Delete`!
   - Also mark `Delete` entries with `destructive: true` in `GuiMenuEntryFrame` / `row_menu_entries` (matching `GuiRowMenuEntry` and Playlists' destructive Delete tone).

4. **Queue panel** (`crates/mbv-gui/src/gui_core/gui_client_state/row_menu.rs`, `overlay.rs`):
   - In `open_gui_row_menu`, for a single-row menu where `queue_item` is `QueueItem::Filesystem(track)`, if `self.app.filesystem_item_target_for_queue_item(track)` returns `Some(target)`:
     - Append `"Rename file"` (`ContextAction::FilesystemRename(target.clone())`) and `"Delete file"` (`ContextAction::FilesystemDelete(vec![target])`) — placed clearly after `"Remove from queue"` (or grouped before `"Clear queue"`, with `"Delete file"` carrying `destructive: true`).
   - `execute_gui_overlay_entry` runs both actions through the shared step of item 7.

5. **Home screen** (`crates/mbv-gui/src/gui_core/gui_library/item_menu.rs`):
   - In `menu_target` for `GuiLibraryMenuRow::Home(home)`, match `QueueItem::Filesystem(track)` into a `GuiLibraryMenuTarget::FilesystemHome(track)` whose menu offers `Play`, `Enqueue`, plus (when `app.filesystem_item_target_for_queue_item(&track)` returns `Some(target)`) `Rename` and `Delete`.

6. **Library multi-selection** (`crates/mbv-gui/src/gui_core/gui_library/item_menu/selection.rs`):
   - When every row of a multi-selection is a Filesystem row, offer `Play`, `Shuffle`, `Enqueue`, and, if EVERY target resolves to `Some(FilesystemItemTarget)`, `Delete` (`ContextAction::FilesystemDelete(all_targets)`). Never offer `Rename` on a multi-selection.
   - Add an arm for these sets to `selection_menu_entries` and `run_selection_menu_entry`, before the `music_selection` arm. It accepts `FilesystemFolder` rows alone (Folders view) and mixed with `Music` rows (a group folder marked together with an album in Grouped view). Today such a set falls through to `home_selection_items`, which answers `None`, so no menu opens. Playback runs row by row, as `run_music_selection_entry` does.

7. **Running the two actions** (core-owned `ContextAction` dispatch):
   - `App::execute_context_action` handles both `FilesystemRename(target)` (calling `App::request_rename_filesystem_item`, which re-validates eligibility and raises `OverlayRequest::RenameFilesystem(target)`) and `FilesystemDelete(targets)` (calling `App::request_delete_filesystem_items`, which raises `OverlayRequest::Confirm`). Every menu surface (Queue, Library rows, Hero More-actions, Home, and multi-selection) routes both through the shared core executor with no GUI pre-step.
   - `run_single_menu_entry` also handles Play, Shuffle, and Enqueue for `FilesystemFolder` (`play_filesystem_folder`, `enqueue_filesystem_folder`) and Play and Enqueue for `FilesystemHome` (`home_play_target`, `home_enqueue_target`), letting other actions fall through to `App::execute_context_action_with_stores`.

### D5: Window-modal Rename overlay (`GuiOverlay::RenameFilesystem`)

Using a window-modal overlay (rather than inline `GuiRowRole::Field` rows) lets Rename work identically across Tree lists, Flat Hero tracklists, Hero More-actions, Queue rows, and Home rows, and automatically enforces single-modal exclusivity via `GuiClientState::overlay`.

- **Core/GUI state** (`crates/mbv-ui-model/src/overlay.rs`, `crates/mbv-client-core/src/app/state/overlay_requests.rs`, `crates/mbv-gui/src/gui_core/gui_client_state/overlay.rs` & `projection.rs`):
  - Add `OverlayRequest::RenameFilesystem(FilesystemItemTarget)` raised by `App::request_rename_filesystem_item` (mirroring `OverlayRequest::Confirm(ConfirmModal)`), drained by the GUI core thread's `apply_pending_overlay_request` into `GuiOverlay::RenameFilesystem { request_id: u64, target: FilesystemItemTarget }`.
  - Opening `RenameFilesystem` replaces any open row menu (and cannot open while a mandatory modal like `DaemonLost` is active; opening a mandatory modal or `Confirm` replaces it).
  - Add `GuiOverlayProjection::RenameFilesystem` and `GuiOverlayFrame::RenameFilesystem`:
    ```rust
    RenameFilesystem {
        request_id: u64,
        heading: String,          // e.g. "Rename file" or "Rename folder"
        initial_name: String,     // stem for file, full name for directory
        extension: Option<String>, // e.g. Some(".flac") for files, None for directories
    }
    ```
- **Bridge intent** (`crates/mbv-gui/src/bridge/` & `core_thread/intents.rs`):
  - Add `CoreInput::CommitFilesystemRename { request_id: u64, name: String }` and `CoreInput::CancelFilesystemRename { request_id: u64 }` (carried via `CoreLink` just like `CoreInput::List`/`CoreInput::Hero`).
  - `request_id` prevents a stale commit from a closed dialog from renaming a later target.
  - On commit: an unchanged name closes the overlay without touching disk. A name that is blank, holds a separator, or is `.` or `..` flashes the error toast and keeps the dialog open, so the user can correct it. Any other name closes the overlay and calls `self.app.spawn_rename_filesystem_item(target, name)`.
- **Window component** (`crates/mbv-gui/src/window/components/rename_overlay.rs`, mounted in `window/app/render.rs`):
  - Reuses POPUP BASE's `PopupLook::Modal` scrim and `DialogLook::Confirm` card style tokens, with:
    - Heading line (`"Rename file"` / `"Rename folder"`)
    - `Field` component (`open: Some(true)` for auto-focus, `value` held in a local signal reset when `request_id` changes, `on_input`, `on_commit`, `on_cancel`) + read-only extension suffix text (e.g., `.flac`) when `extension.is_some()`
    - Action buttons (`Rename` affirmative, `Cancel` cancel) matching `Dialog` button chrome.
  - A press on the scrim cancels the dialog. A press inside the card must not: stop `onpointerdown` at the card, as `popup/press.rs` `inside_press` does. Neither `Field` nor the dialog card stops it today, so a press in the text field would reach the window root, which sends `CoreInput::OutsidePress`, and `dismiss_open_gui_overlay` would close the dialog.
  - Blitz clears the input's focus on a button press, so a refused commit puts the focus back into the field.
- **Window key routing** (`crates/mbv-gui/src/window/screen_gate.rs`):
  - In `route_screen_key` step (1): when `sections.overlay.peek()` is `Some(GuiOverlayFrame::RenameFilesystem { .. })`:
    - Return `Some(KeyOutcome::Core(target))` on bare `"Escape"` (so even if focus leaves the `<input>`, Esc cancels via `GuiOverlay::RenameFilesystem` in core).
    - Return `Some(KeyOutcome::Text)` on every other key so native text editing in `<input>` works without triggering playback or navigation shortcuts!
  - In `overlay.rs` key handling: `GuiOverlay::RenameFilesystem { .. }` dismisses on `Key::Esc` and swallows all other keys if they ever reach core.

### D6: Post-operation cache invalidation and view refresh

When `MusicEvent::FilesystemRenamed` succeeds or `MusicEvent::FilesystemDeleted` reports non-empty `outcome.trashed`:
Refresh only what the change touched: a rename of one file must not read the tags of the whole library again. The held rows stay painted until each reread lands. For each changed path (a deleted path, or the old path of a rename), the **affected level** is the level folder that contains it: the library root in the album-only shape (`filesystem_album_only_for`), else the group folder that is equal to the path or an ancestor of it. A path directly under the root of a group-shape library has no affected level unless it is a group folder itself.

Do both steps for every readable library that contains the changed path, not only the one whose list showed it: with `/music` and `/music/jazz` both added, one file shows in both.

1. In `App` (`crates/mbv-client-core`), on the landing:
   - **Forget what is gone.** Remove the album track lists, track counts, covers, folder listings, and failure marks keyed at or under a changed path, and the same for the new path of a rename. Evict the removed covers' images (`drop_filesystem_cover_images`).
   - **Album tracks.** Reread, through `music_refetch_album_tracks`, each cached album that is an ancestor of a changed path. Leave every other track list as it is: in Grouped view a track list loads only when its album is picked or opened, or while an artist page shows, so a dropped list leaves the Hero tracklist and the open tree albums empty until the user presses them again.
   - **Level fill.** For the affected level, or for the renamed group's new path, do what `refresh_filesystem_level_fills` does for one level: remove its `album_artist_levels` entry, take the covers under it and evict their images, and queue its fill again. Without the removal `LevelFillState::action_for` answers `NoWork`, and the level keeps no covers, counts, or tag artists. Every other level stays `Filled`.
   - **Groups.** In the group shape call `music_refetch_groups`, which keeps the held groups until the new ones land. Do not drop the groups first: `music_source_keys` reads them, and an empty answer makes the Grouped view blank and its refresh fetch nothing.
   - **Folder listings.** Refetch the loaded listing of the changed path's parent folder and every loaded listing at or under the affected level (their covers were taken). For a renamed folder, also fetch the new path of each listing that was loaded under the old one, so open folders stay filled.
   - Record `FilesystemMutationNotice { libraries, deleted: Vec<PathBuf>, renamed: Option<(PathBuf, PathBuf)> }` for the GUI.
   - Flash a brief info toast confirming the rename or the move to Trash, unless a partial failure already flashed an error toast.
2. In `GuiCore`, in the same step, after it drains the waiting Client fetch events and whatever view is active (the change can come from the Queue or Home, and the user can switch to Grouped view later):
   - **Grouped album rows** (`gui.music_albums`, stored under the affected member's own `MusicDestination`, also in an aggregate): remove each entry whose group key is at or under a changed path, and call `store::refetch_group_albums` for each remaining entry whose group key is an ancestor of one. Do not use `refresh_music` for this: it returns early in Folders view. A new or renamed group has no entry, so the usual ensure step loads it.
   - **Rename moves the picks.** Rewrite the old path to the new path in `filesystem_folder_selected` (`dir` and `track_id`), `music_kept_albums`, `music_artist_pages` (the collection), and `music_open_collections`. Load a moved album pick with `app.music_fetch_album_tracks(&library, &new_path)`, where `library` is the notice's library that holds the pick. `load_music_album_tracks` cannot find the owner of a path that no list holds yet, and falls back to the aggregate's first folder.
   - **Delete clears the picks** at or under a deleted path, so the Hero takes its usual fallback.
   - Clear stale list marks if any marked row was deleted or renamed.

## Risks / Trade-offs

- **[Risk] Symlink inside a library pointing outside or inside the library, or library root reached via symlink** → **Mitigation**: `verify_strictly_inside` canonicalizes the item's own library, the target's parent, and the target to reject any link that leaves that library or targets a library root itself. Once containment passes, `rename_entry`, `trash_entries`, and nested-path deduplication operate on and return the **original row paths** (`dest = target.with_file_name(...)`), so a symlink to another item in the same library renames or trashes only the symlink itself (leaving the real target intact), and configured symlinked library roots keep matching cache/selection paths.
- **[Risk] Rename changes filename on disk, but tagged track still displays its embedded title tag** → **Mitigation**: Deliberate product choice (user requested filename stem rename leaving audio tags untouched). In the Rename dialog, pre-filling the filename stem and showing the preserved extension makes it clear the user is renaming the file on disk.
- **[Risk] Queue holds a Filesystem track that was just deleted or renamed on disk** → **Mitigation**: Deliberate product choice (consistent with removing a folder in Settings). Existing queue slots stay intact; if the user later plays a deleted/renamed track, the Owner's existing load-failure reporting handles it cleanly.
- **[Risk] Trash unavailable on minimal/headless Linux or certain mounted filesystems (e.g. network mounts without `.Trash`)** → **Mitigation**: `trash::delete` returns an explicit error, mapped to `FilesystemError::TrashFailed(String)` and shown via an error toast. Never fall back to permanent deletion.
- **[Risk] Stale rename/delete after Settings disables Filesystem or removes the folder while dialog is open** → **Mitigation**: Re-validate `Service::Filesystem` enablement and eligibility both when submitting/confirming and inside the worker via `verify_strictly_inside`, and gate worker completion with `filesystem_runtime.gate.generation()`.
- **[Risk] `trash` is unmaintained and will get no more fixes** → **Mitigation**: Accepted. The version is final and stable, only `trash::delete` on Linux is used, and the call sits behind the `trash_entries_with` seam, so a later replacement changes one function.
- **[Risk] One added folder is inside another added folder** → **Mitigation**: The eligibility gate (D2) and `verify_strictly_inside` (D1) both refuse a target that is, or contains, any added folder.

# Proposal

## Why

Users managing local music through mbv's Filesystem Service currently have to leave mbv and open an external file manager to rename or remove misnamed or unwanted audio files and folders. Adding safe, confirmed Rename and Delete actions directly to Filesystem media items — wherever those items appear in any list — makes day-to-day local library curation self-contained inside mbv.

## What Changes

- Add disk-backed **Rename** and **Delete (Move to Trash)** operations for local Filesystem audio files and sub-folders, strictly bounded to entries inside an enabled, readable Filesystem library folder.
- Expose **Rename** and **Delete** in the context menu (and Hero More-actions menu where applicable) wherever local Filesystem media items appear in any list:
  - Filesystem destination **Folders** view (sub-folder tree rows, track tree rows, Hero tracklist rows, and Hero More-actions menu)
  - Filesystem destination **Grouped** view (non-root group/collection folder rows, album folder rows, track rows, Hero tracklist rows, and Hero More-actions menu)
  - **Queue** panel (single-row menu for a local Filesystem track, labelled distinctly from queue removal)
  - **Home** screen (single-row menu whenever a local Filesystem item appears there)
  - **Library multi-selection** (bulk Delete when every selected item is a deletable local Filesystem file or sub-folder; no bulk Rename)
- Exclude items that do not map to a mutable local entry inside a library: added library root folders (managed in Settings without touching disk), sub-folders that are or contain another added folder, synthesized Grouped Artist rows, remote/shared Filesystem tracks originating on another machine, and items belonging to a disabled Filesystem Service or removed folder.
- Move deleted items to the system Trash (FreeDesktop Trash) after confirmation in the shared confirmation modal; never permanently delete on disk.
- Rename files by editing the filename stem while preserving the file extension, and rename directories by their full folder name, leaving embedded audio tags untouched. Present a window-modal Rename dialog so Rename works identically from every list surface.
- Refresh affected Filesystem library caches and views after a successful rename or delete while leaving existing Queue entries untouched (consistent with removing a folder in Settings).

## Capabilities

### New Capabilities
- `filesystem-item-management`: Safe local rename (stem-preserving for audio files, full name for sub-folders) and move-to-Trash deletion for Filesystem files and sub-folders, including containment checks, confirmation modal, window-modal rename input, off-frame execution, post-operation library refresh, and error reporting.

### Modified Capabilities
- `filesystem-music-library`: Plain Folders view tree rows, Hero tracklist rows, and Hero More-actions menu open context menus matching the library action set.
- `context-menu`: Context menus across all lists displaying local Filesystem media items (Folders view, Grouped view, Hero tracklists, Queue, Home, and Library multi-selection) offer Rename and Delete for eligible items and exclude ineligible items; the Rename dialog participates in single-modal exclusivity.

## Impact

- **Dependencies**: Adds `trash` (exact version and features specified in `design.md`) to workspace and `crates/mbv-filesystem` for FreeDesktop Trash support.
- **Crates affected**: `mbv-filesystem` (containment validation, rename, trash), `mbv-ui-model` (confirm action & context action variants), `mbv-client-core` (disk-operation worker seam, `App` commands/events, confirm dispatch, cache invalidation/refresh), `mbv-gui` (Folders view menus, Grouped view collection/album/track menus, Queue and Home menus, multi-selection Delete, window-modal Rename overlay).
- **Non-goals**: Editing embedded audio tags; deleting or renaming added library root folders; permanently deleting files when Trash fails; mutating or removing existing entries in local or remote Player owner queues; adding row hover buttons or dedicated keyboard shortcuts beyond the existing context-menu key.

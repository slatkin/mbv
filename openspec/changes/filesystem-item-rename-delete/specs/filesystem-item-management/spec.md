# filesystem-item-management Specification

## Purpose

Defines safe disk-backed rename and move-to-Trash deletion for local Filesystem audio files and
sub-folders, including library containment enforcement, modal confirmation and rename input,
off-frame execution, post-operation library refresh, and error reporting.

## ADDED Requirements

### Requirement: Disk mutations stay strictly inside an enabled added Filesystem folder
Filesystem rename and delete SHALL act only while the Filesystem Service is enabled, and only on a
target that resolves strictly inside the added readable library folder whose list shows it. They SHALL refuse a target
that is or contains any added library folder, or that leaves its library through relative segments
or symbolic links. A refused operation SHALL leave the disk unchanged.

#### Scenario: Attempting to mutate an added library root folder
- **GIVEN** an added Filesystem library folder exists
- **WHEN** a rename or delete operation targets that library root folder itself
- **THEN** the operation is refused, nothing on disk changes, and a failure is reported

#### Scenario: Attempting to mutate a folder that holds another added folder
- **GIVEN** a folder and one of its nested sub-folders are both added Filesystem library folders
- **WHEN** a rename or delete operation reached through the outer library targets the nested added folder or a folder that contains it
- **THEN** the operation is refused, nothing on disk changes, and a failure is reported

#### Scenario: Attempting to mutate a path outside every added folder
- **WHEN** a rename or delete operation targets a path outside every added readable Filesystem folder, including via symbolic link traversal
- **THEN** the operation is refused, nothing on disk changes, and a failure is reported

#### Scenario: Filesystem Service is disabled before execution
- **GIVEN** a confirmation or rename dialog was opened for a Filesystem item
- **WHEN** the Filesystem Service is disabled before the user confirms the operation
- **THEN** the operation is refused, nothing on disk changes, and a failure is reported

### Requirement: Delete moves Filesystem items to the system Trash after confirmation
Choosing Delete on eligible Filesystem items SHALL open the shared confirmation modal naming the
item (or item count for a multi-selection) before touching disk; cancelling SHALL change nothing.
Confirming SHALL move each outermost target to FreeDesktop Trash off the frame path, skipping
descendants of an already-selected folder. If Trash fails, mbv SHALL NOT fall back to permanent
deletion and SHALL report the failure via toast.

#### Scenario: Confirming single-item Delete moves it to Trash
- **GIVEN** an eligible Filesystem audio file or sub-folder exists on disk
- **WHEN** the user chooses Delete and confirms the confirmation modal
- **THEN** the file or sub-folder is moved to the system Trash rather than permanently unlinked

#### Scenario: Cancelling Delete leaves disk unchanged
- **WHEN** the user chooses Delete and cancels the confirmation modal
- **THEN** the modal closes and the file or sub-folder remains untouched on disk

#### Scenario: Trash backend is unavailable or fails
- **WHEN** the user confirms Delete and moving the item to Trash fails
- **THEN** the file or sub-folder is not permanently deleted and an error toast reports the failure

#### Scenario: Multi-selection includes a folder and a track inside it
- **GIVEN** a multi-selection contains both an album folder and a track inside that album folder
- **WHEN** the user confirms bulk Delete
- **THEN** the album folder is moved to Trash once without reporting a missing-file error for the nested track

#### Scenario: Bulk Delete partially fails
- **GIVEN** a multi-selection contains multiple eligible Filesystem items and moving one of them to Trash fails while another succeeds
- **WHEN** the user confirms bulk Delete
- **THEN** every remaining target is still attempted, items that moved to Trash are refreshed out of library views, and an error toast reports the failure without permanently deleting any item

#### Scenario: Deleting or renaming a symlink pointing inside a library
- **GIVEN** a symlink inside an added library folder points to another file or folder inside an added library folder
- **WHEN** the user renames or deletes that symlink entry
- **THEN** only the symlink itself is renamed or moved to Trash and its target file or folder remains intact

### Requirement: Rename edits filename stem for files and full name for sub-folders
Choosing Rename on an eligible Filesystem item SHALL open a window-modal Rename dialog pre-filled
with the filename stem for audio files (preserving the file extension) or the full name for
sub-folders. Cancelling or confirming an unchanged name SHALL leave disk unchanged. Confirming a
valid new name SHALL rename the entry in place off the frame path while leaving embedded audio tags
untouched.

#### Scenario: Renaming an audio file preserves its extension and tags
- **GIVEN** an audio file with a file extension and embedded title metadata exists in a library folder
- **WHEN** the user opens Rename, enters a new stem, and confirms
- **THEN** the file is renamed in place with the new stem and the original extension, and its embedded audio tags remain unchanged

#### Scenario: Renaming a sub-folder renames the directory on disk
- **GIVEN** a sub-folder exists inside an added Filesystem library folder
- **WHEN** the user opens Rename, enters a new folder name, and confirms
- **THEN** the directory is renamed in place within its parent folder

#### Scenario: Confirming an unchanged name is a no-op
- **WHEN** the user opens Rename and confirms without changing the name
- **THEN** the dialog closes without performing a disk rename or showing an error

#### Scenario: Pressing inside the Rename dialog
- **WHEN** the Rename dialog is open and the user presses in its text field or on its card
- **THEN** the dialog stays open and keeps the draft

#### Scenario: Cancelling the Rename dialog
- **WHEN** the user opens Rename, edits the text, and cancels
- **THEN** the dialog closes and the file or sub-folder keeps its original name on disk

### Requirement: Rename validates the target name and refuses collisions
A proposed name that is empty or whitespace-only, contains a path separator or null character, or
equals `.` or `..` SHALL be rejected without touching the disk and SHALL report the refusal to the
user. A rename whose target path already exists in the same parent directory SHALL NOT overwrite
the existing entry and SHALL report the collision to the user.

#### Scenario: Invalid name with path separator is rejected
- **WHEN** the user submits a new name containing a path separator or blank text
- **THEN** nothing on disk changes and an error toast reports the refusal

#### Scenario: Target name already exists
- **GIVEN** another file or folder with the target name already exists in the same parent directory
- **WHEN** the user submits that name in Rename
- **THEN** neither entry is overwritten and an error toast reports that the target already exists

### Requirement: Rename dialog exclusively owns modal input
While the Rename dialog is open, it SHALL behave as the one active modal surface: confirming
submits the draft, cancelling dismisses it without acting, text editing keys modify only the draft,
and non-dialog shortcuts SHALL NOT act on underlying panels or open a second modal surface.

#### Scenario: Typing in the Rename dialog does not trigger playback or navigation shortcuts
- **WHEN** the Rename dialog is open and the user types letters or navigation keys
- **THEN** the input modifies only the rename draft and underlying playback and navigation stay unchanged

### Requirement: Completed operations refresh affected library views without mutating queues
After a Filesystem rename or delete succeeds on disk, mbv SHALL invalidate affected cached listings,
track counts, and covers under the affected library folder and refresh open Filesystem views so the
renamed or removed entry updates immediately without a manual refresh. Existing entries in any
local or remote Player owner queue SHALL remain untouched.

#### Scenario: Library views reflect a renamed or deleted item
- **GIVEN** a Filesystem destination is open in Folders view or Grouped view showing an album or track
- **WHEN** the user renames or deletes that item from any list, including the Queue panel
- **THEN** the affected library listings refresh automatically so the deleted item disappears or the renamed item appears under its new name

#### Scenario: A folder read overlaps the disk change
- **GIVEN** a read of a Filesystem folder started before a rename or delete inside that folder
- **WHEN** the read finishes after the rename or delete
- **THEN** the library views show the folder as it is after the change

#### Scenario: Open albums keep their tracks
- **GIVEN** a Filesystem destination in Grouped view shows an album's tracks in the Hero or in an open tree row
- **WHEN** the user deletes or renames one track of that album, or an item outside that album
- **THEN** the album keeps showing its remaining tracks without the user selecting or opening it again

#### Scenario: Queued items remain in the queue after disk delete or rename
- **GIVEN** a Filesystem track is currently present in a Bound queue
- **WHEN** the user deletes or renames that track on disk
- **THEN** the Bound queue keeps its existing slots unchanged

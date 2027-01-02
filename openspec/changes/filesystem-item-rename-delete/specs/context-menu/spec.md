# Spec Delta

## ADDED Requirements

### Requirement: Eligible local Filesystem rows offer Rename and Delete in every list
Every single-row context menu and Hero More-actions menu for an eligible local Filesystem audio file
or sub-folder SHALL offer Rename and Delete after the row's standard entries. This applies across
Folders view (tree and Hero tracklist), Grouped view (non-root group folders, albums, tracks, and
Hero tracklist), the Queue panel, and the Home screen. In the Queue panel, Rename and Delete SHALL
be distinguishable from queue removal and SHALL act on disk rather than removing the queue slot.

#### Scenario: Sub-folder and track in Folders view
- **WHEN** the user opens the context menu on a sub-folder or track in a Filesystem destination's **Folders** view
- **THEN** the menu offers Rename and Delete after the standard playback entries

#### Scenario: Group folder, album folder, and track in Grouped view
- **WHEN** the user opens the context menu on a non-root group folder row, an album row, or a track row in a Filesystem destination's **Grouped** view
- **THEN** the menu offers Rename and Delete after the standard playback entries

#### Scenario: Local Filesystem track in the Queue panel
- **GIVEN** the Queue holds a Filesystem track originating on this machine inside an enabled added Filesystem folder
- **WHEN** the user opens the context menu on that Queue row
- **THEN** the menu offers disk Rename and Delete entries distinguishable from removing the item from the queue

#### Scenario: Local Filesystem item on the Home screen
- **GIVEN** the Home screen lists a local Filesystem item inside an enabled added Filesystem folder
- **WHEN** the user opens the context menu on that Home row
- **THEN** the menu offers Rename and Delete after the row's standard playback entries

### Requirement: Ineligible Filesystem rows omit Rename and Delete
Added Filesystem library root folders (such as top-level member rows in an aggregated Filesystem
destination in **Folders** or **Grouped** view), sub-folders that are or contain another added
Filesystem folder, synthesized **Grouped** view Artist rows,
remote/shared Filesystem tracks originating on another machine, and items belonging to a disabled
Filesystem Service or a removed folder SHALL NOT offer Rename or Delete in any context menu or Hero
More-actions menu.

#### Scenario: Aggregated library root folder row
- **GIVEN** two Filesystem folders are aggregated into one destination
- **WHEN** the user opens the context menu on a top-level library root folder row in **Folders** or **Grouped** view
- **THEN** the menu offers standard playback entries and omits Rename and Delete

#### Scenario: Sub-folder that is or contains another added folder
- **GIVEN** a folder and one of its nested sub-folders are both added Filesystem library folders
- **WHEN** the user opens the context menu, in the outer library, on the nested added folder or on a folder that contains it
- **THEN** the menu offers standard playback entries and omits Rename and Delete

#### Scenario: Synthesized Artist row in Grouped view
- **WHEN** the user opens the context menu on an Artist row in a Filesystem destination's **Grouped** view
- **THEN** the menu offers standard playback entries and omits Rename and Delete

#### Scenario: Remote shared Filesystem track in the Queue
- **GIVEN** the Queue holds a Shared track originating on another machine
- **WHEN** the user opens the context menu on that Queue row
- **THEN** the menu omits disk Rename and Delete entries

#### Scenario: Local track whose folder was removed or Service disabled
- **GIVEN** the Queue holds a Filesystem track from this machine whose library folder was removed or while the Filesystem Service is disabled
- **WHEN** the user opens the context menu on that Queue row
- **THEN** the menu omits disk Rename and Delete entries

### Requirement: Library multi-selections of eligible Filesystem items offer bulk Delete without Rename
When every marked row in a Library list multi-selection is an eligible local Filesystem file or
sub-folder, the multi-selection context menu SHALL offer Delete after the standard playback entries
and SHALL NOT offer Rename. When any marked row is ineligible or belongs to another Service, the
multi-selection menu SHALL NOT offer Delete.

#### Scenario: Multi-selection of Filesystem tracks or sub-folders
- **WHEN** the user marks multiple eligible Filesystem tracks or sub-folders in a Library list and opens the context menu
- **THEN** the menu offers Play, Shuffle, Enqueue, and Delete, and omits Rename

#### Scenario: Multi-selection includes an ineligible row
- **WHEN** the user marks an eligible Filesystem sub-folder together with an added library root folder or a non-Filesystem item and opens the context menu
- **THEN** the menu omits Delete and Rename

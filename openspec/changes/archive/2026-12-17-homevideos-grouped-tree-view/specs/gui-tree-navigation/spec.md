# Spec Delta

## ADDED Requirements

### Requirement: Homevideos feed-view libraries present Incoming, Favourites, and folder groups as a tree

An Emby homevideos feed-view library SHALL present a tree list whose top-level category rows are Incoming, Favourites, and — after a spacer when any folder exists — each non-empty root folder in Service order. Each group row SHALL behave as a Music collection row and Shows section row: accordion expand/collapse only, no selection or Hero change, no hover action besides expand/collapse, no context menu, and no drag. The tree SHALL show no letter rail.

#### Scenario: Top-level groups in order

- **GIVEN** an Emby homevideos feed-view library whose root holds the non-empty folders Channel A and Channel B and an empty folder Unused
- **WHEN** the list paints
- **THEN** the top-level rows are Incoming, Favourites, a non-interactive spacer, Channel A, and Channel B, in that order
- **AND** Unused does not appear and no letter rail shows

#### Scenario: Opening a folder group closes Incoming

- **GIVEN** Incoming is open in a homevideos feed-view tree
- **WHEN** the user opens Channel A
- **THEN** Channel A opens and Incoming closes

#### Scenario: A folder group row is pressed once

- **GIVEN** the Hero shows a selected video
- **WHEN** the user presses the closed Channel A group row once or right-clicks it
- **THEN** Channel A stays closed, no menu opens, and the Hero still shows that video

#### Scenario: Videos under groups keep newest-first order and row actions

- **GIVEN** Channel A is open with two videos added on different dates
- **WHEN** the group's videos paint
- **THEN** the videos order newest-first by date added and carry selection, play, enqueue, context menu, played state, multi-select, and drag

### Requirement: Incoming filters by a 7, 14, or 30 day rolling window

Incoming SHALL list every library video (including loose root videos) whose date added falls within its active rolling window, ordered newest-first by date added, regardless of played state. The Incoming group row SHALL carry a single-choice control switching between 7, 14, and 30 days, defaulting to 7 days. Pressing a window option SHALL change the active window and update Incoming's videos and count without opening, closing, or scrolling the Incoming row, both inline and while pinned.

#### Scenario: Default 7-day window filters older videos

- **GIVEN** a homevideos feed-view library with videos added 2 days ago, 10 days ago, and 25 days ago
- **WHEN** the user opens Incoming with no saved window
- **THEN** the 7-day option is active and only the 2-day-old video appears under Incoming

#### Scenario: Switching to 14 days reveals older videos without collapsing Incoming

- **GIVEN** Incoming is open on the 7-day window
- **WHEN** the user selects the 14-day option on the Incoming row
- **THEN** Incoming stays open and now lists the 2-day-old and 10-day-old videos newest-first

#### Scenario: Switching to 30 days while Incoming is pinned

- **GIVEN** Incoming is open and scrolled so its row is pinned at the top of the list
- **WHEN** the user selects the 30-day option on the pinned Incoming row
- **THEN** the 30-day window becomes active, the 25-day-old video is included, and Incoming remains open without collapsing

#### Scenario: Videos without a parseable date added are excluded from Incoming

- **GIVEN** a video in the library has no parseable date added
- **WHEN** Incoming is open on any window
- **THEN** that video does not appear under Incoming, while still appearing under its own folder group

### Requirement: Homevideos groups load their videos lazily on open

Folder group membership and closed folder video counts SHALL come from the root folder listing and folder-level counts without fetching folder videos ahead of open. Opening Incoming, Favourites, or a folder group SHALL lazily fetch that group's items when not cached. Refreshing the library SHALL refetch only the open group's items in place without clearing painted rows or fetching closed groups.

#### Scenario: Closed folders show counts without fetching their videos

- **GIVEN** a homevideos feed-view library opens with all groups closed
- **WHEN** the root folder listing and folder counts land
- **THEN** each non-empty folder row shows its video count and no per-folder video fetch has started

#### Scenario: Opening a folder lazily loads its videos

- **GIVEN** Channel A is closed and its videos are not cached
- **WHEN** the user opens Channel A
- **THEN** Channel A fetches its videos and reveals them under the group when they arrive

#### Scenario: Reopening a failed group retries its fetch

- **GIVEN** Channel A previously failed to fetch its videos and was closed
- **WHEN** the user opens Channel A again
- **THEN** Channel A clears its failure mark and fetches its videos again

#### Scenario: Refresh refetches only the open group

- **GIVEN** Channel A is open and Channel B is closed
- **WHEN** the user triggers Refresh
- **THEN** Channel A's videos refetch in place and Channel B is not fetched

### Requirement: The Incoming window persists per homevideos library

Each homevideos feed-view library SHALL persist its selected Incoming window (7, 14, or 30 days) in the launch-location file whenever it changes and at orderly exit, and restore it on start. A library with no saved window, or after Reset UI State, SHALL default to 7 days.

#### Scenario: Incoming window survives a restart

- **GIVEN** the user selected the 30-day window for a YouTube homevideos library and quit the GUI Client
- **WHEN** the GUI Client starts again and the user opens that library
- **THEN** Incoming uses the 30-day window

#### Scenario: Reset UI State restores the default window

- **GIVEN** a homevideos library is set to the 14-day window
- **WHEN** the user runs Reset UI State
- **THEN** the library's Incoming window returns to 7 days

## MODIFIED Requirements

### Requirement: A press on a pinned row closes non-category nodes and reveals pinned categories

A press on a pinned non-category row (artist, series, season, or playlist) SHALL close that row's node, and the list SHALL scroll so the closed node's row is the first row in view under its ancestors. A press on a pinned category row (Music collection, Shows section, or homevideos group) SHALL scroll back to that category's row without closing it, keeping the true-accordion invariant. The press SHALL NOT pick the row and SHALL NOT change the Hero. A pinned row SHALL take no other gesture: no double-click, no right-click menu, no hover controls, and no drag, except an inline single-choice control carried by the category row itself.

#### Scenario: A pinned collection is pressed

- **GIVEN** the Jazz row shows pinned with the Coltrane row under it
- **WHEN** the user presses the pinned Jazz row
- **THEN** Jazz stays open, the Jazz row is the first row in view, and no row shows pinned
- **AND** the Hero does not change

#### Scenario: A pinned homevideos group is pressed

- **GIVEN** the Channel A row shows pinned while its videos are scrolled
- **WHEN** the user presses the pinned Channel A row
- **THEN** Channel A stays open, the Channel A row is the first row in view, and no row shows pinned
- **AND** the Hero does not change

#### Scenario: A pinned artist is pressed

- **GIVEN** the Jazz row shows pinned with the Coltrane row under it
- **WHEN** the user presses the pinned Coltrane row
- **THEN** Coltrane closes, Jazz stays open, the Coltrane row is the first row in view under the pinned Jazz row

#### Scenario: A pinned row is right-clicked

- **WHEN** the user right-clicks a pinned row
- **THEN** no menu opens and no node opens or closes

### Requirement: Music collections start closed and the open category persists

A Music destination with collection rows, every Shows destination, and every Emby homevideos feed-view destination SHALL show every category closed when no open category is saved. The GUI Client SHALL persist the open category (or none when all are collapsed) whenever it changes and at orderly exit, and restore it at start. A saved category that the destination no longer holds SHALL restore none. An older launch location SHALL restore its one checked Music collection or one checked homevideos folder as open, and none when it held All or several.

#### Scenario: The first start

- **GIVEN** no saved launch location
- **WHEN** the user opens Music or a homevideos feed-view library
- **THEN** every category row shows closed

#### Scenario: The open collection survives a restart

- **GIVEN** the GUI Client quit with Jazz open in Music
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** Jazz shows open and every other collection shows closed

#### Scenario: The open homevideos group survives a restart

- **GIVEN** the GUI Client quit with Incoming open in a homevideos feed-view library
- **WHEN** the GUI Client starts again and the user opens that library
- **THEN** Incoming shows open and every other group shows closed

#### Scenario: An older launch location with two checked groups

- **GIVEN** a launch location saved before this change with Hip-Hop and Soul checked in Music
- **WHEN** the GUI Client starts and the user opens Music
- **THEN** every collection row shows closed

#### Scenario: An older launch location with one checked group

- **GIVEN** a launch location saved before this change with only Soul checked in Music
- **WHEN** the GUI Client starts and the user opens Music
- **THEN** Soul shows open

#### Scenario: An older launch location with one checked homevideos folder

- **GIVEN** a launch location saved before this change with only Channel A checked in a homevideos feed-view library
- **WHEN** the GUI Client starts and the user opens that library
- **THEN** Channel A shows open

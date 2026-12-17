# gui-tree-navigation Delta Specification

## ADDED Requirements

### Requirement: Homevideos feed-view libraries present folder groups as a tree

An Emby homevideos feed-view library SHALL present a tree list below its summary panel (`gui-library-summary-panel`) whose top-level category rows are each non-empty root folder in Service order, with no Incoming, Recent, or Favourites tree rows and no top spacer. Each folder group row SHALL behave as an accordion-only category band with no letter rail.

#### Scenario: Top-level folder groups in order

- **GIVEN** an Emby homevideos feed-view library whose root holds the non-empty folders Channel A and Channel B and an empty folder Unused
- **WHEN** the tree paints below the summary panel
- **THEN** the top-level tree rows are Channel A and Channel B, in that order
- **AND** Unused, Incoming, Recent, and Favourites do not appear as tree rows and no letter rail shows

#### Scenario: Opening a second folder group closes the first

- **GIVEN** Channel A is open in a homevideos feed-view tree
- **WHEN** the user opens Channel B
- **THEN** Channel B opens and Channel A closes

#### Scenario: A folder group row is pressed once

- **GIVEN** the Hero shows a selected video
- **WHEN** the user presses the closed Channel A group row once or right-clicks it
- **THEN** Channel A stays closed, no menu opens, and the Hero still shows that video

#### Scenario: Videos under groups keep newest-first order and row actions

- **GIVEN** Channel A is open with two videos added on different dates
- **WHEN** the group's videos paint
- **THEN** the videos order newest-first by date added and carry selection, play, enqueue, context menu, played state, multi-select, and drag

### Requirement: A Movies grouped tree organizes movies into three-letter sections

An Emby Movies library in Grouped mode SHALL paint one tree list below its summary panel (`gui-library-summary-panel`) with no letter rail. Its top-level rows SHALL be one row per non-empty three-letter group (`A-C` through `Y-Z`, `#` last) holding its movies in Title order, with no Recent or Favourites tree rows and no top spacer.

#### Scenario: Movies grouped tree opens for the first time

- **WHEN** the user opens a Movies library with no saved mode or open section
- **THEN** each non-empty three-letter group shows closed below the summary panel
- **AND** no letter rail shows

#### Scenario: Empty letter groups are omitted

- **GIVEN** a Movies library whose movies only start with A and M
- **WHEN** the grouped tree paints
- **THEN** the tree shows only the A-C group and the M-O group
- **AND** no other letter group shows

## MODIFIED Requirements

### Requirement: A press on a pinned row closes non-category nodes and reveals pinned categories

A press on a pinned non-category row (artist, series, season, or playlist) SHALL close that node and scroll its row to the top under its ancestors. A press on a pinned category row (Music collection, Shows letter group, homevideos folder group, or Movies letter group) SHALL scroll back to that row without closing it. The press SHALL NOT pick the row or change the Hero, and a pinned row SHALL take no other gesture.

#### Scenario: A pinned collection is pressed

- **GIVEN** the Jazz row shows pinned with the Coltrane row under it
- **WHEN** the user presses the pinned Jazz row
- **THEN** Jazz stays open, the Jazz row is the first row in view, and no row shows pinned
- **AND** the Hero does not change

#### Scenario: A pinned Movies section is pressed

- **GIVEN** the A-C row shows pinned above scrolled movie rows
- **WHEN** the user presses the pinned A-C row
- **THEN** A-C stays open, the A-C row is the first row in view, and no row shows pinned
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

Music with collection rows, Shows, homevideos feed views, and Movies Grouped SHALL start with all category rows closed when none is saved, persist the open category whenever changed and at orderly exit, and restore it at start. A saved category the tree no longer holds — including legacy Incoming, Recent, Upcoming, or Favourites entries — SHALL restore none.

#### Scenario: The first start

- **GIVEN** no saved launch location
- **WHEN** the user opens Music, Shows, Movies, or a homevideos feed-view library
- **THEN** every category row in the tree shows closed

#### Scenario: The open collection survives a restart

- **GIVEN** the GUI Client quit with Jazz open in Music
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** Jazz shows open and every other collection shows closed

#### Scenario: The open homevideos group survives a restart

- **GIVEN** the GUI Client quit with Channel A open in a homevideos feed-view library
- **WHEN** the GUI Client starts again and the user opens that library
- **THEN** Channel A shows open and every other folder group shows closed

#### Scenario: A legacy saved summary section restores all tree groups closed

- **GIVEN** a launch location saved before this change with Incoming open in a homevideos library or Recent open in Shows or Movies
- **WHEN** the GUI Client starts and the user opens that library
- **THEN** every category row in the tree shows closed

#### Scenario: The open Movies section survives a restart

- **GIVEN** the GUI Client quit with M-O open in a Movies library
- **WHEN** the GUI Client starts again and the user opens that Movies library
- **THEN** M-O shows open and every other section shows closed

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

### Requirement: A Shows section row opens and closes and does nothing else

Each three-letter group row (`A-C` through `Y-Z`, and `#` last) of a Shows tree SHALL behave as a pure accordion category band with no selection, Hero change, context menu, drag, or other hover controls. At most one section row SHALL show open without a filter, none SHALL start open when unsaved, and the Shows tree SHALL paint no letter rail and no Recent, Upcoming, or Favourites rows.

#### Scenario: A second section opens

- **GIVEN** the A-C row shows open
- **WHEN** the user double-clicks the D-F row
- **THEN** D-F opens and A-C closes

#### Scenario: A section row is pressed

- **GIVEN** the Hero shows a series
- **WHEN** the user presses the D-F row once
- **THEN** D-F stays as it was and the Hero still shows that series

#### Scenario: Closing the open section collapses it

- **GIVEN** A-C shows open
- **WHEN** the user double-clicks A-C or presses Left on A-C
- **THEN** A-C closes and every section row shows closed

### Requirement: Homevideos groups load their videos lazily on open

Closed folder counts SHALL come from the root folder listing without fetching folder videos ahead of open. Opening the library SHALL load Recent (for the summary panel) and favourites eagerly, while opening a folder group SHALL lazily fetch that folder's videos when uncached. Refreshing SHALL refetch Recent, favourites, and only the open folder group in place without fetching closed folders.

#### Scenario: Closed folders show counts without fetching their videos

- **GIVEN** a homevideos feed-view library opens with all folder groups closed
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
- **THEN** Recent, favourites, and Channel A's videos refetch in place and Channel B is not fetched

### Requirement: A Movies section row opens and closes and does nothing else

Each three-letter group row of a Movies grouped tree SHALL behave as a pure accordion category band: pressing picks nothing and leaves the Hero unchanged, opening/closing follows single-open accordion rules, and it shows no other hover control, no right-click menu, and no drag. All section rows SHALL start closed when no open section is saved.

#### Scenario: Opening a second Movies section closes the first

- **GIVEN** A-C shows open in a Movies grouped tree
- **WHEN** the user opens the D-F section
- **THEN** D-F opens and A-C closes

#### Scenario: Pressing a Movies section row leaves the Hero unchanged

- **GIVEN** the Hero shows a selected movie
- **WHEN** the user presses the closed D-F row once
- **THEN** D-F stays closed and the Hero still shows that movie

#### Scenario: Right-clicking a Movies section row opens no menu

- **WHEN** the user right-clicks a Movies section row
- **THEN** no context menu opens

### Requirement: Movies grouped rows preserve movie row behavior and Fact columns

Movie rows inside a Movies grouped tree SHALL preserve the movie row's Fact columns (Year, Runtime, Genre fitted to the measured list width), artwork thumb, played and resume marks, selection into the Movie Hero, double-click play, hover Play and Enqueue controls, right-click context menu, multi-selection, and drag-and-drop.

#### Scenario: Movie row under a letter group shows Fact columns

- **GIVEN** a wide Movies grouped tree with the A-C section open
- **WHEN** the movie rows under A-C paint
- **THEN** each movie row shows its artwork thumb, title, the fitted Year, Runtime, and Genre Fact columns, and its played or resume mark

#### Scenario: Selecting a movie in Recent shows the Movie Hero

- **GIVEN** the Movies summary panel is on Recent above a Movies grouped tree
- **WHEN** the user presses a movie in Recent or under an open letter group
- **THEN** that movie is selected and the Hero shows that movie

## REMOVED Requirements

### Requirement: Homevideos feed-view libraries present Incoming, Favourites, and folder groups as a tree

**Reason**: Incoming (renamed to Recent) and Favourites moved out of the homevideos tree into the fixed tabbed summary panel (`gui-library-summary-panel`).
**Migration**: Replaced by "Homevideos feed-view libraries present folder groups as a tree" and `gui-library-summary-panel`.

### Requirement: Incoming filters by a 7, 14, or 30 day rolling window

**Reason**: Incoming has been renamed to Recent and moved out of the homevideos tree into the shared tabbed summary panel (`gui-library-summary-panel`), where the rolling-window selector serves both Homevideos and Podcasts.
**Migration**: Use the rolling-window selector on the Recent tab of the library summary panel.

### Requirement: The Incoming window persists per homevideos library

**Reason**: Rolling-window persistence for both Homevideos and Podcasts is now owned by `gui-library-summary-panel`.
**Migration**: Existing saved `feed_incoming_windows` entries migrate seamlessly into the shared per-library rolling-window table.

### Requirement: A Movies grouped tree organizes movies into Recent, Favourites, and three-letter sections

**Reason**: Recent and Favourites moved out of the Movies grouped tree into the fixed tabbed summary panel (`gui-library-summary-panel`) shown in both Grouped and Flat modes.
**Migration**: Replaced by "A Movies grouped tree organizes movies into three-letter sections" and `gui-library-summary-panel`.

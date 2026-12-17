# gui-tree-navigation Delta Specification

## ADDED Requirements

### Requirement: A Movies grouped tree organizes movies into Recent, Favourites, and three-letter sections

An Emby Movies library in Grouped mode SHALL paint one tree list with no letter rail. Its top-level rows SHALL be, in order: Recent, Favourites when non-empty, a spacer when any movie exists, and one row per non-empty three-letter group (`A-C` through `Y-Z`, `#` last). Recent SHALL hold up to the six newest dated movies, newest first. Favourites SHALL hold favourited movies in Title order and SHALL be omitted when empty. Each letter group SHALL hold its movies in Title order. Recent SHALL show even when empty.

#### Scenario: Movies grouped tree opens for the first time

- **WHEN** the user opens a Movies library with no saved mode or open section
- **THEN** Recent, Favourites, and each non-empty three-letter group show closed
- **AND** no letter rail shows

#### Scenario: Recent holds the latest six movies

- **GIVEN** a Movies library with ten dated movies and one undated movie
- **WHEN** the user opens Recent
- **THEN** Recent shows the six most recently added dated movies, newest first
- **AND** the undated movie does not appear in Recent

#### Scenario: Empty letter groups are omitted

- **GIVEN** a Movies library whose movies only start with A and M
- **WHEN** the grouped tree paints
- **THEN** the tree shows Recent, Favourites, a spacer, the A-C group, and the M-O group
- **AND** no other letter group shows

### Requirement: A Movies section row opens and closes and does nothing else

Recent, Favourites, and each three-letter group row of a Movies grouped tree SHALL behave as a pure category band: a press picks nothing and leaves the Hero unchanged, a double-click, the hover Expand/collapse control, and the node keys open and close it, and it shows no other hover control, no right-click menu, and no drag. At most one section row SHALL show open without a filter, and all section rows SHALL start closed when no open section is saved.

#### Scenario: Opening a second Movies section closes the first

- **GIVEN** Recent shows open in a Movies grouped tree
- **WHEN** the user opens the A-C section
- **THEN** A-C opens and Recent closes

#### Scenario: Pressing a Movies section row leaves the Hero unchanged

- **GIVEN** the Hero shows a selected movie
- **WHEN** the user presses the closed Favourites row once
- **THEN** Favourites stays closed and the Hero still shows that movie

#### Scenario: Right-clicking a Movies section row opens no menu

- **WHEN** the user right-clicks a Movies section row
- **THEN** no context menu opens

### Requirement: Movies grouped rows preserve movie row behavior and Fact columns

Movie rows inside a Movies grouped tree SHALL preserve the movie row's Fact columns (`Year`, `Runtime`, `Genre` fitted to the measured list width), artwork thumb, played and resume marks, selection into the Movie Hero, double-click play, hover Play and Enqueue controls, right-click context menu, multi-selection, and drag-and-drop.

#### Scenario: Movie row under a letter group shows Fact columns

- **GIVEN** a wide Movies grouped tree with the A-C section open
- **WHEN** the movie rows under A-C paint
- **THEN** each movie row shows its artwork thumb, title, the fitted Year, Runtime, and Genre Fact columns, and its played or resume mark

#### Scenario: Selecting a movie in Recent shows the Movie Hero

- **GIVEN** Recent shows open in a Movies grouped tree
- **WHEN** the user presses a movie row under Recent
- **THEN** that row is selected and the Hero shows that movie

## MODIFIED Requirements

### Requirement: A press on a pinned row closes non-category nodes and reveals pinned categories

A press on a pinned non-category row (artist, series, season, or playlist) SHALL close that row's node, and the list SHALL scroll so the closed node's row is the first row in view under its ancestors. A press on a pinned category row (Music collection, Shows section, or Movies section) SHALL scroll back to that category's row without closing it, keeping the true-accordion invariant. The press SHALL NOT pick the row and SHALL NOT change the Hero. A pinned row SHALL take no other gesture: no double-click, no right-click menu, no hover controls, and no drag.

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

#### Scenario: A pinned artist is pressed

- **GIVEN** the Jazz row shows pinned with the Coltrane row under it
- **WHEN** the user presses the pinned Coltrane row
- **THEN** Coltrane closes, Jazz stays open, the Coltrane row is the first row in view under the pinned Jazz row

#### Scenario: A pinned row is right-clicked

- **WHEN** the user right-clicks a pinned row
- **THEN** no menu opens and no node opens or closes

### Requirement: Music collections start closed and the open category persists

A Music destination with collection rows, every Shows destination, and every Movies destination in Grouped mode SHALL show every category closed when no open category is saved. The GUI Client SHALL persist the open category (or none when all are collapsed) whenever it changes and at orderly exit, and restore it at start. A saved category that the destination no longer holds SHALL restore none. An older launch location SHALL restore its one checked Music collection as open, and none when it held All or several.

#### Scenario: The first start

- **GIVEN** no saved launch location
- **WHEN** the user opens Music
- **THEN** every collection row shows closed

#### Scenario: The open collection survives a restart

- **GIVEN** the GUI Client quit with Jazz open in Music
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** Jazz shows open and every other collection shows closed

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

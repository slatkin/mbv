# Spec Delta

## ADDED Requirements

### Requirement: Podcasts libraries present Incoming and subscribed shows as a tree

An Audiobookshelf Podcasts library SHALL present a tree list whose top-level category rows are Incoming and — after a spacer when any non-empty show exists — each subscribed show with downloaded episodes, ordered alphabetically by show title. Each group row SHALL behave as a pure category row: accordion expand/collapse only, no selection or Hero change, no hover action besides expand/collapse, no context menu, and no drag. The tree SHALL show no letter rail.

#### Scenario: Top-level groups in order

- **GIVEN** a Podcasts library holding subscribed shows Alpha (3 episodes), Beta (5 episodes), and Empty Show (0 episodes)
- **WHEN** the list paints
- **THEN** the top-level rows are Incoming, a non-interactive spacer, Alpha, and Beta, in that order
- **AND** Empty Show does not appear and no letter rail shows

#### Scenario: Opening a show group closes Incoming

- **GIVEN** Incoming is open in a Podcasts tree
- **WHEN** the user opens Alpha
- **THEN** Alpha opens and Incoming closes

#### Scenario: A show group row is pressed once

- **GIVEN** the Hero shows a selected episode
- **WHEN** the user presses the closed Alpha group row once or right-clicks it
- **THEN** Alpha stays closed, no menu opens, and the Hero still shows that episode

#### Scenario: Episodes under groups keep newest-first order and row actions

- **GIVEN** Alpha is open with two episodes published on different dates
- **WHEN** the group's episodes paint
- **THEN** the episodes order newest-first by publish date and carry selection, play, enqueue, context menu, played/resume state, multi-select, and drag

### Requirement: Podcasts Incoming filters by a 7, 14, or 30 day rolling window

Podcasts Incoming SHALL list downloaded episodes across all subscribed shows whose publish date falls within the active rolling window, ordered newest-first by publish date, regardless of played state. The Incoming row SHALL carry a single-choice control switching between 7, 14, and 30 days, defaulting to 7 days. Selecting a window option SHALL update Incoming's episodes and count without opening, closing, or scrolling Incoming, both inline and while pinned.

#### Scenario: Default 7-day window filters older episodes

- **GIVEN** a Podcasts library with downloaded episodes published 2 days ago, 10 days ago, and 25 days ago
- **WHEN** the user opens Incoming with no saved window
- **THEN** the 7-day option is active and only the 2-day-old episode appears under Incoming

#### Scenario: Switching to 14 days reveals older episodes without collapsing Incoming

- **GIVEN** Incoming is open on the 7-day window
- **WHEN** the user selects the 14-day option on the Incoming row
- **THEN** Incoming stays open and now lists the 2-day-old and 10-day-old episodes newest-first

#### Scenario: Switching to 30 days while Incoming is pinned

- **GIVEN** Incoming is open and scrolled so its row is pinned at the top of the list
- **WHEN** the user selects the 30-day option on the pinned Incoming row
- **THEN** the 30-day window becomes active, the 25-day-old episode is included, and Incoming remains open without collapsing

#### Scenario: Finished episodes remain in Incoming and undated episodes are excluded

- **GIVEN** a downloaded episode published 2 days ago is marked finished and another episode has no parseable publish date
- **WHEN** Incoming is open on any window
- **THEN** the finished episode appears under Incoming with its played state, and the undated episode does not appear under Incoming while remaining visible under its show group

### Requirement: Podcasts groups load their episodes lazily on open

Closed show bands SHALL derive their membership and episode counts from the paged show catalog without fetching per-show episodes ahead of open. Opening a show band SHALL fetch only that show's episodes when not cached. Opening Incoming SHALL run the bounded per-show episode fan-out across non-empty shows. Reopening a group whose previous fetch failed SHALL clear its failure mark and retry. Refreshing SHALL refetch the show catalog and only the open group's episodes in place.

#### Scenario: Closed shows display counts without fetching episodes

- **GIVEN** a Podcasts library opens with all groups closed
- **WHEN** the paged show catalog lands with per-show episode counts
- **THEN** each non-empty show row displays its episode count and no per-show episode fetch has started

#### Scenario: Opening a show lazily loads only that show

- **GIVEN** Alpha and Beta are closed and neither show's episodes are cached
- **WHEN** the user opens Alpha
- **THEN** only Alpha's episodes are requested and Beta's episodes are not requested

#### Scenario: Opening Incoming fans out across non-empty shows

- **GIVEN** Incoming is closed and subscribed shows have not yet fetched their episodes
- **WHEN** the user opens Incoming
- **THEN** the bounded per-show episode fan-out requests episodes for the non-empty shows and populates Incoming as they arrive

#### Scenario: Reopening a failed show retries its fetch

- **GIVEN** Alpha previously failed to fetch its episodes and was closed
- **WHEN** the user opens Alpha again
- **THEN** Alpha clears its failure mark and requests its episodes again

#### Scenario: Refresh refetches only the open group

- **GIVEN** Alpha is open and Beta is closed
- **WHEN** the user triggers Refresh
- **THEN** the show catalog and Alpha's episodes refetch in place while Beta's episodes are not requested

### Requirement: The Podcasts Incoming window persists per library

Each Audiobookshelf Podcasts library SHALL persist its selected Incoming window (7, 14, or 30 days) in the launch-location file whenever it changes and at orderly exit, and restore it on start. A Podcasts library with no saved window, or after Reset UI State, SHALL default to 7 days.

#### Scenario: Incoming window survives a restart

- **GIVEN** the user selected the 30-day window for a Podcasts library and quit the GUI Client
- **WHEN** the GUI Client starts again and the user opens that Podcasts library
- **THEN** Incoming uses the 30-day window

#### Scenario: Reset UI State restores the default window

- **GIVEN** a Podcasts library is set to the 14-day window
- **WHEN** the user runs Reset UI State
- **THEN** the library's Incoming window returns to 7 days

## MODIFIED Requirements

### Requirement: A press on a pinned row closes non-category nodes and reveals pinned categories

A press on a pinned non-category row (artist, series, season, or playlist) SHALL close that row's node, and the list SHALL scroll so the closed node's row is the first row in view under its ancestors. A press on a pinned category row (Music collection, Shows section, homevideos group, Movies section, or Podcasts group) SHALL scroll back to that category's row without closing it, keeping the true-accordion invariant. The press SHALL NOT pick the row and SHALL NOT change the Hero. A pinned row SHALL take no other gesture: no double-click, no right-click menu, no hover controls, and no drag, except an inline single-choice control carried by the category row itself.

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

#### Scenario: A pinned Podcasts group is pressed

- **GIVEN** the Alpha podcast show row shows pinned while its episodes are scrolled
- **WHEN** the user presses the pinned Alpha row
- **THEN** Alpha stays open, the Alpha row is the first row in view, and no row shows pinned
- **AND** the Hero does not change

#### Scenario: A pinned artist is pressed

- **GIVEN** the Jazz row shows pinned with the Coltrane row under it
- **WHEN** the user presses the pinned Coltrane row
- **THEN** Coltrane closes, Jazz stays open, the Coltrane row is the first row in view under the pinned Jazz row

#### Scenario: A pinned row is right-clicked

- **WHEN** the user right-clicks a pinned row
- **THEN** no menu opens and no node opens or closes

### Requirement: Music collections start closed and the open category persists

A Music destination with collection rows, every Shows destination, every Emby homevideos feed-view destination, every Movies destination in Grouped mode, and every Audiobookshelf Podcasts destination SHALL show every category closed when no open category is saved. The GUI Client SHALL persist the open category (or none when all are collapsed) whenever it changes and at orderly exit, and restore it at start. A saved category that the destination no longer holds SHALL restore none. An older launch location SHALL restore its one checked Music collection, one checked homevideos folder, or one checked Podcast show as open, and none when it held All or several.

#### Scenario: The first start

- **GIVEN** no saved launch location
- **WHEN** the user opens Music, a homevideos feed-view library, or a Podcasts library
- **THEN** every category row shows closed

#### Scenario: The open collection survives a restart

- **GIVEN** the GUI Client quit with Jazz open in Music
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** Jazz shows open and every other collection shows closed

#### Scenario: The open homevideos group survives a restart

- **GIVEN** the GUI Client quit with Incoming open in a homevideos feed-view library
- **WHEN** the GUI Client starts again and the user opens that library
- **THEN** Incoming shows open and every other group shows closed

#### Scenario: The open Movies section survives a restart

- **GIVEN** the GUI Client quit with M-O open in a Movies library
- **WHEN** the GUI Client starts again and the user opens that Movies library
- **THEN** M-O shows open and every other section shows closed

#### Scenario: The open Podcasts group survives a restart

- **GIVEN** the GUI Client quit with Incoming open in a Podcasts library
- **WHEN** the GUI Client starts again and the user opens that library
- **THEN** Incoming shows open and every show group shows closed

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

#### Scenario: An older launch location with one checked Podcast show

- **GIVEN** a launch location saved before this change with only Alpha checked in a Podcasts library
- **WHEN** the GUI Client starts and the user opens that library
- **THEN** Alpha shows open

#### Scenario: An older launch location with two checked Podcast shows

- **GIVEN** a launch location saved before this change with Alpha and Beta checked in a Podcasts library
- **WHEN** the GUI Client starts and the user opens that library
- **THEN** every category row shows closed

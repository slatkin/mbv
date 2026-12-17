# gui-tree-navigation Specification

## Purpose

Defines how the GUI tree lists (Music, Shows, Emby homevideos feed views, and the Playlists screen) open and close their nodes and keep the user's place: one open path per tree, pinned rows for the open path, Music collections and Shows sections as the tree's top-level rows, and the A–Z rail of each.

## Related

- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [ADR 0040: The GUI Key Target Follows the Pointer](../../../docs/adr/0040-gui-key-target-follows-the-pointer.md)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Collection row](../../../CONTEXT.md#collection-row)
- [Shows section row](../../../CONTEXT.md#shows-section-row)
- [Movies section row](../../../CONTEXT.md#movies-section-row)
- [Pinned row](../../../CONTEXT.md#pinned-row)
- [Letter rail](../../../CONTEXT.md#letter-rail)
- [Tree list](../../../CONTEXT.md#tree-list)
- [Emby homevideos feed view](../../../CONTEXT.md#emby-homevideos-feed-view)
- [Library list](../../../CONTEXT.md#library-list)
- [Podcast](../../../CONTEXT.md#podcast)
- [Artist root](../../../CONTEXT.md#artist-root)
- [Group heading](../../../CONTEXT.md#group-heading)
- [Artist page](../../../CONTEXT.md#artist-page)
- [GUI Library panel](../../../CONTEXT.md#gui-library-panel)
- [audiobookshelf-podcast-browsing](../audiobookshelf-podcast-browsing/spec.md)
- [audiobookshelf-podcast-library-ui](../audiobookshelf-podcast-library-ui/spec.md)
- [gui-client](../gui-client/spec.md)
- [feed-home-video-group-view](../feed-home-video-group-view/spec.md)
- [emby-favourites](../emby-favourites/spec.md)
- [emby-library-aggregation](../emby-library-aggregation/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [23 A freely scrolled viewport re-anchors only through the origin-carrying operation vocabulary](../../../docs/invariants/23-viewport-re-anchor.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)

## Requirements

### Requirement: Opening a tree node closes its open siblings

In every GUI tree list, at every level, a node that opens SHALL close every open sibling: every open row with the same parent row, or every open top-level row for a top-level node. This SHALL hold for each way a node opens: a double-click, the hover Expand/collapse control, and a key that opens a node. A node that closes SHALL close no other node. The open state of a closed sibling's descendants SHALL NOT change.

#### Scenario: A second artist opens

- **GIVEN** the Music list shows the open collection Jazz with the artist Coltrane open
- **WHEN** the user double-clicks the closed artist row Davis in Jazz
- **THEN** Davis opens and Coltrane closes
- **AND** Jazz stays open

#### Scenario: A second album opens

- **GIVEN** the open artist Coltrane shows the open album Blue Train
- **WHEN** the user presses the Expand/collapse control of the album row Giant Steps
- **THEN** Giant Steps opens and Blue Train closes

#### Scenario: A second collection opens

- **GIVEN** the Music list shows the open collection Jazz
- **WHEN** the user double-clicks the closed collection row Soul
- **THEN** Soul opens and Jazz closes

#### Scenario: A second series opens

- **GIVEN** the Shows tree shows an open series
- **WHEN** the user opens another series row
- **THEN** that series opens and the first series closes

#### Scenario: A second playlist opens

- **GIVEN** the Playlists screen shows an open playlist
- **WHEN** the user double-clicks another playlist row
- **THEN** that playlist opens and the first playlist closes

#### Scenario: A key opens a node

- **GIVEN** the open artist Coltrane and the pointer on the closed artist row Davis
- **WHEN** the user presses the key that opens a node
- **THEN** Davis opens and Coltrane closes

#### Scenario: A sibling reopens with its children as they were

- **GIVEN** the artist Coltrane is open with the album Blue Train open, and the user opened Davis
- **WHEN** the user opens Coltrane again
- **THEN** Coltrane shows Blue Train open, and Davis closes

### Requirement: The Library filter opens matches and a user open still closes siblings

While the Library filter narrows a tree list, every node that holds a match SHALL show open, so several siblings can show open at one time. A node that the user opens while the filter narrows the list SHALL close its open siblings, the ones the filter opened included. A node closed in this way SHALL stay closed while the filter text stays.

#### Scenario: The filter opens two collections

- **GIVEN** the Music collections Jazz and Soul each hold an artist whose name matches the filter text
- **WHEN** the user types the filter text
- **THEN** Jazz and Soul both show open with their matching artists

#### Scenario: A user open under the filter closes the other match

- **GIVEN** the filter shows Jazz and Soul open
- **WHEN** the user closes Soul and then opens it again
- **THEN** Soul shows open and Jazz shows closed while the filter text stays

### Requirement: A row that opens keeps its place on screen

When a node opens and that closes a sibling above it, the list SHALL scroll so the row of the opened node stays at the same place in the list's view.

#### Scenario: An open sibling above closes

- **GIVEN** the artist Coltrane is open with many album rows, and the list is scrolled so the artist row Davis, below them, sits in the middle of the view
- **WHEN** the user double-clicks Davis
- **THEN** Coltrane closes, Davis opens, and the Davis row stays in the middle of the view

### Requirement: The headers of a tree list stay pinned at the top

The headers of a tree list are its letter headings and the rows of its open nodes. When a scroll brings a header to the top of the list, or to the bottom of the rows already pinned there, that header SHALL show pinned at that place, as the list shows it, so it never goes out of sight under a pinned row. Pinned headers SHALL stack from the outermost down, with the letter heading of a level above that level's node. A pinned header SHALL go when the list scrolls past the last row under it. Pinned rows SHALL NOT change the list's scroll range. A pinned letter heading SHALL take no press.

#### Scenario: A letter heading pins under its collection

- **GIVEN** the Jazz row is pinned
- **WHEN** the scroll brings the letter heading B to the bottom of the Jazz row
- **THEN** the heading B shows pinned under the Jazz row

#### Scenario: A scrolled collection pins its row

- **GIVEN** the open collection Jazz holds more artist rows than the view shows
- **WHEN** the user scrolls so the Jazz row is above the view and its artist rows fill the view
- **THEN** the Jazz row shows pinned at the top of the list

#### Scenario: An open artist stacks under its collection

- **GIVEN** the open collection Jazz and its open artist Coltrane, whose album rows fill the view
- **WHEN** the user scrolls so the Jazz and Coltrane rows are above the view
- **THEN** the Jazz row and, under it, the Coltrane row show pinned at the top of the list

#### Scenario: The list scrolls past a node

- **GIVEN** the Coltrane row shows pinned under the Jazz row
- **WHEN** the user scrolls until the first row in view is the next artist row of Jazz
- **THEN** the Coltrane row no longer shows pinned and the Jazz row still does

#### Scenario: The node's own row is in view

- **WHEN** the row of an open node is in view
- **THEN** that row shows only in its place in the list and does not show pinned

#### Scenario: A Shows season pins under its series

- **GIVEN** the Shows tree shows an open series with an open season whose episode rows fill the view
- **WHEN** the user scrolls so the series and season rows are above the view
- **THEN** the series row and, under it, the season row show pinned at the top of the list

#### Scenario: A playlist pins its row

- **GIVEN** the Playlists screen shows an open playlist whose item rows fill the view
- **WHEN** the user scrolls so the playlist row is above the view
- **THEN** the playlist row shows pinned at the top of the list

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

### Requirement: Music collections are the top-level rows of the Music tree

A Music destination whose collections are member libraries or Music groups SHALL show one collection row per collection, in the Service's collection order, as the tree's top-level rows, and no row for All. An open collection row SHALL show that collection's artist rows under it. A Music destination with no collections SHALL show its artist rows as the tree's top-level rows.

#### Scenario: An aggregate Music destination

- **GIVEN** an aggregate Music destination of the libraries Jazz, Soul, and Rock
- **WHEN** the Music list paints
- **THEN** the list shows the collection rows Jazz, Soul, and Rock, in that order, and no other top-level row

#### Scenario: A single library with groups

- **GIVEN** a single Music library whose shape has a group level with the groups Hip-Hop and Soul
- **WHEN** the Music list paints
- **THEN** the list shows the collection rows Hip-Hop and Soul as its top-level rows

#### Scenario: A Subsonic folder with groups

- **GIVEN** a Subsonic Music destination whose levels are group and album
- **WHEN** the Music list paints
- **THEN** the list shows one collection row per group folder

#### Scenario: A library with no group level

- **GIVEN** a single Music library whose shape is album-only
- **WHEN** the Music list paints
- **THEN** the list shows the artist rows as its top-level rows and no collection row

#### Scenario: A collection opens

- **WHEN** the user double-clicks the closed collection row Jazz
- **THEN** Jazz's artist rows show under it in place, sorted by name with a letter heading above the first artist of each letter
- **AND** the destination does not change

### Requirement: An artist shows under each collection that holds it

An artist with albums in two collections SHALL show one artist row under each of those collections. Each such artist row SHALL show, play, enqueue, and shuffle only the albums of its own collection, and its artist page SHALL show only those albums.

#### Scenario: One artist in two collections

- **GIVEN** the artist Coltrane has albums in Jazz and in Soul
- **WHEN** the user opens Jazz
- **THEN** a Coltrane row shows under Jazz with only its Jazz albums

#### Scenario: Play acts on one collection's albums

- **GIVEN** the Coltrane row under Jazz
- **WHEN** the user presses the row's hover Play control
- **THEN** the queue is replaced with the tracks of Coltrane's Jazz albums only

### Requirement: A collection row opens and closes and does nothing else

A press on a collection row SHALL pick nothing and SHALL NOT change the Hero. A double-click on a collection row, its hover Expand/collapse control, and the node keys SHALL open and close it. A collection row SHALL show no hover control other than Expand/collapse, SHALL open no right-click menu, and SHALL start no drag. Opening or closing a collection SHALL NOT change the Hero.

#### Scenario: A collection row is pressed

- **GIVEN** the Hero shows Blue Train
- **WHEN** the user presses the closed collection row Soul once
- **THEN** Soul stays closed and the Hero still shows Blue Train

#### Scenario: A collection is opened

- **GIVEN** the Hero shows Blue Train from Jazz
- **WHEN** the user opens Soul
- **THEN** the Hero still shows Blue Train

#### Scenario: A collection row is right-clicked

- **WHEN** the user right-clicks a collection row
- **THEN** no menu opens

### Requirement: The letter rail covers the open collection

In a Music tree with collection rows, the letter rail SHALL show while a collection is open, wherever the list is scrolled. Its letters SHALL cover only that collection's artist rows: a letter with no artist in that collection SHALL NOT show, and a press on a letter SHALL scroll the list to that collection's first artist of that letter. The rail SHALL NOT jump to a row of another collection. While a filter holds more than one collection open, the rail SHALL cover the open collection of the first row in view, else the first open one. A Music tree with no collection rows SHALL show its rail as a name-sorted list does.

#### Scenario: No collection is open

- **GIVEN** a Music tree with collection rows and no open collection
- **WHEN** the list paints
- **THEN** no letter rail shows

#### Scenario: A collection is open

- **GIVEN** the open collection Jazz
- **WHEN** the list paints
- **THEN** the letter rail shows only the letters that have a Jazz artist

#### Scenario: A letter is pressed inside a collection

- **GIVEN** the open collection Jazz and the letter rail showing
- **WHEN** the user presses the letter D
- **THEN** the list scrolls so the first Jazz artist whose sort name starts with D is fully in view
- **AND** the Hero does not change

#### Scenario: The view is above the open collection

- **GIVEN** the open collection Soul, below the closed collection row Jazz
- **WHEN** the list is scrolled to its top so the first row in view is the Jazz row
- **THEN** the letter rail shows the letters of Soul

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

### Requirement: A tree node opens and closes with a short animation

In every GUI tree list, the child rows of a node that the user opens or closes SHALL grow and fade in, or shrink and fade out, in 150 ms with an ease-out. An open sibling of the opened node, above it or below it, SHALL shrink at the same time. While a sibling above shrinks, the row of the opened node SHALL NOT move, and the rows above the sibling SHALL slide down. The letter headings among moving rows SHALL move with them. Pinned rows SHALL NOT animate. A change of the filter text, a restored open collection, and a Playlists refresh SHALL NOT animate.

#### Scenario: A node is opened

- **WHEN** the user opens a closed tree node
- **THEN** its child rows grow to their full height and fade in, and the row of the node does not move

#### Scenario: An open node above is closed by an open

- **GIVEN** the artist Coltrane is open and the artist row Davis, below its albums, is in view
- **WHEN** the user opens Davis
- **THEN** the Coltrane albums shrink and fade out while the Davis albums grow, and the Davis row does not move

### Requirement: A collection row shows its album count

A collection row SHALL show the number of its albums at its right end, as `32 albums`, or `1 album` for one. It SHALL show no count while its albums are not loaded.

#### Scenario: A collection loads

- **GIVEN** the collection Jazz is still loading
- **WHEN** its 32 albums arrive
- **THEN** the Jazz row shows `32 albums`

### Requirement: A tree parent row shows its child count

A tree parent row SHALL show the number of its children at its right end, in the singular for one: a Music artist row its albums, a Shows series row its seasons, a playlist row its items, a Music album row its tracks, and a Shows season row its episodes. A parent that opens to its grandchildren SHALL show their number instead, and its child count until that number is known. A single-album artist row SHALL show its album's title under the artist name. The count SHALL show while the row is closed, and no count SHALL show while no number is known.

#### Scenario: A closed series

- **GIVEN** a closed series row whose series has four seasons
- **WHEN** the list paints
- **THEN** the row shows `4 seasons`

#### Scenario: A closed single-season series

- **GIVEN** a closed series row whose series has one season of eight episodes
- **WHEN** the list paints
- **THEN** the row shows `8 episodes`

#### Scenario: A single-season series whose episode count is not known

- **GIVEN** a closed series row whose series has one season and no episode count from the Service
- **WHEN** the list paints
- **THEN** the row shows `1 season`

#### Scenario: A closed artist

- **GIVEN** a closed artist row that holds two albums
- **WHEN** the list paints
- **THEN** the row shows `2 albums`

#### Scenario: A closed single-album artist

- **GIVEN** a closed artist row that holds one album, Kind of Blue, of five tracks
- **WHEN** the list paints
- **THEN** the row shows `5 tracks`
- **AND** it shows `Kind of Blue` under the artist name

### Requirement: A pinned row keeps the width of its list row

A pinned row SHALL have the same left edge and width as its row in the list.

#### Scenario: A row pins

- **WHEN** a tree row shows pinned
- **THEN** it does not move or change size horizontally

### Requirement: A Shows section row opens and closes and does nothing else

Recent, Upcoming, Favourites, and each three-letter group row (`A-C` through `Y-Z`, and `#` last) of a Shows tree SHALL be top-level category rows that behave as a Music collection row does: a press picks nothing and leaves the Hero, a double-click, the hover Expand/collapse control, and the node keys open and close it, and it shows no other hover control, no right-click menu, and no drag. At most one section row SHALL show open without a filter. No section row SHALL show open when no open row is saved. The Shows tree SHALL paint no letter rail.

#### Scenario: A second section opens

- **GIVEN** Recent shows open
- **WHEN** the user double-clicks the `A-C` row
- **THEN** `A-C` opens and Recent closes

#### Scenario: A section row is pressed

- **GIVEN** the Hero shows a series
- **WHEN** the user presses the Upcoming row once
- **THEN** Upcoming stays as it was and the Hero still shows that series

#### Scenario: Closing the open section collapses it

- **GIVEN** Recent shows open
- **WHEN** the user double-clicks Recent or presses Left on Recent
- **THEN** Recent closes and every section row shows closed

### Requirement: A parent with one child opens to its grandchildren

A Shows series row whose series holds exactly one season SHALL open directly to that season's episode rows, with no season row. A Music artist row whose collection lists exactly one album for that artist SHALL open directly to that album's track rows, with no album row. A parent with more than one child SHALL keep its child rows. Opening such a parent SHALL load its grandchildren when they are not loaded yet. A series whose one season is known to hold no episode SHALL show no open control.

#### Scenario: A single-season series opens

- **GIVEN** a closed series row whose series holds one season of eight episodes
- **WHEN** the user opens the series row
- **THEN** its eight episode rows show directly under it
- **AND** no season row shows

#### Scenario: A multi-season series opens

- **GIVEN** a closed series row whose series holds two seasons
- **WHEN** the user opens the series row
- **THEN** its two season rows show under it, closed

#### Scenario: A single-album artist opens before its tracks load

- **GIVEN** a closed artist row whose one album has no loaded tracklist
- **WHEN** the user opens the artist row
- **THEN** the artist row shows open while the tracklist loads
- **AND** the album's track rows show directly under the artist row when they arrive

### Requirement: Rows under a parent with one child act as before

An episode or track row directly under a parent with one child SHALL take the same press, double-click, hover controls, menu, drag, and movement keys as it does under a season or album row. The parent row's own press, hover controls, and menu SHALL act on the series or artist as before.

#### Scenario: A track under a single-album artist is pressed

- **GIVEN** an open single-album artist row and its track rows
- **WHEN** the user presses a track row
- **THEN** the Hero shows that track's album, as a press on a track under an album row does

#### Scenario: Left on an episode of a single-season series

- **GIVEN** the cursor is on an episode row directly under an open series row
- **WHEN** the user presses Left
- **THEN** the cursor moves to the series row

### Requirement: Homevideos feed-view libraries present Incoming, Favourites, and folder groups as a tree

An Emby homevideos feed-view library SHALL present a tree list whose top-level category rows are Incoming, Favourites when non-empty, and — after a spacer when any folder exists — each non-empty root folder in Service order. Each group row SHALL behave as a Music collection row and Shows section row: accordion expand/collapse only, no selection or Hero change, no hover action besides expand/collapse, no context menu, and no drag. The tree SHALL show no letter rail.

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

Incoming SHALL list every library video (including loose root videos) whose date added falls within its active rolling window, ordered newest-first by date added, regardless of played state. While open, the Incoming group row SHALL carry a single-choice control switching between 7, 14, and 30 days, defaulting to 7 days; while closed, that control SHALL NOT show. Pressing a window option SHALL change the active window and update Incoming's videos and count without opening, closing, or scrolling the Incoming row, both inline and while pinned.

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

Folder group membership and closed folder video counts SHALL come from the root folder listing and folder-level counts without fetching folder videos ahead of open. Opening the library SHALL load its favourites list so the Favourites group shows when non-empty and stays hidden when empty. Opening Incoming or a folder group SHALL lazily fetch that group's items when not cached. Refreshing the library SHALL refetch only the open group's items in place without clearing painted rows or fetching closed groups.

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

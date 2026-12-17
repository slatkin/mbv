# gui-library-layouts Specification

## Purpose

Defines how a flat GUI Library list uses the width of the Library column: the List layout switch with its Compact list, Large list, and Thumbnails layouts, the Fact columns that show as the measured width allows, and the Thumbnails grid with its keys.

## Related

- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [ADR 0038: The GUI Window Receives Change-Driven Sections](../../../docs/adr/0038-gui-window-receives-change-driven-sections.md)
- [List layout](../../../CONTEXT.md#list-layout)
- [Fact column](../../../CONTEXT.md#fact-column)
- [Library list](../../../CONTEXT.md#library-list)
- [Flat list](../../../CONTEXT.md#flat-list)
- [Tree list](../../../CONTEXT.md#tree-list)
- [List sort](../../../CONTEXT.md#list-sort)
- [Collection dropdown](../../../CONTEXT.md#collection-dropdown)
- [Emby homevideos feed view](../../../CONTEXT.md#emby-homevideos-feed-view)
- [Group heading](../../../CONTEXT.md#group-heading)
- [Letter rail](../../../CONTEXT.md#letter-rail)
- [Hero pane](../../../CONTEXT.md#hero-pane)
- [Service mark](../../../CONTEXT.md#service-mark)
- [Home view](../../../CONTEXT.md#home-view)
- [Favourite](../../../CONTEXT.md#favourite)
- [Podcast](../../../CONTEXT.md#podcast)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [gui-client](../gui-client/spec.md)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)
- [library-row-artwork](../library-row-artwork/spec.md)
- [shared-list-components](../shared-list-components/spec.md)
- [23 A freely scrolled viewport re-anchors only through the origin-carrying operation vocabulary](../../../docs/invariants/23-viewport-re-anchor.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)

## Requirements

### Requirement: A flat Library list offers three List layouts

Each flat Library list of a destination SHALL offer three List layouts: Compact list, Large list, and Thumbnails. Compact list SHALL be the default. Home, a plain non-movie Emby library, a Movies library in Flat mode, Podcasts, Audiobooks, Feeds, and every Favourites view SHALL offer them. The Music, Shows, Movies Grouped, and Emby homevideos feed-view tree lists, Search results, a Hero list band, and the Playlists screen SHALL offer no List layout.

#### Scenario: A Movies library opens for the first time

- **GIVEN** no List layout is saved for a Movies library
- **WHEN** the user switches the library to Flat mode
- **THEN** the list paints in the Compact list layout and the List layout switch marks Compact list

#### Scenario: A Movies library in Grouped mode has no layout switch

- **WHEN** a Movies library paints in Grouped mode
- **THEN** no List layout switch shows and the list paints as the Movies grouped tree

#### Scenario: A tree list has no switch

- **WHEN** the Music destination, a Shows destination, or an Emby homevideos feed-view destination paints its list
- **THEN** no List layout switch shows and the tree paints as before

### Requirement: The List layout switch sits on the title line

The list header's title line SHALL show the List layout switch as one segmented control with one choice per layout, directly after the refresh control (or after the Grouped/Flat toggle when present) and before any dropdown trigger and the sort control. A press on a choice SHALL make it the only active choice and SHALL paint the list in that layout. The switch SHALL bind no key.

#### Scenario: A Podcasts title line

- **WHEN** the Podcasts destination paints
- **THEN** the title line shows the Service mark, then the refresh control, then the List layout switch, then the collection dropdown trigger, then the sort control

#### Scenario: A press selects Thumbnails

- **GIVEN** a Movies library in Flat mode in the Compact list layout
- **WHEN** the user presses the Thumbnails choice
- **THEN** Thumbnails is the only active choice and the list paints as a grid of tiles

### Requirement: A layout change keeps the pick and shows it

A List layout change SHALL keep the Hero's pick, the sort, the filter text, and the collection selection. When the list holds the picked item, the list SHALL scroll so that the picked item's row or tile is fully in view. When the list does not hold it, the list SHALL scroll to its top.

#### Scenario: The picked movie stays in view

- **GIVEN** a Movies library in the Compact list layout, with a movie picked and its row in view
- **WHEN** the user presses the Thumbnails choice
- **THEN** the Hero still shows that movie and its tile is fully in view

#### Scenario: The filter hides the pick

- **GIVEN** the filter text hides the picked item's row
- **WHEN** the user changes the List layout
- **THEN** the list keeps the filter text and shows its first rows

### Requirement: The List layout persists per destination

Each destination SHALL keep its own List layout while the GUI Client runs and across a restart, keyed by the destination's stable identity, as the list sort is kept. Two libraries of the same kind SHALL keep separate layouts. A launch-location file without a saved layout SHALL load every destination in the Compact list layout.

#### Scenario: Two destinations keep their layouts

- **GIVEN** the user set Movies to Thumbnails and left Podcasts in the Compact list layout
- **WHEN** the user opens Podcasts and then Movies
- **THEN** Podcasts paints the Compact list layout and Movies paints Thumbnails

#### Scenario: The GUI starts again

- **GIVEN** the GUI Client quit with Audiobooks in the Large list layout
- **WHEN** the GUI Client starts again and the user opens Audiobooks
- **THEN** Audiobooks paints the Large list layout

#### Scenario: An older launch location loads

- **GIVEN** a launch-location file written before List layouts existed
- **WHEN** the GUI Client starts
- **THEN** every destination opens in the Compact list layout and its saved sort and collections still load

### Requirement: The Compact list layout paints today's rows

In the Compact list layout, a flat list's rows SHALL keep the row height, the thumb, and the row parts they have without a List layout, and SHALL add the Fact columns that the measured list width holds.

#### Scenario: A Compact Podcasts row

- **WHEN** a Podcasts list paints in the Compact list layout at its narrowest Library column
- **THEN** each episode row shows its thumb, its title with the show beneath, its date, and its played mark, at the row height of a top-level row

### Requirement: The Large list layout paints taller rows with a description

In the Large list layout, every item row SHALL be taller than a Compact row, SHALL show a larger thumb in the item's shape, and SHALL show one line of the item's description under the title when the item has a description. A Fact column that holds the description SHALL NOT show in this layout. Heading and spacer rows SHALL keep their Compact height.

#### Scenario: A Large Movies row

- **GIVEN** a movie with an overview
- **WHEN** the Movies list paints in the Large list layout
- **THEN** the movie's row shows a portrait thumb, its title, and one line of its overview under the title

#### Scenario: An item with no description

- **WHEN** a Large row paints for an item with no description
- **THEN** the row shows its title and no description line, at the same height as the other Large rows

### Requirement: The Thumbnails layout paints a grid of tiles

In the Thumbnails layout, each item SHALL paint as one tile: its art in the item's shape, with its title beneath. Tiles SHALL flow in row-major order. The column count SHALL come from the list's measured width and SHALL follow it when the width changes. A letter heading or a section heading SHALL span the full width, and the items after it SHALL start a new tile row.

#### Scenario: A narrower list has fewer columns

- **GIVEN** a Movies list in Thumbnails shows five tiles in each tile row
- **WHEN** the user drags the Hero pane divider so the list column narrows
- **THEN** the grid shows fewer tiles in each tile row in the next frame, in the same item order

#### Scenario: Home sections start new tile rows

- **WHEN** Home paints in the Thumbnails layout
- **THEN** each section heading spans the grid and the section's first item starts a new tile row

#### Scenario: A resize keeps the picked tile in view

- **GIVEN** the picked item's tile is in view
- **WHEN** a resize changes the column count
- **THEN** the picked item's tile is fully in view after the resize

### Requirement: A tile keeps the row's marks and acts

A tile SHALL show the marks its row shows: the played or unplayed mark, the weaker played look, and the progress mark along the bottom edge of its art. A tile SHALL offer the same hover controls, press, double-click, right-press menu, and Enter and `a` keys as its row. A tile SHALL start no drag.

#### Scenario: A press on a tile picks it

- **WHEN** the user presses a movie's tile
- **THEN** the Hero shows that movie and the tile shows as the Hero's item

#### Scenario: A partly played tile

- **GIVEN** an episode played to 40%
- **WHEN** its tile paints
- **THEN** the tile shows the unplayed mark and 40% progress along the bottom edge of its art

#### Scenario: Enter plays the hovered tile

- **WHEN** the pointer rests on a tile and the user presses Enter
- **THEN** the tile's item plays as a double-click on its row plays it

### Requirement: The Thumbnails keys scroll by tile row

While the pointer is over a list in the Thumbnails layout, Up and Down SHALL scroll the list by one tile row, Page Up and Page Down by one viewport, and Home and End to the top and the bottom. Left and Right SHALL do nothing. No key SHALL move a cursor or pick a tile. The tile-row step SHALL follow the current tile height.

#### Scenario: Down scrolls one tile row

- **GIVEN** the pointer rests over a Movies list in Thumbnails
- **WHEN** the user presses Down
- **THEN** the list scrolls by one tile row and the Hero does not change

#### Scenario: Right does nothing

- **GIVEN** the pointer rests over a Movies list in Thumbnails
- **WHEN** the user presses Right
- **THEN** the list does not scroll and the Hero does not change

### Requirement: The letter rail jumps to a tile row

In the Thumbnails layout, a press on a letter of the letter rail SHALL scroll the list so that the tile row that holds the first item of that letter is fully in view. It SHALL pick nothing.

#### Scenario: A letter is pressed in Thumbnails

- **GIVEN** a Movies list in Thumbnails sorted by Title
- **WHEN** the user presses the letter M on the rail
- **THEN** the tile row that holds the first movie whose sort name starts with M is fully in view and the Hero does not change

### Requirement: Fact columns show by the measured list width

In the Compact and Large list layouts, and in a tree list whose rows carry Fact columns (such as a Movies library in Grouped mode), item rows SHALL show the destination's Fact columns beside the title, in priority order. The list SHALL show a Fact column only when its measured width holds the title's minimum width and every column of a lower priority number. As the width falls, the column with the highest priority number SHALL go first. The measured width is the list's own width, not the window's.

#### Scenario: A narrow list drops the genre

- **GIVEN** a Movies list (Grouped or Flat) shows the year, the runtime, and the genre
- **WHEN** the user widens the Hero pane so the list no longer holds the genre column
- **THEN** the rows show the year and the runtime and no genre, in the next frame

#### Scenario: The Queue grows

- **WHEN** the user drags the Queue divider so the list narrows
- **THEN** the list drops its columns by priority from its own measured width

### Requirement: Each destination names its Fact columns

The Fact columns SHALL be, in priority order after the title: a plain Emby library (including a Movies library in both Grouped and Flat modes): year, runtime, genre. Podcasts: date, duration (the time left once started), description. Audiobooks: duration, narrator, genre. Feeds: date, duration. Home: its trailing text. A Favourites view SHALL use its library's columns. An item with no value SHALL leave its cell empty.

#### Scenario: A Podcasts row at full width

- **GIVEN** a started podcast episode with a description
- **WHEN** a wide Podcasts list paints its row in the Compact list layout
- **THEN** the row shows its title with the show beneath, then its date, then its time left, then one line of its description

#### Scenario: A movie with no genre

- **WHEN** a wide Movies list (Grouped or Flat) paints a movie that has no genre
- **THEN** the genre cell of that row is empty and the other rows keep their genre cells in the same place

### Requirement: A fact shows in one place on a row

A fact that a Fact column holds SHALL NOT also show in the row's subtitle or trailing text. The played or unplayed mark SHALL keep its one place at the trailing end of the row, after the Fact columns, and SHALL never drop with a column. The progress mark SHALL stay on the thumb.

#### Scenario: A movie's year is a column

- **WHEN** a Movies list paints a movie row that shows the year column
- **THEN** the year shows in its column and not under the title

#### Scenario: A narrow list keeps the played mark

- **GIVEN** a list too narrow for any Fact column
- **WHEN** a played row paints
- **THEN** the row shows its played mark at its trailing end

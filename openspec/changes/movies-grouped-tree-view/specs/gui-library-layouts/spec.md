# gui-library-layouts Delta Specification

## MODIFIED Requirements

### Requirement: A flat Library list offers three List layouts

Each flat Library list of a destination SHALL offer three List layouts: Compact list, Large list, and Thumbnails. Compact list SHALL be the default. Home, a plain non-movie Emby library, a Movies library in Flat mode, an Emby library in feed-group mode, Podcasts, Audiobooks, Feeds, and every Favourites view SHALL offer them. The Music, Shows, and Movies Grouped tree lists, Search results, a Hero list band, and the Playlists screen SHALL offer no List layout.

#### Scenario: A Movies library opens for the first time

- **GIVEN** no List layout is saved for a Movies library
- **WHEN** the user switches the library to Flat mode
- **THEN** the list paints in the Compact list layout and the List layout switch marks Compact list

#### Scenario: A Movies library in Grouped mode has no layout switch

- **WHEN** a Movies library paints in Grouped mode
- **THEN** no List layout switch shows and the list paints as the Movies grouped tree

#### Scenario: A tree list has no switch

- **WHEN** the Music destination or a Shows destination paints its list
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

The Fact columns SHALL be, in priority order after the title: a plain Emby library (including a Movies library in both Grouped and Flat modes): year, runtime, genre. An Emby library in feed-group mode: date, runtime. Podcasts: date, duration (the time left once started), description. Audiobooks: duration, narrator, genre. Feeds: date, duration. Home: its trailing text. A Favourites view SHALL use its library's columns. An item with no value SHALL leave its cell empty.

#### Scenario: A Podcasts row at full width

- **GIVEN** a started podcast episode with a description
- **WHEN** a wide Podcasts list paints its row in the Compact list layout
- **THEN** the row shows its title with the show beneath, then its date, then its time left, then one line of its description

#### Scenario: A movie with no genre

- **WHEN** a wide Movies list (Grouped or Flat) paints a movie that has no genre
- **THEN** the genre cell of that row is empty and the other rows keep their genre cells in the same place

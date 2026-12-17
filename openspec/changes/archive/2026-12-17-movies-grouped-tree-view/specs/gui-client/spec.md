# gui-client Delta Specification

## ADDED Requirements

### Requirement: A Movies library toggles between Grouped and Flat views

An Emby Movies library (single or aggregate) SHALL show a `Grouped` / `Flat` toggle in its list header, directly right of the refresh button, defaulting to `Grouped`. `Grouped` SHALL present the Movies tree with no letter rail, sort control, or List layout switch. `Flat` SHALL present the full flat list with List layout, sort control, and Title letter rail. Switching modes SHALL preserve the Hero's picked movie.

#### Scenario: Movies opens in Grouped mode by default

- **GIVEN** no saved view mode for a Movies library
- **WHEN** the user opens the Movies library
- **THEN** the toolbar toggle marks Grouped
- **AND** the list paints as the Movies grouped tree with no letter rail, no sort control, and no List layout switch

#### Scenario: Switching from Grouped to Flat

- **GIVEN** a Movies library in Grouped mode with a movie selected in the Hero
- **WHEN** the user presses Flat in the toolbar toggle
- **THEN** the toolbar toggle marks Flat
- **AND** the list paints the full flat movie list with the List layout switch, the sort control, and the letter rail
- **AND** the Hero still shows that movie

#### Scenario: Switching from Flat to Grouped

- **GIVEN** a Movies library in Flat mode with a movie selected in the Hero
- **WHEN** the user presses Grouped in the toolbar toggle
- **THEN** the toolbar toggle marks Grouped
- **AND** the list paints the Movies grouped tree with no letter rail
- **AND** the Hero still shows that movie

#### Scenario: Aggregate Movies library keeps its member selector in both modes

- **GIVEN** an aggregate Movies destination of two Movies libraries
- **WHEN** the user views the library in Grouped mode or in Flat mode
- **THEN** the list header shows the member-library dropdown in both modes
- **AND** changing the checked members updates Recent, Favourites, and the letter groups in Grouped mode as well as the flat list in Flat mode

### Requirement: The Movies view mode persists per destination

Each Movies library SHALL persist its chosen view mode (`Grouped` or `Flat`) by stable destination identity whenever it changes and at orderly exit, and restore it at start. Two Movies libraries SHALL keep separate view modes. An older launch-location file without a saved Movies view mode SHALL open every Movies library in `Grouped` mode. Reset UI State SHALL clear saved Movies view modes and open Movies sections back to defaults (`Grouped`, all sections closed).

#### Scenario: Flat mode survives a restart

- **GIVEN** the user switched a Movies library to Flat mode
- **WHEN** the GUI Client restarts and the user opens that Movies library
- **THEN** the library opens in Flat mode

#### Scenario: Two Movies libraries keep separate view modes

- **GIVEN** the user switched Movies A to Flat mode and left Movies B in Grouped mode
- **WHEN** the user opens Movies B
- **THEN** Movies B paints in Grouped mode

#### Scenario: Reset UI State restores Grouped default

- **GIVEN** a Movies library saved in Flat mode
- **WHEN** the user runs Reset UI State
- **THEN** the Movies library returns to Grouped mode with all sections closed

## MODIFIED Requirements

### Requirement: Each flat Library list has a sort control

A plain non-movie Emby library, a Movies library in Flat mode, Audiobooks, Podcasts, Feeds, and an Emby library in feed-group mode SHALL each show one single-choice sort control in the list header. Audiobooks SHALL offer Title, Author, Newest, and Oldest. Every other flat list SHALL offer Title, Newest, and Oldest. Home, Music, Shows, a Movies library in Grouped mode, Search, and the Playlists screen SHALL show no sort control. A Favourites view SHALL show no sort control.

#### Scenario: A Movies library offers three sorts

- **WHEN** a Movies library in Flat mode paints its list
- **THEN** the list header shows the sort control with Title, Newest, and Oldest, and Title is active

#### Scenario: A Movies library in Grouped mode shows no sort control

- **WHEN** a Movies library in Grouped mode paints its tree
- **THEN** no sort control shows

#### Scenario: Audiobooks offers four sorts

- **WHEN** an Audiobooks destination paints its list
- **THEN** the sort control shows Title, Author, Newest, and Oldest, and Author is active

#### Scenario: Shows shows no sort control

- **WHEN** the Shows destination paints its tree
- **THEN** no sort control shows

#### Scenario: A Favourites view shows no sort control

- **WHEN** a plain non-movie Emby library paints its Favourites view
- **THEN** no sort control shows

### Requirement: The sort control is the rightmost item of the title line

The sort control SHALL sit on the list header's title line as its rightmost item. Where the title line holds a view dropdown trigger, the sort control SHALL sit directly to the right of that trigger; where it holds only a collection dropdown trigger, the sort control SHALL sit directly to the right of that trigger. Where both dropdowns paint, the collection dropdown trigger SHALL sit directly to the left of the view dropdown trigger. Where the title line holds a Grouped/Flat view-mode toggle, that toggle SHALL sit directly to the right of the refresh control, ahead of any List layout switch, dropdown trigger, or sort control. Where the title line holds a List layout switch without a view-mode toggle, the switch SHALL sit directly to the right of the refresh control, to the left of every dropdown trigger and the sort control. The sort control SHALL NOT add a row between the top bar and the list.

#### Scenario: Podcasts title line

- **WHEN** the Podcasts destination paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the collection dropdown trigger, then the sort control at the right end

#### Scenario: A Movies library title line in Flat mode

- **WHEN** a single Movies library paints in Flat mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle, then the List layout switch, then the sort control at the right end

#### Scenario: A Movies library title line in Grouped mode

- **WHEN** a single Movies library paints in Grouped mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle at the right end

#### Scenario: A plain library title line

- **WHEN** a plain non-movie Emby library paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the view dropdown trigger, then the sort control at the right end

#### Scenario: A feed-group library title line

- **WHEN** an Emby library in feed-group mode paints its All view
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the collection dropdown trigger, then the view dropdown trigger, then the sort control at the right end

### Requirement: The letter rail jumps a name-sorted list

A Library list sorted by name SHALL show letter headings and a letter rail from A to Z. A flat list SHALL count as sorted by name exactly while its active sort is Title or Author. In a Music tree with collection rows, the rail SHALL show and jump only inside the open collection (`gui-tree-navigation`). A Movies library in Grouped mode SHALL show no letter headings and no letter rail; in Flat mode sorted by Title it SHALL show letter headings and the letter rail. The rail SHALL show only the letters that have rows. A press on a letter SHALL scroll the list to the first row whose sort key starts with that letter; it SHALL pick and select nothing. In the Shows tree a press on a letter SHALL open that letter's row (`gui-tree-navigation`). The rail's keyboard path SHALL be the list's `/` filter. A list sorted by date SHALL show no letter headings and no rail. A Favourites view SHALL show no letter headings and no rail. An Emby library that is not a feed-group library SHALL show no collection dropdown: the rail or grouped tree replaces the TUI's letter-range pill row, as it does for Shows.

#### Scenario: A plain Emby library paints the rail and no collection dropdown

- **WHEN** a Movies library in Flat mode paints its list sorted by Title
- **THEN** the list is flat and sorted by name, it shows the letter rail, no collection dropdown shows, and no view dropdown shows

#### Scenario: A date sort hides the rail

- **WHEN** the user sorts a Movies library in Flat mode by Newest
- **THEN** the list shows no letter headings and no rail

#### Scenario: A title sort shows the rail on a feed list

- **WHEN** the user sorts Feeds by Title
- **THEN** the list shows letter headings and the rail over the entry titles

#### Scenario: A letter is pressed

- **WHEN** the user presses the letter B on the rail of a Music artist list with no collection rows
- **THEN** the list scrolls so that the first artist whose sort name starts with B is fully visible
- **AND** the Hero does not change

#### Scenario: A letter has no rows

- **WHEN** no row of a name-sorted list starts with Q
- **THEN** the rail shows no Q

### Requirement: Every non-music Emby library destination offers a Favourites view

The GUI destination of every Emby library other than a Shows library, a Movies library, or a Grouped Music library,
meaning a plain non-movie library such as music videos, boxsets, mixed, or a non-grouped music library, SHALL paint a view dropdown
in its list header with exactly two
single-choice entries: All and Favourites, in that order. All SHALL be the default and the choice
SHALL NOT be saved across a restart. A Shows library, a Movies library (in either Grouped or Flat mode), a Grouped Music library, Audiobookshelf, and Feeds
destinations SHALL paint no such dropdown.

#### Scenario: Movies library

- **WHEN** the user opens a Movies destination in Grouped or Flat mode
- **THEN** its list header shows no view dropdown

#### Scenario: Plain non-movie Emby library

- **WHEN** the user opens a plain non-movie Emby destination
- **THEN** its list header shows a view dropdown that marks All and offers Favourites

#### Scenario: Grouped Music library

- **WHEN** the user opens a Grouped Music destination
- **THEN** its list header shows no view dropdown

#### Scenario: Audiobookshelf library

- **WHEN** the user opens an Audiobookshelf destination
- **THEN** its list header shows no view dropdown

#### Scenario: Collection dropdown beside the view dropdown

- **GIVEN** an Emby feed-group destination whose header paints a collection dropdown
- **WHEN** the user presses Favourites
- **THEN** the view dropdown marks Favourites and the collection dropdown is not painted
- **WHEN** the user presses All
- **THEN** both dropdowns paint and the earlier collection pick is kept

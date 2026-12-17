# gui-client Delta Specification

## MODIFIED Requirements

### Requirement: A collection dropdown selects the collections

Podcasts (while flat) and Feeds SHALL each show one collection dropdown in the list header offering All and one entry per collection. The list SHALL show the de-duplicated union of checked collections, or all collections while All is selected. No other destination SHALL show a collection dropdown, and no destination SHALL paint a single-choice All/Favourites view dropdown.

#### Scenario: Collections per destination

- **WHEN** a destination with collections paints its list
- **THEN** the dropdown offers All and the Podcast shows or the Feeds subscriptions

#### Scenario: A destination without collections

- **WHEN** Shows, Audiobooks, a homevideos feed-view library, a Movies library, or a plain Emby library paints its list
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Music paints no view dropdown

- **WHEN** a Grouped Music destination paints its list
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Homevideos feed-view library paints no dropdowns

- **WHEN** an Emby homevideos feed-view destination paints its tree
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Two collections are checked

- **GIVEN** Tifo Football and Off Menu are checked in Feeds, and one entry is in both
- **WHEN** the list paints
- **THEN** the list shows the entries of Tifo Football and Off Menu sorted as one list, and that entry shows one time

#### Scenario: Space over the trigger plays or pauses

- **GIVEN** the dropdown is closed and the pointer rests on its trigger
- **WHEN** the user presses Space
- **THEN** playback plays or pauses and the selection does not change

### Requirement: The collection dropdown sits in the list header and no pill row remains

The GUI Library panel SHALL show no pill row or selector row between the top bar and the list in any destination. The collection dropdown trigger SHALL sit on the list header's title line directly left of the sort control (or at the right end where no sort control paints), and any filter field SHALL share that line, collapsing to a Search control when narrow. The open dropdown SHALL open under its trigger, over the list.

#### Scenario: Podcasts header

- **WHEN** the Podcasts destination paints while flat
- **THEN** the list header's title line shows the Service mark at the left, the filter field, the refresh button, the dropdown trigger, and the sort control at the right end, and nothing else
- **AND** no row of pills or selector controls shows between the top bar and the list

#### Scenario: A narrow line keeps the heading

- **GIVEN** the Library list is too narrow to hold the filter field beside its heading
- **WHEN** the list header paints
- **THEN** the heading keeps its mark and name, and a Search control paints where the field was
- **AND** a press on the Search control opens the filter field under it, over the list rows

#### Scenario: A homevideos feed-view header paints no dropdown triggers

- **WHEN** an Emby homevideos feed-view library paints its tree
- **THEN** the title line shows no collection dropdown trigger, no view dropdown trigger, and no sort control

#### Scenario: No destination paints a pill row

- **WHEN** any destination paints, Home, Shows, and Audiobooks included
- **THEN** no pill row shows above the list

#### Scenario: The dropdown opens under the trigger

- **WHEN** the user presses the trigger
- **THEN** the dropdown opens directly under the trigger, over the list rows

### Requirement: Each flat Library list has a sort control

A plain non-movie Emby library, a Movies library in Flat mode, Audiobooks, Podcasts (while flat), and Feeds SHALL each show one single-choice sort control in the list header. Audiobooks SHALL offer Title, Author, Newest, and Oldest; every other flat list SHALL offer Title, Newest, and Oldest. Home, Music, Shows, Movies Grouped, homevideos feed views, Search, and Playlists SHALL show no sort control.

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

#### Scenario: Homevideos feed-view shows no sort control

- **WHEN** an Emby homevideos feed-view destination paints its tree
- **THEN** no sort control shows

#### Scenario: A Favourites view shows no sort control

- **WHEN** a plain non-movie Emby library shows its Favourites tab in the summary panel
- **THEN** the summary panel shows no sort control

### Requirement: The sort control is the rightmost item of the title line

The sort control SHALL sit at the right end of the list header's title line, directly right of any collection dropdown trigger. Any Grouped/Flat toggle SHALL sit directly right of the refresh control, ahead of any List layout switch, collection dropdown trigger, or sort control. Where no view-mode toggle paints, any List layout switch SHALL sit directly right of the refresh control. The sort control SHALL NOT add a row.

#### Scenario: Podcasts title line

- **WHEN** the Podcasts destination paints while flat
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the collection dropdown trigger, then the sort control at the right end

#### Scenario: A Movies library title line in Flat mode

- **WHEN** a single Movies library paints in Flat mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle, then the List layout switch, then the sort control at the right end

#### Scenario: A Movies library title line in Grouped mode

- **WHEN** a single Movies library paints in Grouped mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle at the right end

#### Scenario: A plain library title line

- **WHEN** a plain non-movie Emby library paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the sort control at the right end, with no view dropdown trigger

#### Scenario: A homevideos feed-view title line

- **WHEN** an Emby homevideos feed-view library paints its tree
- **THEN** the title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control

### Requirement: Shows is one tree of section rows

A GUI Shows destination SHALL mount its summary panel (`gui-library-summary-panel`, holding Recent, Upcoming, and non-empty Favourites) above one tree list of non-empty three-letter series groups (`A-C` through `Y-Z`, `#` last), with no view dropdown, sort control, List layout switch, or letter rail. An aggregate Shows destination SHALL keep its member selector, which narrows both the summary panel and the tree.

#### Scenario: Shows opens for the first time

- **WHEN** the user opens a Shows destination with no saved open section
- **THEN** the summary panel shows Recent active at the top and each non-empty three-letter group row in the tree below shows closed

#### Scenario: Two TV libraries have new episodes

- **GIVEN** two Emby TV libraries each have recent episodes
- **WHEN** the Shows summary panel paints Recent
- **THEN** it shows the episodes of both libraries as one list, newest first

#### Scenario: Favourite shows and episodes

- **GIVEN** a TV library with two favourite series and one favourite episode
- **WHEN** the user opens the Favourites tab of the Shows summary panel
- **THEN** it shows the two series in title order and then the episode as flat selectable items

#### Scenario: A Recent row is pressed

- **GIVEN** the Hero shows a series
- **WHEN** the user presses a Recent item in the summary panel
- **THEN** the Hero shows that episode

#### Scenario: A Recent row plays

- **WHEN** the user plays a Recent item in the summary panel
- **THEN** that episode plays as a Recently added episode row plays

#### Scenario: Nothing is picked

- **WHEN** a Shows destination paints and the user picked nothing
- **THEN** the Shows destination shows no Hero

#### Scenario: Upcoming has no premieres

- **WHEN** no Emby TV library has an upcoming premiere
- **THEN** the Upcoming tab remains available in the summary panel and holds no items

#### Scenario: Home has no relocated sections

- **WHEN** GUI Home paints
- **THEN** it shows only Continue watching and Recently added sections, with no Latest episodes or Upcoming section

### Requirement: Shows Upcoming rows are display-only

An Upcoming item in the Shows summary panel SHALL NOT select into the Hero, play, or enqueue. Pressing it SHALL change nothing, a play or enqueue key over it SHALL do nothing, and the Hero SHALL keep its item.

#### Scenario: An Upcoming row is pressed

- **GIVEN** the Shows Hero shows a series
- **WHEN** the user presses an Upcoming card or row in the summary panel
- **THEN** the Hero still shows that series and nothing plays

#### Scenario: Enter over an Upcoming row

- **WHEN** the pointer rests on an Upcoming item and the user presses Enter
- **THEN** nothing plays and the queue does not change

### Requirement: A Movies library toggles between Grouped and Flat views

An Emby Movies library SHALL show a Grouped / Flat toggle in its list header, defaulting to Grouped, and SHALL mount its summary panel (`gui-library-summary-panel`) above the list in both modes. Grouped SHALL present the letter-group tree with no letter rail, sort control, or List layout switch; Flat SHALL present the flat list with List layout, sort control, and Title letter rail. Switching modes SHALL preserve the Hero pick.

#### Scenario: Movies opens in Grouped mode by default

- **GIVEN** no saved view mode for a Movies library
- **WHEN** the user opens the Movies library
- **THEN** the toolbar toggle marks Grouped, the Movies summary panel shows at the top, and the list below paints as the Movies grouped tree with no letter rail, no sort control, and no List layout switch

#### Scenario: Switching from Grouped to Flat

- **GIVEN** a Movies library in Grouped mode with a movie selected in the Hero
- **WHEN** the user presses Flat in the toolbar toggle
- **THEN** the toolbar toggle marks Flat, the Movies summary panel stays at the top, the list below paints the full flat movie list with List layout, sort control, and letter rail, and the Hero still shows that movie

#### Scenario: Switching from Flat to Grouped

- **GIVEN** a Movies library in Flat mode with a movie selected in the Hero
- **WHEN** the user presses Grouped in the toolbar toggle
- **THEN** the toolbar toggle marks Grouped, the Movies summary panel stays at the top, the list below paints the Movies grouped tree with no letter rail, and the Hero still shows that movie

#### Scenario: Aggregate Movies library keeps its member selector in both modes

- **GIVEN** an aggregate Movies destination of two Movies libraries
- **WHEN** the user views the library in Grouped mode or in Flat mode
- **THEN** the list header shows the member-library dropdown in both modes
- **AND** changing the checked members updates the summary panel's Recent and Favourites tabs as well as the main list below

## REMOVED Requirements

### Requirement: Every non-music Emby library destination offers a Favourites view

**Reason**: Plain non-music Emby libraries now present Recent and Favourites in the fixed tabbed summary panel (`gui-library-summary-panel`), matching Shows, Movies, and Homevideos, so the standalone All/Favourites header view dropdown is retired.
**Migration**: Access a plain Emby library's favourites through the Favourites tab of its summary panel.

### Requirement: A Favourites view replaces the destination's list column

**Reason**: Favourites are now displayed inside the tabbed summary panel above the main list rather than replacing the entire list column.
**Migration**: Select the Favourites tab in the library's summary panel while keeping the main list below intact.

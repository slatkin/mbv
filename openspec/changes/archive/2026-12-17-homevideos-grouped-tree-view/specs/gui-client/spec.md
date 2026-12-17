# Spec Delta

## MODIFIED Requirements

### Requirement: A collection dropdown selects the collections

Podcasts and Feeds SHALL each show one collection dropdown in the list header while the destination's view is All. The dropdown SHALL offer All and one entry per collection: a Podcast show or a Feeds subscription. The list SHALL show the de-duplicated union of the checked collections, or every collection while All is selected. No other destination SHALL show a collection dropdown.

#### Scenario: Collections per destination

- **WHEN** a destination with collections paints its list
- **THEN** the dropdown offers All and the Podcast shows or the Feeds subscriptions

#### Scenario: A destination without collections

- **WHEN** Shows, Audiobooks, a homevideos feed-view library, or a plain Emby library paints its list
- **THEN** no collection dropdown shows
- **AND** a plain Emby library paints its single-choice view dropdown, which is not a collection filter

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

### Requirement: Each flat Library list has a sort control

A plain Emby library, Audiobooks, Podcasts, and Feeds SHALL each show one single-choice sort control in the list header. Audiobooks SHALL offer Title, Author, Newest, and Oldest. Every other flat list SHALL offer Title, Newest, and Oldest. Home, Music, Shows, an Emby library in feed-group mode, Search, and the Playlists screen SHALL show no sort control. A Favourites view SHALL show no sort control.

#### Scenario: A Movies library offers three sorts

- **WHEN** a Movies library paints its list
- **THEN** the list header shows the sort control with Title, Newest, and Oldest, and Title is active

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

- **WHEN** a Movies library paints its Favourites view
- **THEN** no sort control shows

### Requirement: The sort control is the rightmost item of the title line

The sort control SHALL sit on the list header's title line as its rightmost item. Where the title line holds a view dropdown trigger, the sort control SHALL sit directly to the right of that trigger; where it holds only a collection dropdown trigger, the sort control SHALL sit directly to the right of that trigger. Where both dropdowns paint, the collection dropdown trigger SHALL sit directly to the left of the view dropdown trigger. Where the title line holds a List layout switch, the switch SHALL sit directly to the right of the refresh control, to the left of every dropdown trigger and the sort control. The sort control SHALL NOT add a row between the top bar and the list.

#### Scenario: Podcasts title line

- **WHEN** the Podcasts destination paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the collection dropdown trigger, then the sort control at the right end

#### Scenario: A plain library title line

- **WHEN** a Movies library paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the view dropdown trigger, then the sort control at the right end

#### Scenario: A feed-group library title line

- **WHEN** an Emby homevideos library in feed-group mode paints its tree
- **THEN** the title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control

### Requirement: The collection selection persists per destination

Each destination SHALL keep its own selection while the GUI Client runs. Every collection dropdown selection SHALL persist across a restart through the same launch-location entry, keyed by collection target: Podcast shows or Feeds subscriptions. The Music entry of that file SHALL hold the open Music collection (`gui-tree-navigation`). An entry written before targets existed SHALL load as Music. A destination with no saved selection SHALL start on All. The list's sort SHALL persist by the requirement "The list sort persists per destination", not through this entry. A Shows destination's open section row and an Emby homevideos feed-view destination's open group row (`gui-tree-navigation`) SHALL persist through the same file; a Shows or homevideos feed-view destination with no saved open category SHALL start with every category closed. Every list's selected item (Home, Feeds, Music album or artist page, Shows, plain and feed-view Emby libraries including Favourites, Audiobooks, Podcasts, and Playlists) SHALL persist in the launch-location file whenever changed, as well as at orderly exit.

#### Scenario: The user changes destination and returns

- **GIVEN** Tifo Football and Off Menu are checked in Feeds
- **WHEN** the user opens another destination and then Feeds again
- **THEN** Tifo Football and Off Menu are still checked

#### Scenario: The GUI starts again

- **GIVEN** the GUI Client quit with Tifo Football and Off Menu checked in Feeds
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens with Tifo Football and Off Menu checked

#### Scenario: A saved collection no longer exists

- **GIVEN** the GUI Client quit with only Tifo Football checked, and Feeds no longer has Tifo Football
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens on All

#### Scenario: Non-Music selections survive a restart

- **GIVEN** the GUI Client quit with a show checked in Podcasts, a subscription checked in Feeds, and a folder open in an Emby feed-group library
- **WHEN** the GUI Client starts again
- **THEN** Podcasts and Feeds open with those collections checked, and that Emby library opens with that folder group open

#### Scenario: Saved ids restore to their own dropdown

- **GIVEN** a launch entry names the Feeds target with a saved subscription
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens with that subscription checked and no other dropdown reads it

#### Scenario: An old launch entry loads as Music

- **GIVEN** the GUI Client quit with only Soul saved as a Music group before launch entries named a collection target
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Soul collection row shows open

#### Scenario: A destination with no saved selection starts on All

- **GIVEN** the GUI Client quit with no saved Podcasts or Feeds selection
- **WHEN** the GUI Client starts again
- **THEN** Podcasts and Feeds open on All

#### Scenario: The open Shows section survives a restart

- **GIVEN** the GUI Client quit with the `D-F` section open in a Shows destination
- **WHEN** the GUI Client starts again and the user opens that destination
- **THEN** the `D-F` row shows open and every other section row shows closed

#### Scenario: A Shows destination with no saved section starts closed

- **GIVEN** no saved open section for a Shows destination
- **WHEN** the GUI Client starts and the user opens that destination
- **THEN** every section row shows closed

### Requirement: Every non-music Emby library destination offers a Favourites view

The GUI destination of every plain Emby library other than a Shows library, a Grouped Music library, or an Emby homevideos feed-view library — meaning a plain library such as Movies or a non-grouped music library — SHALL paint a view dropdown in its list header with exactly two single-choice entries: All and Favourites, in that order. All SHALL be the default and the choice SHALL NOT be saved across a restart. A Grouped Music library, a Shows library, an Emby homevideos feed-view library, Audiobookshelf, and Feeds destinations SHALL paint no such dropdown.

#### Scenario: Movies library

- **WHEN** the user opens a Movies destination
- **THEN** its list header shows a view dropdown that marks All and offers Favourites

#### Scenario: Grouped Music library

- **WHEN** the user opens a Grouped Music destination
- **THEN** its list header shows no view dropdown

#### Scenario: Homevideos feed-view library

- **WHEN** the user opens an Emby homevideos feed-view destination
- **THEN** its list header shows no view dropdown and Favourites appears as a top-level group row in the tree

#### Scenario: Audiobookshelf library

- **WHEN** the user opens an Audiobookshelf destination
- **THEN** its list header shows no view dropdown

#### Scenario: Collection dropdown beside the view dropdown

- **GIVEN** an aggregate Movies destination whose header paints a member-library dropdown beside the view dropdown
- **WHEN** the user presses Favourites
- **THEN** the view dropdown marks Favourites and the member-library dropdown is not painted
- **WHEN** the user presses All
- **THEN** both dropdowns paint and the earlier member-library pick is kept

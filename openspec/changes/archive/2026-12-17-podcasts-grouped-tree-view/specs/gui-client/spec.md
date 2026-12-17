# Spec Delta

## MODIFIED Requirements

### Requirement: A collection dropdown selects the collections

Feeds SHALL show one collection dropdown in the list header while the destination's view is All. The dropdown SHALL offer All and one entry per Feeds subscription. The list SHALL show the de-duplicated union of the checked collections, or every collection while All is selected. No other destination SHALL show a collection dropdown.

#### Scenario: Collections per destination

- **WHEN** Feeds paints its list
- **THEN** the dropdown offers All and the Feeds subscriptions

#### Scenario: A destination without collections

- **WHEN** Shows, Audiobooks, Podcasts, a homevideos feed-view library, or a plain Emby library paints its list
- **THEN** no collection dropdown shows
- **AND** a plain Emby library paints its single-choice view dropdown, which is not a collection filter

#### Scenario: Music paints no view dropdown

- **WHEN** a Grouped Music destination paints its list
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Homevideos feed-view library paints no dropdowns

- **WHEN** an Emby homevideos feed-view destination paints its tree
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Podcasts library paints no dropdowns

- **WHEN** an Audiobookshelf Podcasts destination paints its tree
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

The GUI Library panel SHALL show no pill row and no selector row between the top bar and the list in any destination. The collection dropdown trigger SHALL sit in the list header on the title's line and SHALL show that it opens a menu. A list that offers a filter SHALL paint its filter field on that line, between the heading and the control group, so the list paints no second row for it. Where the line cannot give the field a width the user can read and type in, the list SHALL paint a Search control in the field's place, so the field never paints over the heading's mark and name. A press on that control SHALL open the field under it, over the list, and the field's own close SHALL return the line to the Search control. Where the destination paints a view dropdown, the collection dropdown trigger SHALL sit directly to the left of the view dropdown trigger; otherwise it SHALL sit directly to the left of the sort control where one paints, and at the right end of the line where none does. The open dropdown SHALL open under its trigger, over the list.

#### Scenario: Podcasts header

- **WHEN** the Podcasts destination paints its tree
- **THEN** the list header's title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control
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

A plain non-movie Emby library, a Movies library in Flat mode, Audiobooks, and Feeds SHALL each show one single-choice sort control in the list header. Audiobooks SHALL offer Title, Author, Newest, and Oldest. Every other flat list SHALL offer Title, Newest, and Oldest. Home, Music, Shows, a Movies library in Grouped mode, an Emby homevideos feed view, Podcasts, Search, and the Playlists screen SHALL show no sort control. A Favourites view SHALL show no sort control.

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

#### Scenario: Podcasts shows no sort control

- **WHEN** an Audiobookshelf Podcasts destination paints its tree
- **THEN** no sort control shows

#### Scenario: A Favourites view shows no sort control

- **WHEN** a plain non-movie Emby library paints its Favourites view
- **THEN** no sort control shows

### Requirement: The sort control is the rightmost item of the title line

The sort control SHALL sit on the list header's title line as its rightmost item. Where the title line holds a view dropdown trigger, the sort control SHALL sit directly to the right of that trigger; where it holds only a collection dropdown trigger, the sort control SHALL sit directly to the right of that trigger. Where both dropdowns paint, the collection dropdown trigger SHALL sit directly to the left of the view dropdown trigger. Where the title line holds a Grouped/Flat view-mode toggle, that toggle SHALL sit directly to the right of the refresh control, ahead of any List layout switch, dropdown trigger, or sort control. Where the title line holds a List layout switch without a view-mode toggle, the switch SHALL sit directly to the right of the refresh control, to the left of every dropdown trigger and the sort control. The sort control SHALL NOT add a row between the top bar and the list.

#### Scenario: Podcasts title line

- **WHEN** the Podcasts destination paints its tree
- **THEN** the title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control

#### Scenario: A Movies library title line in Flat mode

- **WHEN** a single Movies library paints in Flat mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle, then the List layout switch, then the sort control at the right end

#### Scenario: A Movies library title line in Grouped mode

- **WHEN** a single Movies library paints in Grouped mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle at the right end

#### Scenario: A plain library title line

- **WHEN** a plain non-movie Emby library paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the view dropdown trigger, then the sort control at the right end

#### Scenario: A homevideos feed-view title line

- **WHEN** an Emby homevideos feed-view library paints its tree
- **THEN** the title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control

### Requirement: The collection selection persists per destination

Each destination SHALL keep its own selection while the GUI Client runs. Every collection dropdown selection SHALL persist across a restart through the same launch-location entry, keyed by collection target: Feeds subscriptions. The Music entry of that file SHALL hold the open Music collection (`gui-tree-navigation`). An entry written before targets existed SHALL load as Music. A collection-dropdown destination with no saved selection SHALL start on All. The list's sort SHALL persist by the requirement "The list sort persists per destination", not through this entry. A Shows destination's open section row, an Emby homevideos feed-view destination's open group row, and an Audiobookshelf Podcasts destination's open group row (`gui-tree-navigation`) SHALL persist through the same file; a Shows, homevideos feed-view, or Podcasts destination with no saved open category SHALL start with every category closed. Every list's selected item (Home, Feeds, Music album or artist page, Shows, plain and feed-view Emby libraries including Favourites, Audiobooks, Podcasts, and Playlists) SHALL persist in the launch-location file whenever changed, as well as at orderly exit.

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

- **GIVEN** the GUI Client quit with a show group open in Podcasts, a subscription checked in Feeds, and a folder group open in an Emby homevideos feed-view library
- **WHEN** the GUI Client starts again
- **THEN** Podcasts opens with that show group open, Feeds opens with that subscription checked, and that Emby library opens with that folder group open

#### Scenario: Saved ids restore to their own dropdown

- **GIVEN** a launch entry names the Feeds target with a saved subscription
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens with that subscription checked and no other dropdown reads it

#### Scenario: An old launch entry loads as Music

- **GIVEN** the GUI Client quit with only Soul saved as a Music group before launch entries named a collection target
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Soul collection row shows open

#### Scenario: A destination with no saved selection starts on All

- **GIVEN** the GUI Client quit with no saved Feeds or Podcasts selection
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens on All and Podcasts opens with every group closed

#### Scenario: The open Shows section survives a restart

- **GIVEN** the GUI Client quit with the `D-F` section open in a Shows destination
- **WHEN** the GUI Client starts again and the user opens that destination
- **THEN** the `D-F` row shows open and every other section row shows closed

#### Scenario: A Shows destination with no saved section starts closed

- **GIVEN** no saved open section for a Shows destination
- **WHEN** the GUI Client starts and the user opens that destination
- **THEN** every section row shows closed

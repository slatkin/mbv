# emby-favourites Specification

## Purpose

Lets the user favourite and unfavourite Emby items and see each Emby library's favourites in that
library, following the behaviour of the official Emby client.

## Related

- [Favourite](../../../CONTEXT.md#favourite)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Home view](../../../CONTEXT.md#home-view)
- [Library summary panel](../../../CONTEXT.md#library-summary-panel)
- [context-menu](../context-menu/spec.md)
- [gui-library-summary-panel](../gui-library-summary-panel/spec.md)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)
- [stable-music-library-grouping](../stable-music-library-grouping/spec.md)

## Requirements

### Requirement: Supported Emby items offer a favourites entry

A library row or Hero for an Emby item SHALL offer one favourites entry when the item supports
favourites. An item supports favourites when it carries user data and its type is none of Season,
Folder, CollectionFolder, UserView, Channel, Program, Timer, SeriesTimer, Studio, or Tag. The entry
SHALL read "Add to Favourites" for an item that is not a favourite and "Remove from Favourites" for
one that is.

#### Scenario: Movie

- **WHEN** the user opens the menu on a movie that is not a favourite
- **THEN** the menu offers Add to Favourites

#### Scenario: Series is a collection

- **WHEN** the user opens the menu on a TV series that is a favourite
- **THEN** the menu offers Remove from Favourites

#### Scenario: Music track outside a Grouped Music library

- **WHEN** the user opens the menu on a music track in a non-grouped music library or a mixed plain library
- **THEN** the menu offers Add to Favourites even though it offers no played-state entry

#### Scenario: Season

- **WHEN** the user opens the menu on a TV season
- **THEN** the menu offers no favourites entry

### Requirement: The favourites entry is single-row and library-scoped

The favourites entry SHALL NOT appear in a multi-selection menu, on a Queue row, or on an
Audiobookshelf or Feeds row. No row of a Grouped Music library SHALL offer it — artist, album,
and track rows alike: the grouped Music destination is excluded from favourites everywhere.
A music row outside a Grouped Music library, in a non-grouped music library, a mixed plain
library, or Home, SHALL keep the entry the item's type qualifies for.

#### Scenario: Queue row

- **WHEN** the user opens the menu on a Queue row for an Emby movie
- **THEN** the menu offers no favourites entry

#### Scenario: Multi-selection

- **WHEN** two Emby movies are selected and the user opens the menu
- **THEN** the menu offers no favourites entry

#### Scenario: Music artist row

- **WHEN** the user opens the menu on a Grouped Music tree artist row
- **THEN** the menu offers no favourites entry

#### Scenario: Music album row in the grouped tree

- **WHEN** the user opens the menu on an album row of a Grouped Music library
- **THEN** the menu offers no favourites entry

#### Scenario: Music track row in the grouped tree

- **WHEN** the user opens the menu on a track row of a Grouped Music library
- **THEN** the menu offers no favourites entry

### Requirement: Choosing the entry changes the Emby favourite state

Choosing the entry SHALL set or clear the item's favourite state on the Emby server for the
signed-in user. On success the item's state in mbv SHALL show the new value and its entry SHALL
flip. On failure mbv SHALL leave the state unchanged and SHALL show an error toast.

#### Scenario: Add succeeds

- **WHEN** the user chooses Add to Favourites on an unfavourited movie and Emby accepts it
- **THEN** the movie is a favourite and its menu offers Remove from Favourites

#### Scenario: Emby rejects the write

- **WHEN** the user chooses Add to Favourites and Emby answers with an error
- **THEN** the movie stays unfavourited and an error toast shows

### Requirement: Each Emby library lists its own favourites

Every non-music Emby library destination (Shows, Movies in Grouped and Flat modes, homevideos feed views, and plain Emby libraries) SHALL list its own favourites — and no other library's — in the Favourites tab of its summary panel (`gui-library-summary-panel`), omitting the tab when empty. A Grouped Music library SHALL have no Favourites tab.

#### Scenario: TV library Favourites section

- **GIVEN** a TV library with three favourite series and one favourite episode
- **WHEN** the user selects the Favourites tab of its summary panel
- **THEN** it shows the three series in Title order and then the episode as flat items

#### Scenario: Movies library Favourites section

- **GIVEN** a Movies library with two favourite movies and one unfavourited movie
- **WHEN** the user selects the Favourites tab of its summary panel in Grouped or Flat mode
- **THEN** it shows the two favourite movies in Title order and not the unfavourited movie

#### Scenario: Plain Emby library Favourites tab

- **GIVEN** a plain Emby library with a favourite collection and a favourite video
- **WHEN** the user selects the Favourites tab of its summary panel
- **THEN** it shows the collection in Title order and then the video in Title order

#### Scenario: Another library's favourite

- **GIVEN** a favourite movie in the Movies library
- **WHEN** the user selects the Favourites tab of the TV library's summary panel
- **THEN** it does not show the movie

#### Scenario: No favourites

- **WHEN** a library has no favourites
- **THEN** its summary panel omits the Favourites tab

### Requirement: The Favourites tab follows favourite changes

Opening any non-music Emby library SHALL fetch its favourites so the Favourites tab shows when non-empty and stays hidden when empty. Unfavouriting an item SHALL remove it immediately upon write acceptance (returning to Recent if it was the last favourite while Favourites was active). Favouriting an item SHALL update the Favourites tab on write acceptance or Refresh, and Refresh SHALL refetch favourites.

#### Scenario: Unfavourite from the list

- **GIVEN** the Favourites tab shows a series
- **WHEN** the user chooses Remove from Favourites on that item and Emby accepts it
- **THEN** the item leaves the Favourites tab

#### Scenario: Favourite toggled in a Movies library

- **GIVEN** a Movies library with an unfavourited movie
- **WHEN** the user favourites that movie via the Hero heart or context menu and Emby accepts it
- **THEN** the movie immediately appears in the library's Favourites tab in Title order
- **AND** unfavouriting it immediately removes it from the Favourites tab

#### Scenario: Favourite added in another place

- **GIVEN** the user favourited an item in a plain non-movie Emby library's main list
- **WHEN** Emby accepts the write and the user opens the library's Favourites tab
- **THEN** the Favourites tab shows the item

#### Scenario: Refresh

- **WHEN** the user triggers Refresh in a non-music Emby library
- **THEN** that library's favourites list is fetched again

### Requirement: A Favourites row acts as the library's own row

A Favourites row SHALL select into the Hero, play, enqueue, and open the item menu as the same item
does in the library's main list. A collection row plays and shuffles its items as a collection row
does.

#### Scenario: Favourite episode plays

- **WHEN** the user plays a favourite episode row
- **THEN** that episode plays as it does from its season

#### Scenario: Favourite series plays all

- **WHEN** the user chooses Play All on a favourite series row
- **THEN** the series' episodes play as Play All on that series does in the main list

#### Scenario: Favourite artist plays

- **WHEN** the user chooses Play All on a favourite artist row
- **THEN** the artist's tracks play in album, disc, and track order

### Requirement: A non-music Emby Hero carries a heart toggle

The GUI Hero of an Emby item SHALL paint a heart control in its upper right exactly when the item
supports favourites and the Hero does not belong to a Grouped Music destination. The heart SHALL
show the item's favourite state. Pressing it SHALL run the same write as the menu entry: on
success the heart, the menu entry, and every held copy of the item SHALL show the new state; on
failure nothing SHALL change and an error toast SHALL show. A Hero whose item does not support
favourites SHALL paint no heart in place of a disabled one.

#### Scenario: Favourite from the Hero

- **GIVEN** the Hero shows an unfavourited movie
- **WHEN** the user presses the heart and Emby accepts the write
- **THEN** the heart shows the favourite state and the item's menu offers Remove from Favourites

#### Scenario: Unfavourite from the Hero

- **GIVEN** the Hero shows a favourited series
- **WHEN** the user presses the heart and Emby accepts the write
- **THEN** the heart shows the unfavourited state

#### Scenario: Write fails

- **WHEN** the user presses the heart and Emby answers with an error
- **THEN** the heart does not change and an error toast shows

#### Scenario: Music Hero

- **WHEN** the Hero of a Grouped Music destination paints
- **THEN** it shows no heart

#### Scenario: Season Hero

- **WHEN** the Hero shows a TV season
- **THEN** it shows no heart

### Requirement: There is no cross-library favourites section

mbv SHALL NOT show a combined favourites list across libraries. GUI Home SHALL NOT paint a
Favourites section.

#### Scenario: Home

- **WHEN** GUI Home paints
- **THEN** it shows no Favourites section


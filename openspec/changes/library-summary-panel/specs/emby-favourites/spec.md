# emby-favourites Delta Specification

## MODIFIED Requirements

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

### Requirement: The Favourites view follows favourite changes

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

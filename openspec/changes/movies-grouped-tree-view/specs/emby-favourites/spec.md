# emby-favourites Delta Specification

## MODIFIED Requirements

### Requirement: Each Emby library lists its own favourites

The GUI Favourites view of a plain non-movie Emby library SHALL list that library's favourite items and no
item of another library. It SHALL list collections first (Series, BoxSet, MusicArtist, MusicAlbum,
and other items that hold items) and media items after them (Episode, Movie, Audio, Video), each
group in Title order. A TV library SHALL have no Favourites view: its tree SHALL list its favourite
Series and then its favourite Episodes in one Favourites section (`gui-client`), and no favourite of
another type. A Movies library SHALL have no Favourites view dropdown: its Grouped tree SHALL list
its favourite movies in Title order in its Favourites section (`gui-tree-navigation`). A non-grouped music library SHALL list favourite artists, albums, and
songs. A Grouped Music library SHALL have no Favourites view. An empty list SHALL show no rows.

#### Scenario: TV library Favourites section

- **GIVEN** a TV library with three favourite series and one favourite episode
- **WHEN** the user opens the Favourites row of its tree
- **THEN** it shows the three series in Title order and then the episode

#### Scenario: Movies library Favourites section

- **GIVEN** a Movies library with two favourite movies and one unfavourited movie
- **WHEN** the user opens the Favourites section of its grouped tree
- **THEN** it shows the two favourite movies in Title order and not the unfavourited movie

#### Scenario: Another library's favourite

- **GIVEN** a favourite movie in the Movies library
- **WHEN** the user opens the Favourites row of the TV library's tree
- **THEN** it does not show the movie

#### Scenario: No favourites

- **WHEN** a library has no favourites and the user opens its Favourites view or Favourites section
- **THEN** the list shows no rows

### Requirement: The Favourites view follows favourite changes

Opening a library's Favourites view, or opening a Shows destination, SHALL fetch that library's
favourites again. Removing a
favourite from a row of the open view or section SHALL remove that row. Adding a favourite elsewhere SHALL
show on the next opening of the view, and in a Movies grouped tree's Favourites section immediately upon write acceptance.

#### Scenario: Unfavourite from the list

- **GIVEN** the Favourites view shows a series
- **WHEN** the user chooses Remove from Favourites on that row and Emby accepts it
- **THEN** the row leaves the list

#### Scenario: Favourite toggled in a Movies library

- **GIVEN** a Movies library in Grouped mode with an unfavourited movie
- **WHEN** the user favourites that movie via the Hero heart or context menu and Emby accepts it
- **THEN** the movie immediately appears in the library's Favourites section in Title order
- **AND** unfavouriting it immediately removes it from the Favourites section

#### Scenario: Favourite added in another place

- **GIVEN** the user favourited an item from a plain non-movie library's All view
- **WHEN** the user then opens the library's Favourites view
- **THEN** the list shows the item

#### Scenario: Refresh

- **WHEN** the user presses refresh in a Favourites view
- **THEN** the favourites list is fetched again

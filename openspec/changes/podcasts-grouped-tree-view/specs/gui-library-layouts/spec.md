# Spec Delta

## MODIFIED Requirements

### Requirement: A flat Library list offers three List layouts

Each flat Library list of a destination SHALL offer three List layouts: Compact list, Large list, and Thumbnails. Compact list SHALL be the default. Home, a plain Emby library, Audiobooks, Feeds, and every Favourites view SHALL offer them. The Music, Shows, Emby homevideos feed-view, and Podcasts tree lists, Search results, a Hero list band, and the Playlists screen SHALL offer no List layout.

#### Scenario: A Movies library opens for the first time

- **GIVEN** no List layout is saved for a Movies library
- **WHEN** the library paints its list
- **THEN** the list paints in the Compact list layout and the List layout switch marks Compact list

#### Scenario: A tree list has no switch

- **WHEN** the Music destination, a Shows destination, an Emby homevideos feed-view destination, or a Podcasts destination paints its list
- **THEN** no List layout switch shows and the tree paints as before

### Requirement: Each destination names its Fact columns

The Fact columns SHALL be, in priority order after the title: a plain Emby library: year, runtime, genre. Audiobooks: duration, narrator, genre. Feeds: date, duration. Home: its trailing text. A Favourites view SHALL use its library's columns. An item with no value SHALL leave its cell empty.

#### Scenario: A Podcasts row at full width

- **GIVEN** a Podcasts destination painting its grouped tree
- **WHEN** a wide Podcasts tree paints an episode row
- **THEN** no Fact columns paint on the tree row, and the row shows its title, subtitle, trailing publish date, and played mark

#### Scenario: A Feeds row at full width

- **GIVEN** a feed entry with a date and duration
- **WHEN** a wide Feeds list paints its row in the Compact list layout
- **THEN** the row shows its title with the feed beneath, then its date, then its duration

#### Scenario: A movie with no genre

- **WHEN** a wide Movies list paints a movie that has no genre
- **THEN** the genre cell of that row is empty and the other rows keep their genre cells in the same place

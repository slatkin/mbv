# gui-library-layouts Delta Specification

## MODIFIED Requirements

### Requirement: A flat Library list offers three List layouts

Each flat Library list of a destination SHALL offer Compact list (default), Large list, and Thumbnails: Home, plain non-movie Emby, Movies Flat, Podcasts (while flat), Audiobooks, and Feeds. Tree lists (Music, Shows, Movies Grouped, homevideos feed-view), the Library summary panel, Search results, Hero list bands, and Playlists SHALL offer no List layout.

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

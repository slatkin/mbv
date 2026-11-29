# Spec Delta

## MODIFIED Requirements

### Requirement: Item navigation routes per destination kind

When the shell navigates an Emby library to a chosen item (queue "Go to
Library", Search sidebar activation), the landing state SHALL be derived per
destination kind from the item's type, not by rebuilding every ancestor as a
browse level. The target destination SHALL be the one that holds the item's own
library: for a library that is a member of an aggregate destination, that
aggregate destination, with the item's library selected as the only checked
member. The target SHALL NOT be the first library of the item's collection
type. A Movie or generic video item SHALL land on the library's root
browse level with the cursor on the item. A Series SHALL land on the root
browse level with the cursor on the series. An Episode or Season SHALL resolve
its owning Series and land on that show; a Season or Episode SHALL never exist
as the top browse level of the landed navigation. A Music track or album
SHALL resolve to its album and land with that album selected in the Music
surface, with the track list as the workspace content in the album-grouped
view (in a flat music library the landed top level IS the track list). A
MusicArtist SHALL NOT land: the navigation SHALL fail with a flash and leave
the current view unchanged (an artist has no single owning album, and a plain
artist browse chain does not render on a grouped Music surface - verified by
a real-tick render check).

#### Scenario: Episode in the queue navigates to its show

- **WHEN** the user chooses "Go to Library" on a queued Episode
- **THEN** the TV library tab becomes the active tab selection with the show
  selected in the series list
- **AND** no browse level below the series list exists in the landed
  navigation

#### Scenario: Track in the queue navigates to its album

- **WHEN** the user chooses "Go to Library" on a queued Music track
- **THEN** the Music library tab becomes the active tab selection with the
  track's album selected and its track list available as the workspace content

#### Scenario: Movie in the queue navigates to its list row

- **WHEN** the user chooses "Go to Library" on a queued Movie
- **THEN** the movie's library tab becomes the active tab selection with the
  cursor resting on the movie in the root browse level

#### Scenario: Track from the second of several music libraries

- **WHEN** the user chooses "Go to Library" on a queued Music track whose library is the second member of an aggregate Music destination
- **THEN** the aggregate Music destination becomes the active tab selection
- **AND** only the track's own library is checked in its selector

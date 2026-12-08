# Spec Delta

## ADDED Requirements

### Requirement: A Subsonic queue item navigates to its album
"Go to Library" on a queued Subsonic track SHALL open the Music destination of the folder that the item names, with the item's album selected in the tree and the track selected in the album's tracklist once its tracks are available. The destination SHALL be the aggregate destination when the folder is a member of one. A folder that the server no longer lists SHALL surface the existing library-error feedback and leave the current view unchanged.

#### Scenario: Go to Library on a Subsonic track
- **WHEN** the user chooses "Go to Library" on a queued Subsonic track
- **THEN** the folder's Music destination is active with the track's album selected and the track selected in the tracklist

#### Scenario: The folder is gone
- **WHEN** the item's folder id is not listed by the server
- **THEN** the library-error feedback is shown and the active destination and selection are unchanged

#### Scenario: A member of an aggregate
- **WHEN** the item's folder is a member of an aggregate Subsonic destination
- **THEN** that aggregate destination opens with the item's folder as the only checked member

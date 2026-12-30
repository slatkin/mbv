# Spec Delta

## ADDED Requirements

### Requirement: A Filesystem queue item navigates to its album
"Find in Library" on a queued Filesystem track SHALL open the Music destination of its folder, or the aggregate that holds that folder: in **Folders** view it SHALL expand the track's ancestor folder chain and select the track's folder and track; in **Grouped** view it SHALL select the album in the tree and the track in the tracklist once its tracks are available. A track that no added, readable folder on this machine holds SHALL surface the existing library-error feedback and leave the current view unchanged.

#### Scenario: Find in Library on a Filesystem track in plain folder view
- **GIVEN** the destination is in **Folders** view
- **WHEN** the user chooses "Find in Library" on a queued Filesystem track of an added folder on this machine
- **THEN** the folder's Music destination is active with the track's ancestor folders expanded and its folder and track selected

#### Scenario: Find in Library on a Filesystem track
- **GIVEN** the destination is in **Grouped** view
- **WHEN** the user chooses "Find in Library" on a queued Filesystem track of an added folder on this machine
- **THEN** the folder's Music destination is active with the track's album selected and the track selected in the tracklist

#### Scenario: The folder is not added
- **WHEN** the item's folder was removed from the Filesystem page
- **THEN** the library-error feedback is shown and the active destination and selection are unchanged

#### Scenario: A track from another machine
- **WHEN** a Client shows the queue of a peer that holds a Filesystem track shared from another machine and the user chooses "Find in Library" on it
- **THEN** the library-error feedback is shown and the active destination and selection are unchanged

#### Scenario: A member of an aggregate
- **WHEN** the item's folder is a member of an aggregate Filesystem destination
- **THEN** that aggregate destination opens with the item's folder as the only checked member

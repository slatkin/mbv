# filesystem-service Specification

## Purpose

Defines the Filesystem Service: the singleton Service that turns folders on this machine into Music
libraries, its folder list, its Service state, its enabled flag, and its Settings page.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [Service](../../../CONTEXT.md#service)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [Filesystem library](../../../CONTEXT.md#filesystem-library)
- [Service state](../../../CONTEXT.md#service-state)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Library layout](../../../CONTEXT.md#library-layout)
- [filesystem-music-library](../filesystem-music-library/spec.md)
- [filesystem-playback](../filesystem-playback/spec.md)
- [service-enablement](../service-enablement/spec.md)
- [gui-settings-screen](../gui-settings-screen/spec.md)

## Requirements

### Requirement: Filesystem is a singleton Service that is always present
mbv SHALL treat Filesystem as one singleton Service beside Emby, Audiobookshelf, Subsonic, OPDS, Feeds, and Snapcast. It SHALL always be present, also with no folder. It SHALL have no server, no Service credential, and no setup validation against a remote system. Its failure SHALL NOT delay or change another Service.

#### Scenario: No folder added
- **GIVEN** the configuration holds no Filesystem folder
- **WHEN** mbv starts
- **THEN** the Filesystem Service exists with the state Not configured, and no other Service changes

### Requirement: The Filesystem Service state follows its folders
The Filesystem Service state SHALL be Not configured when no folder is added, Disabled when its enabled flag is false, Ready when one or more added folders can be read, and Unavailable when folders are added and none can be read. It SHALL never be Connecting or Needs authentication.

#### Scenario: One folder of two can be read
- **GIVEN** two folders are added and one of them is on a mount that is not present
- **WHEN** mbv reads the folders
- **THEN** the Filesystem Service is Ready

#### Scenario: No added folder can be read
- **GIVEN** one folder is added and it does not exist
- **WHEN** mbv reads the folders
- **THEN** the Filesystem Service is Unavailable

### Requirement: The user adds a folder with the desktop folder picker
The Filesystem page SHALL carry an Add action that opens the XDG desktop portal folder picker. A folder that the user picks SHALL be added to `[filesystem] folders` as an absolute path and SHALL become a library with no restart. A pick that is cancelled SHALL change nothing. A folder that is already added SHALL NOT be added a second time.

#### Scenario: The user adds a folder
- **WHEN** the user presses Add on the Filesystem page and picks a music folder in the portal dialog
- **THEN** the folder is saved in `[filesystem] folders` and its library tab shows with no restart

#### Scenario: The user cancels the picker
- **WHEN** the user presses Add and cancels the portal dialog
- **THEN** the folder list and the configuration do not change

#### Scenario: The folder is already added
- **GIVEN** a folder is added
- **WHEN** the user picks the same folder again
- **THEN** the folder list does not change

#### Scenario: No portal answers
- **WHEN** the user presses Add and no desktop portal answers the request
- **THEN** a failure toast tells the user that the folder picker is not available and the folder list does not change

### Requirement: The user removes a folder from the Filesystem page
Each listed folder SHALL carry a Remove action. Remove SHALL delete the folder from `[filesystem] folders` and SHALL remove its library tab with no restart. Remove SHALL NOT delete or change any file on disk. Queued tracks of that folder SHALL stay in the queue.

#### Scenario: The user removes a folder
- **GIVEN** two folders are added
- **WHEN** the user presses Remove on one folder
- **THEN** that folder leaves `[filesystem] folders` and its tab goes away, and the other folder's tab stays

#### Scenario: Queued tracks of the removed folder
- **GIVEN** the queue holds tracks of a folder
- **WHEN** the user removes that folder
- **THEN** the queue still holds those tracks

### Requirement: The Filesystem page shows each folder and its state
The Filesystem page SHALL list each added folder in the order it was added, with its path and whether mbv can read it. It SHALL carry a Library name override field (blank uses the folder name for one folder or `Files` when multiple folders aggregate) and the Library layout pick. It SHALL carry no server or credential field.

#### Scenario: A folder cannot be read
- **GIVEN** an added folder is on a mount that is not present
- **WHEN** the user opens the Filesystem page
- **THEN** the page lists that folder and shows that mbv cannot read it

#### Scenario: The layout pick takes effect at once
- **GIVEN** the Filesystem layout is albums only
- **WHEN** the user picks groups, then albums on the Filesystem page
- **THEN** `[filesystem.music]` sets `levels` to `["group", "album"]` and each Filesystem library shows its groups with no restart

### Requirement: Folder reads are bounded and their failures are reported
Every folder read and every tag read SHALL run off the frame path. A folder that cannot be read SHALL be reported as unreadable and SHALL NOT stop the reads of the other folders. A file whose tags cannot be read SHALL be listed with the facts its path gives.

#### Scenario: A file has broken tags
- **GIVEN** an album folder holds a track whose tags cannot be read
- **WHEN** mbv lists the album
- **THEN** the track is listed with its file name as its title and the other tracks keep their tags

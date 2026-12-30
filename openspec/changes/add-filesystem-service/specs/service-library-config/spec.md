# Spec Delta

## ADDED Requirements

### Requirement: Filesystem settings live under the filesystem table
mbv SHALL read the Filesystem folders from `[filesystem]` as `folders`, a list of absolute paths in the order they were added, optional `name` (trimmed non-empty text overriding the destination label), and `revision`, raised once for each folder add or remove, and the Filesystem Music library settings from `[filesystem.music]` as `levels`, `aggregate_libraries`, and `aggregate_name` (default `Files`). An absent `folders` SHALL mean no folder. A relative path or an entry that is not text SHALL be logged and skipped. A save SHALL keep every key that mbv does not own.

#### Scenario: Folders are read
- **WHEN** the config holds `[filesystem]` with `folders = ["/home/u/Music", "/mnt/nas/flac"]`
- **THEN** the Filesystem Service has those two folders in that order

#### Scenario: A relative path
- **WHEN** `[filesystem] folders` holds `"Music"`
- **THEN** mbv logs one warning that names the entry and skips it

#### Scenario: A hand-edited folder
- **WHEN** the user adds a path to `[filesystem] folders` by hand and starts mbv
- **THEN** that folder is a Filesystem library

## MODIFIED Requirements

### Requirement: Library routes and the Emby connection do not move
`[library_routes]` SHALL stay a Service-neutral table that maps a library name to a daemon endpoint. A name SHALL match an Emby library name, a Subsonic folder name, or a Filesystem folder name, case-insensitively. `[server]` SHALL stay the Emby connection table.

#### Scenario: A route names a Subsonic folder
- **WHEN** `[library_routes]` holds the name of a Subsonic music folder
- **THEN** play and enqueue from that folder go to that endpoint

#### Scenario: A Subsonic item is routed
- **WHEN** a Subsonic item is played from a destination
- **THEN** its route comes from its library name and never from an Emby ancestor lookup

#### Scenario: A route names a Filesystem folder
- **WHEN** `[library_routes]` holds the name of a Filesystem folder
- **THEN** play and enqueue from that folder go to that endpoint as shared tracks

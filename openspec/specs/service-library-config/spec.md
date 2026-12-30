# service-library-config Specification

## Purpose

Defines where each Service keeps its library settings in `config.toml`, how the old `[library]` keys are still read, and which tables do not belong to a single Service.

## Related

- [Service](../../../CONTEXT.md#service)
- [Library route](../../../CONTEXT.md#library-route)
- [Player endpoint](../../../CONTEXT.md#player-endpoint)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [Filesystem library](../../../CONTEXT.md#filesystem-library)
- [Shared track](../../../CONTEXT.md#shared-track)
- [emby-library-aggregation](../emby-library-aggregation/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [filesystem-music-library](../filesystem-music-library/spec.md)

## Requirements

### Requirement: Emby library settings live under the emby table
mbv SHALL read the Emby library settings from `[emby]` and `[emby.<type>]`. `[emby]` SHALL hold `hidden_libraries` and `feed_view_libraries`. `[emby.<type>]` SHALL hold `aggregate_libraries` and `aggregate_name` for a collection type, and `levels` for `[emby.music]`. An absent or unreadable value SHALL take its default.

#### Scenario: New keys are read
- **WHEN** the config holds `[emby.music]` with `levels = ["album"]`
- **THEN** Emby Music libraries take that shape

#### Scenario: Defaults apply
- **WHEN** the config holds no `[emby]` table and no `[library]` table
- **THEN** `hidden_libraries` is `["live tv"]` and every other Emby library setting holds its default

### Requirement: The Emby page sets the library layout
The Emby setup form SHALL carry a Library layout pick with two choices: groups, then albums (`levels` `["group", "album"]`), and albums only (`levels` `["album"]`). The pick SHALL show the layout in force. A new choice SHALL change only the form, and a successful Save of the form SHALL write it to `[emby.music]`. The Emby Music libraries SHALL show the new layout with no restart. A disabled Emby page SHALL show the layout as a read-only value.

#### Scenario: Choosing the group layout
- **GIVEN** Emby is Ready and the layout is albums only
- **WHEN** the user picks groups, then albums on the Emby page and presses Save
- **THEN** `[emby.music]` sets `levels` to `["group", "album"]`
- **THEN** each Emby Music library shows its groups with no restart

#### Scenario: The pick shows the saved layout
- **GIVEN** `[emby.music]` sets `levels` to `["group", "album"]`
- **WHEN** the user opens the Emby page
- **THEN** the Library layout pick shows groups, then albums

#### Scenario: A first setup carries the layout
- **GIVEN** Emby is Not configured
- **WHEN** the user types a server URL, username, and password, picks groups, then albums, and presses Save, and the check succeeds
- **THEN** the setup is saved and `[emby.music]` sets `levels` to `["group", "album"]`

### Requirement: Subsonic settings live under the subsonic table
mbv SHALL read the Subsonic connection from `[subsonic]` as `url`, `username`, and `revision`, and the Subsonic Music library settings from `[subsonic.music]` as `levels`, `aggregate_libraries`, and `aggregate_name`. `[subsonic]` SHALL hold no password.

#### Scenario: A configured Subsonic Service
- **WHEN** the config holds `[subsonic]` with a URL and a username
- **THEN** Subsonic is configured and its credential is read from the Subsonic secret file

### Requirement: Old library keys are read as a fallback
When a new key is absent, mbv SHALL read the same setting from its old place: `[library]` `hidden_libraries` and `feed_view_libraries`, and `[library.<type>]` `levels`, `aggregate_libraries`, and `aggregate_name`. It SHALL log one warning that names each old key it used. When both places hold a value, the new place SHALL win.

#### Scenario: Only the old keys exist
- **WHEN** the config holds `[library.music]` with `levels = ["group", "album"]` and no `[emby.music]`
- **THEN** Emby Music libraries take that shape and one warning names the old key

#### Scenario: Both places exist
- **WHEN** both `[library.music]` and `[emby.music]` set `levels`
- **THEN** the `[emby.music]` value is used

### Requirement: Saving writes only the new tables
A save SHALL write the Emby library settings only to `[emby]` and `[emby.<type>]`, and SHALL remove the old `[library]` keys and `[library.<type>]` tables that it read. It SHALL keep every key that it does not own.

#### Scenario: A migrated config is saved
- **WHEN** mbv saves a config that it read from `[library]` keys
- **THEN** the saved file holds the same settings under `[emby]` and no `[library]` keys

#### Scenario: Unrelated keys survive
- **WHEN** the config holds an unknown key under `[emby.music]`
- **THEN** a save keeps it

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

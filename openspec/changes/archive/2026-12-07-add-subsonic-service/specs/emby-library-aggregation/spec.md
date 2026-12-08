# Spec Delta

## MODIFIED Requirements

### Requirement: Aggregation settings per collection type
Each Emby collection type's `[emby.<type>]` config section SHALL accept `aggregate_libraries` (a boolean, default on) and `aggregate_name` (text, default the collection type name). An absent or unreadable value SHALL take its default. The settings SHALL be written back with the other library settings. The old `[library.<type>]` section SHALL be read as a fallback, as the `service-library-config` spec states.

#### Scenario: Defaults apply to an absent section
- **WHEN** the config holds no `[emby.music]` section and no `[library.music]` section
- **THEN** aggregation for Music is on and its name is `music`

#### Scenario: A set value overrides the default
- **WHEN** `[emby.movies]` sets `aggregate_libraries = false` and `aggregate_name = "Films"`
- **THEN** Movies libraries are not aggregated

#### Scenario: The old section still applies
- **WHEN** the config holds `[library.movies]` with `aggregate_libraries = false` and no `[emby.movies]` section
- **THEN** Movies libraries are not aggregated

### Requirement: The library replaces the group level
For an aggregate Music destination each member library SHALL be one group whose children are albums. A `"group"` entry in `[emby.music] levels` SHALL be ignored for member libraries, and the shape SHALL be treated as album-only. The artist tree, hero and artwork behaviour SHALL be the same as for a group today.

#### Scenario: Group level ignored when aggregating
- **WHEN** `levels = ["group", "album"]` and two Music libraries aggregate
- **THEN** each library's children are shown as albums, with no folder group inside it

#### Scenario: Group level kept when aggregation is off
- **WHEN** `levels = ["group", "album"]` and aggregation for Music is off
- **THEN** each library keeps its folder groups as before this change

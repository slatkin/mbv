# emby-library-aggregation Specification

## Purpose
Lets the GUI Client present several Emby libraries of one collection type as one destination, so the libraries take the role that groups have in a single library. It covers the settings, which libraries are members, and how the member libraries select and combine content.

## Related

- [Aggregate destination](../../../CONTEXT.md#aggregate-destination)
- [Member library](../../../CONTEXT.md#member-library)
- [Collection dropdown](../../../CONTEXT.md#collection-dropdown)
- [Collection row](../../../CONTEXT.md#collection-row)
- [Letter rail](../../../CONTEXT.md#letter-rail)
- [List sort](../../../CONTEXT.md#list-sort)
- [TV content mode](../../../CONTEXT.md#tv-content-mode)
- [Tab selection](../../../CONTEXT.md#tab-selection)
- [Library route](../../../CONTEXT.md#library-route)
- [Library position](../../../CONTEXT.md#library-position)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [tv-library-content-modes](../tv-library-content-modes/spec.md)
- [service-library-config](../service-library-config/spec.md)

## Requirements

### Requirement: The TUI Client is unchanged
The TUI Client SHALL keep one tab per Emby library and SHALL ignore the aggregation settings. Aggregation SHALL apply to the GUI Client only.

#### Scenario: TUI ignores the settings
- **WHEN** two Music libraries are visible and aggregation for Music is on
- **THEN** the TUI shows one tab per library, as before this change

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

### Requirement: Membership
In the GUI Client, a type's libraries SHALL form one aggregate destination only when aggregation is on for that type and two or more libraries of that type are visible and eligible. A library named in `hidden_libraries` SHALL NOT be visible. A library with no collection type SHALL NOT aggregate.

#### Scenario: Two music libraries aggregate
- **WHEN** two visible Music libraries exist and aggregation for Music is on
- **THEN** one Music destination holds both

#### Scenario: A hidden library is not a member
- **WHEN** a Music library is named in `hidden_libraries`
- **THEN** it is not a member and no destination shows it

#### Scenario: Libraries without a type do not aggregate
- **WHEN** two mixed-content libraries have no collection type
- **THEN** each keeps its own tab

#### Scenario: Aggregation off keeps one tab per library
- **WHEN** aggregation for Music is off and two Music libraries are visible
- **THEN** each library has its own tab as before this change

### Requirement: Single and feed-view libraries are unaffected
A library named in `feed_view_libraries` SHALL NOT be eligible and SHALL keep its own tab. With one visible eligible library of a type the setting SHALL have no effect: that library keeps its own tab and its own name. A membership change while mbv runs SHALL take effect without a manual refresh.

#### Scenario: One library is unaffected
- **WHEN** one visible Movies library exists and aggregation for Movies is on
- **THEN** that library keeps its own tab and name

#### Scenario: Membership changes at runtime
- **WHEN** the user hides one of two aggregated libraries while mbv runs
- **THEN** the destination reverts to that one library's own tab and shows no member selector

### Requirement: One tab per aggregate destination
An aggregate destination SHALL have one tab in the GUI, labelled with the type's `aggregate_name`. The tab SHALL sit at the position of its first member library in the Emby library order. The tab strip, the Mini title, and the names of the navigation rail SHALL show the aggregate name and no member library name. Tab positions SHALL stay count-aware, so Emby, Audiobookshelf and Feeds positions never collide.

#### Scenario: Strip shows the aggregate name only
- **WHEN** three Music libraries aggregate under the name `music`
- **THEN** the tab strip shows one tab labelled `music` and no member name

#### Scenario: Position follows the first member
- **WHEN** Movies, then two Music libraries, then TV shows are the Emby libraries
- **THEN** the order is Movies, the Music destination, TV shows

### Requirement: Member libraries are the selector
Member libraries SHALL take the role of an aggregate destination's groups. In Music each SHALL be a collection row of the tree, with no dropdown. Elsewhere the Collection dropdown SHALL list them, with All or a set of checked libraries, and the list SHALL be the union of their content. The letter rail, the list sort and the TV content modes SHALL stay as in a single library and apply to the union. An aggregate destination SHALL NOT offer a second grouping level from the config.

#### Scenario: Dropdown lists libraries
- **WHEN** the Music list of a Music destination of three libraries paints
- **THEN** it shows one collection row for each of those three libraries, and no Collection dropdown and no All row

#### Scenario: A checked set narrows the list
- **WHEN** the user checks two of three member libraries in a non-Music aggregate destination
- **THEN** the list shows the union of those two libraries' content

### Requirement: The library replaces the group level
For an aggregate Music destination each member library SHALL be one group whose children are albums. A `"group"` entry in `[emby.music] levels` SHALL be ignored for member libraries, and the shape SHALL be treated as album-only. The artist tree, hero and artwork behaviour SHALL be the same as for a group today.

#### Scenario: Group level ignored when aggregating
- **WHEN** `levels = ["group", "album"]` and two Music libraries aggregate
- **THEN** each library's children are shown as albums, with no folder group inside it

#### Scenario: Group level kept when aggregation is off
- **WHEN** `levels = ["group", "album"]` and aggregation for Music is off
- **THEN** each library keeps its folder groups as before this change

### Requirement: Other collection types combine member libraries
For an aggregate destination of a type other than Music, the list SHALL be the union of the checked member libraries' root content, ordered by the destination's current list sort. All SHALL be the default selection. Latest and Upcoming (TV) SHALL show the union of the checked members' shelves. More content SHALL load for every checked member that has more to give, so a member's unloaded rows never block another member's rows.

#### Scenario: Two movie libraries combine
- **WHEN** two Movies libraries aggregate and the selection is All
- **THEN** the list shows the movies of both libraries in one sorted list

#### Scenario: One member exhausted
- **WHEN** one member library has no more rows and another has more
- **THEN** reaching the end of the loaded list loads more rows from the second library only

### Requirement: Saved state for aggregate destinations
The GUI's launch location and collection selection for an aggregate destination SHALL be keyed by the lead member's library ID. A saved identity that names a non-lead member SHALL be discarded and the GUI SHALL open the destination with defaults. A selection that names a library that is no longer a member SHALL fall back to All.

#### Scenario: Old per-library position is dropped
- **WHEN** a position was saved for a library that now belongs to an aggregate destination
- **THEN** the destination opens at its defaults and no error shows

#### Scenario: Removed member falls back
- **WHEN** the saved selection names a library that is hidden now
- **THEN** the selection is All

### Requirement: Playback routes follow the item's own library
Playing or enqueuing an item from an aggregate destination SHALL resolve its `[library_routes]` route from the item's own library, not from the destination's first member. An item whose library has no route SHALL play locally even when another member has one.

#### Scenario: Member route applies to its own items
- **WHEN** only the second of two aggregated Music libraries has a route and the user plays an album from it
- **THEN** the album plays on that route

#### Scenario: A member's route does not leak
- **WHEN** only the first of two aggregated Music libraries has a route and the user plays an album from the second
- **THEN** the album plays locally

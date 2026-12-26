# gui-library-icons Specification

## Purpose

Gives each library type and each app section one defined icon, shown the same way wherever the GUI names a section, and lets the user choose another icon for one library.

## Related

- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [ADR 0037: The GUI Settings Screen Owns Its Interaction State](../../../docs/adr/0037-gui-settings-screen-owns-its-interaction-state.md)
- [Navigation rail](../../../CONTEXT.md#navigation-rail)
- [Service mark](../../../CONTEXT.md#service-mark)
- [Aggregate destination](../../../CONTEXT.md#aggregate-destination)
- [Audiobookshelf library](../../../CONTEXT.md#audiobookshelf-library)
- [Podcast](../../../CONTEXT.md#podcast)
- [gui-client](../gui-client/spec.md)
- [gui-navigation-rail](../gui-navigation-rail/spec.md)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [opds-book-browsing](../opds-book-browsing/spec.md)

## Requirements

### Requirement: Each library type has one icon

The GUI SHALL choose a library's default icon from its type, never its name. Emby collection types (movies, tvshows, music, musicvideos, homevideos, audiobooks, books, games, boxsets, playlists, livetv) SHALL each have their own icon, with folder as fallback. Audiobookshelf books SHALL use audiobooks, podcasts SHALL use podcast, Subsonic folders SHALL use music, OPDS Books SHALL use books, aggregates SHALL match their members, and Queue, Playlists, and Feeds SHALL keep fixed icons. No icon SHALL use colour to identify a library.

#### Scenario: A library named for something else

- **GIVEN** an Emby library named "Podcasts" with the collection type homevideos
- **WHEN** the GUI shows the library
- **THEN** it has the home videos icon

#### Scenario: An unknown type

- **GIVEN** an Emby library with no collection type
- **WHEN** the GUI shows the library
- **THEN** it has the folder icon

#### Scenario: OPDS Books destination icon

- **GIVEN** the OPDS Service is Ready
- **WHEN** the GUI presents the OPDS Books destination in the tab bar or navigation rail
- **THEN** it shows the books icon

### Requirement: The rail and the tab bar show the same icon

The navigation rail and the full tab bar SHALL show the same icon for a section. In the full tab bar each tab SHALL show its icon, and its name when the row has room for it. An icon-only tab SHALL give its name in a tooltip. Pins and rail overflow SHALL NOT apply to the tab bar.

#### Scenario: Full tab bar

- **GIVEN** the window is Wide and presents Movies and Music
- **WHEN** the window paints
- **THEN** each tab shows its icon, and its name when the row has room for it

### Requirement: The user can override a library's icon

The user SHALL be able to choose another icon for one library, from the type icons, a fixed set of general icons, and a fixed set of marks of video and audio services and apps, or return it to the automatic icon. A service mark SHALL show in the same colour as the other icons, never in its brand colour. The choice SHALL apply at once in the rail and the tab bar, SHALL be saved by stable Service library identity, and SHALL survive a restart and Reset UI State. A saved choice that the GUI does not know SHALL act as automatic and SHALL stay saved.

#### Scenario: Two libraries of one type

- **GIVEN** two Movies libraries that do not aggregate
- **WHEN** the user gives one of them the trophy icon
- **THEN** that library shows the trophy icon in the rail and the tab bar, and the other shows the movies icon

#### Scenario: Back to automatic

- **GIVEN** a library has an overridden icon
- **WHEN** the user chooses Automatic
- **THEN** the library shows the icon of its type

#### Scenario: A service mark

- **GIVEN** a home videos library that holds YouTube videos
- **WHEN** the user gives it the YouTube mark
- **THEN** the rail and the tab bar show the YouTube mark in the colour of the other icons

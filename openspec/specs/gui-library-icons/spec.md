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

## Requirements

### Requirement: Each library type has one icon

The GUI SHALL choose a library's default icon from its type and SHALL NOT use its name. For an Emby library the type SHALL be its collection type: movies, tvshows, music, musicvideos, homevideos, audiobooks, books, games, boxsets, playlists, and livetv SHALL each have their own icon, and a missing or other value SHALL have the folder icon. An Audiobookshelf book library SHALL have the audiobooks icon, an Audiobookshelf podcast library SHALL have a podcast icon, and a Subsonic music folder SHALL have the music icon. An aggregate destination SHALL have the icon of its members' type. Queue, Playlists, and Feeds SHALL each have a fixed icon. No icon SHALL use a colour to identify a library.

#### Scenario: A library named for something else

- **GIVEN** an Emby library named "Podcasts" with the collection type homevideos
- **WHEN** the GUI shows the library
- **THEN** it has the home videos icon

#### Scenario: An unknown type

- **GIVEN** an Emby library with no collection type
- **WHEN** the GUI shows the library
- **THEN** it has the folder icon

### Requirement: The rail and the tab bar show the same icon

The navigation rail and the full tab bar SHALL show the same icon for a section. In the full tab bar each tab SHALL show its icon before its name, and the name SHALL stay visible. The tab bar's order and behaviour SHALL NOT change, and pins and rail overflow SHALL NOT apply to it.

#### Scenario: Full tab bar

- **GIVEN** the window is Wide and presents Movies and Music
- **WHEN** the window paints
- **THEN** each tab shows its icon and then its name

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

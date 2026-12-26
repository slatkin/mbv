# Spec Delta: gui-library-icons

## MODIFIED Requirements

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

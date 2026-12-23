# Spec Delta

## MODIFIED Requirements

### Requirement: Find in Library routes every library-backed item through its destination

When the user triggers "Find in Library" from the Queue row menu, activates a
Global Search result, or follows the Home Hero title link, the Client SHALL
resolve the item into a Service-level domain target and delegate settlement to
the item's owning destination. Every library-backed Queue item kind (Emby
movies, shows, homevideos, and music; Subsonic music; Audiobookshelf books and
podcasts; and configured Feeds entries) SHALL offer "Find in Library"; Twitch
items have no library and SHALL omit it. If the target library is a member of
an aggregate destination whose filter excludes that member, settlement SHALL
include that member. Any covering full-slot screen (Settings, Playlists,
Snapcast) SHALL close, a Mini Queue view SHALL surface the Library panel, and a
Pinned Queue view SHALL surface the Mini browse at its own width without opening
the Full view. The Mini browse paints no Hero, so the parts below that name the
Hero SHALL apply there only to the list. Each destination SHALL expand every enclosing collection or
branch in its tree, clear any active list filter hiding the row, scroll the
target row into view below any pinned band, and focus the precise media item:
a Movie or generic Emby item focuses its movie row (expanding its letter band
when grouped); a Homevideo focuses its video row inside its owning folder band;
a TV Episode focuses its episode row inside its expanded letter band, show, and
season (with the Hero showing the show, the owning season expanded, and the
episode highlighted); a TV Season or Series focuses and expands that season or
series; a Music Track (Emby or Subsonic) focuses its track row inside its
expanded collection, artist, and album (with the Hero showing the album and
highlighting the track); a Music Album (Emby or Subsonic) focuses and expands
its album (or flattened single-album artist) row; a Music Artist (Emby or
Subsonic) focuses and expands its artist row with the Artist page in the Hero;
an Audiobookshelf book focuses its book row in its owning Audiobooks library;
a Podcast show with downloaded episodes focuses and expands its show band in
its owning Podcasts library (a 0-episode show has no painted band, is excluded
from Global Search, and reports library-error feedback if targeted); a Podcast
episode focuses its episode row inside its expanded show band; a Feed
subscription opens Feeds filtered to that subscription and focuses its first
entry in the active sort order (or lands cleanly with any list filter cleared
when the subscription has no entries); and a Feed entry focuses its entry row.
Cold destinations whose root catalog has not yet landed SHALL wait for that
root load to finish before reporting a miss. Repeated "Find in Library" actions
on already-visited destinations SHALL re-expand and re-reveal every time without
overriding manual user toggles or scrolling afterward. Unresolvable items or
missing libraries SHALL surface the existing library-error feedback and leave
the current view unchanged.

#### Scenario: Episode in the queue finds its episode in Shows

- **WHEN** the user chooses "Find in Library" on a queued Episode
- **THEN** the Shows destination becomes active with the show's letter band,
  show row, and owning season expanded
- **AND** the episode row is focused and scrolled into view in the tree
- **AND** the Hero shows the series with the owning season expanded and the
  episode highlighted

#### Scenario: Track in the queue finds its track in Music

- **WHEN** the user chooses "Find in Library" on a queued Emby or Subsonic Music track
- **THEN** the Music destination becomes active with the track's collection,
  artist, and album expanded
- **AND** the track row is focused and scrolled into view in the tree
- **AND** the Hero shows the album with the track selected in the tracklist

#### Scenario: Artist from Global Search opens its Artist page

- **WHEN** the user activates an Emby or Subsonic Music artist result in Global Search
- **THEN** the Music destination becomes active with the artist's collection
  expanded and the artist row focused and expanded
- **AND** the Hero shows the Artist page

#### Scenario: Subsonic album from Global Search lands on a cold Music destination

- **GIVEN** the user has not yet opened the Subsonic Music destination in this session
- **WHEN** the user activates a Subsonic album result in Global Search
- **THEN** settlement waits for the Subsonic Music root listing to land
- **AND** its Subsonic Music destination opens with the album's collection and
  artist expanded and the album row focused and expanded

#### Scenario: Movie in the queue finds its movie in Grouped or Flat mode

- **WHEN** the user chooses "Find in Library" on a queued Movie
- **THEN** the Movies destination becomes active with the movie row focused and
  scrolled into view (expanding its letter band in Grouped mode)

#### Scenario: Audiobooks, Podcasts, Homevideos, and Feeds items find their rows

- **WHEN** the user chooses "Find in Library" on a queued Audiobook, Podcast
  episode, Homevideo, or Feed entry
- **THEN** its owning destination becomes active with any enclosing show or
  folder band expanded and the exact item row focused and scrolled into view

#### Scenario: Podcast show from Global Search expands its show band

- **GIVEN** a podcast show with at least one downloaded episode
- **WHEN** the user activates that Audiobookshelf podcast show result in Global Search
- **THEN** its owning Podcasts destination becomes active with the show band
  focused, expanded, and scrolled into view

#### Scenario: Feed subscription from Global Search filters Feeds to that subscription

- **WHEN** the user activates a Feed subscription result in Global Search
- **THEN** the Feeds destination becomes active with only that subscription
  selected in the subscription filter
- **AND** its first entry in the active sort order is focused (or the list lands
  cleanly with any active filter cleared when it has no entries)

#### Scenario: Repeated Find in Library re-expands a previously visited tree

- **WHEN** the user already visited a tree destination, opened another section,
  or typed a hiding filter, and then chooses "Find in Library"
- **THEN** the filter clears, the target's owning ancestors open, and the target
  row scrolls into view again

#### Scenario: A pinned Queue view finds the item in the Mini browse

- **GIVEN** the window is pinned and shows the Queue view with the Queue showing
- **WHEN** the user chooses "Find in Library" on a queued Episode
- **THEN** the Shows list shows in the Mini browse with the episode row focused
  and scrolled into view
- **AND** the window keeps its width, opens no Full view, and paints no Hero

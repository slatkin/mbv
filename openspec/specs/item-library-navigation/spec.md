# item-library-navigation Specification

## Purpose
Lets the user locate a media item directly in its library context from another
surface — the Queue row menu's "Find in Library", Global Search activation, and
the Home Hero title link — expanding its owning collections and focusing the
precise media item across every Service and destination shape.

## Related

- [Library position](../../../CONTEXT.md#library-position)
- [Aggregate destination](../../../CONTEXT.md#aggregate-destination)
- [Member library](../../../CONTEXT.md#member-library)
- [Search sidebar](../../../CONTEXT.md#search-sidebar)
- [Tree list](../../../CONTEXT.md#tree-list)
- [Viewport anchor](../../../CONTEXT.md#viewport-anchor)
- [Workspace](../../../CONTEXT.md#workspace)
- [Wide hero](../../../CONTEXT.md#wide-hero)
- [Library Hero overlay](../../../CONTEXT.md#library-hero-overlay)
- [Mini browse](../../../CONTEXT.md#mini-browse)
- [Podcast](../../../CONTEXT.md#podcast)
- [Audiobookshelf library](../../../CONTEXT.md#audiobookshelf-library)
- [FeedSubscription](../../../CONTEXT.md#feedsubscription)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [emby-library-aggregation](../emby-library-aggregation/spec.md)
- [feed-subscriptions](../feed-subscriptions/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [gui-client](../gui-client/spec.md)
- [filesystem-music-library](../filesystem-music-library/spec.md)
- [23 Viewport re-anchor](../../../docs/invariants/23-viewport-re-anchor.md)
- [45 Find in Library resolves through painted frames](../../../docs/invariants/45-find-in-library-resolves-through-painted-frames.md)

## Requirements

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

#### Scenario: Movie in the queue finds its movie in the Movies tree

- **WHEN** the user chooses "Find in Library" on a queued Movie
- **THEN** the Movies destination becomes active with the movie row focused and
  scrolled into view with its letter band expanded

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

### Requirement: A navigated show opens its detail presentation

When item navigation lands on a Series (chosen directly, or resolved from an
Episode or Season), the show's detail SHALL open through the same hand-off the
destination uses for an ordinary series activation: the Workspace in the Wide
hero arrangement, the Library Hero overlay otherwise. The landing SHALL NOT
depend on a follow-up manual activation to make the show's seasons and episodes
visible.

#### Scenario: Navigated show opens its workspace in Wide

- **WHEN** item navigation resolves a show and the library is in the Wide hero
  arrangement
- **THEN** the show is selected in the series list with its Workspace open

#### Scenario: Navigated show opens the overlay in Narrow

- **WHEN** item navigation resolves a show and the library is not in the Wide
  hero arrangement
- **THEN** the show is selected in the series list and the Library Hero overlay
  opens for it

### Requirement: Navigation replaces the saved Library position

When an item navigation completes for a library, the landed state SHALL become
that library's saved Library position, and the tab-switch activation SHALL NOT
restore a previously saved position over it. A pending restore for a
pre-navigation position SHALL NOT apply after the navigation completes.

#### Scenario: Tab switch keeps the navigated state

- **WHEN** item navigation replaces the browse state and switches the tab
  selection to the target library
- **THEN** the landed cursor and any opened detail survive the tab-switch
  activation pass

#### Scenario: Stale restore does not clobber

- **WHEN** a position restore for the pre-navigation state completes after the
  navigation landed
- **THEN** the landed state remains and the stale restore is discarded

### Requirement: Retained destinations re-anchor to the navigation

When item navigation targets a destination whose Interactive Component is
already mounted, the component SHALL re-anchor its selection to the landed
item before the next presentation push, so the workspace or list reflects the
navigation rather than the pre-navigation selection.

#### Scenario: Previously visited TV library follows the navigation

- **WHEN** item navigation lands on a TV library the user visited earlier in
  the session
- **THEN** the retained TV destination's series selection points at the
  navigated show before the next content push

### Requirement: Navigated workspaces select the chosen episode or track

When item navigation resolves an Episode to its show, the opened TV Workspace
SHALL select that episode (season + episode resolved, fetching season episodes
when uncached) with episode focus. When item navigation resolves a Music track
to its album, the album's workspace track list SHALL select that track. A
Season reveal keeps the show-level landing with default selection. When the
chosen episode or track is absent from the fetched detail, the show/album
landing SHALL stand with default selection and no error. Movie/generic
behavior is unchanged (the cursor already rests on the item).

#### Scenario: Navigated workspace selects the episode

- **WHEN** the user chooses "Find in Library" on a queued Episode and the
  library is in the Wide hero arrangement
- **THEN** the show is selected with its Workspace open
- **AND** the episode is selected in the workspace

#### Scenario: Navigated track list selects the track

- **WHEN** the user chooses "Find in Library" on a queued Music track
- **THEN** the track's album is selected with its track list as the workspace
  content
- **AND** the track is selected in the track list

### Requirement: Grouped Music navigation lands and never silently no-ops

A queue or Search navigation to a Music item in a Grouped Music library SHALL land the tree on the resolved album with that album's Workspace content available, and SHALL select the navigated track in that Workspace once its tracks are available. The landing SHALL apply its own grouped-catalog state and re-anchor a previously retained Music destination rather than depending on an unrelated later event. A navigation SHALL prepare its resolved grouped-catalog landing before committing any tab, nav-stack, saved-position, or retained-component change. A navigation that cannot resolve, activate, or apply that prepared landing SHALL surface the existing library-error feedback and leave the current view unchanged; it SHALL NOT silently do nothing. For a music library whose configured `music.levels` shape is absent, does not terminate at an album level, or does not yield an eligible Grouped Music owner, music item navigation SHALL surface the existing library-error feedback and change no destination state; it SHALL NOT silently no-op.

#### Scenario: Navigated music track lands in the grouped tree

- **WHEN** the user chooses "Find in Library" on a queued Music track in a library whose Grouped Music tree is active
- **THEN** the Music tab is active with the resolved album selected in the tree
- **AND** the album-track Workspace is available with the navigated track selected once its tracks arrive

#### Scenario: Retained grouped Music destination follows the navigation

- **WHEN** the Grouped Music tree for the target library was already mounted and showing another album
- **THEN** the tree re-anchors to the resolved album and no stale selection remains

#### Scenario: Unresolvable music navigation reports a failure

- **WHEN** a music navigation cannot resolve its album or cannot apply a landing
- **THEN** the existing library-error feedback is shown
- **AND** the active tab, nav stack, saved Library position, and retained destination selection remain unchanged

#### Scenario: Apply-stage failure is atomic

- **WHEN** album resolution succeeds but grouped-state construction or application fails
- **THEN** no partial landing becomes visible or saved
- **AND** the existing library-error feedback is shown

### Requirement: A Subsonic queue item navigates to its album
"Find in Library" on a queued Subsonic track SHALL open the Music destination of the folder that the item names, with the item's album selected in the tree and the track selected in the album's tracklist once its tracks are available. The destination SHALL be the aggregate destination when the folder is a member of one. A folder that the server no longer lists SHALL surface the existing library-error feedback and leave the current view unchanged.

#### Scenario: Find in Library on a Subsonic track
- **WHEN** the user chooses "Find in Library" on a queued Subsonic track
- **THEN** the folder's Music destination is active with the track's album selected and the track selected in the tracklist

#### Scenario: The folder is gone
- **WHEN** the item's folder id is not listed by the server
- **THEN** the library-error feedback is shown and the active destination and selection are unchanged

#### Scenario: A member of an aggregate
- **WHEN** the item's folder is a member of an aggregate Subsonic destination
- **THEN** that aggregate destination opens with the item's folder as the only checked member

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

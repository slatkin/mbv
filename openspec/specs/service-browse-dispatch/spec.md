# service-browse-dispatch Specification

## Purpose

Defines how the left panel identifies and dispatches Home, Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, and Feeds behavior without allowing one Service's browse actions to operate on another Service's state.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [Service browse dispatch / Browse target](../../../CONTEXT.md#service-browse-dispatch--browse-target)
- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [OPDS Service](../../../CONTEXT.md#opds-service)
- [Home view](../../../CONTEXT.md#home-view)
- [Tab selection](../../../CONTEXT.md#tab-selection)
- [Podcast](../../../CONTEXT.md#podcast)
- [Audiobookshelf library](../../../CONTEXT.md#audiobookshelf-library)
- [Feeds Service / Feeds tab](../../../CONTEXT.md#feeds-service--feeds-tab)
- [Inline Search](../../../CONTEXT.md#inline-search)
- [Library Hero overlay](../../../CONTEXT.md#library-hero-overlay)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Panel](../../../CONTEXT.md#panel)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [Filesystem library](../../../CONTEXT.md#filesystem-library)
- [Music row](../../../CONTEXT.md#music-row)
- [context-menu](../context-menu/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [opds-service](../opds-service/spec.md)
- [opds-book-browsing](../opds-book-browsing/spec.md)
- [inline-library-search](../inline-library-search/spec.md)
- [gui-client](../gui-client/spec.md)
- [filesystem-music-library](../filesystem-music-library/spec.md)

## Requirements

### Requirement: Left-panel destinations dispatch exhaustively by browse target

Every selected left-panel destination SHALL resolve to exactly one of Home, an Emby library, an Audiobookshelf library, a Subsonic library, a Filesystem library, OPDS Books, or Feeds before destination-specific behavior executes. A destination-specific action SHALL NOT be selected by excluding the other destination kinds.

#### Scenario: Keyboard input reaches its selected destination

- **WHEN** the library panel has focus and the user invokes a destination-specific keyboard action
- **THEN** mbv SHALL dispatch the action only to the selected Home, Emby, Audiobookshelf, Subsonic, Filesystem, OPDS Books, or Feeds handler
- **THEN** no other destination's cursor, selection, or browse state SHALL change

#### Scenario: Mouse input reaches its selected destination

- **WHEN** the user scrolls, clicks, double-clicks, or right-clicks a destination-specific left-panel surface
- **THEN** mbv SHALL interpret the gesture using only that destination's hit targets and actions
- **THEN** no numeric row or library index SHALL be interpreted as belonging to a different destination kind

#### Scenario: Destination has no applicable action

- **WHEN** the user invokes an action that the selected destination does not support
- **THEN** mbv SHALL leave destination, queue, playback, and Service state unchanged
- **THEN** the action SHALL NOT fall through to an Emby operation

### Requirement: Destination-specific handlers operate on explicit destination identity

An Emby browse operation SHALL receive an explicitly selected Emby library identity, and an Audiobookshelf browse operation SHALL receive an explicitly selected Audiobookshelf library identity. A missing or mismatched identity SHALL NOT default to another library. Before browse input, refresh, rendering, help, context-menu, or tab-navigation behavior dispatches, a selected Emby or Audiobookshelf library index that no longer exists SHALL normalize to Home. The operation that encountered the stale identity SHALL perform no destination-specific action.

#### Scenario: Emby action executes

- **WHEN** an Emby library action is dispatched
- **THEN** mbv SHALL apply it to the explicitly selected Emby library
- **THEN** the action SHALL NOT derive an Emby library from an Audiobookshelf or Feeds position

#### Scenario: Destination identity is absent or stale

- **WHEN** a selected destination no longer resolves to current browse state
- **THEN** mbv SHALL select Home and perform no destination-specific part of the triggering operation
- **THEN** mbv SHALL NOT substitute Emby library zero or any other destination

### Requirement: Mixed tab positions preserve destination identity

Tab navigation SHALL map each visible Home, Emby library, Audiobookshelf library, Subsonic library, Filesystem library, OPDS Books, and Feeds destination to a unique position in the displayed order.

#### Scenario: User navigates a mixed tab strip

- **WHEN** Home, one or more Emby libraries, one or more Audiobookshelf libraries, Subsonic libraries, Filesystem libraries, OPDS Books, and Feeds are visible
- **THEN** keyboard and mouse navigation SHALL select the same destination at each displayed position
- **THEN** no two destinations SHALL share a position

### Requirement: Refresh targets the selected browse destination

The global data-refresh action (F5 by default) SHALL invoke the refresh behavior belonging to the selected browse destination, regardless of the pointer target or whether the Library panel is visible. Home SHALL reload Home content. An Emby library SHALL reload that library's current browse scope and its existing destination-specific refresh sources. An Audiobookshelf library SHALL re-request its catalog and the detail/shelf data required by its current view. Feeds SHALL refetch subscribed feeds. F5 SHALL NOT dispatch a Queue refresh or initiate queue or playback mutations. Existing blocking-overlay input precedence SHALL remain in force.

Refresh SHALL preserve valid destination context: selected tab and main Selector pill, filters and sort, browse depth, tree expansion, selected item and Workspace item, local focus, scroll/viewport, multi-selection, open Inline Search and Library Hero overlay, the panel arrangement and resized widths. Unrelated destinations SHALL retain their UI state. Loading SHALL NOT publish an artificial empty catalog that resets otherwise valid context. Successful results SHALL update content in place by stable identity; when a refreshed identity really disappears, the existing destination-specific fallback/clamping rules SHALL apply. A failed fetch SHALL retain previously loaded content for the failed scope and report the failure. Refresh SHALL NOT clear saved presentation state, write launch state or reset Latest acknowledgements.

#### Scenario: User refreshes a browse destination
- **WHEN** Home, an Emby library, an Audiobookshelf library, or Feeds is selected and the user invokes F5 with Library focus
- **THEN** mbv SHALL refresh only that selected destination through its existing Service-specific data sources
- **AND** its still-valid browsing context SHALL remain intact

#### Scenario: User refreshes the queue panel
- **WHEN** the pointer target is the Queue and the user invokes F5
- **THEN** mbv SHALL refresh the selected browse destination rather than the visible queue
- **AND** Queue focus, content, source, selection and playback SHALL remain unchanged by the action

#### Scenario: Library is not painted
- **WHEN** the Library panel is hidden by the current panel arrangement and the user invokes F5
- **THEN** the retained selected browse destination SHALL still be refreshed
- **AND** the action SHALL NOT reveal the Library or change the panel arrangement

#### Scenario: Paged Audiobookshelf refresh retains a valid selection
- **WHEN** a selected Audiobookshelf book or podcast episode remains in the refreshed scope but arrives after the first catalog page or episode result
- **THEN** mbv SHALL retain the current selection and pill while the relevant refresh is loading
- **AND** it SHALL NOT treat a partial result as proof that the selected identity is gone

#### Scenario: Content disappears or the refresh fails
- **WHEN** a successful refresh establishes that the selected item no longer belongs to the current view
- **THEN** mbv SHALL apply that destination's existing valid-item or empty-state fallback without globally resetting the UI
- **WHEN** the fetch fails instead
- **THEN** mbv SHALL report the failure and keep the previously loaded content and context for that failed scope

#### Scenario: A blocking overlay is active
- **WHEN** a blocking overlay owns input and the user presses F5
- **THEN** the existing blocking-overlay policy SHALL suppress the refresh
- **AND** global F5 SHALL NOT bypass that overlay's input boundary

### Requirement: Context actions reflect the selected destination

A Service-specific context menu SHALL open only after dispatch resolves a supported action target. Existing Home and Emby browse menus SHALL remain available for supported Emby-item targets. Audiobookshelf and Feeds browse targets, non-Emby queue items, and missing or stale targets SHALL NOT open an Emby context menu.

#### Scenario: User requests a context menu

- **WHEN** the selected browse destination is Audiobookshelf or Feeds, or the resolved target is non-Emby, absent, or stale
- **THEN** mbv SHALL NOT open an Emby context menu for that destination or target
- **THEN** selection and browse state SHALL remain usable

### Requirement: Browse models remain Service-specific until explicit playback submission

Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, and Feed catalog identities and browse state SHALL remain concrete and separate. Shared playback state SHALL be entered only by an explicit supported play or enqueue action that constructs the corresponding Service-native queue item. The Music rows that the shared Music flow reads are projections that name their Service, and are not a shared catalog.

#### Scenario: User navigates Service-specific content

- **WHEN** the user navigates, filters, refreshes, or selects in an Emby, Audiobookshelf, Subsonic, Filesystem, OPDS Books, or Feeds destination
- **THEN** mbv SHALL retain that Service's native browse identity and state
- **THEN** it SHALL NOT convert the selection into another Service's browse model or a queue item

#### Scenario: Audiobookshelf episode activation precedes playback support

- **WHEN** the user activates or requests enqueue for an Audiobookshelf episode before its playback capability is applied
- **THEN** mbv SHALL consume the request while retaining the selected episode and leaving destination, queue, playback, and Service state unchanged
- **THEN** mbv SHALL NOT quit or enter Emby or Feed handling

### Requirement: Audiobookshelf destinations fork once by media type

An Audiobookshelf destination SHALL resolve its `media_type` (podcast or book) exactly once, at the point its Audiobookshelf library tab is resolved. Downstream browse state, renderers, input handlers, help, and context-menu behavior for that destination SHALL branch on the resolved kind and SHALL NOT re-read `media_type` on a subsequent action.

#### Scenario: User selects a book library tab

- **WHEN** the user selects an Audiobookshelf tab whose library `media_type` is `book`
- **THEN** mbv SHALL dispatch book browse behavior for every subsequent action on that tab without re-checking `media_type`

#### Scenario: User selects an Audiobookshelf podcast library tab

- **WHEN** the user selects an Audiobookshelf tab whose library `media_type` is `podcast`
- **THEN** mbv SHALL dispatch Audiobookshelf podcast browse behavior for every subsequent action on that tab without re-checking `media_type`

#### Scenario: Book and Audiobookshelf podcast tabs are both present

- **WHEN** Home, one or more Emby libraries, one or more Audiobookshelf book libraries, one or more Audiobookshelf podcast libraries, and Feeds are visible
- **THEN** each Audiobookshelf tab SHALL retain the browse kind resolved for it regardless of tab order or navigation between tabs

### Requirement: Library-panel item shortcuts reach every Emby library kind

The library-panel item shortcuts — play (`Ctrl+P`), enqueue (`Ctrl+A`),
toggle watched (`Ctrl+W`), shuffle (`Ctrl+S`), rescan (`Ctrl+R`), and refresh
(bare `r`) — SHALL be handled for every Emby library kind the left panel can
select: generic/Movies/HomeVideos, Music, and TV. Each shortcut SHALL be
resolved by the interactive component that owns the focused destination's
surface, which SHALL resolve the target item from its own cursor and content
and emit a typed request; the shell SHALL apply that request to the
explicitly selected Emby library. A shortcut SHALL NOT be handled for only a
subset of library kinds, and SHALL NOT depend on a legacy fallback keyboard
endpoint.

#### Scenario: Shortcut works on a Music library

- **WHEN** an Emby Music library has left-panel focus, an album is
  highlighted, and no inline track is focused
- **AND** the user presses `Ctrl+S` (shuffle), `Ctrl+R` (rescan), `Ctrl+W`
  (toggle watched), `Ctrl+A` (enqueue), or `Ctrl+P` (play)
- **THEN** the Music workspace component emits the corresponding typed
  request carrying the highlighted album
- **AND** the shell runs the same effect it runs for that shortcut on the
  generic Emby browser, against the selected Music library

#### Scenario: Shortcut works on a TV library

- **WHEN** an Emby TV library has left-panel focus and a series or episode is
  highlighted
- **AND** the user presses `Ctrl+S`, `Ctrl+R`, `Ctrl+W`, `Ctrl+A`, or
  `Ctrl+P`
- **THEN** the TV workspace component emits the corresponding typed request
  carrying the highlighted item
- **AND** the shell runs the same effect it runs for that shortcut on the
  generic Emby browser, against the selected TV library

#### Scenario: Inline track focus keeps its own meaning

- **WHEN** an inline album track is focused in the Music workspace
- **AND** the user presses `Ctrl+P` or `Ctrl+A`
- **THEN** the shortcut acts on the focused track, not the album
- **AND** the album-level library shortcut does not also fire

#### Scenario: Empty list leaves the shortcut unclaimed

- **WHEN** the focused Music or TV library has no highlightable item
- **AND** the user presses one of the library-panel item shortcuts
- **THEN** the component emits no request and destination, queue, playback,
  and Service state are unchanged

### Requirement: Library-panel context and search shortcuts reach every Emby library kind

The library-panel context-menu shortcut (`.`) and search-library shortcut
(`/`) SHALL be handled for every Emby library kind the left panel can select:
generic/Movies/HomeVideos, Music, and TV. Each SHALL be resolved by the
interactive component that owns the focused destination's surface. For `.`,
the component SHALL resolve the target item from its own cursor and content
and emit a typed request; the shell SHALL open the Service context menu for
that item against the explicitly selected Emby library, running the same
effect it runs for `.` on the generic Emby browser. For `/`, the component
SHALL emit the shared open-inline-search request the generic browser emits.
Neither shortcut SHALL be handled for only a subset of library kinds, and
neither SHALL depend on a legacy fallback keyboard endpoint.

#### Scenario: Context menu opens on a Music library album

- **WHEN** an Emby Music library has left-panel focus, an album is
  highlighted, and no inline track is focused
- **AND** the user presses `.`
- **THEN** the Music workspace component emits a typed context-menu request
  carrying the highlighted album
- **AND** the shell opens the Emby context menu for that album, the same menu
  it opens for `.` on the generic Emby browser

#### Scenario: Context menu opens on a TV library

- **WHEN** an Emby TV library has left-panel focus and a series or episode is
  highlighted
- **AND** the user presses `.`
- **THEN** the TV workspace component emits a typed context-menu request
  carrying the series-list selection, which stays authoritative even while
  the Episodes pane is focused
- **AND** the shell opens the Emby context menu for that item

#### Scenario: Inline track focus keeps the track context menu

- **WHEN** an inline album track is focused in the Music workspace
- **AND** the user presses `.`
- **THEN** the context menu targets the focused track, not the album
- **AND** the album-level context-menu request does not also fire

#### Scenario: Search opens the library search on Music and TV

- **WHEN** an Emby Music or TV library has left-panel focus
- **AND** the user presses `/`
- **THEN** the component emits the same open-inline-search request the
  generic Emby browser emits
- **AND** the shell opens inline search scoped to the selected Emby library

#### Scenario: Empty list leaves the shortcut unclaimed

- **WHEN** the focused Music or TV library has no highlightable item
- **AND** the user presses `.`
- **THEN** the component emits no request and no context menu opens

### Requirement: A Subsonic library is a browse destination
A Subsonic music folder SHALL be a left-panel destination of its own kind, resolved with the explicit Service and folder id before any destination-specific behavior runs. Its tab position SHALL follow every Audiobookshelf library and precede Feeds, and SHALL be unique. Refresh on it SHALL reload its shown groups, albums, and tracks. A stale folder id SHALL normalize to Home.

#### Scenario: Input reaches a Subsonic destination
- **WHEN** a Subsonic Music destination is selected and the user invokes a destination-specific action
- **THEN** mbv dispatches the action only to that Subsonic destination's handler and no Emby, Audiobookshelf, or Feeds state changes

#### Scenario: A mixed tab strip includes Subsonic
- **WHEN** Home, Emby libraries, Audiobookshelf libraries, Subsonic folders, and Feeds are visible
- **THEN** each destination has one unique position and the same destination is selected at that position by keyboard and by mouse

#### Scenario: The Subsonic folder no longer exists
- **WHEN** the selected Subsonic folder id is not listed after a reload
- **THEN** mbv selects Home and performs no destination-specific part of the triggering operation

### Requirement: The OPDS Books catalog is a browse destination
The OPDS Service SHALL expose one Books browse destination of its own kind, resolved explicitly before any destination-specific behavior runs. Its tab position SHALL follow every Subsonic destination and precede Feeds, and SHALL be unique. Refresh on it SHALL reload the whole OPDS catalog in place. It SHALL hold concrete OPDS catalog state separate from every playback Service, SHALL NOT construct queue items or submit playback commands, and SHALL NOT open an Emby context menu.

#### Scenario: OPDS Books destination is positioned between Subsonic and Feeds
- **GIVEN** Subsonic, OPDS, and Feeds are all enabled and ready
- **WHEN** mbv builds its presented Library destinations
- **THEN** the Books destination appears after every Subsonic library and before Feeds

#### Scenario: Stale Books destination normalizes cleanly when OPDS is removed or disabled
- **GIVEN** the last active destination saved at launch was OPDS Books
- **WHEN** OPDS is disabled or removed before the next launch
- **THEN** the active destination normalizes to Home without error

### Requirement: A Filesystem library is a browse destination
A Filesystem folder SHALL be a left-panel destination of its own kind, resolved with the explicit Service and folder path before any destination-specific behavior runs. Its tab position SHALL follow every Subsonic library and precede OPDS Books and Feeds, and SHALL be unique. Refresh on it SHALL reread its shown groups, albums, and tracks. A folder that is no longer added or can no longer be read SHALL normalize to Home.

#### Scenario: Input reaches a Filesystem destination
- **WHEN** a Filesystem Music destination is selected and the user invokes a destination-specific action
- **THEN** mbv dispatches the action only to that Filesystem destination's handler and no Emby, Audiobookshelf, Subsonic, OPDS, or Feeds state changes

#### Scenario: A mixed tab strip includes Filesystem
- **WHEN** Home, Emby libraries, Audiobookshelf libraries, Subsonic folders, Filesystem folders, OPDS Books, and Feeds are visible
- **THEN** each destination has one unique position and the same destination is selected at that position by keyboard and by mouse

#### Scenario: The selected folder is removed
- **WHEN** the user removes the selected Filesystem folder on the Filesystem page
- **THEN** mbv selects Home and performs no destination-specific part of the triggering operation

# gui-library-summary-panel Specification

## Purpose

Defines the fixed, always-open tabbed summary panel mounted at the top of eligible GUI Library destinations: its summary tabs, fixed height across Carousel and List modes, single-card stepping carousel, scrollable five-row list view, toolbar controls, item actions, and per-library persistence.

## Related

- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [ADR 0038: The GUI Window Receives Change-Driven Sections](../../../docs/adr/0038-gui-window-receives-change-driven-sections.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Library summary panel](../../../CONTEXT.md#library-summary-panel)
- [Date added](../../../CONTEXT.md#date-added)
- [Emby homevideos feed view](../../../CONTEXT.md#emby-homevideos-feed-view)
- [Podcast](../../../CONTEXT.md#podcast)
- [Favourite](../../../CONTEXT.md#favourite)
- [Hero pane](../../../CONTEXT.md#hero-pane)
- [Mini browse](../../../CONTEXT.md#mini-browse)
- [Mark](../../../CONTEXT.md#mark)
- [gui-client](../gui-client/spec.md)
- [gui-library-layouts](../gui-library-layouts/spec.md)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)
- [emby-favourites](../emby-favourites/spec.md)
- [audiobookshelf-podcast-library-ui](../audiobookshelf-podcast-library-ui/spec.md)
- [feed-home-video-group-view](../feed-home-video-group-view/spec.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)

## Requirements

### Requirement: Eligible Library destinations mount one fixed tabbed summary panel at the top

Every Emby Shows, Emby Movies (Grouped and Flat), Emby homevideos feed-view, plain Emby, and Audiobookshelf Podcasts destination SHALL mount one always-open tabbed summary panel between the list header and the main scrolling list or tree. The panel SHALL stay fixed above the main list and SHALL NOT scroll away with it. Home, Music, Audiobooks, Feeds, Search results, and Playlists SHALL paint no summary panel. The Mini browse of a pinned Queue view (`gui-pin-window`) SHALL paint no summary panel for any destination, and the list SHALL take the panel's height; the panel's tab, mode, and window state SHALL stay saved for the next paint.

#### Scenario: Eligible destinations show the summary panel above the main list

- **WHEN** the user opens an Emby Shows, Emby Movies, Emby homevideos feed-view, plain Emby, or Audiobookshelf Podcasts destination
- **THEN** the tabbed summary panel paints fixed at the top directly under the list header
- **AND** scrolling the main list or tree below leaves the summary panel in place

#### Scenario: Movies keeps the summary panel in both Grouped and Flat modes

- **GIVEN** an Emby Movies destination
- **WHEN** the user switches between Grouped mode and Flat mode
- **THEN** the tabbed summary panel remains mounted at the top in both modes

#### Scenario: Excluded destinations paint no summary panel

- **WHEN** the user opens Home, a Music destination, Audiobooks, or Feeds
- **THEN** no summary panel paints above the list

#### Scenario: The Mini browse paints no summary panel

- **GIVEN** the window is pinned and shows the Queue view
- **WHEN** the user opens Shows in the Mini browse
- **THEN** the Shows list paints directly under the list header with no summary panel

#### Scenario: The Full view keeps the summary panel

- **GIVEN** the Shows summary panel is on its Upcoming tab in the pinned Full view
- **WHEN** the user returns to the Queue view, browses Shows in the Mini browse, and later opens the Full view again
- **THEN** the Shows summary panel paints again on its Upcoming tab

### Requirement: Each eligible destination presents its summary categories as tabs

The summary panel SHALL show one tab per summary category offered by the destination with one active tab at a time, starting on Recent at launch. Recent and Upcoming tabs SHALL remain visible even when empty. A Favourites tab SHALL be omitted when empty, and removing the last favourite while Favourites is active SHALL return the active tab to Recent.

#### Scenario: Shows tabs include Recent, Upcoming, and non-empty Favourites

- **GIVEN** an Emby Shows library with recent episodes, upcoming premieres, and at least one favourite
- **WHEN** the Shows destination paints
- **THEN** the summary panel offers Recent, Upcoming, and Favourites tabs in that order, with Recent active

#### Scenario: Movies and plain Emby offer Recent and non-empty Favourites

- **GIVEN** an Emby Movies library or a plain Emby library with twenty-five dated items and at least one favourite
- **WHEN** the destination paints
- **THEN** the summary panel offers Recent (holding the twenty newest dated items, newest first, excluding undated items) and Favourites

#### Scenario: Homevideos and Podcasts label their recency tab Recent

- **WHEN** an Emby homevideos feed-view library or an Audiobookshelf Podcasts library paints
- **THEN** the first summary tab is Recent rather than Incoming
- **AND** Homevideos also offers Favourites when non-empty while Podcasts offers Recent alone

#### Scenario: Empty Favourites tab is omitted

- **GIVEN** an Emby Movies library with no favourited movies
- **WHEN** the Movies destination paints
- **THEN** the summary panel offers only the Recent tab and omits Favourites

#### Scenario: Removing the last favourite returns to Recent

- **GIVEN** a library's summary panel is on the Favourites tab with one favourite item
- **WHEN** the user unfavourites that item and the server accepts the write
- **THEN** the Favourites tab disappears and the active tab becomes Recent

### Requirement: The summary panel keeps a fixed height regardless of mode or width

The summary panel's content area SHALL maintain one fixed height regardless of whether it displays Carousel mode or List mode, regardless of panel width, and regardless of how many items the active tab holds. Resizing the window or toggling between Carousel and List modes SHALL NOT change the summary panel's height.

#### Scenario: Switching between Carousel and List keeps the panel height fixed

- **GIVEN** a library summary panel displaying in Carousel mode
- **WHEN** the user switches the summary panel to List mode
- **THEN** the summary panel keeps the exact same height and the main list below does not shift vertically

#### Scenario: Resizing the panel keeps the panel height fixed

- **GIVEN** a library summary panel in Carousel mode
- **WHEN** the Library column width grows or shrinks
- **THEN** the summary panel height does not change

### Requirement: Carousel mode shows at least three cards responsively and steps one item at a time

In Carousel mode, the summary panel SHALL show a horizontal strip of media-shaped cards displaying at least three cards at a time and adding more cards as panel width grows. The previous and next controls, the mouse wheel over the carousel, and the bare `Left` and `Right` arrows while the pointer rests anywhere over the strip SHALL step one item at a time and SHALL advance the selected item and Hero accordingly, while clicking any visible card SHALL select it directly. Each step SHALL move the strip's cards one card over, so a step is always visible, and SHALL keep the selected card in view. The strip's pointer marker SHALL cover its whole visible area, both stepping gutters included, and each gesture SHALL be one step.

#### Scenario: Carousel fits at least three cards and expands with width

- **GIVEN** a library summary panel in Carousel mode with ten items
- **WHEN** the panel paints at a narrow Library width
- **THEN** at least three cards are visible at a time
- **WHEN** the Library column widens
- **THEN** additional cards fit responsively within the same fixed height

#### Scenario: Next control steps one card and advances selection

- **GIVEN** a Movies summary panel in Carousel mode with the first recent movie selected
- **WHEN** the user presses the next carousel control
- **THEN** selection advances by one item to the second recent movie and the Hero updates to that movie
- **AND** the strip's cards move one card over, with the picked movie still in view

#### Scenario: Mouse wheel steps one card and changes selection

- **GIVEN** a Homevideos summary panel in Carousel mode with the pointer over the carousel
- **WHEN** the user scrolls the mouse wheel forward by one step
- **THEN** selection advances by one item and the Hero updates to the newly selected video

#### Scenario: A bare arrow anywhere over the strip steps one card

- **GIVEN** a Movies summary panel in Carousel mode with the pointer resting on the strip's leading gutter, and the pointer in no other place on the strip
- **WHEN** the user presses the Right arrow key
- **THEN** the carousel steps one card forward, its cards move one card over, and the Hero shows the newly selected movie
- **AND** the same arrow keeps the meaning the surface under the pointer has while the pointer rests off the strip

#### Scenario: Clicking a visible card selects it into the Hero

- **GIVEN** a summary panel in Carousel mode showing three cards
- **WHEN** the user presses the third visible card
- **THEN** that item becomes selected and the Hero displays it

#### Scenario: Stepping on Shows Upcoming moves the carousel without selecting a Hero

- **GIVEN** the Shows summary panel is on the Upcoming tab in Carousel mode while the Hero displays a series
- **WHEN** the user steps the carousel forward
- **THEN** the carousel shifts by one upcoming premiere and the Hero remains unchanged

### Requirement: List mode displays five scrollable rows inside the fixed height

In List mode, the summary panel SHALL display five item rows at a time inside the fixed content area and SHALL scroll vertically independently of the main list when more than five items are present. Rows SHALL preserve the destination's row actions, played and resume marks, context menu, and drag-to-queue.

#### Scenario: More than five items scroll vertically in List mode

- **GIVEN** a Movies summary panel in List mode with twelve recent movies
- **WHEN** the summary panel paints
- **THEN** five rows are visible at a time inside the fixed height and scrolling vertically reveals the remaining seven rows without scrolling the main list below

#### Scenario: List mode rows keep item actions and drag

- **GIVEN** a Homevideos summary panel in List mode on the Recent tab
- **WHEN** the user presses, double-clicks, right-clicks, or drags a row to the Queue
- **THEN** the row selects into the Hero, plays, opens its context menu, or enqueues onto the Queue as a library row does

### Requirement: Summary panel toolbar provides Hide played, mode switch, and rolling-window controls

The summary panel's tab bar SHALL carry a Hide played toggle (omitted on Shows Upcoming because premieres have no played state), a Carousel / List mode switch, and — on the Recent tab of Emby homevideos feed-view and Audiobookshelf Podcasts libraries — the 7, 14, and 30 day rolling-window switch defaulting to 7 days.

#### Scenario: Hide played filters out played items in Carousel and List modes

- **GIVEN** a Homevideos summary panel on Recent containing one played video and two unplayed videos
- **WHEN** the user enables Hide played
- **THEN** only the two unplayed videos remain in the summary panel
- **WHEN** the user disables Hide played
- **THEN** all three videos appear again

#### Scenario: Shows Upcoming omits the Hide played toggle

- **GIVEN** a Shows destination
- **WHEN** the user activates the Upcoming tab of the summary panel
- **THEN** the Hide played toggle is not shown on the toolbar

#### Scenario: Rolling-window selector updates Homevideos and Podcasts Recent in place

- **GIVEN** a Homevideos or Podcasts summary panel on the Recent tab with the 7-day window active
- **WHEN** the user selects the 14-day or 30-day option on the toolbar
- **THEN** the active window updates, Recent immediately filters to items within that window ordered newest-first, and items without a parseable date remain excluded

### Requirement: Summary panel items act as flat library items

Every playable item in the summary panel (Carousel or List mode) SHALL support selection into the Hero, double-click play, hover Play and Enqueue controls, right-click context menu, and played and resume marks. In Shows Favourites, favourite series and favourite episodes SHALL appear as flat items rather than expandable tree nodes; in Shows Upcoming, premieres SHALL remain display-only.

#### Scenario: Favourite series opens in the Series Hero

- **GIVEN** a Shows library with a favourite series
- **WHEN** the user opens the Favourites tab of the summary panel and presses that series card or row
- **THEN** the Series Hero displays that series and its seasons

#### Scenario: Carousel card supports hover controls and context menu

- **GIVEN** a Movies summary panel in Carousel mode
- **WHEN** the user activates the hover Play or Enqueue control or right-clicks a card
- **THEN** the movie plays, enqueues, or opens its item context menu

### Requirement: Summary panel preferences persist per library and reset on Reset UI State

Each eligible library SHALL persist its Carousel / List mode (defaulting to Carousel), Hide played state (defaulting to off), and — for Homevideos and Podcasts — its Recent rolling window (defaulting to 7 days) keyed by stable destination identity whenever changed and at orderly exit, restoring them on start. Reset UI State SHALL restore every library's summary preferences to their defaults.

#### Scenario: Summary mode and Hide played persist independently per library

- **GIVEN** the user sets Movies A to List mode with Hide played enabled and leaves Movies B in Carousel mode with Hide played disabled
- **WHEN** the GUI Client restarts
- **THEN** Movies A opens in List mode with Hide played enabled and Movies B opens in Carousel mode with Hide played disabled

#### Scenario: Rolling window persists per Homevideos and Podcasts library

- **GIVEN** the user selects the 30-day window on a YouTube homevideos library and the 14-day window on a Podcasts library
- **WHEN** the GUI Client restarts
- **THEN** the YouTube library restores the 30-day window and the Podcasts library restores the 14-day window

#### Scenario: Older launch files load with default summary preferences

- **GIVEN** a launch-location file written before the summary panel existed
- **WHEN** the GUI Client starts
- **THEN** every eligible library opens in Carousel mode with Hide played disabled and any previously saved homevideos incoming window preserved

#### Scenario: Reset UI State clears summary preferences

- **GIVEN** a library saved in List mode with Hide played enabled and a 30-day rolling window
- **WHEN** the user runs Reset UI State
- **THEN** the library returns to Carousel mode with Hide played disabled and the 7-day rolling window

### Requirement: Library filter leaves the summary panel unchanged and opening loads Recent eagerly

Typing in the Library header's filter field SHALL filter only the main list or tree below and SHALL NOT alter the summary panel. Opening a Homevideos feed-view library or an Audiobookshelf Podcasts library SHALL initiate loading the data required for Recent automatically while leaving closed folder or show bands below collapsed.

#### Scenario: Header filter narrows only the main list

- **GIVEN** a Shows library with items in the summary panel and series in the tree below
- **WHEN** the user types a query into the Library filter field
- **THEN** only the series tree below filters to matching rows and the summary panel remains unchanged

#### Scenario: Opening Homevideos or Podcasts loads Recent automatically

- **WHEN** the user opens a Homevideos feed-view library or an Audiobookshelf Podcasts library with all tree groups closed
- **THEN** the Recent tab loads its items automatically for the active rolling window while closed folder or show groups below stay closed

### Requirement: A carousel card shows its titles on its art

In Carousel mode, each card SHALL be the item's art alone, at one height for every card. The card's title and its second line SHALL show on the lower part of the art, inside the card's bounds, and the only text that SHALL show below the art is the card's date line (see *A carousel card shows its item's date under its art*). The titles SHALL sit on a transparent gradient scrim that is opaque at the art's bottom edge and clears upward, so the art shows above the lines. The card SHALL show its played state on the card: an unplayed mark, a progress run, or a watched mark. The card the destination's pick names SHALL show the same mark as a card under the pointer.

#### Scenario: The titles show on the art

- **GIVEN** a Shows summary panel in Carousel mode on the Recent tab
- **WHEN** a card paints for an episode
- **THEN** the series title and the episode line show on the lower part of the card's art
- **AND** the only text below the card's art is its date line

#### Scenario: Every card has one height

- **GIVEN** a Movies summary panel in Carousel mode with portrait posters, and a Podcasts summary panel with square covers
- **WHEN** each panel paints its cards
- **THEN** every card of both panels has the same height

#### Scenario: A partly played item shows its progress on the card

- **GIVEN** a Recent episode that is partly played
- **WHEN** its card paints
- **THEN** the card shows the episode's progress along the top edge of its title band

#### Scenario: A watched item shows its watched mark

- **GIVEN** a Recent episode that is played to the end
- **WHEN** its card paints
- **THEN** the card shows the watched mark in place of the unplayed mark

#### Scenario: The picked card shows the hover mark

- **GIVEN** the destination's pick names the second card of the strip
- **WHEN** the strip paints with the pointer outside it
- **THEN** the second card shows the same mark a card under the pointer shows

### Requirement: A carousel card shows its item's date under its art

In Carousel mode, each card SHALL paint one date line of text below the art box, outside it, in the card's muted watched ink at its second line's type. The line SHALL show the date the item's own Service dates it by, as the one short `day month` date the Client paints for a row date: Emby's `DateCreated` on an Emby item, and a podcast episode's publish instant, which is the date its row trails. A card whose item carries neither date SHALL paint no line and SHALL NOT paint any other date in its place. The date line SHALL add its own height below the art box, and the art box SHALL keep its one height, so every card of a strip keeps one height and the panel's fixed body never clips it.

#### Scenario: A card shows its item's date under its art

- **GIVEN** a Shows summary panel in Carousel mode on the Recent tab, with an episode the library added on 21 September
- **WHEN** that episode's card paints
- **THEN** one line below the card's art box shows the short date `21 Sep`
- **AND** the card keeps the same height a card without a date keeps

#### Scenario: A podcast card shows its episode's publish date

- **GIVEN** a Podcasts summary panel in Carousel mode on the Recent tab, with an episode published on 14 November
- **WHEN** that episode's card paints
- **THEN** one line below the card's art box shows the short date `14 Nov`

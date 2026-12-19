# right-panel-arrangements Specification

## Purpose

Defines the right panel's two responsive hero presentations, which screens use each, and where the
responsive decision is made, so that the wide and narrow presentations can be changed independently
of one another and a new screen inherits a known arrangement without being individually designed.

## Related

- [ADR 0051: Wide Hero Pane Sits Right Of The List](../../../docs/adr/0051-wide-hero-pane-sits-right-of-the-list.md)
- [ADR 0028: Geometry-Scoped Surface Appearance Is A Named Identity](../../../docs/adr/0028-geometry-scoped-surface-identity.md)
- [MediaList](../../../CONTEXT.md#medialist)
- [Breakpoint class](../../../CONTEXT.md#breakpoint-class)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Library Hero overlay](../../../CONTEXT.md#library-hero-overlay)
- [Hero header](../../../CONTEXT.md#hero-header)
- [Workspace](../../../CONTEXT.md#workspace)
- [Wide hero](../../../CONTEXT.md#wide-hero)
- [Hero pane](../../../CONTEXT.md#hero-pane)
- [Main content box](../../../CONTEXT.md#main-content-box)
- [library-hero-overlay](../library-hero-overlay/spec.md)
- [library-panel](../library-panel/spec.md)
- [ui-design-system](../ui-design-system/spec.md)
- [30 Shared UI is never bent to fit a consumer](../../../docs/invariants/30-shared-ui-is-never-bent-to-fit-a-consumer.md)

## Requirements

### Requirement: Each screen is assigned one wide arrangement

Every hero-bearing right-panel browse surface SHALL use Wide hero for its wide presentation. This includes Home, Movies, TV shows, grouped Music, Emby home videos, Audiobookshelf podcasts, Audiobookshelf books, and Feeds. A read-only selected-item hero SHALL remain a projection of the browser-rail selection. A surface whose hero-pane detail workspace contains episodes, tracks, or chapters MAY expose that existing interactive content without changing the shared placement rule. No hero-bearing browse surface SHALL declare a separate detail placement or a surface-specific responsive placement.

#### Scenario: Wide read-only hero surface
- **WHEN** Home, Movies, an Emby home-video library, or Feeds is displayed with wide geometry
- **THEN** the selected-item hero renders in the hero pane
- **AND** the browser rail remains the only focusable browser pane

#### Scenario: Wide interactive detail surface
- **WHEN** TV shows, grouped Music, an Audiobookshelf podcast library, or an Audiobookshelf book library is displayed with wide geometry
- **THEN** the selected item's persistent detail workspace renders in the hero pane
- **AND** the single-column catalog browser renders in the browser rail
- **AND** existing episode, track, or chapter focus behavior remains available where that surface already provides it

#### Scenario: Movies is displayed at a wide width
- **WHEN** the dedicated Movies library meets the wide geometry conditions
- **THEN** the selected-media hero is in the hero pane
- **AND** the letter-range pills and one-column Movies list are in the browser rail

#### Scenario: TV shows is displayed at a wide width
- **WHEN** the TV shows library meets the wide geometry conditions
- **THEN** the selected Series detail, season pills, and persistent episode preview are in the hero pane
- **AND** TV letter-range pills and the one-column Series list are in the browser rail

#### Scenario: Feeds is displayed at a wide width
- **WHEN** Feeds meets the wide geometry conditions
- **THEN** the selected entry's hero is in the hero pane
- **AND** group and watched selectors plus the one-column entry browser are in the browser rail

#### Scenario: Audiobookshelf podcast library is displayed at a wide width
- **WHEN** an Audiobookshelf podcast library meets the wide geometry conditions
- **THEN** the selected show and its filtered episode workspace are in the hero pane
- **AND** the one-column Audiobookshelf podcast-show browser is in the browser rail

#### Scenario: Audiobookshelf book library is displayed at a wide width
- **WHEN** an Audiobookshelf book library meets the wide geometry conditions
- **THEN** it renders the Wide hero arrangement matching grouped Music at the same dimensions

#### Scenario: Hero-bearing surface leaves wide geometry
- **WHEN** any hero-bearing browse surface no longer meets the shared wide geometry conditions
- **THEN** it renders its selected detail inline in a single-column browser
- **AND** no separate fallback is used

#### Scenario: Wide TV shows has an interactive right hero
- **WHEN** TV shows meets the wide geometry conditions
- **THEN** Series browsing remains in the browser rail on the left and the interactive episode workspace remains in the hero pane on the right

#### Scenario: Wide Movies has its selected-media hero
- **WHEN** Movies meets the wide geometry conditions
- **THEN** its selected-media hero renders in the hero pane and its one-column browser in the browser rail

#### Scenario: TV shows falls below the breakpoint
- **WHEN** TV shows does not meet the wide geometry conditions
- **THEN** selected Series detail replaces its ordinary row in its one-column browser

#### Scenario: Movies falls below the shared breakpoint
- **WHEN** Movies does not meet the wide geometry conditions
- **THEN** selected Movie detail replaces its ordinary row in its one-column browser

#### Scenario: Home videos is displayed at a wide width
- **WHEN** an Emby home-video library meets the wide geometry conditions
- **THEN** it renders Wide hero with a one-column browser rail

#### Scenario: Audiobooks is displayed at a wide width
- **WHEN** an Audiobookshelf book library meets the wide geometry conditions
- **THEN** it renders Wide hero matching grouped Music

### Requirement: Screens do not determine their own arrangement

The responsive breakpoint SHALL be evaluated in one place, and its value SHALL be defined in one
place. An individual screen SHALL NOT test the available width to select an arrangement, a column
count, or any presentation that differs between arrangements. The arrangement SHALL own pane
placement, breakpoints, and rectangle splitting; components SHALL own painting; and screens SHALL
provide content and interaction state. Code outside a screen SHALL NOT paint part of that screen's
arrangement.

#### Scenario: The breakpoint value is changed

- **WHEN** the breakpoint value is changed in its single definition
- **THEN** every right-panel screen changes arrangement at the new width
- **AND** no screen requires an individual edit

#### Scenario: One arrangement's presentation is changed

- **WHEN** the presentation of one arrangement is changed
- **THEN** the other arrangement is unaffected

#### Scenario: A keyboard or activation decision runs on the resize tick

- **WHEN** a terminal resize is delivered and a keyboard or activation decision that branches on
  the breakpoint runs during that same tick, before any frame has been painted at the new size
- **THEN** the decision uses the breakpoint that matches the new terminal size
- **AND** it never uses a breakpoint left over from the previous frame's paint

#### Scenario: No decision reads a previous-frame paint signal

- **WHEN** any consumer needs to know whether the right panel is currently in the wide or narrow
  presentation
- **THEN** it reads the one paint-free breakpoint predicate derived from the current mount area
  and terminal size
- **AND** no consumer derives that decision from a component's previous-frame painted rect, a
  previous-frame painted area's nonzero width or height, or a post-paint mirror of a mounted
  component's own reported geometry

#### Scenario: A narrow-only or wide-only geometry field remains paint-produced

- **WHEN** a consumer needs the actual painted geometry of a specific pane (for example, to
  resolve a context-menu anchor or a hit target) after a frame has already painted at the current
  breakpoint
- **THEN** it MAY continue to read that pane's painted rect
- **AND** only the choice of which breakpoint branch to take is required to be paint-free, not
  every rect consumed once inside that branch

### Requirement: The Wide hero pane is a shared filled container

Every Wide hero destination's hero pane SHALL be painted by a single shared arrangement
primitive. That primitive SHALL derive the hero pane's extent from the shared Wide hero
presentation itself, fill that extent, and return the one shared content-inset rect that
destinations lay their hero content into. A destination SHALL NOT be able to supply a hero-pane
extent of its own to the primitive.

The fill SHALL be unconditional: it does not depend on whether an item is selected, whether the
destination has hero data, which provider supplied the item, or how tall the painted content is.
A destination SHALL NOT resize, re-derive, clamp, or conditionally skip the fill, and SHALL NOT
apply a destination-specific content inset. The hero pane's content inset SHALL be the single
shared pane inset used by every Wide hero destination; no destination defines its own.

The status-row reserve remains owned solely by the shared Wide hero presentation: the filled
hero pane SHALL bottom out exactly one row above the status bar on every destination, in every
selection state, at every Wide geometry. Destinations SHALL NOT paint a separate strip below the
hero pane to simulate that reserve.

#### Scenario: Every Wide hero destination fills its hero pane

- **WHEN** any Wide hero destination renders at Wide geometry
- **THEN** every cell of its hero pane carries the shared hero-pane surface
- **AND** no cell of the hero pane shows the browser rail's backdrop surface

#### Scenario: Nothing is selected

- **WHEN** a Wide hero destination renders at Wide geometry with no selected item, no hero
  data, or an empty library
- **THEN** its hero pane is still filled to its full extent
- **AND** only the pane's content is absent, not the pane

#### Scenario: Hero content is shorter than the pane

- **WHEN** a Wide hero destination's hero content occupies fewer rows than the hero pane
- **THEN** the content is anchored to the top of the pane's content inset
- **AND** the pane's painted extent is unchanged by the content's height

#### Scenario: The hero pane bottoms out one row above the status bar

- **WHEN** any Wide hero destination renders at Wide geometry
- **THEN** the filled hero pane's bottom edge is exactly one row above the status bar
- **AND** no destination paints an additional row of any surface below the hero pane

#### Scenario: A destination attempts to supply its own pane extent

- **WHEN** a destination has computed or mutated a hero-pane rect of its own
- **THEN** that rect cannot be used to paint the pane
- **AND** the painted extent is the one the shared Wide hero presentation produced

#### Scenario: Every destination uses one content inset

- **WHEN** two Wide hero destinations render at the same Wide geometry
- **THEN** their hero content begins at the same offset from their hero pane's edges

### Requirement: Pane focus treatment follows one rule

A Wide hero pane SHALL render the focused surface treatment when, and only when, that
pane hosts a workspace that can hold focus and that workspace currently holds focus. This rule
SHALL be resolved by the shared pane primitive, not by each destination: a destination SHALL
declare only which of the two closed kinds its hero pane is — a read-only hero, or a focusable
workspace together with that workspace's current focus state — and the primitive SHALL derive
the surface treatment from that declaration. A destination SHALL NOT be able to declare a
read-only pane as focused, and SHALL NOT select a surface treatment directly.

A hero pane whose content is a read-only projection of the browser rail's selection SHALL always
render the resting surface treatment, regardless of whether the right panel or the browser rail is
focused.

#### Scenario: A focusable right workspace holds focus

- **WHEN** a Wide hero destination whose hero pane hosts a focusable workspace has focus in
  that workspace
- **THEN** its hero pane renders the focused surface treatment

#### Scenario: A focusable right workspace does not hold focus

- **WHEN** the same destination's focus is in the browser rail, or the right panel is unfocused
- **THEN** its hero pane renders the resting surface treatment

#### Scenario: A read-only hero pane never renders as focused

- **WHEN** a destination whose hero pane is a read-only hero renders in any focus state
- **THEN** its hero pane renders the resting surface treatment

### Requirement: Wide hero presents up to two focusable panes

The Wide hero arrangement SHALL present up to two panes, of which at most one is focused, and
only while the right panel itself is focused. A screen with a read-only hero pane — Home, the
wide Movies library, and Feeds — SHALL expose only its browser-rail list as focusable content. A
screen whose hero pane hosts an interactive workspace — the wide TV shows library, grouped
Music, an Audiobookshelf book library, and an Audiobookshelf podcast library — SHALL expose both
the browser-rail list and that hero-pane workspace as focusable content. While browser-rail browsing is
active, the hero pane SHALL remain a projection of the selected item; when the hero-pane workspace's
selection is active, the hero pane SHALL receive focus.

#### Scenario: Wide Movies has Library focus

- **WHEN** the wide Movies library is displayed and the Library panel has focus
- **THEN** the browser-rail Movies list is the focused pane
- **AND** the right selected-media hero remains read-only and does not become a second focus target

#### Scenario: Wide TV shows has Series-list focus

- **WHEN** the wide TV shows library is displayed and episode selection is inactive
- **THEN** the browser-rail Series list is the focused pane
- **AND** the right Series and episode workspace renders as an unfocused preview

#### Scenario: Wide TV shows has episode focus

- **WHEN** episode selection is active in the wide TV shows library
- **THEN** the right-hand episode workspace is the focused pane
- **AND** the browser-rail Series list renders its unfocused treatment

#### Scenario: An Audiobookshelf podcast workspace takes focus

- **WHEN** episode selection is active in a wide Audiobookshelf podcast library
- **THEN** the right-hand episode workspace is the focused pane and renders the focused surface
  treatment
- **AND** the browser-rail show list renders its unfocused treatment

#### Scenario: Focus moves between panes

- **WHEN** the user moves focus within a Wide hero screen that has focusable hero content
- **THEN** exactly one pane is focused and the other renders its unfocused appearance

#### Scenario: The right panel is unfocused

- **WHEN** the right panel is not focused
- **THEN** neither pane of a Wide hero screen renders as focused

### Requirement: Hero overview and media-list boxes have distinct ownership

When the shown item has overview text, every Wide hero destination SHALL render it in one recessed
overview main-content box below the Hero header, through the shared Library panel, at one
panel-owned internal padding value. When the item has no overview text, no overview box SHALL render.
The overview box carries only the Hero text description.

A destination with structured episode, track, or chapter content SHALL additionally render one
separate recessed media-list box (the Workspace box). The Library panel owns both box and viewport
rects and the Workspace box's surface, which is accent-soft while its list holds focus and the
backdrop surface otherwise; the destination component owns its embedded `WideMediaList<Target>`,
including rows, target identity, cursor, scroll, selection, intent translation, and hit geometry. A
Hero SHALL NOT carry a structured listing or mutable list state. The destination SHALL NOT define its
own box geometry or surface.

#### Scenario: TV presents overview before episodes

- **WHEN** a selected Series with overview text renders at Wide geometry
- **THEN** title and ordered metadata render first
- **AND** one blank row separates the metadata from the overview main-content box
- **AND** a separate media-list box follows the overview box
- **AND** season pills are parent chrome above the episode `WideMediaList` viewport

#### Scenario: A structured workspace renders its media list

- **WHEN** TV, Music, or Audiobookshelf renders selected structured content
- **THEN** its parent-owned `WideMediaList` renders inside the separate media-list box
- **AND** canonical row, scroll, selection, and hit geometry are preserved

#### Scenario: The overview is empty

- **WHEN** a selected item supplies no description text
- **THEN** no overview main-content box is painted
- **AND** the media-list box, if any, follows the Hero header directly

#### Scenario: Two overview payloads are compared

- **WHEN** two description payloads render in the overview main-content box at the same pane width
- **THEN** both begin at the same offset from the box's edges

#### Scenario: The media list takes focus

- **WHEN** a Workspace list holds focus on any destination
- **THEN** its media-list box renders the accent-soft surface

### Requirement: The right panel has exactly two hero presentations

The right panel SHALL provide exactly two responsive hero presentations for every hero-bearing browse surface. At or above the shared breakpoint, when the existing minimum-height guard is satisfied, the surface SHALL use Wide hero: a single-column browser occupies the browser rail on the left and the selected hero or detail workspace occupies the hero pane on the right. Otherwise the surface SHALL use selected-row replacement: the selected item's ordinary row is replaced by its variable-height detail block in the single-column scrolling browser.

A separate detail block SHALL NOT be an arrangement or fallback. A surface SHALL NOT reserve a hero in a separate full-width area above its browser. Every library is hero-bearing.

The inline hero SHALL render one content shape across all surfaces: title, optional metadata line, optional overview text, and an optional image. The image chosen by the shared artwork policy (`library-panel`) SHALL render right-aligned, sized from its aspect, with the text wrapping around it and continuing at full width below it; a surface without an image renders the same form without the image. No surface SHALL render structured lists (seasons, episodes, tracks, chapters), selector pills, or list controls inside the inline hero; structured lists SHALL be accessed through the Library Hero overlay's Workspace (`library-hero-overlay`).

#### Scenario: A browse surface enters the narrow presentation

- **WHEN** a hero-bearing browse surface's available width falls below the shared breakpoint
- **THEN** it renders one browser column
- **AND** the selected item's ordinary row is replaced by inline detail at the same flow position
- **AND** the inline hero shows title, metadata, overview, and a right-aligned image with wrap-around text
- **AND** no separate hero area is reserved above the browser
- **AND** no structured lists render inside the inline hero

#### Scenario: Wide geometry has insufficient height

- **WHEN** a hero-bearing browse surface meets the shared width breakpoint but fails the existing minimum-height guard
- **THEN** it uses selected-row replacement
- **AND** it restores the ordinary selected row if detail cannot fit

#### Scenario: A browse surface enters the wide presentation

- **WHEN** a hero-bearing browse surface meets the shared width and minimum-height conditions
- **THEN** it renders Wide hero
- **AND** its browser is a single-column browser rail

#### Scenario: Panel mode changes

- **WHEN** the user cycles Panel mode
- **THEN** the presentation is recomputed from the width and height available to the right panel
- **AND** the same shared breakpoint and minimum-height guard apply

#### Scenario: A library enters the narrow presentation

- **WHEN** a library browse surface does not meet the shared wide geometry conditions
- **THEN** it renders one list column with selected detail inline at the active row
- **AND** the inline hero shows one content shape (title, metadata, overview, image) with no structured lists

#### Scenario: A 16:9 image in the narrow presentation

- **WHEN** the selected item's image is a 16:9 thumbnail in the narrow presentation
- **THEN** it renders right-aligned with wrap-around text, the same form as a poster or cover

#### Scenario: A formerly separate-detail surface crosses the breakpoint

- **WHEN** a formerly separate-detail surface crosses below the shared breakpoint
- **THEN** it uses selected-row replacement and retains no separate detail assignment

#### Scenario: A formerly separate-detail surface crosses the breakpoint

- **WHEN** a formerly separate-detail surface crosses the shared breakpoint in either direction
- **THEN** it switches only between Wide hero and selected-row replacement

#### Scenario: A wide hero screen falls below the breakpoint

- **WHEN** a Wide hero surface crosses below the shared breakpoint
- **THEN** it renders selected-row replacement with one browser column

#### Scenario: A Wide hero screen falls below the breakpoint

- **WHEN** a Wide hero surface no longer meets either wide geometry condition
- **THEN** it renders selected-row replacement

### Requirement: Shared Wide hero arrangement owns the status-row reserve
The shared Wide hero arrangement primitive SHALL reserve the one status-bar row when it computes the hero and list panes, so every Wide hero destination inherits the reserve from one place. Screens and components SHALL NOT re-derive the reserve (no per-tab `saturating_sub(1)`, `bottom_pad`, or equivalent) on top of the panes the shared primitive returns.

#### Scenario: Panels leave one blank row above the status bar
- **WHEN** any Wide hero destination (Home, Feeds, and the non-migrated media tabs that share the primitive) renders in the Wide layout
- **THEN** exactly one blank row separates the bottom of the content panels from the status bar, and that reserve is applied by the shared arrangement primitive rather than the screen.

### Requirement: Music and Audiobookshelf adopt the TV and Movies Wide precedent

Grouped Music and Audiobookshelf Podcast and Book destinations SHALL use the same Wide right-panel contract established by TV and Movies. When the shared width and minimum-height predicate is satisfied, the provider-owned detail/workspace SHALL occupy the hero pane, while parent-owned browser-level pills followed by ordinary one-column rows SHALL occupy the browser rail. The arrangement SHALL reuse the shared predicate, pane framing, content spacing, and short-height fallback. No Wide presentation SHALL use an Inline hero or selected-row replacement in the browser rail.

#### Scenario: Wide provider workspace and ordinary left rail
- **WHEN** grouped Music or an Audiobookshelf Podcast or Book destination meets the shared Wide geometry conditions
- **THEN** its provider-owned detail/workspace renders in the hero pane
- **AND** its browser-level pills and ordinary one-column rows render in the browser rail
- **AND** the browser rail contains no Wide Inline hero or selected-row replacement.

#### Scenario: Shared geometry fallback is retained
- **WHEN** the destination crosses the shared width or minimum-height guard
- **THEN** it uses the same shared predicate, pane framing, content spacing, and short-height fallback as TV and Movies
- **AND** it uses the shared Inline fallback, or suppresses detail when the shared minimum cannot fit
- **AND** it does not define a destination-specific breakpoint or arrangement.

### Requirement: Audiobookshelf Podcast and Book Wide surfaces route through the shared browser rail

The Audiobookshelf Podcast Wide surface SHALL render through the shared Wide hero browser-rail arrangement rather than a bespoke painter. The Audiobookshelf Book Wide browser rail already routes through the shared browser rail; its defect is that the `render_book_browser` call reused there carries the inline selected-row replacement path, and that replacement path SHALL NOT be used in the Wide browser rail. These are provider-arrangement repairs this slice owns, distinct from the canonical list control itself. The Podcast Wide browser rail SHALL present the same pill row it presents at Narrow width. The Book Wide hero pane SHALL use the shared provider-detail-workspace framing and content spacing used by grouped Music, and its browser rail SHALL show ordinary fixed-height one-column rows with no selected-row replacement and no Inline hero. Neither surface SHALL define a destination-specific breakpoint, column-sizing rule, or fallback.

#### Scenario: Audiobookshelf Podcast Wide has pill-row parity with Narrow
- **WHEN** an Audiobookshelf Podcast library meets the shared Wide geometry conditions
- **THEN** its browser rail renders the shared pill row over the one-column show browser
- **AND** it routes through the shared Wide hero browser rail, not a surface-specific painter.

#### Scenario: Book Wide uses shared workspace framing
- **WHEN** an Audiobookshelf Book library meets the shared Wide geometry conditions
- **THEN** the selected book's provider detail workspace renders in the hero pane with the shared framing and spacing used by grouped Music
- **AND** the browser rail renders ordinary fixed-height one-column rows with no selected-row replacement or Inline hero.

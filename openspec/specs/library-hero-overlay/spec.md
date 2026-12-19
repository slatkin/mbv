# library-hero-overlay Specification

## Purpose
Defines the Library-local overlay that reveals the selected item's existing Hero content in non-Wide geometry while leaving the Queue independently usable.

## Related

- [ADR 0051: Wide Hero Pane Sits Right Of The List](../../../docs/adr/0051-wide-hero-pane-sits-right-of-the-list.md)
- [Library Hero overlay](../../../CONTEXT.md#library-hero-overlay)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Hero header](../../../CONTEXT.md#hero-header)
- [Hero pane](../../../CONTEXT.md#hero-pane)
- [Workspace](../../../CONTEXT.md#workspace)
- [Wide hero](../../../CONTEXT.md#wide-hero)
- [MediaList](../../../CONTEXT.md#medialist)
- [Selector row](../../../CONTEXT.md#selector-row)
- [canonical-media-lists](../canonical-media-lists/spec.md)
- [destination-latest-modes](../destination-latest-modes/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [library-list-hero](../library-list-hero/spec.md)
- [library-panel](../library-panel/spec.md)
- [music-library-hero](../music-library-hero/spec.md)
- [23 Viewport re-anchor](../../../docs/invariants/23-viewport-re-anchor.md)
- [30 Shared UI is never bent to fit a consumer](../../../docs/invariants/30-shared-ui-is-never-bent-to-fit-a-consumer.md)

## Requirements

### Requirement: Hero entry per destination and Grouped Music node gestures

In every geometry where the Wide Hero arrangement does not apply, pressing Enter on a selected hero-bearing canonical browser row SHALL open a Library Hero overlay for that item. A Grouped Music album leaf or artist root SHALL open the overlay through Enter. The overlay SHALL present the same Hero header, metadata, overview, artwork, provider links, and optional Workspace content that the selected target's Wide Hero pane presents. Inline Search results and an active Grouped Music tree filter SHALL retain their specified activation behavior and SHALL NOT open the overlay. In particular, Enter on an artist root while the Grouped Music tree filter is active SHALL retain the filter's local expansion behavior. A double-click on a Grouped Music tree node SHALL NOT open the overlay: it SHALL toggle the node's expansion or, for a track item, activate playback as specified for the tree.

For an item, artist root, or album leaf with a Workspace, opening the overlay SHALL give focus to its constituent media list. In an artist Workspace, every activation route — keyboard Enter, Hero activation, and row double-click — SHALL start from the chosen track through the remainder of the artist's in-scope discography; album Workspace activation SHALL retain album scope. For an item without a Workspace, opening SHALL give focus to the Hero overlay and a subsequent Enter SHALL perform the item's existing activation behavior.

Audiobookshelf podcast episodes are not hero-bearing browser rows: the podcast tab lists downloaded episodes directly, its hero has no Workspace and no inline or overlay presentation, and Enter on a selected episode performs its play activation immediately.

Rows of any destination's `Latest` list are not hero-bearing browser rows in non-Wide geometry: Enter or a double-click on one performs its play activation immediately and SHALL NOT open the overlay. TV `Upcoming` rows are premiere notices, not media items, and SHALL NOT open the overlay.

#### Scenario: Parent with constituent media opens focused Workspace

- **WHEN** the user presses Enter on a selected series, album, or audiobook book in non-Wide geometry
- **THEN** the Library Hero overlay opens for that selected item
- **AND** its episode, track, or chapter media list holds focus

#### Scenario: Grouped Music artist root opens focused Workspace

- **WHEN** the user presses Enter on a selected artist root in non-Wide Grouped Music with no tree filter active
- **THEN** the Library Hero overlay opens for that artist root
- **AND** its grouped artist-track Workspace holds focus

#### Scenario: Grouped Music tree double-click does not open the overlay

- **WHEN** the user double-clicks an artist root, album leaf, or track item in non-Wide Grouped Music with no tree filter active
- **THEN** no Library Hero overlay opens
- **AND** the node's expand-or-play behavior runs instead

#### Scenario: Filtered Grouped Music album dismisses into its overlay

- **WHEN** the user presses Enter on an album leaf while a non-Wide Grouped Music tree filter is active
- **THEN** the same key action dismisses the filter and focuses that album in the unfiltered tree
- **AND** its Library Hero overlay opens with the album-track Workspace focused

#### Scenario: Leaf requires a second Enter

- **WHEN** the user presses Enter on a selected hero-bearing item without a Workspace in non-Wide geometry
- **THEN** the first Enter opens the Library Hero overlay without activating the item
- **AND** a subsequent Enter while the overlay holds Library focus performs the item's existing activation

#### Scenario: Canonical browser double-click opens detail first

- **WHEN** the user double-clicks a hero-bearing canonical browser row outside Grouped Music in non-Wide geometry
- **THEN** its Library Hero overlay opens without directly activating the item
- **AND** a later Enter or double-click inside a leaf Hero performs its existing activation

#### Scenario: Inline Search is unchanged

- **WHEN** Inline Search is active in non-Wide geometry and the user presses Enter on a result
- **THEN** the result performs its existing navigation or activation behavior
- **AND** no Library Hero overlay opens

#### Scenario: Podcast episode plays without an overlay

- **WHEN** the user presses Enter on a selected Audiobookshelf podcast episode in non-Wide geometry
- **THEN** the episode performs its play activation
- **AND** no Library Hero overlay opens

#### Scenario: Latest row plays without an overlay

- **WHEN** the user presses Enter on, or double-clicks, a selected row of any destination's `Latest` list in non-Wide geometry
- **THEN** the row performs its play activation
- **AND** no Library Hero overlay opens

### Requirement: The overlay is confined to the Library pane

The Library Hero overlay SHALL occupy exactly the same area as the current Library pane it overlays. In non-Wide geometry the pane it is placed and dimmed within SHALL be the Library browser's inset list box below the reserved Selector row and its spacer band, so neither the overlay frame nor its dimmed backdrop covers those chrome rows. Its elevation, Library-only dimmed backdrop, and visible `Esc` dismissal hint SHALL make its overlay status evident. It SHALL NOT paint a border frame, occupy, cover, or dim any part of a visible Queue pane.

The overlay SHALL recompute its placement from the current Library pane whenever terminal geometry or Panel mode changes. Its internal Hero composition SHALL follow the existing Wide Hero space-allocation rules, including shrinking artwork before removing a present Workspace list viewport.

#### Scenario: Both panels remain visually distinct

- **WHEN** the Library Hero overlay is open while both Library and Queue are visible
- **THEN** the overlay and dimmed backdrop are contained within the Library pane
- **AND** the Queue pane remains uncovered and undimmed

#### Scenario: Non-Wide chrome rows stay outside the overlay

- **WHEN** the Library Hero overlay is open in non-Wide geometry
- **THEN** its frame and dimmed backdrop are contained within the browser's inset list box
- **AND** the Selector row and the spacer band below it remain undimmed and uncovered

#### Scenario: Geometry changes while open

- **WHEN** the terminal is resized or Panel mode changes while the overlay remains applicable
- **THEN** the overlay is recentered and resized from the resulting Library pane
- **AND** no overlay cell crosses into the Queue pane

### Requirement: Queue remains independently operable

A visible Queue SHALL remain focusable and fully operable while the Library Hero overlay is open. Moving panel focus to Queue SHALL leave the overlay open, preserve its internal cursor and scroll state, and render it unfocused. Returning panel focus to Library SHALL restore the overlay's previous internal focus and state.

While Queue holds focus, Queue SHALL retain its complete keyboard behavior, including Esc handling; the Library Hero overlay SHALL NOT claim those keys.

#### Scenario: Queue takes focus

- **WHEN** panel focus moves from an open Library Hero overlay to Queue
- **THEN** the overlay remains open and renders unfocused
- **AND** Queue receives its ordinary keyboard and pointer input

#### Scenario: Library focus returns

- **WHEN** panel focus returns to Library while its Hero overlay remains open
- **THEN** the overlay regains its prior internal focus, cursor, and scroll position

#### Scenario: Escape remains Queue-local

- **WHEN** the Hero overlay is open and Queue holds focus
- **THEN** pressing Esc performs Queue's existing Esc behavior
- **AND** the Hero overlay remains open

### Requirement: Dismissal is explicit and does not pass through

While Library holds focus, pressing Esc SHALL dismiss the Library Hero overlay, restore focus to the underlying browser list, and preserve that list's selected target and scroll position. Clicking the dimmed Library area outside the overlay SHALL also dismiss it, and that pointer gesture SHALL NOT select, activate, or otherwise mutate an underlying browser row. Clicking Queue SHALL operate Queue and SHALL NOT dismiss the overlay.

Changing the active Library destination SHALL dismiss the overlay. If refresh removes the stable parent target represented by the overlay, the overlay SHALL dismiss rather than bind to a different selected item.

#### Scenario: Escape dismisses from Library

- **WHEN** the Hero overlay is open and Library holds focus
- **THEN** pressing Esc closes it and restores browser-list focus
- **AND** the browser keeps the same selected target and scroll position

#### Scenario: Backdrop click dismisses without click-through

- **WHEN** the user clicks the dimmed Library area outside the Hero overlay
- **THEN** the overlay closes
- **AND** the underlying browser receives no part of that pointer gesture

#### Scenario: Queue click leaves overlay open

- **WHEN** the user clicks a target in the visible Queue while the Hero overlay is open
- **THEN** Queue handles the click normally
- **AND** the Hero overlay remains open

#### Scenario: Destination changes

- **WHEN** the active Library destination changes while the Hero overlay is open
- **THEN** the overlay closes rather than appearing over the new destination

### Requirement: Workspace interaction matches the Wide Hero pane

A Workspace shown in the Library Hero overlay SHALL use the same canonical media-list owner, rows, selectors, loading and empty states, stable-target behavior, and provider-specific intent translation as the corresponding Wide Hero Workspace. Activating a track, episode, chapter, or other constituent row SHALL perform its existing action and SHALL leave the overlay open with its list state preserved.

The overlay SHALL NOT snapshot or duplicate Workspace rows at open time. Provider completions and ordinary refresh SHALL update the existing Workspace in place and preserve its cursor by stable target where possible.

#### Scenario: Child activation leaves overlay open

- **WHEN** the user presses Enter or double-clicks a constituent row in the overlay's focused Workspace
- **THEN** the row's existing provider-specific action occurs
- **AND** the overlay remains open with the Workspace still focused

#### Scenario: Workspace data completes while open

- **WHEN** matching provider data completes while the overlay shows a loading Workspace
- **THEN** the Workspace updates to ready or empty state in place
- **AND** the Workspace takes the focus its rows could not provide at open, seeds its cursor on the first row, and paints that cursor
- **AND** the overlay remains open

#### Scenario: Workspace focus is not re-seized

- **WHEN** the user leaves the Workspace's focus (Esc or a shell focus clear) while the overlay stays open
- **THEN** an ordinary refresh push does not re-focus the Workspace

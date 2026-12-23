## Purpose

Defines context-menu placement, presentation, and input ownership so the menu
behaves as one consistent modal surface across every view that supports it.

## Related

- [ADR 0024: Mouse events through component subscriptions](../../../docs/adr/0024-mouse-events-through-component-subscriptions.md)
- [MediaList](../../../CONTEXT.md#medialist)
- [Media-list row](../../../CONTEXT.md#media-list-row)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Favourite](../../../CONTEXT.md#favourite)
- [Emby homevideos feed view](../../../CONTEXT.md#emby-homevideos-feed-view)
- [Destination Latest mode](../../../CONTEXT.md#destination-latest-mode)
- [Selector row](../../../CONTEXT.md#selector-row)
- [Queue list](../../../CONTEXT.md#queue-list)
- [canonical-media-lists](../canonical-media-lists/spec.md)
- [media-list-multi-select](../media-list-multi-select/spec.md)
- [emby-favourites](../emby-favourites/spec.md)
- [queue-content-shuffle](../queue-content-shuffle/spec.md)

## Requirements

### Requirement: Keyboard-triggered menu anchors to the selected item
When the context menu is opened via the keyboard shortcut from Home, an Emby
browse view, a Feeds list, an Audiobookshelf podcast or book list, or the
queue, its position SHALL be derived from the painted rectangle of
the currently selected row or grid cell in the focused panel.

The menu's right edge SHALL align with the selected item's right edge whenever
the rendered menu fits horizontally at that position. The menu SHALL open with
its top edge aligned to the selected item's top edge when its full rendered
height fits below that edge in the containing panel. Otherwise it SHALL open
upward with its bottom edge aligned to the selected item's bottom edge.

After choosing the preferred position, the menu SHALL be clamped inside the
containing panel when exact alignment would place it outside that panel.

#### Scenario: Selected item near the top of the panel
- **WHEN** the shortcut is pressed and the menu fits from the selected item's
  top edge to the panel's bottom edge
- **THEN** the menu opens downward with its top-right corner aligned to the
  selected item's top-right corner

#### Scenario: Selected item near the bottom of the panel
- **WHEN** the shortcut is pressed and the menu does not fit below but does fit
  above the selected item
- **THEN** the menu opens upward with its bottom-right corner aligned to the
  selected item's bottom-right corner

#### Scenario: Preferred alignment exceeds a panel edge
- **WHEN** the preferred placement would extend outside the containing panel
- **THEN** the menu position is clamped to that panel's nearest edge

#### Scenario: Selected item is a grid cell
- **WHEN** a supported Emby view presents selectable items in multiple columns
  and the shortcut is pressed
- **THEN** the menu anchors to the selected cell's actual on-screen rectangle,
  not the full row or panel width

#### Scenario: Nested detail content is present
- **WHEN** the selected row or cell expands or renders nested hero/detail
  content
- **THEN** the outer selectable row or cell remains the menu anchor and nested
  content does not replace it

#### Scenario: Unsupported destination is active
- **WHEN** the focused panel has no selected row or cell, for example an
  empty list, and the shortcut is pressed
- **THEN** no context menu opens

#### Scenario: Audiobookshelf row is selected
- **WHEN** an Audiobookshelf podcast episode or book row is selected and the
  shortcut is pressed
- **THEN** a context menu opens anchored to that row

### Requirement: Mouse-triggered menu retains pointer anchoring
When a context menu is opened by mouse, its anchor SHALL be the click position
and SHALL NOT depend on selected-item geometry. Placement SHALL be recalculated
while rendering and clamped to remain visible using the same bounds policy as a
keyboard-triggered menu. Right-click SHALL open the context menu on every
surface that paints a selectable row and has a
keyboard-triggered context menu, not only on a fixed subset of surfaces.

The painted row SHALL name the item that was clicked. No code SHALL derive the
target from coordinates.

#### Scenario: Mouse-triggered menu opens
- **WHEN** a selectable row on any surface with a keyboard context menu is
  right-clicked
- **THEN** the menu opens from the click position rather than the selected
  item's keyboard anchor

#### Scenario: Right-click parity across surfaces
- **WHEN** a surface supports opening its context menu by keyboard
- **THEN** right-clicking a selectable row on that surface opens the same menu
  with the same entries
- **AND** a surface with no keyboard context menu opens none on right-click

### Requirement: Open menu exclusively owns keyboard input
While the context menu is open, it SHALL claim every keyboard event before all
other key handlers. Up and Down SHALL move the highlight to the previous or
next selectable entry, skipping separators and wrapping at the ends. Enter
SHALL execute the highlighted action after closing the menu. Esc SHALL close
the menu without acting. Every other key SHALL be swallowed.

#### Scenario: Move the highlighted entry
- **WHEN** Up or Down is pressed while the menu is open
- **THEN** the highlight moves in that direction, skips non-selectable entries,
  and wraps among selectable entries

#### Scenario: Execute the highlighted entry
- **WHEN** Enter is pressed while the menu is open
- **THEN** the menu closes and the highlighted entry's action executes exactly
  once

#### Scenario: Dismiss without acting
- **WHEN** Esc is pressed while the menu is open
- **THEN** the menu closes and no entry's action executes

#### Scenario: Another shortcut is pressed
- **WHEN** any other key is pressed, including tab selection, refresh, and
  playback keys
- **THEN** the key is swallowed and neither the underlying view nor another
  overlay changes

### Requirement: Only one modal surface is active
The context menu SHALL NOT coexist with another modal surface. A context-menu open request while
another modal surface is active SHALL do nothing. A mandatory modal activated while the context menu
is open SHALL close and replace the context menu.

#### Scenario: Shortcut is pressed over an existing overlay
- **WHEN** another modal surface is active and the context-menu shortcut is pressed
- **THEN** no context menu opens and the existing surface remains active

#### Scenario: Mandatory modal activates asynchronously
- **WHEN** a mandatory modal becomes active while a context menu is open
- **THEN** the context menu closes and only the mandatory modal remains active

### Requirement: Open menu owns mouse interaction
While the context menu is open, its existing menu-click behavior SHALL remain:
clicking an actionable entry closes the menu and executes that action, while
clicking outside closes it without acting. Other mouse events SHALL NOT mutate
or navigate the obscured view.

#### Scenario: Mouse wheel moves while menu is open
- **WHEN** a wheel event occurs while the context menu is open
- **THEN** the underlying selection and scroll state do not change

### Requirement: Library lists share one standard action set
Every library list row menu SHALL use the standard set in this order. A leaf
row offers Play, Enqueue, then one played-state entry. A collection row
offers Play All, Shuffle, Enqueue, then one played-state entry. An Emby
row whose item supports favourites (capability `emby-favourites`) adds one
favourites entry after the played-state entry, or after Enqueue when the
row has no played-state entry. A multi-selection offers Play, Shuffle, Add to
Queue, Mark played, then Mark unplayed, and no favourites entry. Entries a
documented exception removes SHALL be left out without reordering the rest.

#### Scenario: Movie leaf
- **WHEN** the user opens the context menu on an unplayed movie that is not a favourite
- **THEN** the menu offers Play, Enqueue, Mark played, Add to Favourites, in that order

#### Scenario: TV season collection
- **WHEN** the user opens the context menu on a TV season with unplayed episodes
- **THEN** the menu offers Play All, Shuffle, Enqueue, Mark played, in that order

#### Scenario: TV series collection
- **WHEN** the user opens the context menu on a TV series that is not a favourite and has unplayed episodes
- **THEN** the menu offers Play All, Shuffle, Enqueue, Mark played, Add to Favourites, in that order

#### Scenario: Audiobookshelf podcast episode leaf
- **WHEN** the user opens the context menu on an unfinished Audiobookshelf podcast episode
- **THEN** the menu offers Play, Enqueue, Mark played, in that order

#### Scenario: Feeds multi-selection
- **WHEN** three Feeds entries are selected and the user opens the context menu
- **THEN** the menu offers Play, Shuffle, Enqueue, Mark played, Mark unplayed, in that order

### Requirement: Every painted library row resolves its own menu
A library row's menu SHALL target the item that row paints, whatever source
filled the list. This SHALL include rows in an Emby homevideos feed view and
rows shown in a destination's Latest mode.

#### Scenario: YouTube video row
- **WHEN** the user right-clicks a video row in an Emby homevideos feed view, such as a YouTube tab
- **THEN** the standard leaf menu opens for that video

#### Scenario: Latest row
- **WHEN** an Emby library is in Latest mode and the user presses the menu key on a row
- **THEN** the standard menu opens for the item that row shows

### Requirement: The played-state entry is labelled Played and follows state
Every played-state entry SHALL read "Mark played" or "Mark unplayed". No menu
SHALL say "Watched". A single-row menu SHALL offer only the entry that changes
the current state: Mark unplayed for a played or finished item, or a
collection with no unplayed children, and Mark played otherwise, including
in-progress items.

#### Scenario: Played movie
- **WHEN** the user opens the context menu on a played movie
- **THEN** the menu offers Mark unplayed and does not offer Mark played or any "Watched" entry

#### Scenario: Played feed entry
- **WHEN** the user opens the context menu on a played Feeds entry
- **THEN** the menu offers Mark unplayed and does not offer Mark played

#### Scenario: In-progress book
- **WHEN** the user opens the context menu on an Audiobookshelf book with a saved position that is not finished
- **THEN** the menu offers Mark played and does not offer Mark unplayed

### Requirement: Shuffle is offered only for collections and multi-selections
Shuffle SHALL appear only on a collection row, meaning a row with playable
items under it such as a series, season, album, artist, or folder, and on a
multi-selection. A leaf row SHALL NOT offer Shuffle. An Audiobookshelf book is
a leaf: its chapters are positions inside one queue item, not a collection of
items. This rule covers the Shuffle entry that replaces the queue. The Queue
list Shuffle entry (capability `queue-content-shuffle`) is a different entry:
it reorders the existing queue instead of replacing it, and it appears on every
Queue row.

A collection row's Shuffle SHALL start playback exactly as its Play All does,
on every screen that paints the row: it replaces the queue with the row's
playable items and starts the first one. The row's own library SHALL supply the
fetch and the route, never whichever destination a Client shows last, and a
screen whose destination names no library — Home, Feeds — SHALL still shuffle
the row. Enqueue SHALL NOT start playback and SHALL NOT replace the queue.

#### Scenario: Single book has no Shuffle
- **WHEN** the user opens the context menu on one Audiobookshelf book
- **THEN** the menu does not offer Shuffle

#### Scenario: A collection row's Shuffle plays from any screen
- **WHEN** the user chooses Shuffle on a BoxSet row the Home list paints
- **THEN** the queue is replaced with the BoxSet's playable items in random order and the first starts

#### Scenario: Audiobookshelf multi-selection shuffles
- **WHEN** two Audiobookshelf podcast episodes are selected and the user chooses Shuffle
- **THEN** the queue is replaced with both episodes in random order and the first starts

#### Scenario: Queue row offers the order toggle, not queue replacement
- **WHEN** the user opens the context menu on a Queue row
- **THEN** the menu offers the Queue list Shuffle entry, which reorders the existing queue
- **AND** the menu does not offer the Shuffle entry that replaces the queue

### Requirement: Music rows offer no played-state entry
Music tracks, albums, and artists SHALL NOT offer Mark played or Mark
Unplayed, either on a single row or in a multi-selection. mbv never resumes
music and ignores music played state everywhere, so the entry would have no
visible effect. This rule does not remove the favourites entry
(capability `emby-favourites`), which music items outside a Grouped Music
library offer.

#### Scenario: Album menu outside a Grouped Music library
- **WHEN** the user opens the context menu on a music album in a non-grouped music library
- **THEN** the menu offers Play All, Shuffle, Enqueue, Add to Favourites, and no played-state entry

#### Scenario: Album menu in a Grouped Music library
- **WHEN** the user opens the context menu on a music album of a Grouped Music library
- **THEN** the menu offers Play All, Shuffle, Enqueue, and no favourites entry

#### Scenario: Mixed multi-selection with a track
- **WHEN** a multi-selection holds a movie and a music track
- **THEN** the menu offers neither Mark played nor Mark unplayed

### Requirement: List-specific removals follow the standard entries
An entry that removes an item from the list it is shown in SHALL appear after
the standard entries. Continue Watching rows SHALL add Remove from Continue
Watching, and a removable multi-selection SHALL add Remove.

#### Scenario: Continue Watching row
- **WHEN** the user opens the context menu on an unplayed Continue Watching row
- **THEN** the menu offers Play, Enqueue, Mark played, Add to Favourites, then Remove from Continue Watching

#### Scenario: Continue Watching multi-selection
- **WHEN** two Continue Watching rows are selected and the user opens the context menu
- **THEN** Remove is the last entry, after Mark unplayed

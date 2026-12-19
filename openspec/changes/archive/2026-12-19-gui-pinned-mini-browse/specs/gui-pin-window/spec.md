# Spec Delta

## ADDED Requirements

### Requirement: The Mini browse shows a list in the Queue's place

In the Queue view, the Mini browse SHALL show the active destination's list in the Queue panel's place, at the Queue view's width. It SHALL paint no Library summary panel and no Hero. A row pick SHALL select the row and open nothing. Play, Enqueue, and the row menu SHALL act from the row. A pin SHALL start with the Queue showing.

#### Scenario: A list shows in the Queue's place

- **GIVEN** the pinned window shows the Queue view at 400 px with the Queue showing
- **WHEN** the user picks Shows in the destination dropdown
- **THEN** the Shows list shows in the Queue panel's place and the window stays 400 px wide
- **AND** no summary panel paints above the list

#### Scenario: A row pick opens no Hero

- **GIVEN** the Mini browse shows Movies
- **WHEN** the user picks a movie row
- **THEN** the row is selected and no Hero opens

#### Scenario: Enqueue keeps the list

- **GIVEN** the Mini browse shows Music
- **WHEN** the user enqueues an album from its row
- **THEN** the album appends to the queue and the Music list stays

### Requirement: The header browses in place in the Queue view

In the Queue view, a press on a destination in the header (a dropdown row, the Home icon, or the Playlists icon) SHALL make it active and show it in the Mini browse. While the Mini browse shows a destination, a press on that destination again or on the dropdown's Queue row SHALL show the Queue. No header press in the Queue view SHALL open the Full view.

#### Scenario: A dropdown row browses in place

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the user picks Music in the destination dropdown
- **THEN** Music becomes active and its list shows in the Mini browse
- **AND** the window does not open the Full view

#### Scenario: The Queue row shows the Queue

- **GIVEN** the Mini browse shows Music
- **WHEN** the user picks Queue in the destination dropdown
- **THEN** the Queue shows in the Queue view

#### Scenario: A second press shows the Queue

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user picks Shows in the destination dropdown again
- **THEN** the Queue shows in the Queue view

#### Scenario: Another destination keeps the Mini browse

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user picks Music in the destination dropdown
- **THEN** Music becomes active and its list shows in the Mini browse

#### Scenario: The Playlists icon browses in place

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the user presses the Playlists icon
- **THEN** the Playlists screen shows in the Queue panel's place and the window keeps its width
- **AND** a second press on the Playlists icon shows the Queue

### Requirement: The active tab closes the Full view

In the Full view, a press on the active destination's tab SHALL close the Full view, and a press on another tab SHALL make it active and keep the Full view.

#### Scenario: The active tab closes the Full view

- **GIVEN** the pinned window shows the Full view with Shows active
- **WHEN** the user presses the Shows tab
- **THEN** the window returns to the Queue view

#### Scenario: Another tab keeps the Full view

- **GIVEN** the pinned window shows the Full view with Shows active
- **WHEN** the user presses the Music tab
- **THEN** Music becomes active and the Full view stays

### Requirement: A play shows the Queue

When a user action in the Full view or in the Mini browse starts playback now, the window SHALL show the Queue in the Queue view after the Owner accepts the queue replacement, at most one time per action and for every output. Enqueue, a refused or cancelled play, and a remote-control Play SHALL NOT change the view or the Mini browse.

#### Scenario: Play from the Full view

- **GIVEN** the pinned window shows the Full view
- **WHEN** the user plays an album from the Library
- **THEN** playback starts and the window shows the Queue in the Queue view

#### Scenario: Play from the Mini browse

- **GIVEN** the Mini browse shows Movies
- **WHEN** the user plays a movie from its row
- **THEN** playback starts and the Queue shows in the Queue view

#### Scenario: Enqueue keeps the Full view

- **GIVEN** the pinned window shows the Full view
- **WHEN** the user enqueues an item
- **THEN** the item appends and the Full view stays

#### Scenario: A refused play keeps the Mini browse

- **GIVEN** the Mini browse shows Movies
- **WHEN** the user plays a movie and cancels the resume prompt
- **THEN** the Movies list stays

#### Scenario: A remote Play keeps the view

- **GIVEN** the pinned window shows the Full view or the Mini browse
- **WHEN** an Emby remote-control session sends a Play command that plays now
- **THEN** playback starts and the window keeps what it shows

### Requirement: The Queue view keeps its pick

The Queue view SHALL keep its pick, the Queue or the Mini browse, while the Full view or the rail shows. A close of the Full view that no play causes, and an expand from the rail, SHALL show that pick again, on the destination that is active then. A play SHALL set the pick to the Queue.

#### Scenario: The Full view closes to the Mini browse

- **GIVEN** the Mini browse shows Shows and the user drags the window out to the Full view
- **WHEN** the Full view closes because the user presses outside the window
- **THEN** the Queue view shows the Shows list in the Mini browse

#### Scenario: The Full view closes to the Queue

- **GIVEN** the Queue view shows the Queue and the user drags the window out to the Full view
- **WHEN** the user drags the window back in to the Queue view
- **THEN** the Queue view shows the Queue

#### Scenario: The rail expands to the Mini browse

- **GIVEN** the Mini browse shows Music
- **WHEN** the user presses `z` to collapse the window to the rail and then expands it
- **THEN** the Queue view shows the Music list in the Mini browse

## REMOVED Requirements

### Requirement: The header moves between the views

**Reason**: The header no longer opens the Full view. In the Queue view it browses in place.
**Migration**: See "The header browses in place in the Queue view". The inner-edge drag opens the Full view.

### Requirement: A play from the Full view returns to the Queue view

**Reason**: A play from the Mini browse now also shows the Queue.
**Migration**: See "A play shows the Queue".

## MODIFIED Requirements

### Requirement: A pinned window has a Queue view and a Full view

A pinned window SHALL show one of two views. The Queue view SHALL show the Queue panel alone or the Mini browse in its place, and the window width SHALL be the Queue column width: the rail width while the panel is collapsed, otherwise the Queue column's dragged or default width. The Full view SHALL show the Library and the Queue panel. A pin SHALL start in the Queue view with the Queue showing. The Queue view SHALL show the Queue panel alone also when the window showed the Library in the Mini arrangement before the pin, and an Unpin SHALL return to the panel that the window showed before the pin. The views SHALL take their widths from these rules and from no `[panel]` width key.

#### Scenario: Queue view width follows the Queue column

- **GIVEN** the user dragged the Queue column to 520 px in an earlier session
- **WHEN** the user pins the window
- **THEN** the window is 520 px wide and shows the Queue panel alone

#### Scenario: Pin from a Mini window that shows the Library

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Library shows in the Queue column's place
- **WHEN** the user pins the window
- **THEN** the pinned window shows the Queue panel alone
- **AND** an Unpin shows the Library again

#### Scenario: Unpin from the Mini browse

- **GIVEN** the window was not pinned and showed the Queue in the Mini arrangement, then the user pinned it and the Mini browse shows Shows
- **WHEN** the user presses Unpin
- **THEN** the window shows the Queue as before the pin

#### Scenario: Pinned width keys have no effect

- **GIVEN** `[panel] width = 300` and `width_expanded = 900`
- **WHEN** the user pins the window and opens the Full view
- **THEN** neither view takes its width from those keys

### Requirement: The Full view closes when the keyboard leaves the window

While the pinned window shows the Full view, a loss of the window's keyboard focus SHALL return it to the Queue view. A focus loss in the Queue view, in the Mini browse, or in the rail SHALL change nothing. A focus change that the GUI's own re-dock causes SHALL change no view.

#### Scenario: A click on a tiled window

- **GIVEN** the pinned window shows the Full view over a tiled window
- **WHEN** the user clicks the part of the tiled window that shows beside the panel
- **THEN** the pinned window returns to the Queue view

#### Scenario: A focus loss in the Queue view

- **GIVEN** the pinned window shows the Queue view
- **WHEN** the user clicks a tiled window
- **THEN** the pinned window keeps the Queue view

#### Scenario: A focus loss in the Mini browse

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user clicks a tiled window
- **THEN** the Shows list stays in the Mini browse

### Requirement: A pinned Queue view collapses to the rail

In a pinned window, the collapse toggle SHALL shrink the window to the rail width, and an expand SHALL restore the Queue column width that the window had before the collapse. The Full view SHALL return to the Queue view before it collapses. The collapse SHALL also apply while the Mini browse shows, and the rail SHALL show the Queue panel's rail. The global header SHALL NOT show while the pinned window is at the rail width.

#### Scenario: Collapse shrinks the window

- **GIVEN** the pinned window shows the Queue view at 400 px
- **WHEN** the user presses the footer's collapse control
- **THEN** the window shrinks to the rail width and shows the rail with no header

#### Scenario: Expand restores the width

- **GIVEN** the pinned window shows the rail and was 520 px wide before the collapse
- **WHEN** the user presses the rail's expand control
- **THEN** the window grows to 520 px and shows the Queue view

#### Scenario: Collapse from the Mini browse

- **GIVEN** the Mini browse shows Music at 400 px
- **WHEN** the user presses `z`
- **THEN** the window shrinks to the rail width and shows the rail with no header

### Requirement: The inner edge resizes the pinned window

The pinned window's edge away from the docked output edge SHALL be a resize handle in the Queue view and the Full view. A drag SHALL change the window width live. In the Queue view it SHALL set the Queue column width within that column's limits and save it as a divider drag does; a pull past the column's maximum width SHALL snap the window open to the Full view at the Full view width. In the Full view it SHALL set the Full view width; a pull in past the Full view's minimum width SHALL snap the window back to the Queue view at its saved width. After a snap, the rest of that drag SHALL change no width. The rail SHALL have no resize handle.

#### Scenario: Drag the Queue view wider

- **GIVEN** the pinned window is docked at the left edge in the Queue view at 400 px
- **WHEN** the user drags the window's right edge 100 px to the right
- **THEN** the window and the Queue column are 500 px wide, and the width is saved

#### Scenario: A pull past the maximum opens the Full view

- **GIVEN** the pinned window is docked at the left edge in the Queue view at the Queue column's maximum width
- **WHEN** the user keeps dragging the window's right edge to the right
- **THEN** the window snaps open to the Full view at the Full view width

#### Scenario: A pull in past the minimum closes the Full view

- **GIVEN** the pinned window is docked at the left edge in the Full view at its minimum width
- **WHEN** the user keeps dragging the window's right edge to the left
- **THEN** the window snaps back to the Queue view at its saved width

#### Scenario: The rail has no handle

- **GIVEN** the pinned window shows the rail
- **WHEN** the user presses and drags the rail's inner edge
- **THEN** the window width does not change

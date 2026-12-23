# gui-pin-window Specification

## Purpose

Lets the user dock the running GUI window at a side edge of the output as a pinned window beside the tiled windows, move it between its Queue view and its Full view with the mouse, and put it back as a normal window, all without a new process.

## Related

- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [ADR 0045: The GUI Hosts Pinwin in Its Own Process](../../../docs/adr/0045-the-gui-hosts-pinwin-in-its-own-process.md)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Client](../../../CONTEXT.md#client)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Tray](../../../CONTEXT.md#tray)
- [Owner action](../../../CONTEXT.md#owner-action)
- [Panel covering](../../../CONTEXT.md#panel-covering)
- [Pinned window](../../../CONTEXT.md#pinned-window)
- [Pinned surface](../../../CONTEXT.md#pinned-surface)
- [Queue view](../../../CONTEXT.md#queue-view)
- [Full view](../../../CONTEXT.md#full-view)
- [Mini browse](../../../CONTEXT.md#mini-browse)
- [Navigation rail](../../../CONTEXT.md#navigation-rail)
- [Panel host](../../../CONTEXT.md#panel-host)
- [Settings screen](../../../CONTEXT.md#settings-screen)
- [gui-navigation-rail](../gui-navigation-rail/spec.md)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [pin-swap](../pin-swap/spec.md)

## Requirements

### Requirement: The header offers Pin and Unpin

The global header SHALL show one pin control beside the Settings control whenever pinning is available. While the window is not pinned, a press SHALL pin it at the `[panel] side` edge. While the window is pinned, the control SHALL show as Unpin, and a press SHALL put the window back as a normal compositor window. The header SHALL show the control in every arrangement.

#### Scenario: Pin from a tiled window

- **GIVEN** the GUI window is a normal tiled window and `[panel] side` is `right`
- **WHEN** the user presses the pin control
- **THEN** the window docks at the right output edge in the Queue view
- **AND** the control shows as Unpin

#### Scenario: Unpin

- **GIVEN** the GUI window is pinned
- **WHEN** the user presses Unpin
- **THEN** the window opens as a normal compositor window and the control shows as Pin

### Requirement: Pinning is available only with a layer-shell host

Pinning SHALL be available only when the GUI runs on a Wayland session whose compositor offers layer-shell and the GUI's panel host started. Otherwise the header SHALL show no pin control, and the GUI SHALL work as a normal window. A failed host start SHALL be logged once and SHALL show no toast.

#### Scenario: X11 session

- **WHEN** the GUI starts on an X11 session
- **THEN** the header shows no pin control and the window works as before

#### Scenario: No layer-shell

- **WHEN** the GUI starts on a Wayland compositor without layer-shell
- **THEN** the header shows no pin control and one warning is logged

### Requirement: Pin and Unpin keep the window state

Pin and Unpin SHALL keep the window's state: the active destination, the picked item, the scroll positions, the open overlays, the Queue panel's toggles, and the Library interaction state. Playback SHALL continue without a pause. The GUI SHALL NOT start a new process or attach to the Owner again.

#### Scenario: Pin while playing

- **GIVEN** an item plays and Music shows a picked album
- **WHEN** the user pins the window and then opens the Full view
- **THEN** playback continues without a pause and Music shows the same picked album

#### Scenario: Unpin keeps the Owner link

- **GIVEN** the GUI window is pinned and attached to the Owner process
- **WHEN** the user presses Unpin
- **THEN** the window stays attached to the same Owner connection and no new Client attaches

### Requirement: A refused pin leaves the window as it was

When the panel host refuses a pin, for example because the layout leaves the output no width, the window SHALL stay a normal window and a warning toast SHALL name the reason.

#### Scenario: Gutters leave no width

- **GIVEN** the `[panel]` gutters leave the output no width for a panel
- **WHEN** the user presses the pin control
- **THEN** the window stays a normal window and a warning toast names the reason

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

### Requirement: The Full view width is learned

The Full view SHALL first open at the Queue column width plus the Wide arrangement's minimum Library column width. A drag on the window's inner edge in the Full view SHALL set the Full view width, and the GUI SHALL save it and use it for each later Full view, also after a relaunch. Reset UI State SHALL drop the saved Full view width.

#### Scenario: First Full view is Wide

- **GIVEN** no Full view width is saved and the output is tall enough for Wide
- **WHEN** the user opens the Full view
- **THEN** the Library shows the Hero pane beside the list

#### Scenario: A dragged Full view width is kept

- **GIVEN** the user dragged the Full view to 1500 px
- **WHEN** the user returns to the Queue view and opens the Full view again, in this or a later session
- **THEN** the Full view is 1500 px wide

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

### Requirement: The covering follows the view

The pinned Queue view SHALL reserve a strip beside it so that the tiled windows move aside while `[panel] reserve` is on, and SHALL draw over the tiled windows while it is off. The Full view SHALL always draw over the tiled windows and hold the strip that the Queue view reserved, so a change between the views moves no tiled window.

#### Scenario: Open the Full view

- **GIVEN** `[panel] reserve` is on and the pinned window shows the Queue view
- **WHEN** the user opens the Full view
- **THEN** the window covers the tiled windows and no tiled window moves

#### Scenario: Reserve off

- **GIVEN** `[panel] reserve` is off
- **WHEN** the user pins the window
- **THEN** the window draws over the tiled windows and no tiled window moves

### Requirement: The pinned window docks at the configured side

The pinned window SHALL dock at the `[panel] side` edge, left or right, with the `[panel]` gutters. The GUI's column order SHALL NOT change with the side. A view change and a collapse SHALL animate when the window docks at the right edge and SHALL apply in one step when it docks at the left edge.

#### Scenario: Left dock keeps the column order

- **GIVEN** `[panel] side` is `left`
- **WHEN** the pinned window opens the Full view
- **THEN** the Queue panel is at the output's left edge and the Library is to its right

#### Scenario: Left dock changes in one step

- **GIVEN** `[panel] side` is `left` and the pinned window shows the Queue view
- **WHEN** the user opens the Full view
- **THEN** the window takes the Full view width in one step with no animation

### Requirement: The pinned state persists across launches

At an orderly exit the GUI SHALL save whether its window was pinned. At start, when the saved state is pinned and pinning is available, the first window SHALL open pinned in the Queue view. When pinning is not available, the window SHALL open as a normal window and the saved state SHALL stay as it was.

#### Scenario: Start pinned

- **GIVEN** the GUI exited while pinned
- **WHEN** the user starts the GUI again on the same session
- **THEN** the window opens pinned in the Queue view

#### Scenario: Start on X11 after a pinned exit

- **GIVEN** the GUI exited while pinned on Wayland
- **WHEN** the user starts the GUI on an X11 session
- **THEN** the window opens as a normal window

### Requirement: Panel settings apply live while pinned

While the window is pinned, a change to Side, Reserve space, or a gutter SHALL apply to the running window and SHALL be saved only when the panel host accepts it. A refused change SHALL show a warning toast with the reason and save nothing. Disabling Reserve space SHALL release any held strip immediately in either view. Enabling Reserve space in the Full view SHALL be saved and apply at the next Queue view. An accent change SHALL be saved and apply at the next pin, with a neutral toast that says so.

#### Scenario: Side change while pinned

- **GIVEN** the pinned window is docked at the right edge
- **WHEN** the user changes Side to left in the Settings screen
- **THEN** the window moves to the left edge and the value is saved

#### Scenario: Disable Reserve space while pinned

- **GIVEN** the pinned window holds a reserved strip
- **WHEN** the user turns Reserve space off in the Settings screen
- **THEN** the reserved strip is released immediately, tiled windows reclaim the space, and the value is saved

#### Scenario: Refused gutter

- **GIVEN** the window is pinned
- **WHEN** the user steps a gutter to a value that leaves the output no width
- **THEN** a warning toast names the reason, the window does not change, and the value is not saved

#### Scenario: Accent change while pinned

- **GIVEN** the window is pinned
- **WHEN** the user turns the accent off
- **THEN** the value is saved, the window does not change, and a neutral toast says it applies at the next pin

### Requirement: The pinned GUI window supersedes the TUI pin for the Tray

The pinned GUI window SHALL be the pin the Tray manages. The Tray's Pin and Unpin item SHALL pin and unpin the GUI window: while a pinned GUI window is attached, the menu shows **Unpin** and choosing it unpins that window; while a GUI window is attached unpinned, the menu shows **Pin** and choosing it pins that window. The Tray SHALL NOT launch `mbv-tui` for a GUI window, in either direction. With no GUI window attached and no pinned TUI panel attached, **Pin** SHALL start the GUI window already pinned. A pinned TUI panel that is attached on its own keeps its existing **Unpin** swap back to a terminal (pin-swap "Unpin replaces the pinned Client with a terminal Client"). The Tray's left click and `mbv --toggle` act on the pinned window as "The pinned window hides and shows" states. The GUI SHALL need no `pinwin` program at run time.

#### Scenario: Tray Unpin with a pinned GUI attached

- **GIVEN** a pinned GUI window is attached to the Owner process
- **WHEN** the user opens the Tray menu
- **THEN** the menu shows **Unpin** and no **Pin** item
- **WHEN** the user chooses **Unpin**
- **THEN** the window opens as a normal window, stays attached to the same Owner connection, and no `mbv-tui` process starts

#### Scenario: Tray Pin with an unpinned GUI attached

- **GIVEN** a GUI window is attached to the Owner process and is not pinned
- **WHEN** the user chooses **Pin** in the Tray menu
- **THEN** the same window docks at the `[panel] side` edge, and no `mbv-tui` process starts

#### Scenario: Tray Pin with no GUI window attached

- **GIVEN** no GUI window is attached and no pinned TUI panel is attached
- **WHEN** the user chooses **Pin** in the Tray menu
- **THEN** the Owner process starts a GUI window that opens pinned, and no `mbv-tui` process starts

#### Scenario: A pinned GUI window that reports pinned shows Unpin

- **GIVEN** a GUI window attached over the local transport reports that it is pinned
- **WHEN** the menu opens
- **THEN** the menu shows **Unpin**, the same as for a pinned TUI panel

#### Scenario: mbv-tui --toggle with only a pinned GUI

- **GIVEN** only a pinned GUI window is open and no pinwin panel named `mbv` runs
- **WHEN** the user runs `mbv-tui --toggle`
- **THEN** the GUI window does not change, and the command reports pinwin's reason and exits with status 1

#### Scenario: No pinwin program installed

- **GIVEN** the `pinwin` program is not installed
- **WHEN** the user pins the GUI window on a compositor with layer-shell
- **THEN** the window docks

### Requirement: The pinned window hides and shows

The `mbv` program SHALL accept `--toggle`, which asks the running Owner process to hide the newest pinned surface if it is shown, or to show it if it is hidden, and exits with status 0. The newest pinned surface SHALL be the most recently attached Client that has a pinned GUI window or a TUI pinned panel. `mbv --toggle` SHALL NOT start the Owner process, a window, or a panel. When no Owner process runs or no pinned surface is open, it SHALL report the reason (stderr on a terminal, otherwise a desktop notification) and exit with status 1. A Tray left click SHALL ask for the same toggle, and a failed request from the Tray SHALL do nothing.

#### Scenario: Hide from a compositor key

- **GIVEN** the GUI window is pinned and shown in the Queue view with `[panel] reserve` on
- **WHEN** the user presses a compositor key bound to `mbv --toggle`
- **THEN** the window hides, the tiled windows take back the reserved strip, playback continues, and the process exits with status 0

#### Scenario: The key toggles a TUI pinned panel

- **GIVEN** the newest pinned surface is a TUI pinned panel
- **WHEN** the user runs `mbv --toggle`
- **THEN** the TUI pinned panel hides or shows as it does for `mbv-tui --toggle`

#### Scenario: Unpinned window

- **GIVEN** the GUI window is open but not pinned, and no TUI pinned panel runs
- **WHEN** the user runs `mbv --toggle` in a terminal
- **THEN** one line says that no pinned mbv window is open, the window does not change, and the process exits with status 1

#### Scenario: Nothing running from a key

- **GIVEN** no Owner process runs
- **WHEN** a compositor key runs `mbv --toggle`
- **THEN** a desktop notification gives the reason, and no Owner process, window, or panel starts

#### Scenario: Toggle from the Tray

- **GIVEN** a pinned GUI window is the newest pinned surface
- **WHEN** the user left-clicks the Tray icon
- **THEN** the window hides or shows as it does for `mbv --toggle`

### Requirement: A hidden pinned window keeps its state

A hide SHALL release the reserved strip and give up the keyboard. Playback SHALL continue. A show SHALL map the window again in the Queue view at the Queue view's width, give the reserved strip back, and take the keyboard. Hiding and showing SHALL keep the window state as Pin and Unpin keep it. The hidden state SHALL NOT be saved: a Pin, an Unpin, and a pinned start SHALL show the window.

#### Scenario: Show from a compositor key

- **GIVEN** the pinned GUI window is hidden
- **WHEN** the user presses the same key
- **THEN** the window shows in the Queue view at the same width, with its state as it was, and takes the keyboard

#### Scenario: Hide from the Full view

- **GIVEN** the pinned GUI window is shown in the Full view
- **WHEN** the user hides it and then shows it
- **THEN** the window shows in the Queue view

#### Scenario: A pinned start shows the window

- **GIVEN** the GUI window was hidden when the GUI exited while pinned
- **WHEN** the GUI starts again
- **THEN** the window opens pinned and shown

### Requirement: A pinned window can be closed

A pinned window SHALL show a Close control beside the Pin and Unpin control. A press SHALL close the window and quit the GUI, as the window's own close does. An unpinned window SHALL show no Close control, because the compositor provides one.

#### Scenario: Close a pinned window

- **GIVEN** the GUI window is pinned
- **WHEN** the user presses the Close control
- **THEN** the window closes and the GUI quits

### Requirement: The Mini browse shows a list in the Queue's place

In the Queue view, the Mini browse SHALL show the active destination's list in the Queue panel's place, at the Queue view's width, beside the navigation rail. It SHALL paint no Library summary panel and no Hero. A row pick SHALL select the row and open nothing. Play, Enqueue, and the row menu SHALL act from the row. A pin SHALL start with the Queue showing.

#### Scenario: A list shows in the Queue's place

- **GIVEN** the pinned window shows the Queue view at 400 px with the Queue showing
- **WHEN** the user presses Shows in the navigation rail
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

### Requirement: A section press browses in place in the Queue view

In the Queue view, a press on a section of the navigation rail other than Queue, or on the header's Home icon, SHALL make it active and show it in the Mini browse. While the Mini browse shows a destination, a press on that destination again or on the rail's Queue section SHALL show the Queue. No header or rail press in the Queue view SHALL open the Full view.

#### Scenario: A rail section browses in place

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the user presses Music in the navigation rail
- **THEN** Music becomes active and its list shows in the Mini browse
- **AND** the window does not open the Full view

#### Scenario: The Queue section shows the Queue

- **GIVEN** the Mini browse shows Music
- **WHEN** the user presses Queue in the navigation rail
- **THEN** the Queue shows in the Queue view

#### Scenario: A second press shows the Queue

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user presses Shows in the navigation rail again
- **THEN** the Queue shows in the Queue view

#### Scenario: Another destination keeps the Mini browse

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user presses Music in the navigation rail
- **THEN** Music becomes active and its list shows in the Mini browse

#### Scenario: The Playlists section browses in place

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the user presses Playlists in the navigation rail
- **THEN** the Playlists screen shows in the Queue panel's place and the window keeps its width
- **AND** a second press on Playlists shows the Queue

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

#### Scenario: Shuffle from the Mini browse

- **GIVEN** the Mini browse shows Home
- **WHEN** the user shuffles a BoxSet row from its row menu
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

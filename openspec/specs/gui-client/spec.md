# gui-client Specification

## Purpose
Defines the GUI Client: a Client that presents mbv in a native desktop window. It is a Client of the per-user Owner process.

## Related

- [ADR 0023: One Central Keyboard Router](../../../docs/adr/0023-one-central-keyboard-router.md)
- [ADR 0051: Wide Hero Pane Sits Right Of The List](../../../docs/adr/0051-wide-hero-pane-sits-right-of-the-list.md)
- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [ADR 0038: The GUI Window Receives Change-Driven Sections](../../../docs/adr/0038-gui-window-receives-change-driven-sections.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [ADR 0040: The GUI Key Target Follows the Pointer](../../../docs/adr/0040-gui-key-target-follows-the-pointer.md)
- [ADR 0043: The Clients Are Separate Crates Over One Client Core](../../../docs/adr/0043-clients-are-separate-crates-over-one-client-core.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Service](../../../CONTEXT.md#service)
- [Service mark](../../../CONTEXT.md#service-mark)
- [Owner program](../../../CONTEXT.md#owner-program)
- [Owner process](../../../CONTEXT.md#owner-process)
- [mpv child process](../../../CONTEXT.md#mpv-child-process)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Client](../../../CONTEXT.md#client)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Client core](../../../CONTEXT.md#client-core)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Attach](../../../CONTEXT.md#attach)
- [Queue slot](../../../CONTEXT.md#queue-slot)
- [Bound](../../../CONTEXT.md#bound)
- [Playhead](../../../CONTEXT.md#playhead)
- [Viewport anchor](../../../CONTEXT.md#viewport-anchor)
- [Wheel step](../../../CONTEXT.md#wheel-step)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Mark](../../../CONTEXT.md#mark)
- [List drag](../../../CONTEXT.md#list-drag)
- [Drop target](../../../CONTEXT.md#drop-target)
- [Insertion position](../../../CONTEXT.md#insertion-position)
- [Region mark](../../../CONTEXT.md#region-mark)
- [Upcoming premiere](../../../CONTEXT.md#upcoming-premiere)
- [Favourite](../../../CONTEXT.md#favourite)
- [Tab selection](../../../CONTEXT.md#tab-selection)
- [Recently added](../../../CONTEXT.md#recently-added)
- [Breakpoint class](../../../CONTEXT.md#breakpoint-class)
- [Panel](../../../CONTEXT.md#panel)
- [Pointer target](../../../CONTEXT.md#pointer-target)
- [Pinned window](../../../CONTEXT.md#pinned-window)
- [Queue view](../../../CONTEXT.md#queue-view)
- [Mini browse](../../../CONTEXT.md#mini-browse)
- [Navigation rail](../../../CONTEXT.md#navigation-rail)
- [Full view](../../../CONTEXT.md#full-view)
- [Queue list](../../../CONTEXT.md#queue-list)
- [Library panel](../../../CONTEXT.md#library-panel)
- [GUI Library panel](../../../CONTEXT.md#gui-library-panel)
- [Settings screen](../../../CONTEXT.md#settings-screen)
- [Settings row](../../../CONTEXT.md#settings-row)
- [Collection dropdown](../../../CONTEXT.md#collection-dropdown)
- [Collection row](../../../CONTEXT.md#collection-row)
- [Pinned row](../../../CONTEXT.md#pinned-row)
- [Selector row](../../../CONTEXT.md#selector-row)
- [Letter rail](../../../CONTEXT.md#letter-rail)
- [Library Status bar](../../../CONTEXT.md#library-status-bar)
- [Library Hero overlay](../../../CONTEXT.md#library-hero-overlay)
- [List sort](../../../CONTEXT.md#list-sort)
- [List layout](../../../CONTEXT.md#list-layout)
- [Library list](../../../CONTEXT.md#library-list)
- [Tree list](../../../CONTEXT.md#tree-list)
- [Shows section row](../../../CONTEXT.md#shows-section-row)
- [Hero meta line](../../../CONTEXT.md#hero-meta-line)
- [Branch swatch (GUI)](../../../CONTEXT.md#branch-swatch-gui)
- [Leaf well (GUI)](../../../CONTEXT.md#leaf-well-gui)
- [Artist page](../../../CONTEXT.md#artist-page)
- [Album header](../../../CONTEXT.md#album-header)
- [Hero pane](../../../CONTEXT.md#hero-pane)
- [Keyboard Router](../../../CONTEXT.md#keyboard-router)
- [Window section](../../../CONTEXT.md#window-section)
- [Section batch](../../../CONTEXT.md#section-batch)
- [Playhead anchor](../../../CONTEXT.md#playhead-anchor)
- [Workspace](../../../CONTEXT.md#workspace)
- [Workspace list](../../../CONTEXT.md#workspace-list)
- [Audiobookshelf library](../../../CONTEXT.md#audiobookshelf-library)
- [Podcast](../../../CONTEXT.md#podcast)
- [Emby homevideos feed view](../../../CONTEXT.md#emby-homevideos-feed-view)
- [Feeds Service / Feeds tab](../../../CONTEXT.md#feeds-service--feeds-tab)
- [FeedSubscription](../../../CONTEXT.md#feedsubscription)
- [Feed platform](../../../CONTEXT.md#feed-platform)
- [Library summary panel](../../../CONTEXT.md#library-summary-panel)
- [Library playback panel](../../../CONTEXT.md#library-playback-panel)
- [Group heading](../../../CONTEXT.md#group-heading)
- [Structural row](../../../CONTEXT.md#structural-row)
- [Management Service](../../../CONTEXT.md#management-service)
- [daemon-disconnect-handling](../daemon-disconnect-handling/spec.md)
- [emby-favourites](../emby-favourites/spec.md)
- [gui-drag-and-drop](../gui-drag-and-drop/spec.md)
- [gui-library-summary-panel](../gui-library-summary-panel/spec.md)
- [gui-library-layouts](../gui-library-layouts/spec.md)
- [gui-navigation-rail](../gui-navigation-rail/spec.md)
- [gui-pin-window](../gui-pin-window/spec.md)
- [gui-queue-chooser](../gui-queue-chooser/spec.md)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [gui-toasts](../gui-toasts/spec.md)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)
- [item-library-navigation](../item-library-navigation/spec.md)
- [library-row-artwork](../library-row-artwork/spec.md)
- [queue-playback-panel](../queue-playback-panel/spec.md)
- [service-enablement](../service-enablement/spec.md)
- [23 A freely scrolled viewport re-anchors only through the origin-carrying operation vocabulary](../../../docs/invariants/23-viewport-re-anchor.md)
- [30 Shared UI is never bent to fit a consumer](../../../docs/invariants/30-shared-ui-is-never-bent-to-fit-a-consumer.md)
- [32 A section mark covers every source that can change the section](../../../docs/invariants/32-section-marks-cover-their-sources.md)
- [33 A click never costs the window its keyboard](../../../docs/invariants/33-window-keyboard-survives-a-click.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)
- [gui-ebook-reader](../gui-ebook-reader/spec.md)

## Requirements

### Requirement: The GUI Client is one native program

mbv SHALL ship the GUI Client as the `mbv` program, the default app. The `mbv` program SHALL load and link no terminal UI library. The GUI Client SHALL run no web engine process and no script engine.

#### Scenario: The GUI Client starts on its own

- **WHEN** the user starts the GUI Client program
- **THEN** it opens one native window and presents mbv in it without a terminal

#### Scenario: The GUI Client is one process

- **WHEN** the GUI Client window is open
- **THEN** the GUI Client runs as one process with no web engine child process

### Requirement: The GUI program ships beside the Owner program

Every release artifact (the tarball, the `.deb`, and the Arch packages) SHALL install the `mbv` program beside the `mbv-owner` program, and SHALL declare the Vulkan loader and fontconfig runtime dependencies. No artifact SHALL declare a WebKitGTK dependency. The GUI Client finds and starts its Owner from the sibling `mbv-owner` program, and the ctrl protocol version handshake refuses a mismatched pair, so both programs SHALL come from one build. The installed desktop entry SHALL start `mbv` with no terminal and SHALL set `StartupWMClass` to the window's app id.

#### Scenario: A package installs both programs

- **WHEN** the tarball, the `.deb`, or an Arch package is installed
- **THEN** `mbv` and `mbv-owner` are installed in the same directory

#### Scenario: A package declares the render stack

- **WHEN** the `.deb` or an Arch package is inspected
- **THEN** it depends on the Vulkan loader and fontconfig
- **AND** it does not depend on WebKitGTK

#### Scenario: The desktop entry opens the window

- **WHEN** the user starts mbv from the desktop launcher
- **THEN** the GUI Client opens and no terminal window opens

### Requirement: The GUI Client attaches to the Owner process as a Client

The GUI Client SHALL be a Client of the Owner process. It SHALL find, start, and attach to the Owner process by the rules of `owner-program`. It SHALL NOT hold the owner lock. It SHALL NOT become a Player owner. When the Owner process exits, the GUI Client SHALL follow `daemon-disconnect-handling`: an announced shutdown SHALL end the run, and an unannounced connection loss SHALL present the recovery dialog.

#### Scenario: No Owner process is running

- **WHEN** the GUI Client starts and no Owner process is running
- **THEN** the GUI Client starts the Owner process from the `mbv-owner` program and attaches to it

#### Scenario: Stay-alive is disabled and another Client is attached

- **GIVEN** Stay-alive is disabled and another Client is attached
- **WHEN** the GUI Client starts and the Owner refuses its attach
- **THEN** the GUI Client opens no window and exits with a failure status
- **AND** it reports the Owner's explanation

#### Scenario: The Owner process speaks an incompatible ctrl protocol version

- **GIVEN** a running Owner process whose ctrl protocol version is incompatible with the GUI Client's
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window, leaves that Owner process running, and exits with a failure status
- **AND** it reports the attach failure

#### Scenario: Unannounced Owner loss presents the recovery dialog

- **GIVEN** the GUI Client is attached to the Owner process
- **WHEN** the connection closes with no announced shutdown
- **THEN** the window shows the recovery dialog with the last playing title, the daemon log path, and the Restart and resume, Restart, don't resume, and Quit choices, each on its key
- **AND** no other key and no press outside the dialog answers it, and the GUI Client does not exit on its own

### Requirement: The Owner process owns every playback run

The GUI Client SHALL send playback and queue requests to the Owner process over ctrl, and SHALL start no playback run on its own. A local video SHALL play in the window of the mpv child process, unless the user turned the window video route on. Then the GUI Client SHALL host the run's mpv core in its window, as `window-video-route` states, and the Owner process SHALL still own the run.

#### Scenario: Video plays with the window video route off

- **GIVEN** the window video route is off
- **WHEN** the user plays a video item from the GUI Client
- **THEN** the Owner process plays it in the mpv child process window
- **AND** the GUI Client window does not show the video

### Requirement: The first GUI slice presents the player panel of the design canvas

The GUI Client SHALL present one player panel whose content, arrangement, and states follow the design canvas. The window SHALL show the top bar as one global header across the full window width, above the Library panel and the Queue column, in every arrangement; the Settings screen SHALL show no global header. The panel SHALL show no header row above its artwork: the artwork SHALL be the panel's topmost content, directly under the global header. The footer line SHALL show the playback-target chooser and the collapse control at its left edge. The GUI Client SHALL paint no now-playing status word on any surface. No GUI surface SHALL show the prefix-armed state. No status line SHALL show toasts: they show as floating cards (`gui-toasts`). The footer line SHALL show the total time of the shown queue and, while rows are marked, the total time of the marked rows. A surface, or a Library destination, that the GUI Client does not yet present SHALL be absent, with no stub and no placeholder: the top bar carries only the destination tabs that the GUI Client presents, and the Search control only once Search is presented.

#### Scenario: The queue has slots

- **GIVEN** the Owner process holds a Bound queue with slots
- **WHEN** the GUI Client window is open
- **THEN** the expanded panel shows, from top to bottom, the artwork with its overlays, the title, the queue header, the queue rows, and a footer line
- **AND** the footer line's left shows the playback target with a chooser and the collapse control
- **AND** the artwork shows the active item, with the track chips at its top left, the season and episode badge at its top right, and the player controls at its bottom
- **AND** the player controls have two rows: the scrubber alone across the full width, and under it play/pause, previous, back 10 s, forward 30 s, and next at the left and the elapsed and remaining clocks at the right
- **AND** the queue lists the slots in canonical order, marks the start slot, and numbers every row with its 1-based position in the queue

#### Scenario: The Status bar projection holds a toast

- **WHEN** a toast is presented
- **THEN** the GUI Client shows it as a floating card, and the footer line does not show it

#### Scenario: The prefix is armed while a toast shows

- **GIVEN** a toast shows
- **WHEN** the user arms prefix mode
- **THEN** the toast card stays, and the footer line does not show the armed state

#### Scenario: The prefix is armed

- **WHEN** the user arms prefix mode
- **THEN** no surface shows the armed state, and the next chord resolves in the prefix namespace

#### Scenario: The queue is empty

- **GIVEN** the Owner process holds an empty queue
- **WHEN** the GUI Client window is open
- **THEN** the panel shows an empty-queue state in the type, colour, and spacing of the canvas

#### Scenario: A surface is not yet ported

- **WHEN** the user presses a key bound to a surface that the GUI Client does not present
- **THEN** no surface opens and no placeholder appears

#### Scenario: A destination is not yet presented

- **GIVEN** the GUI Client presents only the Music destination
- **WHEN** the top bar paints
- **THEN** it shows no tab for another destination, and a digit key for one opens nothing

#### Scenario: The artwork has a still slot

- **WHEN** the expanded panel paints the artwork of the active item
- **THEN** a loaded image fills the panel's width and takes its height from the artwork's aspect
- **AND** no placeholder image and no source caption paint
- **AND** the season and episode badge sits at the top right of the artwork

#### Scenario: The footer paints the queue's source text

- **WHEN** the expanded panel paints the footer line
- **THEN** the left line shows the playback-target chooser and the collapse control, then the queue's existing source text — the playlist text the frame carries — without a leading icon, the right line shows the shown queue's total time, and the line uses the canvas footer's type and border
- **AND** the footer shows no Player-owner label and no liveness dot
- **AND** the autosave and dirty states still paint in the footer line when they are active and the Library panel does not show

#### Scenario: The footer's target chooser opens above the band

- **WHEN** the user presses the playback-target control in the footer line
- **THEN** the chooser's popover opens above the footer band, anchored to the pressed control, and lists the live choice list with the attached output marked
- **AND** Esc and a press outside the popover close it

#### Scenario: No now-playing status word paints

- **WHEN** the window paints at any playback state
- **THEN** no surface paints a now-playing status word

#### Scenario: The footer totals the marked rows

- **GIVEN** three rows of the shown queue are marked
- **WHEN** the footer line paints
- **THEN** it shows the total time of the three marked rows beside the total time of the queue

#### Scenario: No row is marked

- **WHEN** no row of the shown queue is marked
- **THEN** the footer shows only the total time of the queue

#### Scenario: A runtime is unknown

- **GIVEN** the shown queue holds a slot whose runtime is unknown
- **WHEN** the footer line paints
- **THEN** the total shows the sum of the known runtimes and marks it as a lower bound

#### Scenario: The filter narrows the rows

- **GIVEN** the Queue filter narrows the shown queue
- **WHEN** the footer line paints
- **THEN** the total time still covers every slot of the shown queue

#### Scenario: The header spans both columns

- **GIVEN** the Library panel and the Queue column show, or the Queue column is collapsed to its rail
- **WHEN** the window paints
- **THEN** the top bar spans the full window width, and the Library column and the Queue column or its rail start below it

#### Scenario: The Settings screen shows

- **WHEN** the Settings screen shows
- **THEN** no global header paints

### Requirement: The player controls overlay the artwork

In the expanded panel, the player controls SHALL paint over the bottom of the artwork and SHALL take no more than one third of the artwork's height. The controls SHALL scale down with the artwork's height to stay inside that limit. The track chips and the season and episode badge SHALL paint over the top of the artwork. A press on a control over the artwork SHALL act on that control, not on the artwork.

#### Scenario: A short image scales the controls

- **GIVEN** the artwork's height is less than three times the controls' full height
- **WHEN** the expanded panel paints
- **THEN** the controls scale down so that they take no more than one third of the artwork's height

#### Scenario: A press lands on a control over the artwork

- **WHEN** the user presses play/pause over the artwork
- **THEN** the play/pause request runs and the artwork's own press does not

#### Scenario: A track popover opens over the artwork

- **WHEN** the user opens the audio popover from its chip at the top of the artwork
- **THEN** the popover paints in full, also where it reaches past the bottom of the artwork

### Requirement: The player controls auto-hide when the user turns it on

The player controls over the artwork SHALL show at all times by default. A right-click on the expanded panel's artwork or controls SHALL open the panel's context menu at the pointer, whose single auto-hide entry SHALL turn auto-hide on and off and close the menu with the choice; Esc SHALL close the menu with no toggle, and a press outside the menu SHALL close it. With auto-hide on, the controls SHALL hide while an item plays and the pointer is not over the artwork, and SHALL show while the pointer is over the artwork and while the playback is paused. Auto-hide SHALL NOT hide the track chips or the badge. The choice SHALL persist across launches.

#### Scenario: The user opens the panel's menu

- **WHEN** the user right-clicks the expanded panel
- **THEN** the panel's context menu opens at the pointer, and its auto-hide entry carries the check the current setting holds

#### Scenario: The user toggles auto-hide from the menu

- **WHEN** the user presses the menu's auto-hide entry, or presses Enter while the menu is open
- **THEN** auto-hide flips, the choice persists across launches, and the menu closes with the choice

#### Scenario: Auto-hide is off

- **GIVEN** auto-hide is off
- **WHEN** an item plays and the pointer is away from the artwork
- **THEN** the player controls show

#### Scenario: Auto-hide hides the controls during playback

- **GIVEN** auto-hide is on
- **WHEN** an item plays and the pointer is away from the artwork
- **THEN** the player controls are hidden and the track chips and the badge still show

#### Scenario: The pointer comes over the artwork

- **GIVEN** auto-hide is on and an item plays
- **WHEN** the pointer moves over the artwork
- **THEN** the player controls show

#### Scenario: The playback is paused

- **GIVEN** auto-hide is on
- **WHEN** the playback is paused and the pointer is away from the artwork
- **THEN** the player controls show

#### Scenario: The choice persists

- **GIVEN** the user turned auto-hide on
- **WHEN** the GUI Client starts again
- **THEN** auto-hide is on

### Requirement: The player panel without an image shows the player alone

When the active item has no image, the expanded panel SHALL paint no artwork box. Under the global header it SHALL show the track chips and the badge on one line, then the player controls, then the title. The player controls SHALL always show in that case, whatever the auto-hide setting, and the panel's right-click menu SHALL still carry the auto-hide entry and its setting.

#### Scenario: The item has no image

- **GIVEN** the active item has no image
- **WHEN** the expanded panel paints
- **THEN** no artwork box and no placeholder paint, and the track chips and badge line, the player controls, and the title paint in that order under the global header

#### Scenario: Auto-hide is on and the item has no image

- **GIVEN** auto-hide is on and the active item has no image
- **WHEN** an item plays and the pointer is away from the panel
- **THEN** the player controls show, and the panel's menu entry still marks auto-hide on

### Requirement: The stopped player shows no control row

While nothing plays — no item loaded by the player, whether the shown queue is the local Client's, a peer's, or empty — the player panel SHALL paint no playback block in any layout: no scrubber, no transport, no clocks, no artwork, and no title, in the expanded panel, in the compact strip, in the Mini view, in the pinned Queue view, and at every window width. The queue SHALL take the rows the block would hold. A loaded item that is paused SHALL keep the block.

#### Scenario: A stopped player paints no block

- **GIVEN** the player holds no item while the shown local queue holds slots
- **WHEN** the player panel paints
- **THEN** no scrubber, no transport, no clocks, no artwork, and no title paint
- **AND** the queue takes the rows the block would hold

#### Scenario: A paused item keeps the block

- **GIVEN** the player holds an item and playback is paused
- **WHEN** the player panel paints
- **THEN** the scrubber, the transport, the clocks, the artwork, and the title paint

#### Scenario: A shown peer queue is stopped

- **GIVEN** the shown queue is a peer's queue and nothing plays
- **WHEN** the player panel paints
- **THEN** the panel paints no playback block

#### Scenario: An empty shown local queue is stopped

- **GIVEN** a shown local queue holds no slots and nothing plays
- **WHEN** the player panel paints
- **THEN** the panel paints no playback block

### Requirement: GUI keys resolve through the one keyboard router

For every action that the player panel and the Status bar present, each key chord SHALL resolve through the Client core's keyboard router with the `[keys]` configuration. The key hints that the canvas shows for them are the default bindings. The canvas chords `z` (collapse), `q` (queue fold), and `c` (cycle subtitle) bind in a GUI-only key context. The Library panel's keys are GUI keys that the requirement "The Library keys act on the hovered row" defines; a key that the Library panel does not take SHALL reach the keyboard router.

#### Scenario: A configured binding is used

- **GIVEN** the user rebinds a queue action in `[keys]`
- **WHEN** the user presses the new chord in the GUI Client
- **THEN** the GUI Client runs that queue action

#### Scenario: Prefix mode

- **WHEN** the user arms prefix mode in the GUI Client
- **THEN** the next chord resolves in the prefix namespace
- **AND** no GUI surface shows the armed state

### Requirement: Keys go to the pointer target

The GUI Client SHALL hold no Panel focus. At each key press it SHALL find the key's target under the pointer: a Library row, the Library column, or the Queue list box (its header, rows, and footer). A key that the target does not take SHALL go to the keyboard router. With no target, only the global chords SHALL act. A pointer move, a press, or a scroll SHALL NOT store a focus.

#### Scenario: A key acts where the pointer is

- **GIVEN** the user last pressed a Queue row
- **WHEN** the pointer rests on a Library row and the user presses `a`
- **THEN** the Library row is added to the queue
- **AND** the Queue's active row does not change

#### Scenario: A key over the Queue list box reaches the Queue

- **WHEN** the pointer rests over the Queue list box and the user presses `/`
- **THEN** the Queue filter opens

#### Scenario: A key with no target runs only the global chords

- **GIVEN** the pointer rests over the player block above the Queue list box
- **WHEN** the user presses Down, then Space
- **THEN** Down changes nothing
- **AND** Space plays or pauses

#### Scenario: A scroll moves a new row under a still pointer

- **GIVEN** the pointer rests over the Music list
- **WHEN** the wheel scrolls the list so that another track row is under the pointer, and the user presses Enter without a pointer move
- **THEN** the track row now under the pointer plays

#### Scenario: The pointer leaves the window

- **WHEN** the pointer is outside the window and the user presses a key
- **THEN** only the global chords act

### Requirement: Open text fields and menus keep the keys

While the Search field, the Library filter, the Queue filter, or the collection dropdown's filter field is open for typing, it SHALL take the keys wherever the pointer is. While a core overlay is open or prefix mode is armed, every key SHALL go to the Client core. Esc SHALL close the open Library row menu, the item menu, the Hero overlay, the collection dropdown, or the Search results wherever the pointer is.

#### Scenario: The pointer moves while the user types

- **GIVEN** the Library filter is open
- **WHEN** the pointer moves over the Queue list box and the user types `bo`
- **THEN** the Library filter holds `bo`
- **AND** the Queue does not change

#### Scenario: Esc closes the row menu away from the pointer

- **GIVEN** a Library row's menu is open
- **WHEN** the pointer rests over the Queue list box and the user presses Esc
- **THEN** the row menu closes
- **AND** the Queue does not change

#### Scenario: The dropdown filter keeps the keys

- **GIVEN** the collection dropdown is open
- **WHEN** the pointer moves over the Queue list box and the user types `ti`
- **THEN** the dropdown filter holds `ti`
- **AND** the Queue does not change

### Requirement: The Queue is a ledger with one active row

While the Queue holds slots, it SHALL have one active row, the row that keys act on. The active row SHALL NOT paint a selection indicator: only marked rows (a multi-selection) show as selected. A press on a row, and the arrow, Page Up, Page Down, Home, and End keys over the Queue list box, SHALL move the active row. A hover SHALL NOT move it. Keys over the Queue list box SHALL act on the active row. The now-playing row, the hovered row, and each marked row SHALL be distinguishable.

#### Scenario: A hover does not move the active row

- **GIVEN** the third Queue row is the active row
- **WHEN** the pointer rests on the fifth Queue row
- **THEN** the third row stays the active row
- **AND** the fifth row shows as hovered

#### Scenario: The active row paints no selection indicator

- **GIVEN** the third Queue row is the active row and no row is marked
- **WHEN** the Queue paints its rows
- **THEN** the third row paints no selection fill unless it is the playing or hovered row

#### Scenario: An arrow key over the Queue moves the active row

- **GIVEN** the pointer rests over the Queue list box and the third row is the active row
- **WHEN** the user presses Down
- **THEN** the fourth row is the active row and it is fully visible

#### Scenario: Enter plays the active row, not the hovered row

- **GIVEN** the third Queue row is the active row and the pointer rests on the fifth row
- **WHEN** the user presses Enter
- **THEN** the third row plays

#### Scenario: The playing row and a marked row differ

- **WHEN** the second row plays and the fourth row is marked
- **THEN** each of the two rows shows its own state, and neither hides the other

### Requirement: Scrolling follows the cursor

The queue SHALL keep the cursor row fully visible after every keyboard movement. The queue SHALL scroll as every GUI list scrolls, so a row at the viewport's edge can show in part.

#### Scenario: The cursor moves past the last visible row

- **WHEN** the user moves the queue cursor below the last fully visible row
- **THEN** the queue scrolls so that the cursor row is fully visible

#### Scenario: The wheel leaves a part row at the edge

- **WHEN** the user scrolls the queue with the wheel to a position between two rows
- **THEN** the queue keeps that position, and the row at the edge shows in part

### Requirement: Motion never delays input

Any animation in the GUI Client SHALL be feedback only. A key press SHALL take effect on the next frame, whether or not an animation is in progress.

#### Scenario: Keys arrive during an animation

- **WHEN** the user presses a movement key while a transition is in progress
- **THEN** the movement applies on the next frame and the transition does not queue or delay it

### Requirement: GUI pointer input resolves through semantic targets

A pointer press, drag, or wheel step anywhere in the window SHALL resolve to the semantic target that the GUI painted at that point in the current frame: the component under the pointer receives it. The effect SHALL be the gesture that the design canvas defines. Every surface (the Library panel, the Queue, the player panel, the menus, the dialogs, and the Settings screen) SHALL resolve pointer input in this one way.

#### Scenario: The slice gestures

- **WHEN** the user uses the pointer on the panel
- **THEN** the panel supports row selection, row activation, the row menu, row drag, wheel scrolling, the transport controls, the scrubber, the track chips and their popovers, the playback-target chooser, and the collapse and fold controls

#### Scenario: A queue row is clicked

- **WHEN** the user clicks a painted queue row
- **THEN** the queue cursor moves to that slot

#### Scenario: The wheel moves over the queue

- **WHEN** the user scrolls the wheel over the queue
- **THEN** the queue viewport moves as a Library list's viewport moves under the wheel, and the cursor follows the Client core's wheel rule against the rows in view

#### Scenario: A control is clicked in a surface without focus

- **GIVEN** the queue has focus
- **WHEN** the user clicks the play/pause control
- **THEN** playback toggles

#### Scenario: A press lands on no target

- **WHEN** the user clicks a point with no painted target
- **THEN** nothing changes

#### Scenario: A menu covers a row

- **GIVEN** an open menu paints over a queue row or a Library row
- **WHEN** the user presses on a menu entry
- **THEN** the entry receives the press and the row beneath it does not

### Requirement: The panel changes state with its own size

The panel SHALL pick one of four states from its own size, not from the window size: expanded, compact strip, expanded without queue, or rail. The `z` key SHALL toggle the collapse and the `q` key SHALL toggle the queue fold. The Client core SHALL hold the two toggles. The collapse SHALL apply only while the Library panel shows beside the panel or the window is pinned: while the Queue column is the only column of a window that is not pinned (the Mini view's Queue, or no Library content), the panel SHALL paint as if not collapsed and the footer line SHALL show no collapse control. In a pinned window the collapse SHALL follow `gui-pin-window` "A pinned Queue view collapses to the rail". The front end SHALL pick the layout from the measured size of the panel container, the same measurement that it reports to the Client core in `LayoutReport`, so the painted layout, the list capacity, and the hit map follow one size.

#### Scenario: The container is shorter than 520 px

- **WHEN** the panel container is shorter than 520 px
- **THEN** the panel shows the compact strip: a 96×54 still, the title, the parent line with the next item, play/pause, next, and a thin progress line

#### Scenario: The queue is folded

- **WHEN** the user presses `q` in the expanded panel
- **THEN** the queue rows are replaced by one line with the remaining count, the queue finish clock, and a control that expands the queue

#### Scenario: The panel is collapsed to the rail

- **WHEN** the user presses `z`
- **THEN** the panel shows the 72 px rail: a progress ring around the artwork, play/pause, next, the remaining time, and a control that expands the panel
- **AND** pressing `z` again restores the previous state

#### Scenario: A queue-only window does not collapse

- **GIVEN** the window is not pinned and the Queue column is the only column in the window
- **WHEN** the user opens the panel, or presses `z`
- **THEN** the footer line shows no collapse control and the panel never shows the rail beside an empty window

#### Scenario: A pinned Queue view collapses

- **GIVEN** the window is pinned and shows the Queue view
- **WHEN** the user opens the panel
- **THEN** the footer line shows the collapse control
- **AND** a press on it shrinks the window to the rail

### Requirement: The Library column paints the playback panel while the Queue column is hidden

While the window paints the Library column and no Queue column — the Mini arrangement's Library view, and the pinned Queue view's Mini browse — the window SHALL paint the playback panel in the position the Queue column's player panel has it: first in the window, above the toolbar and the navigation rail, at the full window width. The toolbar, the rail, and the library content SHALL start below the panel, so a section press replaces only the queue and never moves the panel. The panel SHALL be the playback block the Queue column's player panel would paint in the same panel container: the full block with its stage, title, scrubber, and transport while the container is tall enough for the expanded artboard, and the compact strip (the 96×54 still, the title, the parent line with the next item, play/pause, next, and the thin progress line) while the container is shorter than 520 px. It SHALL carry the content the Queue column's panel carries for the same playback. A press on either control SHALL run the transport action it runs in the Queue column.

The panel SHALL paint only while the player holds an item. While nothing plays it SHALL paint nothing, so the library content takes the rows it would hold. No layout that paints the Queue column SHALL paint it.

#### Scenario: A library section press keeps the panel

- **GIVEN** the pinned Queue view shows the Queue column while an item is loaded
- **WHEN** the user presses a library section of the navigation rail
- **THEN** the Mini browse shows that library's list in place of the queue
- **AND** the playback panel stays in the same position, at the same width, with the still, the title, and its transport

#### Scenario: A tall window keeps the full panel

- **GIVEN** the Mini arrangement shows the Queue view in a panel container 520 px tall or more while an item is loaded
- **WHEN** the user presses a library section
- **THEN** the window paints the full playback block with its stage above the toolbar, not the compact strip

#### Scenario: The Queue section keeps the panel

- **GIVEN** the Mini browse shows a library while an item is loaded
- **WHEN** the user presses the Queue section of the navigation rail
- **THEN** the Queue column paints the playback panel and the queue below it

#### Scenario: Nothing plays

- **GIVEN** the Library column is the window's only column and no item is loaded
- **WHEN** the Library column paints
- **THEN** no playback panel paints, and the library content takes the rows the panel would hold

#### Scenario: Both columns show

- **WHEN** the window paints the Queue column beside the Library column
- **THEN** the Library column paints no playback panel

### Requirement: The scrubber seeks and previews

The scrubber SHALL show the played progress and a thumb. It SHALL show no chapter boundaries and no intro or credits marks. The elapsed time and the remaining time show on the transport row. The whole scrubber row SHALL be the bar's hit area. A press on the bar SHALL seek to that position. While the pointer drags on the bar, the bar SHALL keep its hover state and the time tip SHALL follow the pointer. The back 10 s and forward 30 s chords SHALL do the same work as the transport buttons.

#### Scenario: The pointer hovers the bar

- **WHEN** the pointer is over the scrubber row
- **THEN** the bar shows its hover state and a tip shows the time at the pointer, with no trickplay frame and no chapter
- **AND** focus and playback do not change

#### Scenario: The bar is pressed

- **WHEN** the user presses the bar at a position
- **THEN** the Owner process seeks to that position

#### Scenario: No trickplay frames exist

- **GIVEN** the active item has trickplay data, or has none
- **WHEN** the pointer is over the scrubber row
- **THEN** the tip shows the time at the pointer and no frame, the same in both cases

#### Scenario: The bar is dragged

- **WHEN** the user drags on the bar
- **THEN** the bar keeps its hover state and the time tip follows the pointer

#### Scenario: The item has chapters

- **GIVEN** the active item has chapters and intro and credits segments
- **WHEN** the scrubber paints
- **THEN** the bar shows no chapter boundary and no intro or credits mark

### Requirement: Track chips open popovers

The panel SHALL show one chip each for the video stream, the audio track, and the subtitle track of the active item. The audio and subtitle chips SHALL each open a popover that lists the choices and marks the chosen one, and the open chip SHALL show the canvas's open state. The video chip's press SHALL change nothing: the video chip shows the resolved stream label only and SHALL NOT open a popover. The chosen track SHALL be sent to the Owner process. The `c` key SHALL cycle the subtitle track.

#### Scenario: A subtitle track is chosen

- **WHEN** the user opens the subtitle popover and chooses a track
- **THEN** the Owner process switches to that track and the popover marks it
- **AND** the popover lists Off and each subtitle track

#### Scenario: The open chip shows its state

- **WHEN** a chip's popover is open
- **THEN** that chip paints the canvas's open state and the other two do not

#### Scenario: The video chip is pressed

- **WHEN** the user presses the video chip
- **THEN** no popover opens and no request leaves the Client

### Requirement: The queue shows a row menu and drag reorder

The queue header SHALL hold only what the requirement "The queue header holds the chooser and its controls" (`gui-queue-chooser`) names. Every row SHALL have the same fixed height and SHALL carry its queue ordinal, its title, and a right column. The right column SHALL show the item's duration in every row state, except while the row shows its hover Play control in its place. A row with progress (partly played, or now playing) SHALL show a progress ring after its title; the ring SHALL be the row's only progress mark and SHALL NOT add height to the row. The now-playing row's ring SHALL follow the playhead. Music is exempt from played state: a music row SHALL show neither the played mark nor the unplayed mark and SHALL keep the ordinary title look, whatever played facts the item carries. A music row has no resume progress, so only the now-playing music row SHALL show a ring, and that ring SHALL follow the playhead. A row SHALL show no time-left text and no start mark. A played row and an unplayed row SHALL each show its played or unplayed mark before the duration in the right column, as the requirement "Rows mark their played state" states; a partly played row is an unplayed row. The now-playing row SHALL keep its own look and SHALL show neither mark, and no row SHALL be struck through. Every queue edit SHALL be a request to the Player owner of the shown queue. The window content SHALL NOT change the canonical queue.

#### Scenario: Rows show their state

- **WHEN** the queue holds a watched row, the active row, and a row with partial progress
- **THEN** the watched row shows the played mark and the played look, and its title is not struck through
- **AND** the active row is filled and shows no played or unplayed mark
- **AND** the partial row shows the unplayed mark and keeps its progress ring
- **AND** every row has the same height, the partial row included
- **AND** each row carries its 1-based queue ordinal as the canvas paints it

#### Scenario: The right column is switched

- **WHEN** the queue holds a new row, a partly played row, a watched row, and the now-playing row
- **THEN** each row's right column shows that item's duration
- **AND** the header shows no right-column switch, and no row shows a time left or an end time
- **AND** no GUI key switches the right column

#### Scenario: The now-playing ring follows the playhead

- **WHEN** the now-playing item plays on
- **THEN** its row's ring advances with the playhead, and its right column keeps the item's duration

#### Scenario: A music row shows no played mark

- **WHEN** the queue holds a music item that is not playing, whether the item carries a played flag or not
- **THEN** its row shows no played mark, no unplayed mark, and no progress ring, and its right column keeps the item's duration

#### Scenario: A playing music row shows the progress ring

- **WHEN** the queue's now-playing item is music
- **THEN** its row shows a progress ring that follows the playhead, and its right column keeps the item's duration

#### Scenario: The queue header counts the queue

- **WHEN** the queue header paints
- **THEN** it shows no remaining count and no queue finish clock

#### Scenario: A stopped queue marks its start slot

- **GIVEN** the shown queue is stopped with its third slot as its start slot
- **WHEN** the queue rows paint
- **THEN** no row carries a start mark, and no row is the now-playing row

#### Scenario: A peer queue marks its playing row

- **GIVEN** the GUI Client shows a peer that reports no start slot and plays its second slot
- **WHEN** the queue rows paint
- **THEN** the second row is the now-playing row, and no row carries a start mark

#### Scenario: Play turns the start mark into the playing mark

- **GIVEN** the shown queue is stopped with its third slot as its start slot
- **WHEN** the user presses Play
- **THEN** the third row becomes the now-playing row, and no row carries a start mark

#### Scenario: A row is hovered

- **WHEN** the pointer is over a queue row
- **THEN** the row paints the canvas's hovered row: it keeps its ordinal, and the hover Play control takes the place of the duration and the played or unplayed mark at the row's trailing end

#### Scenario: The row menu opens

- **WHEN** the user right-clicks the row or its hover Play control
- **THEN** the menu opens with Play now (`⏎`), Mark played (`w`), Find in Library (`g`), Shuffle, Remove from queue (`dd`), and Clear queue (`c`)
- **AND** the menu shows no Play next entry

#### Scenario: The destructive entry is distinct

- **WHEN** the row menu paints
- **THEN** Remove from queue paints in the canvas's destructive colour, separated from the other entries by the menu divider

#### Scenario: A row is removed from the menu

- **WHEN** the user chooses Remove from queue
- **THEN** the Player owner of the shown queue removes that slot from it

#### Scenario: A row is dragged

- **WHEN** the user drags a row to a new position and releases it over the Queue's list
- **THEN** the drag follows the rules of the `gui-drag-and-drop` capability
- **AND** the Player owner of the shown queue moves the slot to the new position

#### Scenario: A row is moved by key

- **WHEN** the user presses `Alt+J` on a row
- **THEN** the row moves one place down, as the drag would do

### Requirement: The GUI Client uses the typography and colours of the canvas

Text SHALL use one family, Lexend Deca, which SHALL ship with the GUI Client, and the window SHALL fetch no font at runtime. Durations, times, and counts SHALL take tabular figures. Every clock the panel paints SHALL use the canvas's zero-padded 24-hour `HH:MM` form, and every minus sign in a time SHALL be U+2212. The queue, row menu, popover, and drag visuals SHALL paint the canvas hexes that name no `mbv-theme` slot through GUI-local `--canvas-*` tokens in the window's stylesheet.

#### Scenario: Fonts load with no network

- **GIVEN** the machine has no network
- **WHEN** the GUI Client window opens
- **THEN** text and times show in the bundled family

#### Scenario: A finish clock passes midnight

- **GIVEN** the queue's finish time falls on the next day
- **WHEN** the panel paints a finish clock
- **THEN** the time shows as zero-padded 24-hour `HH:MM`, and the queue finish clock carries the canvas's next-day suffix

#### Scenario: Queue canvas colours resolve locally

- **WHEN** the queue, row menu, popover, or drag visuals paint a colour that names no `mbv-theme` slot
- **THEN** the value is the canvas hex, read from the GUI-local `--canvas-*` tokens of the window's stylesheet
- **AND** `mbv-theme`'s slot table stays unchanged

### Requirement: The GUI presents the Library panel beside the Queue panel

The GUI Client SHALL present the Library panel and the Queue panel in one window. The Library panel's content, arrangement, and states SHALL follow the Library artboard of the design canvas. Neither panel SHALL hold a focus: a press in either panel SHALL act at once, and keys SHALL go to the pointer target (the requirement "Keys go to the pointer target"). While both panels show, the Queue panel's column SHALL be at the left window edge and the Library panel SHALL be to its right, at the right window edge. While the Queue panel is collapsed to its rail, the rail SHALL be at the left window edge.

#### Scenario: Both panels show

- **GIVEN** the window is wide enough for both panels
- **WHEN** the GUI Client window is open
- **THEN** the Library panel and the Queue panel both show
- **AND** neither panel shows as focused

#### Scenario: The Queue column is at the left window edge

- **GIVEN** the window is wide enough for both panels
- **WHEN** the GUI Client window is open
- **THEN** the Queue panel's column starts at the left window edge
- **AND** the Library panel is to its right and reaches the right window edge

#### Scenario: The collapsed rail is at the left window edge

- **GIVEN** the window is wide enough for both panels
- **WHEN** the user collapses the Queue panel to its rail
- **THEN** the rail starts at the left window edge, to the left of the Library panel
- **AND** the rail's expand control points toward the Library panel

#### Scenario: The GUI Client starts with configured Services

- **GIVEN** an Emby Service with a Music library is configured
- **WHEN** the GUI Client attaches to the Owner
- **THEN** the Library loads that Service's libraries by the Client core's Service startup steps, with no step copied into the GUI Client

#### Scenario: The user presses in the panel without focus

- **GIVEN** the user last pressed a Queue row
- **WHEN** the user presses a Library row
- **THEN** the press acts on the Library row at once

#### Scenario: The queue is empty

- **WHEN** the queue is empty
- **THEN** the Queue panel shows its empty-queue state

### Requirement: The window arrangement follows the Library column width

The GUI Client SHALL arrange the panels from the measured Library column width (the window width minus the Queue panel's current width), with thresholds from the canvas sizes: Mini below 480 px, Narrow from 480 px, and Wide from 880 px with at least 600 px of height. The Queue panel SHALL keep its own four states inside each arrangement. In Mini one panel SHALL show at a time: the Queue panel, or the Library panel in its place by "The top bar shows the sections and Search" and, in a pinned window, by `gui-pin-window` "A section press browses in place in the Queue view". In Wide the list SHALL be at the left edge of the Library panel and the Hero pane SHALL be to its right, and the list SHALL take every width the Hero pane leaves.

#### Scenario: The window is Mini

- **WHEN** the Library column width is below 480 px
- **THEN** only the Queue panel shows

#### Scenario: Mini shows one panel at a time

- **GIVEN** the window is Mini and the Library shows in the Queue panel's place
- **WHEN** the window paints
- **THEN** the Queue panel does not show beside the Library

#### Scenario: A key in Mini does not show the Library

- **GIVEN** the window is Mini and the Queue shows
- **WHEN** the user presses a Queue key, such as a cursor move or play/pause
- **THEN** only the Queue panel shows

#### Scenario: The window is Narrow

- **WHEN** the Library column width is Narrow
- **THEN** both panels show, the Library panel shows its list without a Hero pane, and picking an item opens the Hero as an overlay over the list

#### Scenario: The window is Wide

- **WHEN** the Library column width is Wide and the height guard holds
- **THEN** both panels show and the Hero pane sits beside the list

#### Scenario: The Wide list is at the left edge of the Library panel

- **GIVEN** the Library column width is Wide, the height guard holds, and the section carries no Hero
- **WHEN** the window paints
- **THEN** the list starts at the left edge of the Library panel and fills the Library column

#### Scenario: The Wide Hero pane is at the right edge of the Library panel

- **GIVEN** the Library column width is Wide, the height guard holds, and the section carries a Hero
- **WHEN** the window paints
- **THEN** the Hero pane ends at the right edge of the Library panel
- **AND** the list is to the left of the Hero pane and fills the width the Hero pane leaves

#### Scenario: The window is resized across a threshold

- **GIVEN** a collection pill is selected and the Hero shows an item
- **WHEN** the Library column width crosses a threshold
- **THEN** the arrangement changes and the selected pill and the Hero's item do not change

### Requirement: The window content takes the destination and Search keys

While the Library panel shows, the window content SHALL take the digits `1` to `7`, which open the first to seventh destination tab after Home, wherever the pointer is. Once Search is presented, it SHALL also take `Ctrl+K`, which focuses the Search field. The window content SHALL NOT take Tab or Shift+Tab: they SHALL go to the Client core's keyboard router. While a core overlay is open or prefix mode is armed, every key SHALL go to the Client core.

#### Scenario: Tab reaches the keyboard router

- **WHEN** the user presses Tab while the Library panel shows
- **THEN** the Client core's keyboard router resolves the chord
- **AND** no pane of the window takes a focus

#### Scenario: A digit opens a destination

- **WHEN** the user presses `2` while the Library panel shows
- **THEN** the second destination tab after Home becomes active

### Requirement: A router destination step opens a presented destination

When the Client core's keyboard router resolves a destination step in the GUI Client (the next or previous destination, or a destination by number), the Client core SHALL open that destination as a press on its tab opens it. It SHALL NOT open a destination that the GUI Client does not present.

#### Scenario: Tab opens the next destination

- **WHEN** the user presses Tab while the Library panel shows
- **THEN** the next presented destination opens and loads its content, as a press on its tab does

### Requirement: Every Library destination loads its content from the frame

The GUI Client SHALL load the active Library destination's content from its frame, with no tab click, for every destination kind: Music, Shows, plain Emby libraries, Audiobooks, Podcasts, Feeds, and Home. For each destination the loads SHALL run in one order: the root list, then the selection, then the content that depends on the selection. A destination that has no work for a step SHALL still take that step as a no-op.

#### Scenario: A restored Shows or Emby library loads its root list
- **GIVEN** the GUI Client starts with a Shows or plain Emby library as its saved destination
- **WHEN** the window paints its first frame for that destination
- **THEN** the library's root list load starts with no tab click
- **AND** the default selection's detail loads once the root list lands

#### Scenario: A restored Audiobooks or Podcasts library loads its catalog
- **GIVEN** the GUI Client starts with an Audiobooks or Podcasts library as its saved destination and its catalog is not loaded
- **WHEN** the window paints its first frame for that destination
- **THEN** the catalog load starts with no tab click
- **AND** the selection's loads start after the catalog lands

#### Scenario: A repaint starts no second load
- **GIVEN** a destination's root load is in flight, or its content is loaded
- **WHEN** the frame paints again
- **THEN** no second request for the same content starts

#### Scenario: A failed load is not retried by a repaint
- **GIVEN** a destination's load failed
- **WHEN** the frame paints again
- **THEN** the load is not started again
- **AND** a press on the destination's tab or on its failed collection starts it again

#### Scenario: A tab press and a frame load the same content
- **WHEN** the user presses a destination's tab
- **THEN** the destination loads the same content, in the same order, as the frame does for a restored destination

### Requirement: The Library keys act on the hovered row

While the pointer is over the Library column, the window content SHALL take the Library keys. `/` opens the list filter. Enter plays the hovered row and `a` adds it to the queue; with no hovered row they do nothing. While the pointer is over the destination's list, the arrow, Page Up, Page Down, Home, and End keys scroll that list. Every key that the window content does not take SHALL go to the Client core's keyboard router.

#### Scenario: Enter plays the hovered row

- **WHEN** the pointer rests on a track row of the Music list and the user presses Enter
- **THEN** the track plays as a double-click on the row plays it

#### Scenario: The Library keys reach the Library under the pointer

- **GIVEN** the pointer rests over the Library list
- **WHEN** the user presses `/`, types `bo`, presses Esc, and then presses Space
- **THEN** `/` opens the Library filter, not the Queue filter, the list shows only the rows whose names contain `bo`, Esc closes the filter, and Space plays or pauses

#### Scenario: The filter picks nothing

- **GIVEN** the Hero shows an album
- **WHEN** the Library filter narrows the list so that the album's row is hidden
- **THEN** the Hero still shows the album

#### Scenario: The Queue keeps its keys under the pointer

- **GIVEN** the pointer rests over the Queue list box
- **WHEN** the user presses `/`, then Esc, then `a`
- **THEN** `/` opens the Queue filter and `a` opens the audio popover

#### Scenario: An arrow key scrolls the list

- **GIVEN** the pointer rests over the Music list
- **WHEN** the user presses Down
- **THEN** the list scrolls by one row
- **AND** no row is picked and the Hero does not change

#### Scenario: Enter with no hovered row

- **GIVEN** the pointer rests over the Library column but on no row
- **WHEN** the user presses Enter or `a`
- **THEN** nothing plays and the queue does not change

#### Scenario: Enter plays an Emby library's folder

- **WHEN** the pointer rests on a folder or boxset row of an Emby library and the user presses Enter
- **THEN** the folder plays through the Client core's folder-play rule, the queue is replaced by its items, and no nested list opens

#### Scenario: Prefix mode passes the Library

- **GIVEN** the pointer rests over the Library column and prefix mode is armed
- **WHEN** the user presses a key
- **THEN** the key resolves in the prefix namespace, and the Library does not take it

### Requirement: Library rows have no cursor and no selection

No Library list, Hero tracklist, or Workspace table SHALL have a keyboard cursor or a selected row. A single press on a Hero tracklist row or a Workspace table row SHALL do nothing. A double-click on such a row, its hover play button, or Enter while the pointer rests on it SHALL play it. The item that the Hero shows SHALL stay marked in the list.

#### Scenario: A press on a Hero row plays nothing

- **WHEN** the user presses once on a row of the Hero tracklist or a Workspace table
- **THEN** nothing plays and no row becomes selected

#### Scenario: Enter plays the hovered Hero row

- **WHEN** the pointer rests on a Workspace table row and the user presses Enter
- **THEN** that row plays

#### Scenario: The Hero's item stays marked

- **GIVEN** the Hero shows an album that the user picked
- **WHEN** the pointer moves away from the list
- **THEN** the album's row stays marked as the Hero's item

### Requirement: Every list selects rows the way a desktop list does

The Queue, every Library list, a Hero tracklist, a Workspace table, the Search
results, and the Playlists screen SHALL each support one Multi-selection built
the same three ways. A bare press SHALL select the pressed row and clear the
existing marks. A Ctrl press SHALL toggle exactly the pressed row's mark. A
Shift press SHALL extend the marks from the row the last bare press, Ctrl press,
or drag box named to the pressed row, keeping the rows the presses before it
marked. A drag over the list SHALL paint a box, and the rows that box crosses
SHALL be the whole selection when the pointer is released, except on a row the
list already holds in its selection (the row it paints as its pick, or one of
its marks), where the drag SHALL carry that row instead (the row move, the drag
to the Queue, and the Queue's reorder). A modified press or a drag box SHALL NOT
run the row's own press. Every marked row SHALL paint the marked fill, and a row that leaves
the list SHALL leave the selection.

#### Scenario: A Ctrl press marks one row

- **GIVEN** a Library list with no marked row
- **WHEN** the user holds Ctrl and presses the third row
- **THEN** only the third row is marked and no other row is
- **AND** the pressed row's own press runs nothing

#### Scenario: A Shift press marks the span

- **GIVEN** the user pressed the second row, then held Ctrl and pressed the fifth row
- **WHEN** the user holds Shift and presses the seventh row
- **THEN** the fifth, sixth, and seventh rows are marked

#### Scenario: A drag box marks the rows it crosses

- **GIVEN** a list that marks no row
- **WHEN** the user presses the list's empty space and drags across the fourth row to the sixth
- **THEN** a box paints over those rows while the pointer moves
- **AND** the fourth, fifth, and sixth rows are marked on release

#### Scenario: The Queue's marks are its own

- **GIVEN** three Queue rows are marked with Ctrl presses
- **WHEN** the user holds Shift and presses the last row
- **THEN** every row from the first marked row to the last is marked, and the footer totals the marked rows

### Requirement: A collection dropdown selects the collections

Feeds SHALL show one collection dropdown in the list header offering All and one entry per collection. The list SHALL show the de-duplicated union of checked collections, or all collections while All is selected. No other destination SHALL show a collection dropdown, and no destination SHALL paint a single-choice All/Favourites view dropdown.

#### Scenario: Collections per destination

- **WHEN** a destination with collections paints its list
- **THEN** the dropdown offers All and the Feeds subscriptions

#### Scenario: A destination without collections

- **WHEN** Shows, Audiobooks, a homevideos feed-view library, a Movies library, or a plain Emby library paints its list
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Music paints no view dropdown

- **WHEN** a Grouped Music destination paints its list
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Homevideos feed-view library paints no dropdowns

- **WHEN** an Emby homevideos feed-view destination paints its tree
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Podcasts library paints no dropdowns

- **WHEN** an Audiobookshelf Podcasts destination paints its tree
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Two collections are checked

- **GIVEN** Tifo Football and Off Menu are checked in Feeds, and one entry is in both
- **WHEN** the list paints
- **THEN** the list shows the entries of Tifo Football and Off Menu sorted as one list, and that entry shows one time

#### Scenario: Space over the trigger plays or pauses

- **GIVEN** the dropdown is closed and the pointer rests on its trigger
- **WHEN** the user presses Space
- **THEN** playback plays or pauses and the selection does not change

### Requirement: The collection dropdown sits in the list header and no pill row remains

The GUI Library panel SHALL show no pill row or selector row between the top bar and the list in any destination. The collection dropdown trigger SHALL sit on the list header's title line directly left of the sort control (or at the right end where no sort control paints), and any filter field SHALL share that line, collapsing to a Search control when narrow. The open dropdown SHALL open under its trigger, over the list.

#### Scenario: Podcasts header

- **WHEN** the Podcasts destination paints its tree
- **THEN** the list header's title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control
- **AND** no row of pills or selector controls shows between the top bar and the list

#### Scenario: A narrow line keeps the heading

- **GIVEN** the Library list is too narrow to hold the filter field beside its heading
- **WHEN** the list header paints
- **THEN** the heading keeps its mark and name, and a Search control paints where the field was
- **AND** a press on the Search control opens the filter field under it, over the list rows

#### Scenario: A homevideos feed-view header paints no dropdown triggers

- **WHEN** an Emby homevideos feed-view library paints its tree
- **THEN** the title line shows no collection dropdown trigger, no view dropdown trigger, and no sort control

#### Scenario: No destination paints a pill row

- **WHEN** any destination paints, Home, Shows, and Audiobooks included
- **THEN** no pill row shows above the list

#### Scenario: The dropdown opens under the trigger

- **WHEN** the user presses the trigger
- **THEN** the dropdown opens directly under the trigger, over the list rows

### Requirement: Each flat Library list has a sort control

A plain non-movie Emby library, a Movies library in Flat mode, Audiobooks, and Feeds SHALL each show one single-choice sort control in the list header. Audiobooks SHALL offer Title, Author, Newest, and Oldest; every other flat list SHALL offer Title, Newest, and Oldest. Home, Music, Shows, Movies Grouped, homevideos feed views, Podcasts, Search, and Playlists SHALL show no sort control.

#### Scenario: A Movies library offers three sorts

- **WHEN** a Movies library in Flat mode paints its list
- **THEN** the list header shows the sort control with Title, Newest, and Oldest, and Title is active

#### Scenario: A Movies library in Grouped mode shows no sort control

- **WHEN** a Movies library in Grouped mode paints its tree
- **THEN** no sort control shows

#### Scenario: Audiobooks offers four sorts

- **WHEN** an Audiobooks destination paints its list
- **THEN** the sort control shows Title, Author, Newest, and Oldest, and Author is active

#### Scenario: Shows shows no sort control

- **WHEN** the Shows destination paints its tree
- **THEN** no sort control shows

#### Scenario: Homevideos feed-view shows no sort control

- **WHEN** an Emby homevideos feed-view destination paints its tree
- **THEN** no sort control shows

#### Scenario: Podcasts shows no sort control

- **WHEN** an Audiobookshelf Podcasts destination paints its tree
- **THEN** no sort control shows

#### Scenario: A Favourites tab shows no sort control

- **WHEN** a plain non-movie Emby library shows its Favourites tab in the summary panel
- **THEN** the summary panel shows no sort control

### Requirement: The sort control is the rightmost item of the title line

The sort control SHALL sit at the right end of the list header's title line, directly right of any collection dropdown trigger. Any Grouped/Flat toggle SHALL sit directly right of the refresh control, ahead of any List layout switch, collection dropdown trigger, or sort control. Where no view-mode toggle paints, any List layout switch SHALL sit directly right of the refresh control. The sort control SHALL NOT add a row.

#### Scenario: Podcasts title line

- **WHEN** the Podcasts destination paints its tree
- **THEN** the title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control

#### Scenario: A Movies library title line in Flat mode

- **WHEN** a single Movies library paints in Flat mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle, then the List layout switch, then the sort control at the right end

#### Scenario: A Movies library title line in Grouped mode

- **WHEN** a single Movies library paints in Grouped mode
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the Grouped/Flat toggle at the right end

#### Scenario: A plain library title line

- **WHEN** a plain non-movie Emby library paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the sort control at the right end, with no view dropdown trigger

#### Scenario: A homevideos feed-view title line

- **WHEN** an Emby homevideos feed-view library paints its tree
- **THEN** the title line shows the Service mark at the left, the filter field, and the refresh button, with no List layout switch, no dropdown trigger, and no sort control

### Requirement: A press selects one sort

A press on a sort choice SHALL make it the only active choice and SHALL re-sort the list. The control SHALL bind no key. A sort change SHALL keep the Hero's pick and the filter text, and SHALL scroll the list to its top.

#### Scenario: Newest is pressed on a Movies library

- **GIVEN** a Movies library sorted by Title with a movie picked
- **WHEN** the user presses Newest
- **THEN** Newest is the only active choice, the list shows the most recently added movie first, and the Hero still shows the picked movie

#### Scenario: The filter survives a sort change

- **GIVEN** the list filter holds text
- **WHEN** the user presses another sort choice
- **THEN** the filter keeps its text and the re-sorted list shows only the rows that match it

### Requirement: Each sort orders rows by one key

Title SHALL order rows by title ascending: the Emby sort name, the book title, and the episode or entry title. Author SHALL order books by the author sort key and then the title. Newest SHALL put the latest date first and Oldest the earliest first. Emby rows and books SHALL use the date they were added to the server. Podcast episodes and Feeds entries SHALL use their publish date. A row with no date SHALL stay last in both date sorts.

#### Scenario: A homevideos folder group lists newest first

- **WHEN** the user opens an Emby homevideos folder group
- **THEN** its videos list newest-first by date added, a video with no date shows last, and no sort control shows

#### Scenario: Newest on Audiobooks

- **WHEN** the user sorts Audiobooks by Newest
- **THEN** the list shows the most recently added book first

#### Scenario: Title on Podcasts

- **WHEN** the user sorts Podcasts by Title
- **THEN** the list shows the checked shows' episodes ordered by episode title

### Requirement: The list sort persists per destination

Each destination SHALL keep its own sort while the GUI Client runs and across a restart, keyed by the destination's stable identity. Two libraries of the same kind SHALL keep separate sorts. A destination with no saved sort SHALL open on its default: Title for a plain Emby library, Author for Audiobooks, and Newest for the others. A launch-location file from before this change SHALL load a saved feed-based date order as that destination's sort.

#### Scenario: Two Movies libraries keep separate sorts

- **GIVEN** the user sorts one Movies library by Newest and leaves a second Movies library on Title
- **WHEN** the user opens the second library
- **THEN** it shows Title active

#### Scenario: The GUI starts again

- **GIVEN** the GUI Client quit with a YouTube library sorted by Title
- **WHEN** the GUI Client starts again and the user opens that library
- **THEN** it shows Title active and the list is sorted by title

#### Scenario: An old file holds an Oldest date order

- **GIVEN** a launch-location file written before this change holds Oldest for a Podcasts library
- **WHEN** the GUI Client starts
- **THEN** that Podcasts library opens sorted by Oldest

### Requirement: The list header names a Service destination by its Service mark

The GUI Library list header of a Service destination SHALL show the destination's Service mark at the left of its title line and SHALL show no text title. Emby destinations SHALL show the Emby mark. Audiobookshelf destinations SHALL show the Audiobookshelf mark. Home and the Playlists screen SHALL keep their text title. The mark SHALL NOT change the rest of the header.

#### Scenario: A plain Emby library shows the Emby mark

- **WHEN** the user opens a Movies library tab
- **THEN** the list header shows the Emby mark and no "Movies" title text

#### Scenario: An Emby homevideos feed view shows the Emby mark

- **WHEN** the user opens an Emby homevideos feed-view library whose content comes from YouTube
- **THEN** the list header shows the Emby mark, not the YouTube mark

#### Scenario: Music shows the Emby mark

- **WHEN** the user opens a Music destination
- **THEN** the list header shows the Emby mark and no "Artists" title text

#### Scenario: Shows shows the Emby mark

- **WHEN** the user opens a Shows destination
- **THEN** the list header shows the Emby mark and no title text

#### Scenario: Audiobookshelf destinations show the Audiobookshelf mark

- **WHEN** the user opens an Audiobooks or a Podcasts destination
- **THEN** the list header shows the Audiobookshelf mark and no title text

#### Scenario: Home keeps its title

- **WHEN** the user opens Home
- **THEN** the list header shows the "Home" title and no Service mark

### Requirement: The Feeds mark follows the checked subscriptions

The Feeds tab's list header SHALL show a Feed platform's mark when the selection is not All and every checked FeedSubscription comes from that one Feed platform. In every other case it SHALL show the RSS mark. The mark SHALL change when the selection changes. A FeedSubscription's Feed platform SHALL come from its URL alone, with no network request.

#### Scenario: Only YouTube subscriptions are checked

- **GIVEN** the Feeds tab has two YouTube subscriptions and one podcast RSS subscription on a generic host
- **WHEN** the user checks both YouTube subscriptions and nothing else
- **THEN** the list header shows the YouTube mark

#### Scenario: All is selected

- **WHEN** the Feeds selection is All
- **THEN** the list header shows the RSS mark, also when every subscription comes from YouTube

#### Scenario: Two platforms are checked

- **WHEN** the user checks one YouTube subscription and one SoundCloud subscription
- **THEN** the list header shows the RSS mark

#### Scenario: A generic subscription is checked

- **WHEN** the user checks only a subscription whose URL shows no known Feed platform
- **THEN** the list header shows the RSS mark

#### Scenario: A PeerTube subscription on any instance

- **WHEN** the user checks only a PeerTube channel feed served from a self-hosted PeerTube instance
- **THEN** the list header shows the PeerTube mark

#### Scenario: The mark follows a selection change

- **GIVEN** only YouTube subscriptions are checked and the header shows the YouTube mark
- **WHEN** the user also checks a podcast RSS subscription on a generic host
- **THEN** the list header shows the RSS mark

### Requirement: The selection is All or checked collections

The selection SHALL be All or a non-empty set of checked collections, never both. A press on an unchecked collection SHALL check it and clear All. A press on a checked collection SHALL uncheck it; when no collection stays checked, the selection SHALL become All. A press on All SHALL uncheck every collection. A destination SHALL start on All when it holds no saved selection.

#### Scenario: The first collection is checked

- **GIVEN** All is selected
- **WHEN** the user presses Tifo Football
- **THEN** only Tifo Football is checked and All is not

#### Scenario: A second collection is checked

- **GIVEN** Tifo Football is checked
- **WHEN** the user presses Off Menu
- **THEN** Tifo Football and Off Menu are checked

#### Scenario: The last collection is unchecked

- **GIVEN** only Tifo Football is checked
- **WHEN** the user presses Tifo Football
- **THEN** All is selected and no collection is checked

#### Scenario: All is pressed

- **GIVEN** Tifo Football and Off Menu are checked
- **WHEN** the user presses All
- **THEN** All is selected and no collection is checked

#### Scenario: A failed collection is fetched again on a press

- **GIVEN** a Music collection whose albums failed to load
- **WHEN** the user opens its collection row
- **THEN** the collection's albums are requested again and its artist rows show once they load
- **AND** a repaint alone does not request them again

#### Scenario: A checked collection no longer exists

- **GIVEN** Tifo Football and Off Menu are checked, and Feeds no longer has Tifo Football
- **WHEN** the list paints
- **THEN** only Off Menu is checked
- **AND** when Feeds has none of the checked collections, All is selected

### Requirement: The dropdown trigger names the selection

The closed dropdown SHALL show a trigger that names the selection: All, the one checked collection, or the count of checked collections. A press on the trigger SHALL open the dropdown, or close it while it is open.

#### Scenario: Two collections are checked

- **GIVEN** Tifo Football and Off Menu are checked
- **WHEN** the dropdown is closed
- **THEN** the trigger shows the count of checked collections

#### Scenario: The trigger opens the dropdown

- **WHEN** the user presses the trigger
- **THEN** the dropdown opens with All and every collection, each with its check state

### Requirement: The open dropdown filters its collections and closes

The open dropdown SHALL show a filter field. Text in the field SHALL narrow the collection entries to the ones whose name matches, by the Library filter's match rule; All SHALL stay shown. A check change SHALL leave the dropdown open. A press outside the dropdown, a destination change, or Esc SHALL close it and clear the filter text. The dropdown SHALL bind no other key.

#### Scenario: The filter narrows the entries

- **GIVEN** the dropdown is open
- **WHEN** the user types `tifo`
- **THEN** the dropdown shows All and Tifo Football, and no other collection

#### Scenario: A check leaves the dropdown open

- **GIVEN** the dropdown is open
- **WHEN** the user presses a collection
- **THEN** its check state changes and the dropdown stays open

#### Scenario: A press outside closes the dropdown

- **GIVEN** the dropdown is open with the filter text `tifo`
- **WHEN** the user presses a Library row outside the dropdown
- **THEN** the dropdown closes and the next open shows an empty filter

### Requirement: The collection selection persists per destination

Each destination SHALL keep its own selection while the GUI Client runs. Every collection dropdown selection SHALL persist across a restart through the same launch-location entry, keyed by collection target: Feeds subscriptions. The Music entry of that file SHALL hold the open Music collection (`gui-tree-navigation`). An entry written before targets existed SHALL load as Music. A collection-dropdown destination with no saved selection SHALL start on All. The list's sort SHALL persist by the requirement "The list sort persists per destination", not through this entry. A Shows destination's open section row, an Emby homevideos feed-view destination's open group row, and an Audiobookshelf Podcasts destination's open group row (`gui-tree-navigation`) SHALL persist through the same file; a Shows, homevideos feed-view, or Podcasts destination with no saved open category SHALL start with every category closed. Every list's selected item (Home, Feeds, Music album or artist page, Shows, plain and feed-view Emby libraries including Favourites, Audiobooks, Podcasts, and Playlists) SHALL persist in the launch-location file whenever changed, as well as at orderly exit.

#### Scenario: The user changes destination and returns

- **GIVEN** Tifo Football and Off Menu are checked in Feeds
- **WHEN** the user opens another destination and then Feeds again
- **THEN** Tifo Football and Off Menu are still checked

#### Scenario: The GUI starts again

- **GIVEN** the GUI Client quit with Tifo Football and Off Menu checked in Feeds
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens with Tifo Football and Off Menu checked

#### Scenario: A saved collection no longer exists

- **GIVEN** the GUI Client quit with only Tifo Football checked, and Feeds no longer has Tifo Football
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens on All

#### Scenario: Non-Music selections survive a restart

- **GIVEN** the GUI Client quit with a show group open in Podcasts, a subscription checked in Feeds, and a folder group open in an Emby homevideos feed-view library
- **WHEN** the GUI Client starts again
- **THEN** Podcasts opens with that show group open, Feeds opens with that subscription checked, and that Emby library opens with that folder group open

#### Scenario: Saved ids restore to their own dropdown

- **GIVEN** a launch entry names the Feeds target with a saved subscription
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens with that subscription checked and no other dropdown reads it

#### Scenario: An old launch entry loads as Music

- **GIVEN** the GUI Client quit with only Soul saved as a Music group before launch entries named a collection target
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Soul collection row shows open

#### Scenario: A destination with no saved selection starts on All

- **GIVEN** the GUI Client quit with no saved Feeds or Podcasts selection
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens on All and Podcasts opens with every group closed

#### Scenario: The open Shows section survives a restart

- **GIVEN** the GUI Client quit with the `D-F` section open in a Shows destination
- **WHEN** the GUI Client starts again and the user opens that destination
- **THEN** the `D-F` row shows open and every other section row shows closed

#### Scenario: A Shows destination with no saved section starts closed

- **GIVEN** no saved open section for a Shows destination
- **WHEN** the GUI Client starts and the user opens that destination
- **THEN** every section row shows closed

### Requirement: Every list persists its selected item

Each GUI list — Home, Feeds, Music (album or artist page), Shows, plain and feed-view Emby libraries (All and Favourites), Audiobooks, Podcasts, and Playlists — SHALL persist its selected item across restarts by stable identity and write the launch-location file whenever a persisted selection or open category changes. Opening or switching an accordion category SHALL NOT change the Hero. When the saved item is no longer in the list, or when no item was ever picked, the destination SHALL show no Hero.

#### Scenario: Another collection opens

- **GIVEN** the Hero shows Paul's Boutique from Hip-Hop
- **WHEN** the user opens Soul and Hip-Hop closes
- **THEN** the Hero still shows Paul's Boutique

#### Scenario: The kept pick survives a restart

- **GIVEN** the user selected an item in Home, Shows, Movies, Music, Audiobooks, Podcasts, Feeds, or Playlists
- **WHEN** the GUI Client restarts
- **THEN** each list restores its selected item and shows its Hero once its catalog lands

#### Scenario: The kept item is gone

- **GIVEN** a list kept an item that the library no longer holds
- **WHEN** the user opens that destination
- **THEN** the destination shows no Hero

### Requirement: Shows is one tree of section rows

A GUI Shows destination SHALL mount its summary panel (`gui-library-summary-panel`, holding Recent, Upcoming, and non-empty Favourites) above one tree list of non-empty three-letter series groups (`A-C` through `Y-Z`, `#` last), with no view dropdown, sort control, List layout switch, or letter rail. An aggregate Shows destination SHALL keep its member selector, which narrows both the summary panel and the tree.

#### Scenario: Shows opens for the first time

- **WHEN** the user opens a Shows destination with no saved open section
- **THEN** the summary panel shows Recent active at the top and each non-empty three-letter group row in the tree below shows closed

#### Scenario: Two TV libraries have new episodes

- **GIVEN** two Emby TV libraries each have recent episodes
- **WHEN** the Shows summary panel paints Recent
- **THEN** it shows the episodes of both libraries as one list, newest first

#### Scenario: Favourite shows and episodes

- **GIVEN** a TV library with two favourite series and one favourite episode
- **WHEN** the user opens the Favourites tab of the Shows summary panel
- **THEN** it shows the two series in title order and then the episode as flat selectable items

#### Scenario: A Recent row is pressed

- **GIVEN** the Hero shows a series
- **WHEN** the user presses a Recent item in the summary panel
- **THEN** the Hero shows that episode

#### Scenario: A Recent row plays

- **WHEN** the user plays a Recent item in the summary panel
- **THEN** that episode plays as a Recently added episode row plays

#### Scenario: Nothing is picked

- **WHEN** a Shows destination paints and the user picked nothing
- **THEN** the Shows destination shows no Hero

#### Scenario: Upcoming has no premieres

- **WHEN** no Emby TV library has an upcoming premiere
- **THEN** the Upcoming tab remains available in the summary panel and holds no items

#### Scenario: Home has no relocated sections

- **WHEN** GUI Home paints
- **THEN** it shows only Continue watching and Recently added sections, with no Latest episodes or Upcoming section

### Requirement: Shows Upcoming rows are display-only

An Upcoming item in the Shows summary panel SHALL NOT select into the Hero, play, or enqueue. Pressing it SHALL change nothing, a play or enqueue key over it SHALL do nothing, and the Hero SHALL keep its item.

#### Scenario: An Upcoming row is pressed

- **GIVEN** the Shows Hero shows a series
- **WHEN** the user presses an Upcoming card or row in the summary panel
- **THEN** the Hero still shows that series and nothing plays

#### Scenario: Enter over an Upcoming row

- **WHEN** the pointer rests on an Upcoming item and the user presses Enter
- **THEN** nothing plays and the queue does not change

### Requirement: The panel widths persist across launches

The Queue panel's column width and the Wide Hero pane's width that the user dragged SHALL persist across launches of the GUI Client, and a double-click SHALL reset a divider to its default and save the default. A saved width that is missing or unreadable SHALL fall back to the default. A drag of the Queue divider to the right SHALL make the Queue column wider. A drag of the Hero divider to the left SHALL make the Hero pane wider. A list width saved by an earlier GUI Client SHALL load as no width. A width saved before the columns changed sides SHALL load as the same column's width.

#### Scenario: A dragged divider survives a restart

- **GIVEN** the user dragged the Hero divider so the Hero pane is 300 px wide
- **WHEN** the GUI Client starts again
- **THEN** the Hero pane opens at 300 px

#### Scenario: A drag to the right widens the Queue column

- **GIVEN** both panels show, the Queue panel is not collapsed, and a Queue column 50 px wider is inside the allowed width range
- **WHEN** the user drags the Queue divider 50 px to the right
- **THEN** the Queue column is 50 px wider and the Library column is 50 px narrower

#### Scenario: A drag to the left widens the list

- **GIVEN** the Library column width is Wide, the height guard holds, the Hero pane shows, and the Queue column is 50 px wider than its minimum
- **WHEN** the user drags the Queue divider 50 px to the left
- **THEN** the Queue column is 50 px narrower, the list is 50 px wider, and the Hero pane keeps its width

#### Scenario: A drag to the left widens the Hero pane

- **GIVEN** the Library column width is Wide, the height guard holds, and a Hero pane 50 px wider is inside the allowed width range
- **WHEN** the user drags the Hero divider 50 px to the left
- **THEN** the Hero pane is 50 px wider and the list is 50 px narrower

#### Scenario: An earlier list width does not load

- **GIVEN** an earlier GUI Client saved a list width of 420 px and no Hero pane width
- **WHEN** the GUI Client starts
- **THEN** the Hero pane opens at 368 px and the list fills the rest of the Library column

#### Scenario: A saved Queue width keeps its column

- **GIVEN** an earlier GUI Client saved a Queue column width of 460 px
- **WHEN** the GUI Client starts
- **THEN** the Queue column at the left window edge opens at 460 px

### Requirement: The GUI Client keeps its own launch location

At orderly exit the GUI Client SHALL save its launch location: the open collection of each Grouped Music destination, the album the Music Hero last showed in each, and the other per-destination selections it keeps. It SHALL save no Panel focus. At start it SHALL restore each destination's saved selection; a Music destination with no saved open collection SHALL open with every collection closed. Every start SHALL open on Home, whatever destination the GUI Client was on at exit; the saved destination SHALL change nothing, and a destination the user has not opened SHALL still hold its restored selection when the user opens it. A launch location saved before this change SHALL still load, and its saved Panel focus SHALL change nothing. The GUI Client SHALL NOT save its launch location while the window is open.

#### Scenario: An older launch location loads

- **GIVEN** a launch location that an earlier GUI Client saved on Music with Queue focus
- **WHEN** the GUI Client starts
- **THEN** it opens on Home, Music still holds its saved open collection, and no panel shows as focused

#### Scenario: A saved selection waits behind Home

- **GIVEN** the GUI Client exited on Shows after the user opened a Music collection
- **WHEN** the GUI Client starts and the user opens Music
- **THEN** Home was the first page shown, and Music opens with that collection open

### Requirement: The Music list is the canvas tree

The Music list SHALL show the artists of each open collection as a tree of artist rows, album rows, and track rows (an artist with exactly one album SHALL show its track rows with no album row), with a letter heading above the first artist of each letter, under that collection's row (`gui-tree-navigation`). A press on an artist row SHALL pick the artist and the Hero SHALL show its artist page, as the requirement "A picked Music artist shows an artist page" states. A press on an album row SHALL pick the album. Neither press SHALL open or close its row. A double-click on an artist or album row SHALL open or close it, as every GUI tree parent row does. A press on a track row SHALL pick its album. A double-click on a track row SHALL play that track as the Enter play does.

#### Scenario: A track is double-clicked

- **WHEN** the user double-clicks a track row of the list
- **THEN** the queue is replaced and the track plays
- **AND** with autoload on the queue holds that track's album in disc and track order starting at the track, and with autoload off the track alone

#### Scenario: An album is opened

- **WHEN** the user double-clicks an album row whose tracks are not loaded
- **THEN** the album opens, its tracks appear when they load, and the Hero shows the album

#### Scenario: An album is pressed

- **GIVEN** an album row is closed
- **WHEN** the user presses the album row once
- **THEN** the Hero shows the album
- **AND** the album row stays closed

#### Scenario: A track row is pressed

- **WHEN** the user presses a track row
- **THEN** the Hero shows the track's album
- **AND** no row becomes selected

#### Scenario: An artist row is pressed

- **GIVEN** an artist row is closed
- **WHEN** the user presses the artist row once
- **THEN** the Hero shows the artist page
- **AND** the artist row stays closed

#### Scenario: The rows show their facts

- **WHEN** the list paints an album row and a track row
- **THEN** the album row shows the album's year and the track row shows the track number

#### Scenario: The list is loading or empty

- **WHEN** the destination's collections are loading or hold no artists
- **THEN** the list paints a loading state or an empty text

### Requirement: A picked Music artist shows an artist page

A press on a Music artist row SHALL pick the artist, and the Hero SHALL show the artist page for it. The press SHALL NOT open or close the row. The artist page SHALL paint in the Hero's stacked column: the artist's artwork, the artist name as its title, and a meta line with the artist's album count, the span of the artist's release years, and the artist's track count and total time once every album of the artist has loaded its tracks. Its actions SHALL be Play, Shuffle, and Enqueue. Its list band SHALL show the artist's tracks grouped by album, in the order of the albums in the list and then in disc and track order, with one album section for each album, as the requirement "The artist page shows each album as a section" states. The artist page SHALL offer no More actions control.

Play, Shuffle, and Enqueue SHALL act on the whole artist: every album of the artist that the list holds under the artist row's collection, in the list's album order. The artist page's Shuffle SHALL therefore play the whole artist, unlike the album Hero's Shuffle, which plays its one album. A double-click on a track row of the page, its hover Play control, or Enter while the pointer rests on it SHALL replace the queue and start playback from that track through the rest of the tracks that the page shows, in the page's order, and it SHALL NOT stop at the end of the track's album. A track row's hover Enqueue control SHALL append only that track. A press on a track row SHALL change nothing. A press on an album header SHALL open or close its section and change nothing else.

The artist page SHALL load the tracks of every album of the artist when the artist is picked, and SHALL show each album's group as its tracks arrive. An album whose tracks have not loaded SHALL show its header and no rows, and SHALL NOT be part of a played sequence. The artist's row SHALL stay marked in the list while the Hero shows its page. A press on an album row or a track row of the list SHALL end the artist page and show that album. The artist page SHALL NOT be saved in the launch location.

#### Scenario: An artist row is pressed

- **GIVEN** the Hero shows an album
- **WHEN** the user presses a Music artist row
- **THEN** the Hero shows the artist page for that artist, and the artist row is marked
- **AND** the artist row does not open or close

#### Scenario: The page fills in as the tracks load

- **GIVEN** the user presses an artist whose albums have not loaded their tracks, and every album section is open
- **WHEN** the tracks of the albums arrive
- **THEN** each album's group shows its tracks as they arrive, and the track count and total time show in the meta line once every album has loaded

#### Scenario: A track is played from the artist page

- **GIVEN** the artist page shows three loaded albums
- **WHEN** the user double-clicks the first track of the second album
- **THEN** the queue is replaced and playback starts at that track
- **AND** the queue holds that track, the rest of the second album, and every track of the third album, in order

#### Scenario: Enter plays the hovered artist page track

- **WHEN** the pointer rests on a track row of the artist page and the user presses Enter
- **THEN** the track plays as a double-click on the row plays it

#### Scenario: Play acts on the whole artist

- **WHEN** the artist page shows an artist with two albums and the user presses Play
- **THEN** the queue is replaced with every track of the first album followed by every track of the second album, and playback starts at the first track

#### Scenario: Enqueue acts on the whole artist

- **WHEN** the artist page shows an artist with two albums and the user presses Enqueue
- **THEN** every track of the first album followed by every track of the second album is appended to the queue, and the queue's current item does not change

#### Scenario: Shuffle acts on the whole artist

- **GIVEN** the artist page shows an artist with two albums
- **WHEN** the user presses the artist page's Shuffle control
- **THEN** the queue is replaced with every track of the first album and of the second album, in shuffled order

#### Scenario: An album row ends the artist page

- **GIVEN** the Hero shows an artist page
- **WHEN** the user presses an album row of the list
- **THEN** the Hero shows that album

#### Scenario: A track row of the list ends the artist page

- **GIVEN** the Hero shows an artist page
- **WHEN** the user presses a track row of the list
- **THEN** the Hero shows the album of that track

#### Scenario: A selection that drops the artist

- **GIVEN** the Hero shows the artist page of an artist in Hip-Hop
- **WHEN** a refresh lands and the destination no longer holds that artist
- **THEN** the Hero shows an album, as the requirement "Music keeps its last picked album" states

#### Scenario: A selection that keeps the artist

- **GIVEN** the Hero shows the artist page of an artist in Hip-Hop
- **WHEN** the user opens Soul and Hip-Hop closes
- **THEN** the Hero still shows the artist page

#### Scenario: The artist page is not kept across a restart

- **GIVEN** the GUI Client quit while the Hero showed an artist page
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Hero shows the album it last showed in Music, and no artist page

#### Scenario: The overlay shows the artist page

- **GIVEN** the arrangement is Narrow
- **WHEN** the user presses a Music artist row and then chooses View Detail from the row's menu
- **THEN** the Hero overlay opens and shows the artist page

### Requirement: The artist page shows each album as a section

The artist page's list band SHALL show each album of the artist as one section: an album header, then the album's track rows. The header SHALL show the album's name, its release year while the Service names one, and whether the section is open. The album's name SHALL show in the colour of that album's Branch swatch in the Music list. The header SHALL show no Branch swatch, artwork, or hover controls.

#### Scenario: Each album has a header

- **GIVEN** the artist page shows an artist with three albums
- **WHEN** the list band paints
- **THEN** it shows three album headers in the list's album order, each with the album's name and release year, and each followed by its section

#### Scenario: A yearless album shows no year

- **GIVEN** the Service names no release year for an album of the artist
- **WHEN** the album's header paints
- **THEN** the header shows the album's name and its open state, and no year

#### Scenario: The header colour matches the album's swatch

- **GIVEN** the Music list shows the artist open with no filter, and its second album row shows a Branch swatch
- **WHEN** the artist page shows the same artist
- **THEN** the second album header shows the album's name in the colour of that album row's Branch swatch

#### Scenario: A filter keeps the header colour

- **GIVEN** the artist page shows an artist with three albums
- **WHEN** the user types a Music list filter that shows only the artist's third album
- **THEN** the third album row's Branch swatch and the third album header show the same colour as before the filter

#### Scenario: The header shows no swatch

- **WHEN** the artist page shows an album header
- **THEN** the header shows no Branch swatch, no artwork, and no hover controls

### Requirement: A press on an album header opens or closes its section

A press on an artist page album header SHALL close the section while it is open, and open it while it is closed. A section that opens SHALL close the open section of the page. An open section SHALL show the album's track rows. A closed section SHALL show its header and no track rows. The press SHALL NOT pick a row, start playback, change the queue, or change the Music list. A section's open state SHALL NOT change the artist page's Play, Shuffle, or Enqueue.

#### Scenario: A press opens a closed section

- **GIVEN** an album section of the artist page is closed
- **WHEN** the user presses its album header
- **THEN** the section opens and shows the album's track rows, and the header shows that the section is open

#### Scenario: Opening a section closes the open one

- **GIVEN** the first album section of the artist page is open
- **WHEN** the user presses the third album's header
- **THEN** the third section opens and the first section closes

#### Scenario: A press closes an open section

- **GIVEN** an album section of the artist page is open
- **WHEN** the user presses its album header
- **THEN** the section closes, its track rows do not show, and its header stays

#### Scenario: A header press changes no playback

- **GIVEN** a track plays and the queue holds three items
- **WHEN** the user presses an album header of the artist page
- **THEN** the same track plays, the queue holds the same three items, and the Music list's picked row does not change

#### Scenario: Play ignores the open state

- **GIVEN** the artist page shows an artist with two albums, both sections closed
- **WHEN** the user presses Play
- **THEN** the queue is replaced with every track of the first album followed by every track of the second album

### Requirement: Artist page sections start from defaults and keep their state for the session

When the artist page first shows an artist in a session, the album of the playing track SHALL start open if the artist has it. Else, one album SHALL start open, and several albums SHALL start closed. A later track change SHALL NOT open or close a section. When the page shows the artist again in the session, its sections SHALL be as the user left them. A restart SHALL apply the defaults again.

#### Scenario: Several albums start closed

- **WHEN** the user picks an artist with four albums
- **THEN** the artist page shows four album headers, every section is closed, and no track row shows

#### Scenario: One album starts open

- **WHEN** the user picks an artist with one album
- **THEN** the artist page shows that album's header with its section open and its track rows showing

#### Scenario: The playing album starts open

- **GIVEN** a track of an artist's second album plays
- **WHEN** the user picks that artist, with four albums, for the first time in the session
- **THEN** the second album's section is open and every other section is closed

#### Scenario: A track change opens no section

- **GIVEN** the artist page shows the second album open
- **WHEN** playback moves to a track of the artist's third album
- **THEN** the second album's section stays open and the third album's section stays closed

#### Scenario: The sections stay as the user left them

- **GIVEN** the user opened the artist page's third album section
- **WHEN** the user picks another artist and then picks the first artist again
- **THEN** the third album's section is open and every other section is closed

#### Scenario: A restart applies the defaults

- **GIVEN** the user opened the third album section of an artist with four albums
- **WHEN** the GUI Client starts again, no track plays, and the user picks that artist
- **THEN** every section of the artist page is closed

### Requirement: The letter rail jumps a name-sorted list

A Library list sorted by name SHALL show letter headings and a letter rail from A to Z. A flat list SHALL count as sorted by name exactly while its active sort is Title or Author. In a Music tree with collection rows, the rail SHALL show and jump only inside the open collection (`gui-tree-navigation`). A Movies library in Grouped mode SHALL show no letter headings and no letter rail; in Flat mode sorted by Title it SHALL show letter headings and the letter rail. The rail SHALL show only the letters that have rows. A press on a letter SHALL scroll the list to the first row whose sort key starts with that letter; it SHALL pick and select nothing. In the Shows tree a press on a letter SHALL open that letter's row (`gui-tree-navigation`). The rail's keyboard path SHALL be the list's `/` filter. A list sorted by date SHALL show no letter headings and no rail. The Library summary panel SHALL show no letter headings and no rail. An Emby library that is not a homevideos feed view SHALL show no collection dropdown: the rail or grouped tree covers its letters, as it does for Shows.

#### Scenario: A plain Emby library paints the rail and no collection dropdown

- **WHEN** a Movies library in Flat mode paints its list sorted by Title
- **THEN** the list is flat and sorted by name, it shows the letter rail, and no collection dropdown shows

#### Scenario: A date sort hides the rail

- **WHEN** the user sorts a Movies library in Flat mode by Newest
- **THEN** the list shows no letter headings and no rail

#### Scenario: A title sort shows the rail on a feed list

- **WHEN** the user sorts Feeds by Title
- **THEN** the list shows letter headings and the rail over the entry titles

#### Scenario: A letter is pressed

- **WHEN** the user presses the letter B on the rail of a Music artist list with no collection rows
- **THEN** the list scrolls so that the first artist whose sort name starts with B is fully visible
- **AND** the Hero does not change

#### Scenario: A letter has no rows

- **WHEN** no row of a name-sorted list starts with Q
- **THEN** the rail shows no Q

### Requirement: The Hero shows the picked item with its actions

The Hero SHALL show the picked album with its square artwork, its title, its meta line, and its tracklist, or, while an artist is picked, the artist page that the requirement "A picked Music artist shows an artist page" states. The album Hero's meta line SHALL show the artist, then the album's year, track count, and total time. It SHALL NOT show the selected collections, the artist's album count, or the artist's track count and total time: those facts belong to the Library Status bar and the artist page. It SHALL offer Play, Shuffle, Enqueue with the key hint `a`, and More actions. Shuffle SHALL play the picked album's own items shuffled, as the album's menu Shuffle entry does, and SHALL leave the artist's other albums out of the queue. Play SHALL replace the queue and start the item without any confirmation prompt (user decision 2026-11-27: no confirmation stands before a queue replacement). More actions SHALL open the item's menu. A tracklist row SHALL show the hover controls that the requirement "GUI Library rows show hover controls" defines, and a double-click on a tracklist row SHALL play that track, as it does in every Workspace list (Shows episodes, Audiobooks chapters, Feeds entries). The tracklist row of the track playing at the playhead SHALL show as the playing row, as the requirement "Library lists and Workspace tables paint through shared parts" states.

#### Scenario: The Hero paints a picked album

- **WHEN** the user picks the album Licensed to Ill
- **THEN** the Hero shows, from top to bottom, the square artwork, the title Licensed to Ill, a meta line with the artist, the year, the track count, and the time, the actions, and the tracklist
- **AND** the Hero shows no selected collections, no album count, no artist track count, and no artist total time

#### Scenario: Shuffle plays the picked album alone

- **GIVEN** the Hero shows a picked album of an artist with two albums
- **WHEN** the user presses the Hero's Shuffle control
- **THEN** the queue is replaced with the picked album's playable items in shuffled order, and the artist's other album contributes nothing

#### Scenario: Play next from the Hero

- **WHEN** the Hero shows a picked album
- **THEN** it offers no Play next control, and the `n` key admits nothing

#### Scenario: A tracklist row's hover controls

- **WHEN** the pointer is over a tracklist row and the user presses its Enqueue control
- **THEN** that track is appended at the end of the queue

#### Scenario: A tracklist row is played

- **GIVEN** the pointer is over a tracklist row
- **WHEN** the user presses the row's Play control, or double-clicks the row
- **THEN** the track plays: the queue is replaced, as a double-clicked list track is

#### Scenario: More actions opens the item menu

- **WHEN** the user presses the Hero's More actions control
- **THEN** the item's menu opens in the row-menu look, and each entry runs its action for that item

### Requirement: The top bar shows the sections and Search

The window SHALL show a top bar with a Home icon and the destination tabs as its global header. Once Search is presented, the top bar SHALL show the Search control at its right end, and a press on the control SHALL open the Search field there. A press on a tab SHALL make its destination active. In Mini the top bar SHALL show no tab strip, no dropdown, and no Playlists icon: the tab strip's place SHALL show a title that names Queue while the Queue shows, otherwise the current tab or Playlists (or `Libraries` while none of them is current), and the navigation rail (`gui-navigation-rail`) SHALL list the sections. A press on the rail's Queue section SHALL show the Queue, and a press on any other section SHALL act as a press on that tab or on the Playlists icon. The Home icon SHALL stay beside the title. The Search field SHALL search all enabled Services (or the single Service selected in its attached Service scope dropdown), show results grouped under Service Group headings below the field, and activate a result by Enter or a press. In a pinned window, a destination press SHALL follow `gui-pin-window` "A section press browses in place in the Queue view".

#### Scenario: A tab is pressed

- **WHEN** the user presses the Music tab
- **THEN** Music becomes the active destination and its tab is marked current

#### Scenario: The rail holds the tabs in Mini

- **GIVEN** the arrangement is Mini and the Library shows Shows in the Queue's place
- **WHEN** the window paints the top bar
- **THEN** the Home icon shows, then the title Shows, and no tab strip and no dropdown
- **AND** the rail marks Shows

#### Scenario: The title names Queue while the Queue shows

- **GIVEN** the arrangement is Mini and the Queue shows
- **WHEN** the window paints the top bar
- **THEN** the title is Queue
- **AND** the rail marks Queue

#### Scenario: The Queue section shows the Queue

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Library shows
- **WHEN** the user presses Queue in the rail
- **THEN** the Queue shows in the Library's place

#### Scenario: A tab is pressed in Mini while the Queue shows

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Queue shows
- **WHEN** the user presses a destination in the rail
- **THEN** that destination becomes active and the Library shows in place of the Queue

#### Scenario: The active destination's tab is pressed again in Mini while the Library shows

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Library shows for an active destination
- **WHEN** the user presses that destination in the rail again, or the Home icon while the Home content is present
- **THEN** the Library's press flips the view back to the Queue

#### Scenario: A different destination's tab is pressed in Mini while the Library shows

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Library shows for an active destination
- **WHEN** the user presses a rail destination that is not active
- **THEN** that destination becomes active and the Library stays showing

#### Scenario: A tab is pressed in a pinned Queue view

- **GIVEN** the window is pinned and shows the Queue view with the Queue showing
- **WHEN** the user presses a destination in the rail
- **THEN** that destination becomes active and its list shows in the Queue column's place
- **AND** the window keeps its width and does not open the Full view

#### Scenario: Search opens from the keyboard

- **GIVEN** the Library panel shows
- **WHEN** the user presses `Ctrl+K`
- **THEN** the Search field in the top bar has focus

#### Scenario: A Search result is activated

- **WHEN** the user activates a Search result
- **THEN** the GUI Client opens the result's destination on that item

### Requirement: Search sends a settled query and shows only its answer

The Search field SHALL send a query only after the typing stops for a short interval. While a query runs with no rows yet arrived, the results SHALL show a loading state. A result that answers an older query SHALL change nothing. When every queried Service fails, the results SHALL show a failure state and no rows. A result whose item type has no Library destination SHALL NOT show. An emptied field SHALL clear the results at once, and Esc SHALL clear the field and close the results.

#### Scenario: Fast typing sends one query

- **WHEN** the user types several characters in quick succession in the Search field
- **THEN** the window sends one query after the typing stops

#### Scenario: An older answer arrives late

- **GIVEN** the user changed the query while the earlier query was running
- **WHEN** the answer to the earlier query arrives
- **THEN** the results do not change

#### Scenario: A query fails

- **WHEN** every queried Service for the running query fails
- **THEN** the results show the failure state and no rows

### Requirement: Global Search queries all enabled Services asynchronously

Global Search SHALL query every enabled, available searchable Service (Emby, Audiobookshelf, Subsonic, Feeds), even when Emby is disabled or not configured, and SHALL exclude Management Services. Remote Services SHALL run asynchronously and independently; Feeds SHALL match synchronously. Superseded query responses SHALL be discarded. A failure state SHALL appear only when every queried Service fails; partial failures SHALL keep hits from succeeding Services. When no searchable Service is available, Search SHALL show its empty state without error.

#### Scenario: Multiple Services return matches asynchronously

- **GIVEN** Emby, Subsonic, Audiobookshelf, and Feeds are enabled and available
- **WHEN** the user enters a search query with scope set to All
- **THEN** each Service searches independently without blocking the others
- **AND** matching results appear progressively as each Service completes

#### Scenario: Global Search works without Emby

- **GIVEN** Emby is disabled or not configured, and Subsonic and Feeds are enabled and available
- **WHEN** the user enters a search query
- **THEN** Subsonic and Feeds are queried and their matching results are shown

#### Scenario: Superseded query response is discarded

- **GIVEN** the user typed an earlier query and then changed it to a newer query before the earlier query finished
- **WHEN** a Service response for the earlier query arrives
- **THEN** the earlier response is discarded and the displayed results continue to reflect the newer query

#### Scenario: One Service fails while others succeed

- **GIVEN** Emby and Subsonic are queried for the same search term
- **WHEN** Subsonic fails and Emby returns matching results
- **THEN** Emby's results remain displayed under its heading and no full-list failure notice replaces them

#### Scenario: Every queried Service fails

- **GIVEN** every queried Service returns an error for the active query
- **WHEN** all in-flight queries finish
- **THEN** the Search results list shows its failure state

#### Scenario: No searchable Services are enabled

- **GIVEN** no searchable Service is enabled and available
- **WHEN** the user enters a search query
- **THEN** no remote search request is sent and the Search results list shows its empty state

### Requirement: Global Search groups results under Service headings

Global Search results SHALL be grouped under Service Group headings (Structural rows) in canonical Service order, omitting any Service with no hits. Each result row SHALL carry media-kind and context metadata distinguishing its item kind. Keyboard highlight navigation over Search results SHALL step over Structural rows and rest only on selectable result rows.

#### Scenario: Services with no matches omit their heading

- **GIVEN** Emby and Feeds return matches and Subsonic returns none
- **WHEN** the Search results list paints
- **THEN** Group headings appear for Emby and Feeds only, with their matching rows beneath each heading

#### Scenario: Highlight navigation skips Service headings

- **GIVEN** Search results are displayed under one or more Service Group headings
- **WHEN** the user moves the highlight up or down with the keyboard
- **THEN** the highlight moves only between selectable result rows and never lands on a Group heading

### Requirement: Global Search attaches an icon-only Service scope dropdown to the search input

When two or more searchable Services are available, the expanded Search control SHALL attach a pointer-only, icon-only dropdown button to the search textbox showing only the active Service mark (or an all-Services icon by default) with no text label, plus an accessible name and tooltip. This dropdown is pointer-only and carries no keyboard chord. When fewer than two searchable Services are available, the button SHALL be omitted. Its menu SHALL list All and each enabled searchable Service with its Service mark and name. Interacting with the dropdown SHALL NOT collapse Search, clicking outside SHALL close the menu, and pressing Escape while the menu is open SHALL close only the menu first. Selecting a Service SHALL restrict queries and results to it, reusing already-landed results without re-querying, and widening back to All SHALL query only unqueried Services. If the selected Service becomes unavailable while Search is open, scope SHALL reset to All.

#### Scenario: Icon-only scope button appears with multiple Services

- **GIVEN** Emby and Audiobookshelf are enabled and available
- **WHEN** the user expands the Search control
- **THEN** an icon-only dropdown button is attached to the search input showing the all-Services icon with no text label

#### Scenario: Scope button is omitted with one Service

- **GIVEN** only one searchable Service is enabled and available
- **WHEN** the user expands the Search control
- **THEN** no Service scope dropdown button is shown

#### Scenario: Restricting search to a single Service before typing

- **GIVEN** Emby and Subsonic are enabled and available
- **WHEN** the user opens the scope dropdown, selects Subsonic, and types a query
- **THEN** the attached dropdown button shows the Subsonic Service mark with no text
- **AND** only Subsonic is queried and only Subsonic results are displayed

#### Scenario: Narrowing an already-loaded All search to one Service

- **GIVEN** a search under All has returned results from Emby and Feeds
- **WHEN** the user selects Feeds from the scope dropdown without changing the query
- **THEN** only Feeds results remain displayed and no new remote search request is sent

#### Scenario: Widening from one Service back to All queries only missing Services

- **GIVEN** the user searched under Subsonic only and Subsonic results have landed while Emby is also available
- **WHEN** the user switches the scope dropdown to All without changing the query
- **THEN** Emby is queried for the active query while Subsonic's landed results are kept without re-querying Subsonic

#### Scenario: Selected Service becomes unavailable while Search is open

- **GIVEN** Search is open and restricted to Subsonic
- **WHEN** Subsonic becomes disabled or unavailable
- **THEN** the Service scope resets to All

#### Scenario: Escape closes the open scope menu before dismissing Search

- **GIVEN** the Search control is expanded and the Service scope menu is open
- **WHEN** the user presses Escape once
- **THEN** the scope menu closes and the Search input remains expanded with focus
- **WHEN** the user presses Escape a second time
- **THEN** the Search control dismisses

### Requirement: Global Search state is non-persistent

Global Search SHALL NOT persist queries, results, or Service scope across sessions or dismissals. Dismissing Search or activating a result by pointer press or keyboard SHALL clear the query and results, collapse the Search control, and reset the Service scope to all Services.

#### Scenario: Dismissing or activating by pointer or keyboard resets scope to All

- **GIVEN** the user restricted Global Search to Audiobookshelf and results are shown
- **WHEN** the user dismisses Search or clicks or activates a result, and later expands Search again
- **THEN** the Search control collapses after activation, the query is empty on reopen, and the Service scope is reset to all Services

### Requirement: The Library column shows no bottom bar

The Library column SHALL show no bar under its list in any destination: no location, no key hints, and no prefix state. A Library list and the Playlists list SHALL end a clear gap above the window's bottom edge.

#### Scenario: Music shows no bottom bar

- **GIVEN** Music is active with an album picked
- **WHEN** the Library column paints
- **THEN** the list ends a small gap above the bottom of the column, and no bar shows in the gap

### Requirement: Artwork comes from the core's image cache

The window SHALL paint artwork (the Library art, the queue card art, and the trickplay sheets) only from the mbv image cache. A section SHALL carry a reference to an image, never the image's bytes. The window SHALL load a referenced image from the Client core, and the Client core SHALL answer from its image cache. The window SHALL make no network request for an image.

#### Scenario: An album is picked

- **WHEN** the user picks an album whose artwork is not yet cached
- **THEN** the Hero paints the artwork placeholder until a later update references the cached image
- **AND** the window content makes no network request for the artwork

#### Scenario: The same image shows again

- **GIVEN** the window already loaded an album's artwork
- **WHEN** the user picks a different album and then picks the first album again
- **THEN** no update carries the artwork's bytes

#### Scenario: A referenced image is no longer cached

- **GIVEN** an update referenced an image
- **WHEN** the Client core no longer holds that image when the window loads it
- **THEN** the window shows the image's loading state in its place

### Requirement: Library lists and Workspace tables paint through shared parts

The Library's pills, the Hero's meta line, letter headings, scrollers, Workspace tables, and Hero action buttons SHALL each have one painter that every destination in scope uses. Every list of data in the GUI (each Library list, the Playlists tree, the Queue, and each Hero Workspace table, the Music artist page included) SHALL paint through the one list component, and no list SHALL paint a row of its own. A Library list row and a Playlists row SHALL have one of three levels, and every row of one level SHALL look the same in every list that paints the same List layout, with the look of that level in the Music list:

- A flat row is every row of a flat list. A tree root row is a tree list's item row above its child rows (a Music artist, a Shows series, a Playlists playlist, and each item directly under a Shows section). Each SHALL paint with its art thumb (`library-row-artwork`) when the item has art. All flat rows SHALL share one look, and all tree root rows SHALL share one look.
- A branch row (the Music album row's look) is a Music album or a Shows season. It SHALL paint as the list's branch row.
- A leaf row (the Music track row's look) is a Music track, a Shows episode, or a Playlists item. It SHALL paint as the list's leaf row.

A destination SHALL supply the row's data and the meaning of its acts, and SHALL NOT supply or restate the row's look, its structure, or its handlers. The Queue and each Workspace table SHALL keep their own look through their own values of the list's look tokens, and SHALL share the list's mechanics: scrolling, the visible-row window, selection, hover, the hover controls, the row menu, and the play marks. The list rows and the Workspace table rows SHALL carry one play state, and the played title tone and the resume percent SHALL come from one derivation shared by both; no destination SHALL convert the play state into a second state of its own. A plain Emby library's row SHALL carry the play state its item carries, derived by the one shared Emby derivation, in plain mode and in an Emby homevideos feed view alike. A row whose item carries a play state SHALL show its played or unplayed mark and look, as the requirement "Rows mark their played state" states; a row whose item carries no play state SHALL show neither. A Workspace table SHALL paint a number cell, a title, a duration, and a progress run, and a sectioned body's rows SHALL show the row's own facts: a Music track's number, title, and duration, and a Shows episode's title, runtime, and description. Every Workspace table but a sectioned body's (the album Hero's tracklist, the artist page's list band, and a Shows series' season band) SHALL paint a header row. When the Hero pane is too narrow for every column, the Workspace table SHALL drop the progress run first and the duration next, and SHALL keep the number cell and the title. The row that plays at the playhead SHALL show as the playing row over its whole width, with its title emphasised and a playing mark in place of its number. In a Music Hero's Workspace table, the playing row SHALL show only the playing mark in place of its number, and in a Shows series' season band the playing episode's row SHALL show the playing mark with no playing fill. A sectioned body's row titles, a Music track's and a Shows episode's alike, SHALL share one style: bold and in the sand accent `#DABC7F` whether the row is played or playing or not, with the check mark alone showing the played state, with no indent before a title that has no playing mark. A season band episode row's hover controls SHALL stand on its title line, over the runtime, and never over its description. The playing mark SHALL move while playback plays, and SHALL stand still while playback is paused. A highlight that is not the playing row SHALL still mark focus only. An Audiobooks chapter row SHALL show its number when it is not the playing row. The Music artist page's album headers and a Shows series' season headers SHALL be heading rows of their Workspace table, which no press selects; a press on one SHALL open or close its section, and a season header SHALL also carry the season's own controls.

#### Scenario: A list row looks the same in every destination

- **WHEN** a Home, Emby, Audiobooks, Podcasts, or Feeds row paints in the Compact list layout
- **THEN** it paints with the same height, title, subtitle, trailing text, and selection fill as every other flat row
- **AND** a Music artist, Shows series, or Playlists playlist row paints with the same height, title, subtitle, trailing text, and selection fill as every other tree root row

#### Scenario: Continue watching shows the time left

- **WHEN** a Home Continue watching row paints
- **THEN** its trailing text is the time left in that item

#### Scenario: A nested row keeps its look

- **WHEN** a Shows season row, a Shows episode row, or a Playlists item row paints
- **THEN** a season paints as the branch row and an episode or a Playlists item paints as the leaf row, each without a thumb
- **AND** a season looks as a Music album row looks, and an episode or a Playlists item looks as a Music track row looks

#### Scenario: The Queue keeps its look on the shared list

- **WHEN** the Queue paints its rows
- **THEN** each row keeps its ordinal, its title, its duration, its progress ring, its now-playing fill, its marked fill, and its divider as before this change
- **AND** its scrolling, hover, hover Play control, and row menu follow the same rules as a Library list's

#### Scenario: A played row mutes its title

- **GIVEN** a list row's item carries a play state
- **WHEN** the item is played
- **THEN** the row shows the played mark and the played look

#### Scenario: An Emby library row carries the shared play state

- **GIVEN** a plain Emby library row whose item is played, partly played with a resumable position, or not played
- **WHEN** the row paints, in plain mode or in an Emby homevideos feed view
- **THEN** a played item's row shows the played mark and the played look
- **AND** a partly played item's row shows the unplayed mark and the unplayed look
- **AND** a row of an item that is not played shows the unplayed mark
- **AND** a collection row (a folder, a boxset, or a series) carries the same state by the same derivation
- **AND** a music item's row is ordinary, whatever its stored played or resume facts

#### Scenario: A row with no play state shows no mark

- **GIVEN** a Music track row or a Playlists item row, whose item carries no play state
- **WHEN** the row paints
- **THEN** the row shows no played or unplayed mark and keeps its present look

#### Scenario: A Workspace row carries the shared play state

- **GIVEN** a Workspace destination carries a play state on its rows, as the Shows episodes Workspace and the Feeds entries Workspace do
- **WHEN** a Workspace row paints
- **THEN** the row carries the play state the list rows carry, and no second state or percent beside it
- **AND** a played row shows the played mark and look, a partly played row shows the unplayed mark and paints its progress run at its resume percent, and an ordinary row shows the unplayed mark and paints no progress run

#### Scenario: The playing Workspace row keeps its own mark

- **GIVEN** a Workspace row outside a Music Hero is the one playing at the playhead
- **WHEN** the row paints
- **THEN** the whole row shows as the playing row, its title is emphasised, and the playing mark shows in place of its number
- **AND** the row's carried play state does not change that look, and the row shows no played or unplayed mark

#### Scenario: A Music Hero's playing row shows only the mark

- **GIVEN** a track row of the album Hero or the artist page is the one playing at the playhead
- **WHEN** the row paints
- **THEN** the playing mark shows in place of its number, and the row shows no playing fill, and its title is bold and sand as every track title is

#### Scenario: A season band's playing row shows only the mark

- **GIVEN** an episode row of a Shows series Hero is the one playing at the playhead
- **WHEN** the row paints
- **THEN** it shows the playing mark and no playing fill, and its title is bold and sand as every episode title is

#### Scenario: The playing mark moves only while playback plays

- **GIVEN** a Hero list shows the row that plays at the playhead
- **WHEN** playback plays, and then the user pauses it
- **THEN** the playing mark moves while playback plays, and stands still while it is paused

#### Scenario: A playing episode or entry shows the playing mark

- **GIVEN** a Shows episode or Feeds entry in a Hero list is the one playing at the playhead
- **WHEN** its Workspace row paints
- **THEN** the row shows the playing mark

#### Scenario: A partly played row with no percent stays ordinary

- **GIVEN** a Workspace row is partly played and carries no resume percent
- **WHEN** the row paints
- **THEN** the row paints no progress run and shows the unplayed mark

#### Scenario: An artist page album label is a heading

- **WHEN** the Hero shows the Music artist page
- **THEN** each album header paints as a heading row of the artist page's Workspace table, and a press on it opens or closes its section and selects no row

#### Scenario: A season header is a heading

- **WHEN** the Hero shows a Shows series
- **THEN** each season header paints as a heading row of the season band, a press on it selects and opens that season, and it selects no list row

#### Scenario: A Music Hero paints no header row

- **WHEN** the Hero shows a picked album, an artist page, or a Shows series
- **THEN** its Workspace table paints no header row above the rows

#### Scenario: A narrow Hero pane keeps the track titles

- **GIVEN** the Hero shows an album and the Hero pane is at its minimum width
- **WHEN** the tracklist paints
- **THEN** each track row shows its number and its title, and the columns that do not fit are absent

### Requirement: Music Hero track rows show number, title, and duration with no column header

A track row of the artist page and of the album Hero's tracklist SHALL show the track's number, its title, and its duration. Neither list band SHALL show a column header row. The album Hero's tracklist SHALL show no album header.

#### Scenario: No column header on the artist page

- **WHEN** the artist page shows an open album section
- **THEN** the list band shows the album header and the track rows, and no column header row above them

#### Scenario: A track row's cells

- **WHEN** an artist page track row paints in a Hero pane wide enough for every column
- **THEN** the row shows the track's number, its title, and its duration

#### Scenario: The album Hero shows tracks only

- **WHEN** the Hero shows a picked album
- **THEN** its tracklist shows the album's track rows, no album header, and no column header row

### Requirement: The window updates only the sections that changed

The Client core SHALL send the window an update only when the content of at least one window section changed. An update SHALL carry only the changed sections, each with its own revision. The window SHALL replace only the sections that an update names and SHALL keep every other section as it was. The Client core SHALL NOT send an update only because a timer fired. When only time passed, it SHALL send an update only when a toast expires or a Library deadline passes.

#### Scenario: Nothing changes while the window is idle

- **GIVEN** playback is paused or stopped and no toast is shown
- **AND** no Library deadline is pending
- **WHEN** the user gives no input and no Service or Owner event arrives
- **THEN** the window receives no update

#### Scenario: A Library deadline passes

- **GIVEN** the user selected a Library row and gives no more input
- **WHEN** the navigation-idle gate of the Hero neighbour warm-up passes, or the retry time of an interrupted art fetch passes
- **THEN** the window receives an update that carries only the Library sections whose content changed

#### Scenario: One section changes

- **GIVEN** the Library panel shows a list
- **WHEN** the user moves the queue cursor
- **THEN** the update carries the queue section
- **AND** the update does not carry the Library list

#### Scenario: Two sections change together

- **WHEN** the active slot changes
- **THEN** the queue section, the playback section, and the playhead arrive in one update
- **AND** the window never paints the new active slot in one section and the old one in another

#### Scenario: A pick changes only the detail

- **GIVEN** the Library list shows many rows
- **WHEN** the user picks a different row
- **THEN** the update carries the Library detail
- **AND** the update does not carry the Library list

### Requirement: A repaint copies no section content

The window SHALL read a Library list, Library detail, Queue, or Settings section without copying its rows or entries. A repaint that follows a change to some other section SHALL NOT allocate a new value for a section whose revision did not change. A section update SHALL cost one copy of that section's content, however many components read it.

#### Scenario: A repaint after another section changed keeps the Queue value

- **GIVEN** the window holds a Queue section at one revision
- **WHEN** a batch updates only the Status bar section
- **THEN** every reader of the Queue section sees the same Queue value as before the batch

#### Scenario: A Library section update copies the section once

- **GIVEN** the Library panel and its destination list both read the Library list section
- **WHEN** a batch carries a new revision of that section
- **THEN** the window holds one new value of the section
- **AND** the panel and the destination list read that one value

#### Scenario: A repeated revision writes nothing

- **WHEN** a batch carries a section at the revision that the window already holds
- **THEN** the window keeps the value it holds and notifies no reader of that section

### Requirement: The playhead advances in the window between discontinuities

The Client core SHALL send the playhead (the active slot, the position, the runtime, and the paused state) only when it is discontinuous: a track change, a pause or a resume, a runtime change, a seek, or a drift past a tolerance between the position the window predicts and the position the Owner reports. Between two sends the window SHALL advance the position itself while playback is not paused.

#### Scenario: Playback runs without input

- **GIVEN** an item plays
- **WHEN** the user gives no input for ten seconds
- **THEN** the scrubber and the elapsed and remaining times advance with playback
- **AND** the window receives no playhead update

#### Scenario: The user pauses

- **WHEN** the user pauses playback
- **THEN** the window receives the playhead with the paused state and the position at the pause
- **AND** the scrubber and the elapsed and remaining times stop

#### Scenario: The user seeks

- **WHEN** the user seeks forward 30 seconds
- **THEN** the window receives the playhead with the new position
- **AND** the scrubber and the elapsed and remaining times continue from it

#### Scenario: The reported position drifts

- **GIVEN** the window's predicted position and the Owner's newest reported position differ by more than the tolerance
- **WHEN** the Client core observes that report
- **THEN** the window receives the playhead with the reported position

#### Scenario: The output reports no new position

- **GIVEN** an item plays on an output that reports its position only from time to time
- **WHEN** no new report arrives
- **THEN** the window keeps advancing its predicted position
- **AND** the window receives no playhead update

### Requirement: The window derives the values that follow the position or the wall clock

The window SHALL derive every value that follows the playback position or the wall clock from the last playhead and its own clock: the elapsed and remaining times, the finish times, the active queue row's progress, and the current Audiobooks chapter. The Client core SHALL send none of these values.

#### Scenario: A minute passes

- **GIVEN** an item plays or is paused
- **WHEN** the wall clock passes to the next minute and the user gives no input
- **THEN** the finish times show the new minute
- **AND** the window receives no update

#### Scenario: Playback enters the next chapter

- **GIVEN** the Hero shows the playing book
- **WHEN** the playback position passes into the next chapter
- **THEN** the Hero marks the next chapter as the current chapter
- **AND** the window receives no update

### Requirement: The Client core holds the player panel's interaction state

The interaction state of the player panel and the Status bar (the Queue's active row, selection, marks, prefix mode, the collapse and queue-fold toggles, and the open menu or popover) SHALL live in the Client core, not in the window content. For these surfaces the window content SHALL paint what the Client core projects and SHALL send the Client core each act the user takes on a painted target (a press, an activation, a menu request, a drag's drop, a seek) and each key with its pointer target. The Queue's viewport, hover, and drag gesture are window content state (the requirement "The window content holds the Library panel's interaction state"). The GUI Client SHALL have no Panel focus.

#### Scenario: A key arrives in the window content

- **GIVEN** the Library panel does not take the key
- **WHEN** the user presses a key while the GUI window has focus
- **THEN** the Client core resolves the chord through the one keyboard router, against the key's pointer target

#### Scenario: A queue drag drops

- **WHEN** the user drops a dragged queue row
- **THEN** the window content sends the Client core one move act that names every row the drag carries and the insertion position
- **AND** the Client core sends the move request and keeps the queue's order authority

#### Scenario: A Library drag drops

- **WHEN** the user drops a dragged Library row on the Queue
- **THEN** the window content sends the Client core one drop act that names the dragged row, the Queue's list, and the insertion position
- **AND** the Client core resolves the row's items and sends the insertion request

### Requirement: Layout and the predicted playhead are not interaction state

The layout that the container size picks SHALL NOT count as interaction state. The position that the window advances between two playhead updates SHALL be a prediction of the Client core's playhead, not interaction state. The Library panel's interaction state is the exception that the requirement "The window content holds the Library panel's interaction state" defines.

#### Scenario: A resize picks a layout

- **WHEN** the window content picks a panel state from its container size
- **THEN** the Client core's collapse and queue-fold toggles do not change

### Requirement: The window content holds the Library panel's interaction state

The Library panel's interaction state (hover, scroll, open tree nodes, filter and Search text, the open Hero overlay and item menu) SHALL live in the window content. The Queue's viewport, hover, and drag gesture SHALL also live in the window content, which reports the Queue's rows in view to the Client core. The Library panel SHALL hold no cursor and no focus. The Client core SHALL hold the data selection: the active destination, each destination's selected collection, and the Hero's item. The window content SHALL change the data selection only through the Client core.

#### Scenario: A scroll changes no data selection

- **WHEN** the user scrolls a Library list or opens a tree node
- **THEN** the window content changes its own state and the Client core's data selection does not change

### Requirement: A window that opens receives every section

When the window content mounts, it SHALL ask the Client core for its sections. The Client core SHALL answer with one update that carries every section that is present. Until that update arrives, the window SHALL paint no content.

#### Scenario: The window opens on an attached Owner

- **GIVEN** the Owner holds queue slots and the GUI launch location names a picked album
- **WHEN** the GUI Client window opens
- **THEN** the window asks for its sections once when it mounts
- **AND** the window paints the theme, the queue, the playback panel, the Library list, and the Hero as the core holds them

#### Scenario: The window mounts during the attach

- **GIVEN** the Owner attach waits for an Owner that shuts down
- **WHEN** the GUI Client starts
- **THEN** no window content mounts until the attach completes
- **AND** once it mounts, the window paints no content until its first update arrives

#### Scenario: A layout report changes nothing

- **WHEN** the window reports a layout that moves no list capacity and no region a section reads
- **THEN** the window receives no update

### Requirement: The window paints the stylesheet

The window's author stylesheet SHALL apply to the document from the first frame. The author stylesheet is the generated Tailwind sheet (`app.generated.css`), the cell-unit rule, and the theme rule. A class in the window markup SHALL paint the declarations of its rule.

#### Scenario: The window opens

- **WHEN** the GUI Client window opens
- **THEN** a Tailwind class in the markup resolves to the computed value of its rule

### Requirement: The window content follows a resize

When the surface size of the GUI Client window changes, the next presented frame SHALL lay out the window content at the new size. No later event SHALL be needed for the layout to change. When a measured box changes size for any cause (a window resize, a divider drag, a panel state change, or a content change), the layout that the window picks from that box's size SHALL follow it in the frame after the change, with no wait for a later presented frame.

#### Scenario: The user drags a window edge

- **WHEN** the user drags a window edge
- **THEN** each presented frame lays out the content at that frame's surface size

#### Scenario: A divider drag re-lays out the panel

- **WHEN** the user drags the Queue divider so the Queue panel crosses one of its state thresholds
- **THEN** the panel paints its new state in the frame after the one where its width changed

#### Scenario: A narrower column re-cuts its text

- **WHEN** a column narrows so that a title no longer fits
- **THEN** the title is cut to the new width in the frame after the one where the column narrowed

### Requirement: A resize keeps the selected row in view

A Library list whose viewport a resize moves SHALL scroll so that the destination's selected row — the row the core's detail part names — is fully visible, when that row showed in the viewport before the resize. A selection the user had already scrolled out of view SHALL stay out of view, and the first measurement of a list SHALL scroll nothing on the selection's account.

#### Scenario: The window narrows under a selected row

- **GIVEN** a Music list scrolled to its top, with the selected album's row in view and the list taller than the window
- **WHEN** the user drags the window's bottom edge up so the album's row no longer fits
- **THEN** the list scrolls so that the album's row is fully visible

#### Scenario: A scrolled-away selection stays away

- **GIVEN** the selected row is above the viewport, because the user scrolled the list down
- **WHEN** the user resizes the window
- **THEN** the list does not scroll the selected row into view

### Requirement: Pointer input never stops the GUI Client

A click, double-click, drag, or wheel step on any point of the window SHALL NOT end the GUI Client process. This holds when the input arrives after an earlier input changed the document.

#### Scenario: The user double-clicks a queue row

- **GIVEN** an earlier press rebuilt the queue rows
- **WHEN** the user double-clicks a queue row
- **THEN** the row plays
- **AND** the window stays open and accepts the next input

### Requirement: The window looks as the Svelte front end looked

Each surface of the window SHALL paint the markup structure, class strings, and computed colours of its Svelte source at commit `38248e262^` (`crates/mbv-gui/ui/src/`). A difference from that source SHALL exist only where a Blitz gap named in `design.md` (D20) forces it.

#### Scenario: The Queue panel paints at the queue column width

- **WHEN** the Queue panel paints at the queue column width
- **THEN** the panel fills that column
- **AND** no band of a colour that the Svelte panel did not paint appears

### Requirement: GUI tree parent rows open and close on double-click

A GUI tree parent row is a row that opens to child rows in the same list: a Music collection, artist, or album, a Shows series or season under its section row, and a Playlists screen playlist. On every screen, a press on a parent row SHALL pick it, a Music collection row excepted, and SHALL NOT open or close it. An opening parent row SHALL close its open siblings. A double-click on a parent row SHALL open it when closed and close it when open, and SHALL NOT play it.

#### Scenario: A series is double-clicked

- **GIVEN** the Shows list shows a closed series row under its section
- **WHEN** the user double-clicks the series row
- **THEN** the series opens and its season rows show under it
- **AND** the Hero shows the series

#### Scenario: A series is pressed

- **GIVEN** a series row is open
- **WHEN** the user presses the series row once
- **THEN** the series stays open and the Hero shows the series

#### Scenario: An open artist is double-clicked

- **GIVEN** an artist row is open
- **WHEN** the user double-clicks the artist row
- **THEN** the artist closes and its album rows no longer show

#### Scenario: A playlist is double-clicked

- **GIVEN** the Playlists screen shows a closed playlist row and the queue holds other items
- **WHEN** the user double-clicks the playlist row
- **THEN** the playlist opens and its item rows show under it
- **AND** the queue does not change and nothing starts to play

#### Scenario: A playlist plays from its Play control

- **GIVEN** the Playlists screen has a playlist row picked
- **WHEN** the user presses the playlist's Play control or the Play entry of its right-click menu
- **THEN** the playlist plays

#### Scenario: A node the filter opened is double-clicked

- **GIVEN** the Library filter shows an artist row open because one of its albums matches
- **WHEN** the user double-clicks the artist row
- **THEN** the artist closes while the filter text stays

### Requirement: An open GUI tree parent joins its child rows as one group

A GUI tree root row (a Music artist, a Shows series under a section row, a Playlists playlist) that is open SHALL show that it is open. When it shows at least one child row, those rows SHALL show as one group joined to the root, from its first child row to the last row of its subtree. A closed root, and the rows after a group, SHALL show as ordinary top-level rows. The artist rows of an open Music collection SHALL be the roots here.

#### Scenario: An open artist shows its group

- **GIVEN** the Music list shows an open artist with three album rows, one of them open with its track rows
- **WHEN** the list paints
- **THEN** the artist row shows that it is open
- **AND** the album rows and the track rows show as one group joined to the artist row, which ends at the last track or album row of the artist
- **AND** the next artist row shows as an ordinary top-level row

#### Scenario: A scrolled list keeps the group whole

- **GIVEN** an open series whose group is taller than the list
- **WHEN** the user scrolls so that only rows inside the group are in view
- **THEN** every row in view still shows as part of the group, with no break between rows

#### Scenario: An open parent with no child rows shows no group

- **GIVEN** an open album whose tracklist has not loaded, or an open playlist with no items
- **WHEN** the list paints
- **THEN** the parent row shows that it is open and no group shows under it

#### Scenario: A flat list shows no group

- **WHEN** a Home, Emby, Audiobooks, Podcasts, or Feeds list paints
- **THEN** no row shows as open and no group shows

### Requirement: The leaf rows of one parent sit in one well

The child rows that an open tree root row shows, branch rows and leaf rows, SHALL sit together in one recessed well under the root row, indented to it, with no separator between two rows. The leaf rows of an open branch row SHALL stay in the same well, indented past their branch row. A leaf row directly under a root row SHALL take no such indent. The well and its rows SHALL follow the list column's width, and a leaf row's text SHALL stay on one line.

#### Scenario: An open album's tracks sit in one well

- **GIVEN** an artist with two albums is open, and one album is open with twelve track rows
- **WHEN** the list paints
- **THEN** the two album rows and the twelve track rows show inside one well under the artist row
- **AND** the track rows are indented past their album row

#### Scenario: An open playlist's items sit in a well under the playlist

- **GIVEN** the Playlists screen shows an open playlist with items
- **WHEN** the screen paints
- **THEN** the item rows show inside one well directly under the playlist row

#### Scenario: The list column is narrowed

- **GIVEN** an open album shows a track whose title is longer than the well
- **WHEN** the user narrows the list column
- **THEN** the well narrows with the column and the track title stays on one line

### Requirement: Sibling branch rows are told apart by a swatch

Each branch row SHALL show a Branch swatch. The swatch's colour SHALL follow the row's position among all the branch rows under the same parent, so two adjacent sibling rows never show one colour while no filter narrows the list. The colour SHALL NOT change when the list scrolls or when a filter narrows it. A Music album's swatch colour SHALL also name the album on the artist page. A branch row SHALL load no artwork. Collection, root, and leaf rows SHALL show no swatch.

#### Scenario: Adjacent albums show different swatches

- **GIVEN** an open artist shows four album rows
- **WHEN** the list paints
- **THEN** each album row shows a swatch, and no two adjacent album rows show the same swatch colour

#### Scenario: A scroll keeps the swatch colours

- **GIVEN** an open series shows twelve season rows and the list shows only some of them
- **WHEN** the user scrolls the list
- **THEN** each season row keeps the swatch colour it showed before the scroll

#### Scenario: A filter keeps the swatch colours

- **GIVEN** an open series shows four season rows
- **WHEN** the user types a filter that shows only the third season
- **THEN** the third season row keeps the swatch colour it showed before the filter

#### Scenario: A playlist tree shows no swatch

- **WHEN** the Playlists screen shows an open playlist
- **THEN** no row of the playlist's group shows a swatch

### Requirement: An open branch row shows that it is open

An open branch row SHALL look different from a closed branch row. A branch row SHALL show its secondary facts, open or closed: a Music album its year and track count, and a Shows season its episode count. An open Music album SHALL also show its total time once its tracklist has loaded. The branch row the Hero shows SHALL stay marked while it is open.

#### Scenario: An album is opened

- **GIVEN** a closed album row whose tracklist has loaded
- **WHEN** the user double-clicks the album row
- **THEN** the album row shows that it is open
- **AND** its secondary facts show the year, the track count, and the total time

#### Scenario: An open album is the Hero's subject

- **GIVEN** the Hero shows an album and that album's row is open
- **WHEN** the list paints
- **THEN** the album row shows both that it is open and that it is the Hero's item

#### Scenario: An open season shows its episode count

- **GIVEN** an open season whose episodes have loaded
- **WHEN** the list paints
- **THEN** the season row's secondary facts show the episode count

#### Scenario: A closed album shows its track count

- **GIVEN** a closed album row of 10 tracks whose tracklist has not loaded
- **WHEN** the list paints
- **THEN** the album row's secondary facts show `10 tracks`

### Requirement: GUI Library rows show hover controls

While the pointer rests on a GUI Library row, the row SHALL show its hover controls at its trailing end, and they SHALL take the place of the row's trailing text. This holds for every top-level list row, every tree child row, every Hero tracklist row, every Workspace table row, and every Playlists screen row. When the pointer leaves the row, the controls SHALL go and the trailing text SHALL show again. A row's number SHALL stay while the controls show. A row whose only hover control is its expand/collapse toggle, such as a Shows section row, SHALL keep its trailing text and place that control clear of it, so the count a section row carries never hides under the pointer.

#### Scenario: The pointer rests on an album row

- **WHEN** the pointer rests on a Music album row
- **THEN** the row shows its hover controls in place of the album's year

#### Scenario: The pointer leaves the row

- **GIVEN** a row shows its hover controls
- **WHEN** the pointer leaves the row
- **THEN** the controls go and the row's trailing text shows again

#### Scenario: A tracklist row keeps its number

- **WHEN** the pointer rests on a Hero tracklist row
- **THEN** the row shows its track number and its hover controls, and the controls take the place of its duration

#### Scenario: The pointer moves onto a control

- **GIVEN** the pointer rests on a selected Music album row
- **WHEN** the pointer moves from the row onto one of its hover controls
- **THEN** the row keeps its hover look and its selection fill, and the controls carry the same look as the rest of the row

#### Scenario: The controls leave the row's divider

- **WHEN** a row that paints a divider under itself shows its hover controls
- **THEN** the divider still shows under the controls, as under the rest of the row

### Requirement: A row's hover controls follow its kind

A collection row SHALL show Play, Enqueue, and Shuffle. A collection row is an Emby folder or boxset, a Music artist or album, a Shows series or season, a Home row that names a collection, a saved playlist, or a tree root or category header (a Movies or Shows letter header, a Music collection, a Podcasts show, or a folder header of a folder feed). A header's controls act on everything under it, whether or not the header is open. A media row SHALL show Play and Enqueue. An Audiobooks chapter row SHALL show Play only. A row that cannot play, such as a Shows Upcoming row, SHALL show no hover controls. No row SHALL show a Play next control.

#### Scenario: A series row's controls

- **WHEN** the pointer rests on a Shows series row
- **THEN** the row shows Play, Enqueue, and Shuffle

#### Scenario: A top-level tree parent's controls

- **WHEN** the pointer rests on a top-level Music artist row that names an item
- **THEN** the row shows Play, Enqueue, Shuffle, and Expand/collapse
- **AND** a top-level Shows series row and a Playlists screen playlist row show the same four controls

#### Scenario: A category header's controls

- **WHEN** the pointer rests on a Shows letter header and the user presses Play
- **THEN** the queue holds the episodes of every series under that header

#### Scenario: A top-level tree parent with no item

- **WHEN** the pointer rests on a Music artist row that names no item
- **THEN** the row shows Expand/collapse alone

#### Scenario: An episode row's controls

- **WHEN** the pointer rests on a Shows episode row of the Workspace table
- **THEN** the row shows Play and Enqueue, and no Shuffle

#### Scenario: A playlist item row's controls

- **WHEN** the pointer rests on an item row of an open saved playlist
- **THEN** the row shows Play and Enqueue, and no Shuffle

#### Scenario: A chapter row's controls

- **WHEN** the pointer rests on an Audiobooks chapter row
- **THEN** the row shows Play only

#### Scenario: An Upcoming row shows no controls

- **WHEN** the pointer rests on a Shows Upcoming row
- **THEN** the row shows no hover controls and keeps its trailing text

#### Scenario: A section row keeps its count

- **GIVEN** a Shows section row whose trailing text is `2 favourites`
- **WHEN** the pointer rests on that row
- **THEN** the row shows its expand/collapse control left of `2 favourites`, and the count stays in view

### Requirement: A hover control does what the row's menu entry does

Play, Enqueue, and Shuffle SHALL each have the same effect as the entry of the same name in the row's right-click menu. A row with no right-click menu, such as an Audiobooks chapter row, SHALL play as its double-click plays it. A press on a hover control SHALL NOT also count as a press or a double-click on the row.

#### Scenario: Enqueue from an album row

- **GIVEN** the queue holds two items
- **WHEN** the user presses the Enqueue control of a Music album row
- **THEN** the album's tracks are appended after the two items, as the album's right-click Enqueue entry appends them

#### Scenario: Shuffle from a folder row

- **WHEN** the user presses the Shuffle control of an Emby folder row
- **THEN** the folder's items play in shuffled order, as the folder's right-click Shuffle entry plays them

#### Scenario: Play from a tracklist row

- **WHEN** the user presses the Play control of a Hero tracklist row
- **THEN** the track plays as a double-click on the row plays it

#### Scenario: Play from a chapter row

- **WHEN** the user presses the Play control of an Audiobooks chapter row
- **THEN** the book plays from that chapter, as a double-click on the row plays it

#### Scenario: A control press does not pick the row

- **GIVEN** the Hero shows an album
- **WHEN** the user presses the Enqueue control of another album's row
- **THEN** the Hero still shows the first album

### Requirement: A GUI tree parent row shows an expand control on hover

A GUI tree parent row SHALL show an Expand/collapse control with its other hover controls. A press on the control SHALL open the node when it is closed and close it when it is open, as a double-click on the row does. The control SHALL show which of the two a press does now. A row that is not a parent row SHALL show no Expand/collapse control.

#### Scenario: A closed artist is expanded from its control

- **GIVEN** a Music artist row is closed
- **WHEN** the user presses the row's Expand/collapse control
- **THEN** the artist opens and its album rows show under it
- **AND** nothing plays and the queue does not change

#### Scenario: An open playlist is collapsed from its control

- **GIVEN** a saved playlist row is open on the Playlists screen
- **WHEN** the user presses the row's Expand/collapse control
- **THEN** the playlist closes and its item rows no longer show

#### Scenario: A leaf row has no expand control

- **WHEN** the pointer rests on a track, episode, or playlist item row
- **THEN** the row shows no Expand/collapse control

### Requirement: A queue row shows a Play control on hover

While the pointer rests on a queue row, the row SHALL show a Play control in its right column, in place of the item's duration, at the row's trailing end. A press on the control SHALL play that slot, as a double-click on the row does. A double-click on the control SHALL NOT play the row a second time.

#### Scenario: A hovered queue row plays from its control

- **GIVEN** the queue holds five items and the second plays
- **WHEN** the user presses the Play control of the fourth row
- **THEN** the fourth slot plays and the queue order does not change

### Requirement: The GUI Client offers no Play next

The GUI Client SHALL offer no button, menu entry, hover control, or key that admits an item directly after the active slot, and none that moves a queued slot to play next. A drag or a move key moves a queued slot. A drop of a Library or Workspace row SHALL insert at the insertion position the user chose, also when that position is directly after the active slot.

#### Scenario: No Play next in the Hero or the row menus

- **WHEN** the Hero, a Library right-click menu, or the queue row menu shows
- **THEN** it shows no Play next action

#### Scenario: `n` over the Library is not a Library key

- **GIVEN** the pointer rests on a Library row
- **WHEN** the user presses `n`
- **THEN** the queue does not change, and the key goes to the Client core's keyboard router

#### Scenario: A drop directly after the active row

- **GIVEN** the second slot of the shown queue plays
- **WHEN** the user drops a Library track row at the position directly below the second row
- **THEN** the track is inserted as the third item

### Requirement: Open Shows rows in view load their children

In a Shows tree, an open series row in view whose seasons are not loaded SHALL load them, and an open season row in view whose episodes are not loaded SHALL load them. The loads SHALL start without a pick and SHALL NOT change the Hero. Only a few such loads SHALL run at one time; the rest SHALL wait, and a row that leaves the view before its load starts SHALL NOT load.

#### Scenario: Scrolling after a filter opened many series

- **GIVEN** the Library filter opened many series rows in a Shows library
- **WHEN** the user scrolls the list
- **THEN** the open series rows that come into view show their seasons when the seasons load
- **AND** no load starts for a series that never came into view

#### Scenario: A row scrolled past

- **GIVEN** an open series row is waiting for its seasons to load
- **WHEN** the user scrolls the row out of view before its load starts
- **THEN** no load starts for that series

### Requirement: Every GUI Library list header shows a refresh button

The list header of every GUI Library destination SHALL show a refresh button on its title line: Home, Music, Shows, each plain Emby library, an Emby homevideos feed view, Audiobooks, Podcasts, and Feeds. It SHALL sit directly to the left of the dropdown trigger, or of the sort control where there is no trigger, or at the right end of the title line where there is neither, as in Music. Where the title line also carries a List layout switch, the switch SHALL sit directly to the right of the refresh button and every dropdown trigger and the sort control SHALL follow it.

#### Scenario: Home title line

- **WHEN** Home paints
- **THEN** the refresh button sits directly to the left of the List layout switch

#### Scenario: Shows title line

- **WHEN** a single-library Shows destination paints
- **THEN** the refresh button sits at the right end of the title line

### Requirement: A refresh reloads the list and keeps its rows until the new ones arrive

A press on the refresh button SHALL reload the shown destination's list from its Service. The list SHALL keep its rows until the new rows arrive. A failed refresh SHALL keep the rows the list showed. A refresh SHALL NOT change the pick, the filter, the scroll position, or which rows are open.

#### Scenario: A refresh brings a new item

- **GIVEN** a Movies library shows its rows and a movie was added on the server
- **WHEN** the user presses the refresh button
- **THEN** the rows stay on screen while the refresh runs
- **AND** the new movie shows when the refresh lands

#### Scenario: A failed refresh

- **GIVEN** a list shows its rows and the Service cannot be reached
- **WHEN** the user presses the refresh button
- **THEN** the rows stay on screen

#### Scenario: Shows refresh

- **WHEN** the user presses the refresh button in a Shows destination
- **THEN** the series, the latest episodes, the premieres, and the favourites reload and the open rows stay open

### Requirement: A tree refresh reloads the children of the open rows in view

In a tree list, a refresh SHALL also reload the children of each open parent row in view: the tracks of an open Music album, the seasons of an open Shows series, and the episodes of an open Shows season. A refresh SHALL start no load for the children of an open parent row that is out of view.

#### Scenario: A refresh of an open album in view

- **GIVEN** the Music list shows an open album with its tracks in view
- **WHEN** the user presses the refresh button
- **THEN** the album stays open and its tracks reload in place

#### Scenario: An open album out of view

- **GIVEN** the Music list holds an open album that is scrolled out of view
- **WHEN** the user presses the refresh button
- **THEN** no track load starts for that album

#### Scenario: A refresh of an open series in view

- **GIVEN** the Shows tree shows an open series with its seasons in view
- **WHEN** the user presses the refresh button
- **THEN** the series stays open and its seasons reload in place

### Requirement: Rows mark their played state

A GUI row whose item carries a play state SHALL show its played or unplayed state by its look and by a mark. A played row SHALL look weaker than an unplayed row in its title, its secondary text, its trailing text, and its thumb. A partly played row SHALL be an unplayed row and SHALL keep its progress mark. Each mark SHALL carry an accessible name for its state. Every row of a list that carries a play state SHALL keep one same-size place for the mark.

#### Scenario: An unplayed row

- **GIVEN** a Home Recently added row whose item is not played
- **WHEN** the row paints
- **THEN** the row shows the unplayed mark before its trailing text
- **AND** the mark's accessible name names the unplayed state

#### Scenario: A played row

- **GIVEN** a Podcasts episode row whose item is played
- **WHEN** the row paints
- **THEN** the row shows the played mark in the unplayed mark's place
- **AND** its title, subtitle, trailing text, and thumb paint weaker than an unplayed row's
- **AND** its title is not struck through
- **AND** the mark's accessible name names the played state

#### Scenario: A partly played row

- **GIVEN** a Home Continue watching row at 40%
- **WHEN** the row paints
- **THEN** the row shows the unplayed mark and the unplayed look
- **AND** its thumb shows 40% progress along its bottom edge, as before

#### Scenario: The state changes in place

- **GIVEN** a Shows episode row that is not played
- **WHEN** the user marks the episode played and the row paints again
- **THEN** the played mark takes the unplayed mark's place
- **AND** the row's title and trailing text keep their positions

#### Scenario: A row with no trailing text

- **GIVEN** a Home row whose item carries a play state and no trailing text
- **WHEN** the row paints
- **THEN** the mark shows at the row's trailing end

#### Scenario: The hover controls cover the trailing end

- **GIVEN** a Feeds entry row that offers hover controls
- **WHEN** the pointer rests on the row
- **THEN** the mark hides with the trailing text while the hover controls show

### Requirement: Every GUI shape has one component

Every shape that the GUI paints more than once (a list of data, a Hero, a control, a text field, a popup, a bar, a Settings row, a panel) SHALL have one component that owns its look and its behaviour. Each surface that shows the shape SHALL use that component. A change to a shape's look or behaviour SHALL reach every surface that shows it, and no surface SHALL keep its own copy of the shape.

#### Scenario: A list look change reaches every list

- **WHEN** the look of a list row level changes in the one list component
- **THEN** the change shows in every Library list, the Playlists tree, the Queue, and every Workspace table that paints that level, with no other edit

#### Scenario: A control look change reaches every control

- **WHEN** the look of a button changes in the one control component
- **THEN** the change shows on every button in the window, in the Library, the Queue, the player panel, the menus, the dialogs, and the Settings screen

#### Scenario: Menus and Settings rows are not lists

- **WHEN** a menu entry or a Settings row paints
- **THEN** it paints through its own one component, the menu entry or the Settings row, and not through the list component

### Requirement: Destinations differ only in data

Every Library destination SHALL show its list and its Hero through the same list and Hero components, under the same interaction rules. A destination SHALL differ from another only in the rows, the Hero content, and the meaning of a row act that the Client core gives it. A fix to list or Hero behaviour SHALL reach every destination. A destination here is a Library tab; the Settings screen's Services and Sessions sections and the Queue's output choosers are not destinations and keep their own owners.

#### Scenario: A tree behaves the same in each destination

- **WHEN** the user presses, double-clicks, expands, collapses, hovers, or right-clicks a row in the Music tree, the Shows tree, or the Playlists tree
- **THEN** the press, the play, the toggle, the hover controls, and the row menu behave by the same rules in all three trees
- **AND** the Client core decides what each act does for that destination's item

#### Scenario: A Hero behaves the same in each destination

- **WHEN** the Hero shows an item in any destination
- **THEN** its header, art, facts, overview, cast, action row, and list band follow the same rules, and a destination with no list band shows none

### Requirement: One drag gesture serves every drag

The list row drags, the scrubber seek drag, and the two divider drags SHALL follow the pointer anywhere, also outside the window. The scrubber and divider drags SHALL end on the release, also outside the window. The list row drags and the scrubber SHALL share one gesture that starts on pointer motion after a press. A list row drag SHALL start on a press on a row the list already holds in its selection (its pick or one of its marks), so a press on any other row is the drag box's (requirement "Every list selects rows the way a desktop list does"). A list row drag SHALL take effect only on a release over its drop target (`gui-drag-and-drop`) and SHALL cancel on any other release.

#### Scenario: A Queue row drag moves the slot

- **GIVEN** the Queue holds slots
- **WHEN** the user presses anywhere on a queue row, moves the pointer, and releases over another position in the Queue's list
- **THEN** the drag preview and the insertion position follow the pointer, and the release moves the slot to the insertion position

#### Scenario: A drag leaves the list

- **WHEN** the user drags a queue row and moves the pointer outside the list, but inside the window
- **THEN** the drag continues to follow the pointer, and the Queue shows no insertion position

#### Scenario: A scrubber drag leaves the bar

- **WHEN** the user drags on the scrubber and moves the pointer off the bar
- **THEN** the seeks made so far stand, and no further seek happens until the release

#### Scenario: A Queue row drag ends outside the window

- **GIVEN** the user drags a queue row, and the insertion position shows
- **WHEN** the user moves the pointer outside the window and releases there
- **THEN** the drag ends with no move

#### Scenario: A drag returns to the window

- **WHEN** the user drags a queue row outside the window and back over the Queue's list without a release
- **THEN** the drag continues, and the preview and the insertion position follow the pointer again

#### Scenario: A divider drag leaves the window

- **WHEN** the user drags a divider and moves the pointer outside the window
- **THEN** the column width keeps following the pointer inside its allowed range, and the release ends the drag and saves the width

#### Scenario: The pointer leaves the window during a drag

- **WHEN** the pointer leaves the window while a drag is armed
- **THEN** the drag continues to follow the pointer, and the release ends it

#### Scenario: A new press cancels an armed drag

- **WHEN** a drag is armed and the user presses again
- **THEN** the armed drag cancels with no effect

#### Scenario: A scrubber press seeks

- **WHEN** the user presses on the scrubber bar
- **THEN** the player seeks to that position

#### Scenario: A scrubber drag seeks while over the bar

- **WHEN** the user drags on the scrubber with the pointer over the bar
- **THEN** the seek follows the pointer continuously, throttled

#### Scenario: Esc cancels a Queue drag

- **WHEN** the user presses Esc while a Queue row drag is armed
- **THEN** the drag ends with no move, and the key does nothing else

#### Scenario: A Library row drag ends over the Queue

- **WHEN** the user drags a Library row that offers Enqueue and releases it over the Queue's list
- **THEN** the row's items are inserted at the insertion position

### Requirement: The Hero paints one stacked column

The Hero SHALL paint its parts stacked in this order, with no part beside another: the artwork, the title, the meta line, the actions with the favourite heart, the overview, the labelled fact rows, the cast, and the list band. An absent part SHALL leave no space. The artwork and the title SHALL be pinned above the rest: they never scroll, and the meta line through the list band scroll under them as one scrolling body, which SHALL keep at least 120 px of scroll room at every supported pane height. The Wide Hero pane and the Narrow Hero overlay SHALL paint the same stack. The Hero SHALL paint no header band and no backdrop.

#### Scenario: A movie's Hero

- **GIVEN** a movie with a year, two genres, a runtime, an IMDb link, a director, a release date, a studio, an overview, and a cast
- **WHEN** the Hero shows the movie
- **THEN** the Hero shows, from top to bottom, the poster, the movie's title, a meta line with the year, the genres, the runtime, and the IMDb link, the actions, the overview, rows for the director, the release date, and the studio, and the cast names
- **AND** no part of the Hero sits beside another part, and no backdrop shows

#### Scenario: A Podcasts episode's Hero

- **WHEN** the Hero shows an episode of a podcast
- **THEN** the title is the episode's name and the meta line starts with the podcast's name, then the publish date and the duration
- **AND** no Episodes list band shows in the Hero

### Requirement: The Hero title is the picked item's own name

The Hero's title SHALL be the picked item's own name. When the item belongs to a larger unit (the series of an episode, the podcast of an episode, the feed of an entry, the artist of an album), the meta line SHALL start with that unit's name, followed by the item's short facts. A Home Hero's link to a library place SHALL be the larger unit's name when the item has one, else the title. For an episode, the series name SHALL open the series' library place, not the episode's.

#### Scenario: A flat episode names its series in the meta line

- **WHEN** a Home or flat Shows Hero shows an episode whose payload names a series
- **THEN** the title is the episode's name and the meta line starts with the series name

#### Scenario: A Home Hero's series name opens its library place

- **WHEN** the user presses the series name in the meta line of a Home Hero that shows an episode
- **THEN** the TV library becomes the active destination with that show selected
- **AND** the navigation does not select the episode

#### Scenario: A Home movie's title opens its library place

- **WHEN** the user presses the title of a Home Hero that shows a movie
- **THEN** the movie's library becomes the active destination with that movie selected

#### Scenario: A Home feed entry has a plain title

- **WHEN** a Home Hero shows a feed entry
- **THEN** the meta line starts with the feed's name, and neither the feed's name nor the title is a link

### Requirement: The Hero artwork follows the List layout

In the Compact and Large list layouts and in a list with no List layout, the Hero SHALL show a video item's poster and an audio item's cover. In the Thumbnails layout, the Hero SHALL show a video item's backdrop, or its poster when it has no backdrop, and SHALL show no artwork for an audio item. Landscape and portrait artwork SHALL fill the Hero pane's inner width (the pane width less the column's padding) and SHALL be capped at 320 px tall, cropping taller art inside the rounded box. Square artwork SHALL stay square, capped at 320 × 320 px and centred inside a wider Hero pane.

#### Scenario: A movie in Thumbnails

- **GIVEN** a Movies list in the Thumbnails layout and a movie with a backdrop
- **WHEN** the user picks the movie
- **THEN** the Hero shows the movie's backdrop and not its poster

#### Scenario: A podcast episode in Thumbnails

- **GIVEN** a Podcasts list in the Thumbnails layout
- **WHEN** the user picks an episode
- **THEN** the Hero shows no artwork and starts with the title

#### Scenario: A movie with no backdrop in Thumbnails

- **GIVEN** a Movies list in the Thumbnails layout and a movie with no backdrop
- **WHEN** the user picks the movie
- **THEN** the Hero shows the movie's poster

### Requirement: The Hero overview opens in full on request

The Hero SHALL show at most about six lines of the overview. When the overview is longer, a control under it SHALL show the rest, and a second press SHALL cut it again. A shorter overview SHALL show no control. A new pick SHALL show the new overview cut.

#### Scenario: A long overview

- **GIVEN** a movie whose overview is ten lines long at the Hero pane's width
- **WHEN** the Hero shows the movie and the user presses the control under the overview
- **THEN** the Hero first shows about six lines and the control, and after the press shows all ten lines

#### Scenario: A new pick cuts the overview

- **GIVEN** the Hero shows a full overview after a press on the control
- **WHEN** the user picks another item with a long overview
- **THEN** the Hero shows the new overview cut, with the control

### Requirement: The Hero cast is a list of names

The cast section SHALL show each person who is not a director by name only, as a names-only carded list: one bordered, rounded card with a padded row per name, the rows alternating fills, one column, with no photo, no initials, and no role. A director SHALL show in a director fact row and not in the cast. The Client core SHALL fetch no cast photo.

#### Scenario: A movie's cast

- **WHEN** the Hero shows a movie with a director and three actors
- **THEN** the cast section lists the three actors' names and no photo, initials, or role
- **AND** the director shows in the director row only

### Requirement: Each Hero fact shows in one place

Each Hero fact SHALL show in one place only. The short facts (a year, a genre, a runtime or duration, a count, an external link) SHALL be in the meta line, and the facts that need a label (a director, a full release date, a studio or network, an author, a publish date) SHALL be label and value rows. A full release date row MAY show while the meta line shows the year. A link in the meta line SHALL open that link when pressed.

#### Scenario: An IMDb link is pressed

- **WHEN** the user presses the IMDb link in a movie Hero's meta line
- **THEN** the link opens

### Requirement: The Hero list bands follow the destination

Music, a Shows series, Audiobooks, and Feeds SHALL show their Hero list band under the cast. Home, Podcasts, plain Emby libraries, and a flat Shows episode Hero SHALL NOT show a list band. The Music track band and a Shows series' season band SHALL paint bare, with no titled section header. The Audiobooks chapter band and the Feeds entry band SHALL have a titled section header. A Shows series' band SHALL show the series grouped by season, as the requirement "The Shows series Hero body groups the series by season" states. A destination SHALL map its facts onto the stacked column and SHALL NOT add a layout or paint its own copy of a part.

#### Scenario: A Feeds entry's Hero

- **WHEN** the Hero shows an entry of a feed
- **THEN** the list band holds that feed's entries, newest first, with the selected entry marked

#### Scenario: A TV series' actions act on the whole series

- **WHEN** a series is selected and the user presses the Hero's Play or Enqueue
- **THEN** every season of the series is played or appended, in season and episode order

#### Scenario: A TV series' actions act on the selected season

- **GIVEN** a series Hero whose second season is selected
- **WHEN** the user presses that season header's Play or Enqueue control
- **THEN** the second season is played or appended, and no other season's episodes are

#### Scenario: A TV series shows its seasons

- **WHEN** the Hero shows a series with three seasons
- **THEN** its list band shows the three seasons as sections, one of them open, and no season dropdown

### Requirement: No Hero shows playback progress

No Hero SHALL show playback progress: no progress bar, no resume position, and no remaining time. The queue handles playback, and Play SHALL still resume from the stored position.

#### Scenario: A partly played item shows no progress

- **GIVEN** a movie or an audiobook was played to half its length
- **WHEN** the Hero shows it
- **THEN** the Hero shows no progress bar, no resume position, and no remaining time
- **AND** a press on Play starts the item from its stored position

### Requirement: The Hero pane width stays in its range

The Wide Hero pane SHALL be 368 px wide by default and SHALL NOT be narrower: a drag SHALL hold its width between 368 px and 568 px, and never wider than the Library column width less 320 px, so a Library column too narrow for the pane and the list gives the pane its minimum. A double-click on the Hero divider SHALL reset the width to 368 px. A saved width SHALL be held in the same range again when the Library column narrows. The Playlists screen's tree column SHALL keep its own 260 px default and its 220 px to 368 px range on the Hero divider's saved width.

#### Scenario: A double-click resets the Hero pane

- **GIVEN** the user dragged the Hero pane to 420 px
- **WHEN** the user double-clicks the Hero divider
- **THEN** the Hero pane is 368 px wide and 368 px is saved

#### Scenario: The Hero pane stops at its cap

- **GIVEN** the Library column is 1100 px wide
- **WHEN** the user drags the Hero divider so the pane widens
- **THEN** the Hero pane stops at 568 px

#### Scenario: The Hero pane stops at its minimum

- **WHEN** the user drags the Hero divider so the pane narrows
- **THEN** the Hero pane stops at 368 px

#### Scenario: The Playlists tree column keeps its range

- **GIVEN** the Playlists screen paints in Wide
- **WHEN** the user drags its divider so the tree column widens
- **THEN** the tree column stops at 368 px and the saved width holds 368 px

### Requirement: The Hero pane is absent without a Hero

In Wide, while the Library section carries no Hero, the Hero pane and its divider SHALL be absent and the list SHALL take the whole Library column. A destination SHALL carry no Hero until the user picks a row in it, and a pick that no longer names a row of the list SHALL leave no Hero: a tab opened with nothing picked shows no Hero pane in Wide and no Hero overlay in Narrow. The Hero pane SHALL scroll its content on its own, apart from the list.

#### Scenario: An empty Shows destination

- **GIVEN** the arrangement is Wide
- **WHEN** a Shows destination holds no series and no recent episode
- **THEN** no Hero pane and no Hero divider show, and the list fills the whole Library column

#### Scenario: The Hero scrolls alone

- **GIVEN** the Hero shows an album with a long tracklist
- **WHEN** the user scrolls over the Hero pane
- **THEN** the Hero pane scrolls and the list does not

### Requirement: The Shows series Hero body groups the series by season

A Shows series Hero's list band SHALL show each season of the series as one section: a season header, then that season's episode rows. Each season's section SHALL be its own block, and a space SHALL separate it from the next season's block, so the next season's header never follows the previous season's last episode row directly. The band SHALL show no column header row, no season dropdown, and no label above the blocks. One season SHALL be selected at a time, and the selected season's section SHALL be the only open one. The selected section SHALL show the season's name, its episode count, and its overview before its episode rows; every other season SHALL show its header alone. A season section SHALL show no season image. A season header's hover controls SHALL take the episode count's place and SHALL leave the open state mark visible.

#### Scenario: Every season has a header

- **GIVEN** the Hero shows a series with three seasons
- **WHEN** its list band paints
- **THEN** the band shows three season headers in the series' season order, one of them open

#### Scenario: The selected season heads its own block

- **GIVEN** a season of the shown series holds an episode count and an overview
- **WHEN** the user selects that season
- **THEN** its section shows the season's name, its episode count, and its overview, then its episode rows

#### Scenario: A season without a Service fact shows none

- **GIVEN** the Service names no overview for a season
- **WHEN** its section opens
- **THEN** the section shows the season's name and its episode count, and no overview

#### Scenario: The band shows no column header and no dropdown

- **WHEN** a Shows series Hero's list band paints
- **THEN** it shows no column header row above the season headers and no season dropdown

#### Scenario: The band shows no label above the blocks

- **WHEN** a Shows series Hero's list band paints
- **THEN** the first season's block starts the band, with no label above it

#### Scenario: A season whose episodes have not landed

- **GIVEN** a season of the shown series has no episode rows yet
- **WHEN** the user selects that season
- **THEN** its section shows the season's name, episode count, and overview, and no episode rows

#### Scenario: An open season is separated from the next header

- **GIVEN** the Hero shows a series with two seasons and the first season's section is open
- **WHEN** the list band paints
- **THEN** the first season's last episode row ends its block, and a space separates it from the second season's header

#### Scenario: Closed seasons are separate blocks

- **GIVEN** the Hero shows a series with three seasons and every section is closed
- **WHEN** the list band paints
- **THEN** the band shows three season headers, each in its own block, with a space between consecutive blocks

### Requirement: A press on a season header selects and opens its section

A press on a season header SHALL select that season and open its section, and SHALL close the section that was open. A press on the selected season's header SHALL close its section and leave no season selected. The press SHALL NOT pick a row, start playback, change the queue, or change the series list. A pressed season row of the Shows All list SHALL show its series in the Hero, and SHALL select and open that season's section in the Hero body.

#### Scenario: A press opens a closed season

- **GIVEN** no season of the shown series is selected
- **WHEN** the user presses the second season's header
- **THEN** the second season is selected, its section opens, and no other section is open

#### Scenario: Selecting a season closes the open one

- **GIVEN** the first season's section is open
- **WHEN** the user presses the third season's header
- **THEN** the third season's section opens and the first season's section closes

#### Scenario: A press closes the selected season

- **GIVEN** the second season is selected and its section is open
- **WHEN** the user presses the second season's header again
- **THEN** the section closes, its episode rows do not show, and no season is selected

#### Scenario: A header press changes no playback

- **GIVEN** an episode plays and the queue holds three items
- **WHEN** the user presses a season header of the shown series
- **THEN** the same episode plays, the queue holds the same three items, and the series list's picked row does not change

#### Scenario: A season row press opens the Hero's section

- **GIVEN** the Hero shows a series and its list band holds no selected season
- **WHEN** the user presses that series' second season row in the Shows All list
- **THEN** the Hero's second season is selected and its section opens, the first season's section closes if it was open, and playback does not change

### Requirement: The series Hero's sections start from defaults and keep their state for the session

When the Hero first shows a series in a session, the season holding the playing episode SHALL start selected if the series has it. Else, a one-season series' only season SHALL start selected, and a series of several seasons SHALL start with no season selected. A later track change SHALL NOT select or open a section. When the Hero shows the series again in the session, its sections SHALL be as the user left them. A restart SHALL apply the defaults again.

#### Scenario: Several seasons start closed

- **WHEN** the user picks a series with four seasons and no episode of it plays
- **THEN** the Hero shows four season headers, every section is closed, and no episode row shows

#### Scenario: One season starts open

- **WHEN** the user picks a series with one season
- **THEN** that season's section is open and its episode rows show

#### Scenario: The playing episode's season starts open

- **GIVEN** an episode of a series' second season plays
- **WHEN** the user picks that series, with four seasons, for the first time in the session
- **THEN** the second season's section is open and every other section is closed

#### Scenario: A track change opens no section

- **GIVEN** the Hero shows the second season of a series open
- **WHEN** playback moves to an episode of the series' third season
- **THEN** the second season's section stays open and the third season's section stays closed

#### Scenario: The sections stay as the user left them

- **GIVEN** the user opened the third season's section of a series
- **WHEN** the user picks another series and then picks the first series again
- **THEN** the third season's section is open and every other section is closed

#### Scenario: A restart applies the defaults

- **GIVEN** the user opened the third season's section of a series with four seasons
- **WHEN** the GUI Client starts again, no episode plays, and the user picks that series
- **THEN** every section of the series is closed

### Requirement: Each season header carries the season's own actions

Each season header SHALL offer Play, Shuffle, and Enqueue that act on that season alone: every episode of the season, in the season's episode order. A control's press SHALL NOT select or open a section, and SHALL NOT change the Hero's own actions.

#### Scenario: A season plays on its own

- **GIVEN** the Hero shows a series with three seasons and each season holds episodes
- **WHEN** the user presses the second season's Play control
- **THEN** the queue holds the second season's episodes in their order, and no episode of the first or third season is in it

#### Scenario: A season is enqueued on its own

- **GIVEN** the queue holds one episode and the Hero shows a series with three seasons
- **WHEN** the user presses the third season's Enqueue control
- **THEN** the third season's episodes follow the episode the queue held, in their order

#### Scenario: A season's control opens no section

- **GIVEN** the first season's section is open
- **WHEN** the user presses the second season's Play control
- **THEN** the first season stays selected and open, and the second season's section stays closed

### Requirement: A Shows episode's detailed row shows its title, runtime, and description

An episode row of a series Hero's selected season SHALL be its own block, with a space between it and the next episode's block. The block SHALL show the episode's title, its runtime, and its description. The row SHALL carry the episode's play state: a played episode SHALL show its played mark, and a partly played one SHALL show its progress. The row SHALL keep its hover Play and Enqueue controls and its double-click play.

#### Scenario: A detailed episode row's facts

- **WHEN** the selected season's episode rows paint in a Hero pane wide enough for every fact
- **THEN** each row shows the episode's title, its runtime, and its description

#### Scenario: A played episode keeps its mark

- **GIVEN** an episode of the selected season is played, and another is partly played
- **WHEN** their rows paint
- **THEN** the played episode's row shows the played mark and the partly played episode's row shows its progress

#### Scenario: A detailed row plays the episode

- **WHEN** the user double-clicks an episode row of the selected season
- **THEN** the queue is replaced and playback starts at that episode, as a double-click on a Hero list row starts it today

#### Scenario: Each episode is its own block

- **GIVEN** the selected season holds four episodes
- **WHEN** its episode rows paint
- **THEN** each episode shows in its own block with its title line and its description line
- **AND** a space separates consecutive episode blocks, and no line divides them

### Requirement: The series Hero body loads every season's episodes

When the Hero shows a series, the Client core SHALL load the episodes of every season of the series, a few at a time, without waiting for the reader to open a section, and SHALL keep what it holds. Sections SHALL show their episode rows as the loads land.

#### Scenario: Sections fill in as the episodes land

- **GIVEN** the Hero shows a series whose seasons' episodes have not landed
- **WHEN** the episodes of the seasons arrive
- **THEN** each season's rows show as its load lands, with no press needed

#### Scenario: The loads are bounded

- **GIVEN** a series with twelve seasons, none of whose episodes are held
- **WHEN** the Hero shows the series
- **THEN** the Client core loads a few seasons at a time and the rest wait their turn

### Requirement: A Movies library toggles between Grouped and Flat views

An Emby Movies library SHALL show a Grouped / Flat toggle in its list header, defaulting to Grouped, and SHALL mount its summary panel (`gui-library-summary-panel`) above the list in both modes. Grouped SHALL present the letter-group tree with no letter rail, sort control, or List layout switch; Flat SHALL present the flat list with List layout, sort control, and Title letter rail. Switching modes SHALL preserve the Hero pick.

#### Scenario: Movies opens in Grouped mode by default

- **GIVEN** no saved view mode for a Movies library
- **WHEN** the user opens the Movies library
- **THEN** the toolbar toggle marks Grouped, the Movies summary panel shows at the top, and the list below paints as the Movies grouped tree with no letter rail, no sort control, and no List layout switch

#### Scenario: Switching from Grouped to Flat

- **GIVEN** a Movies library in Grouped mode with a movie selected in the Hero
- **WHEN** the user presses Flat in the toolbar toggle
- **THEN** the toolbar toggle marks Flat, the Movies summary panel stays at the top, the list below paints the full flat movie list with List layout, sort control, and letter rail, and the Hero still shows that movie

#### Scenario: Switching from Flat to Grouped

- **GIVEN** a Movies library in Flat mode with a movie selected in the Hero
- **WHEN** the user presses Grouped in the toolbar toggle
- **THEN** the toolbar toggle marks Grouped, the Movies summary panel stays at the top, the list below paints the Movies grouped tree with no letter rail, and the Hero still shows that movie

#### Scenario: Aggregate Movies library keeps its member selector in both modes

- **GIVEN** an aggregate Movies destination of two Movies libraries
- **WHEN** the user views the library in Grouped mode or in Flat mode
- **THEN** the list header shows the member-library dropdown in both modes
- **AND** changing the checked members updates the summary panel's Recent and Favourites tabs as well as the main list below

### Requirement: The Movies view mode persists per destination

Each Movies library SHALL persist its chosen view mode (`Grouped` or `Flat`) by stable destination identity whenever it changes and at orderly exit, and restore it at start. Two Movies libraries SHALL keep separate view modes. An older launch-location file without a saved Movies view mode SHALL open every Movies library in `Grouped` mode. Reset UI State SHALL clear saved Movies view modes and open Movies sections back to defaults (`Grouped`, all sections closed).

#### Scenario: Flat mode survives a restart

- **GIVEN** the user switched a Movies library to Flat mode
- **WHEN** the GUI Client restarts and the user opens that Movies library
- **THEN** the library opens in Flat mode

#### Scenario: Two Movies libraries keep separate view modes

- **GIVEN** the user switched Movies A to Flat mode and left Movies B in Grouped mode
- **WHEN** the user opens Movies B
- **THEN** Movies B paints in Grouped mode

#### Scenario: Reset UI State restores Grouped default

- **GIVEN** a Movies library saved in Flat mode
- **WHEN** the user runs Reset UI State
- **THEN** the Movies library returns to Grouped mode with all sections closed

### Requirement: The GUI Client opens its window only after the attach completes

The GUI Client SHALL complete the Owner attach before it opens a window. When the attach cannot complete, the GUI Client SHALL open no window, SHALL report the reason, and SHALL exit with a failure status.

#### Scenario: The window opens after the attach

- **WHEN** the GUI Client starts and the attach completes
- **THEN** the window opens after the attach, not before it

#### Scenario: The configuration does not load

- **GIVEN** the configuration file does not parse
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window, starts no Owner process, and exits with a failure status
- **AND** it reports the parse error

#### Scenario: The Owner process does not start

- **GIVEN** no Owner process is running and the `mbv-owner` program does not start
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window and exits with a failure status
- **AND** it reports why the Owner process did not start

#### Scenario: The Owner process refuses connections

- **GIVEN** an Owner process holds the owner lock and accepts no connections
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window and exits with a failure status
- **AND** it reports the Owner process's PID and how to stop it

#### Scenario: The Owner process is shutting down

- **GIVEN** the running Owner process is shutting down
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window while it waits for that Owner process to exit
- **AND** when it exits within the wait, the GUI Client starts a new Owner process, attaches, and then opens the window
- **AND** when it is still running at the end of the wait, the GUI Client opens no window, reports that the Owner process is still shutting down, and exits with a failure status

#### Scenario: A failure is reported where the user can see it

- **WHEN** the attach fails and the GUI Client was started from a terminal
- **THEN** the reason goes to standard error
- **AND** when the GUI Client was started with no terminal, the reason goes to a desktop notification

### Requirement: A launch location from an earlier build still restores Movies view modes

A launch-location file that an earlier build saved with Movies view modes SHALL restore each saved mode by stable destination identity, as a file that the current build saved does. A saved mode that no Movies view offers SHALL leave that library in Grouped mode.

#### Scenario: A Flat mode saved by an earlier build restores

- **GIVEN** a launch-location file that an earlier build wrote with a Movies library in Flat mode
- **WHEN** the GUI Client starts and the user opens that Movies library
- **THEN** the library opens in Flat mode

#### Scenario: A mode no view offers opens Grouped

- **GIVEN** a launch-location file that holds a view mode for a Movies library which the Movies views do not offer
- **WHEN** the GUI Client starts and the user opens that Movies library
- **THEN** the library opens in Grouped mode

### Requirement: A Podcasts library restores only the launch keys the current build writes

At start the GUI Client SHALL restore a Podcasts library's saved episode pick and saved open show only when the saved key is one the current build writes. A saved key written by an earlier build in another form SHALL restore nothing for that library: no episode is picked and every show band is closed. A key the current build writes SHALL restore as before.

#### Scenario: An episode pick saved by an earlier build

- **GIVEN** a launch location whose Podcasts entry holds an episode pick in a form an earlier build wrote
- **WHEN** the GUI Client starts and the user opens that Podcasts library
- **THEN** no episode is picked and the Hero shows no episode
- **AND** the library paints as a library with no saved pick

#### Scenario: An open show saved by an earlier build

- **GIVEN** a launch location whose Podcasts entry names its open show in a form an earlier build wrote
- **WHEN** the GUI Client starts and the user opens that Podcasts library
- **THEN** every show band is closed

#### Scenario: A current open show and pick restore

- **GIVEN** a launch location the current build wrote, holding an open show and an episode pick under that show
- **WHEN** the GUI Client starts and the user opens that Podcasts library
- **THEN** that show band is open and that episode is picked

### Requirement: The Library panel slot hosts the Ebook Reader screen with an optional Focus mode

When an ebook opens for reading, the Ebook Reader screen SHALL occupy the Library panel slot with the Queue panel visible beside it by default. Activating Focus mode SHALL hide the Queue column so the reader spans the window; deactivating Focus or closing the reader SHALL restore the Queue column and prior Library state. Opening Settings, Playlists, or Snapcast SHALL supersede the reader without losing progress.

#### Scenario: Ebook Reader shares the window with Queue by default

- **GIVEN** the window presents the Queue column and the Library panel
- **WHEN** the user opens a book in the reader
- **THEN** the Ebook Reader takes the Library panel slot and the Queue column stays visible at its left

#### Scenario: Focus mode collapses Queue while reading

- **GIVEN** the Ebook Reader is open beside the Queue column
- **WHEN** the user enables Focus mode in the reader
- **THEN** the Queue column is hidden and the Ebook Reader spans the full window width

#### Scenario: Opening Settings while reading in Focus mode

- **GIVEN** the Ebook Reader is open in Focus mode
- **WHEN** the user opens the Settings screen and later closes Settings
- **THEN** reading progress is preserved and the window returns cleanly without leaving the Queue column permanently lost

### Requirement: The tab bar fits its destinations in one row

The destination tabs SHALL form one row in one of three layouts: all names; icons, with the current name as far as the room allows; or icons for the tabs that fit, and a "+N" menu button. The current destination SHALL always be in the row, last when it does not fit among the first tabs. When the room is too small, the current name SHALL be shortened or left out, and a tooltip SHALL give the full name. The layout SHALL depend only on the width, the destinations, and the current one.

#### Scenario: Twelve destinations in a narrow row

- **GIVEN** the tab bar holds twelve destinations and the current destination is YouTube
- **WHEN** the row has room for seven tabs and the menu button
- **THEN** the row shows seven tabs, and YouTube is one of them
- **AND** the menu holds the other five destinations

#### Scenario: The current destination stays in the row

- **GIVEN** the row fits seven tabs of twelve destinations and the current destination is the ninth in library order
- **WHEN** the window paints the top bar
- **THEN** the current destination is the last tab in the row
- **AND** the seventh destination in library order is in the menu

#### Scenario: The bar narrows and then widens again

- **GIVEN** the top bar is wide enough to show every destination
- **WHEN** the window narrows until some tabs leave the row, and then widens to its first width again
- **THEN** the row shows the same tabs and the same menu entries as it showed at that width the first time
- **AND** no tab extends past the edge of the bar

### Requirement: The tab bar's menu holds the destinations that do not fit

The "+N" button SHALL show the number of destinations in the menu. The menu SHALL list each destination that is not in the row, in library order, with its icon and name. A press on an entry SHALL make that destination the current destination and close the menu. Escape and a press outside the menu SHALL close it.

#### Scenario: A menu entry is picked

- **GIVEN** the "+N" menu lists a destination
- **WHEN** the user picks that destination from the menu
- **THEN** it is the current destination and it is in the row
- **AND** the menu closes

#### Scenario: Escape closes the menu

- **GIVEN** the "+N" menu is open
- **WHEN** the user presses Escape
- **THEN** the menu closes and no tab changes

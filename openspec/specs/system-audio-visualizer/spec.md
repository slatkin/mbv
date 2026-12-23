# system-audio-visualizer Specification

## Purpose

**No Client in this repository presents this.** The text below describes the retired terminal UI. Do not design, plan, or keep parity for it; `gui-client` holds the window's behaviour.

The embedded visualizer captures the audible default system output through PipeWire and renders a stereo vectorscope without changing playback routing.

## Related

- [ADR 0009: The v key controls the audio visualizer](../../../docs/adr/0009-v-key-controls-audio-visualizer.md)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Session](../../../CONTEXT.md#session)
- [Direct remote control](../../../CONTEXT.md#direct-remote-control)
- [Cast attachment](../../../CONTEXT.md#cast-attachment)
- [queue-playback-panel](../queue-playback-panel/spec.md)
- [context-menu](../context-menu/spec.md)

## Requirements

### Requirement: Local playback can show a system-audio vectorscope

When the visualizer is selected during supported local playback, mbv SHALL capture stereo PCM from the current default PipeWire system-output monitor and display it in the queue card's artwork rectangle.

#### Scenario: Visualizer starts with local playback

- **WHEN** supported local playback begins with the visualizer selected
- **THEN** mbv starts PipeWire capture and displays vectorscope points in the queue artwork rectangle without changing mpv audio output configuration

#### Scenario: Unrelated system audio is present

- **WHEN** another application produces audio on the current default system output
- **THEN** that application's stereo PCM MAY contribute to the vectorscope

### Requirement: Queue card selects artwork or visualization

mbv SHALL keep the artwork/visualizer queue-card selection session-local: every launch SHALL display artwork when available, and pressing unmodified `v` SHALL switch between those two contents without changing the queue card's reserved rectangle. The same selection SHALL also be reachable from the queue card's context menu. When the Queue panel is visible and no playback is active, the queue card SHALL NOT be rendered and SHALL reserve zero rows instead; the selection persists and takes effect on the next playback, and pressing `v` while idle SHALL NOT create a card rectangle.

#### Scenario: Launch after selecting the visualizer

- **WHEN** a previous run ended with the visualizer selected
- **THEN** the next launch displays queue artwork instead of the visualizer

#### Scenario: User selects the visualizer

- **WHEN** the queue card is rendered, displays artwork, and the user presses unmodified `v`
- **THEN** the same queue card rectangle displays the visualizer

#### Scenario: User selects artwork

- **WHEN** the queue card is rendered, displays the visualizer, and the user presses unmodified `v`
- **THEN** the same queue card rectangle displays the current queue artwork

#### Scenario: User selects the visualizer from the queue card menu

- **WHEN** the queue card is rendered, displays artwork, and the user chooses the menu's visualizer entry
- **THEN** the same queue card rectangle displays the visualizer

#### Scenario: User selects artwork from the queue card menu

- **WHEN** the queue card is rendered, displays the visualizer, and the user chooses the menu's artwork entry
- **THEN** the same queue card rectangle displays the current queue artwork

#### Scenario: Idle queue-visible layout collapses the card

- **WHEN** the visualizer is selected, the Queue panel is visible, and no playback is active
- **THEN** no queue card rectangle SHALL be rendered and the Queue panel SHALL occupy those rows

#### Scenario: Idle visualizer selection captures no audio

- **WHEN** the user presses `v` with no playback active
- **THEN** mbv SHALL NOT start system-audio capture and SHALL NOT repaint on the visualizer's frame cadence

#### Scenario: Selected item has no usable artwork

- **WHEN** the visualizer is selected and the current queue item has no usable artwork
- **THEN** the visualizer is displayed instead of the bundled queue-card placeholder

#### Scenario: Artwork is still loading

- **WHEN** artwork is selected and a usable image fetch is still pending and the queue card is rendered
- **THEN** mbv preserves the queue card's loading reservation until the fetch resolves

#### Scenario: Terminal images are disabled

- **WHEN** terminal images are disabled and the user switches between artwork and the visualizer while the queue card is rendered
- **THEN** the queue card keeps the same fallback rectangle, artwork selection renders no terminal image, the visualizer remains available, and mbv does not fetch artwork

### Requirement: Idle queue-visible layouts issue no card image fetches

When the Queue panel is visible and no playback is active, mbv SHALL NOT fetch the card artwork for the cursor-selected item and SHALL NOT prefetch neighbour artwork for the card, because no card is rendered. Fetching SHALL resume when playback starts or the layout no longer shows the Queue panel.

#### Scenario: Idle cursor movement fetches nothing

- **WHEN** the Queue panel is visible with no playback active and the queue cursor moves
- **THEN** no card image fetch SHALL be issued for the newly selected item

#### Scenario: First playing frame after cold idle reserves the full slot

- **WHEN** playback starts before any card image has rendered this session
- **THEN** the queue card SHALL reserve its full uncached slot height while the first fetch is in flight and shrink to the image when it resolves

### Requirement: Visualizer has one embedded placement

mbv SHALL render the embedded visualizer only in the queue card's artwork rectangle and SHALL NOT reserve a separate visualizer area below the queue list or within unused playback-panel rows.

#### Scenario: Visualizer is selected

- **WHEN** the visualizer is selected in any panel mode that displays the Queue panel
- **THEN** it occupies the queue artwork rectangle and the queue list retains all rows previously reserved for a separate visualizer

### Requirement: Visualizer does not reroute playback

The visualizer SHALL NOT create, modify, or destroy persistent PipeWire nodes, links, sinks, sources, loopbacks, or modules, and SHALL NOT change or restore mpv `ao` or `audio-device` properties.

#### Scenario: Playback routing remains unchanged

- **WHEN** the visualizer is enabled during playback
- **THEN** it leaves persistent PipeWire routing and mpv audio properties unchanged

### Requirement: PipeWire visualizer failure is isolated from playback

If PipeWire is unavailable, the default monitor cannot be captured, the stream disconnects, or sample data cannot be consumed, mbv SHALL log the diagnostic, clear active vectorscope points, and keep playback and normal input handling running.

#### Scenario: Capture fails

- **WHEN** PipeWire capture becomes unavailable or its stream disconnects
- **THEN** mbv logs the diagnostic, clears active vectorscope points, and keeps playback and input handling running

### Requirement: Capture resources are bounded and cleaned up

mbv SHALL keep captured PCM in a bounded latest-sample buffer, supervise the PipeWire capture thread and stream, and release those resources after normal or failed shutdown.

#### Scenario: Capture outpaces rendering

- **WHEN** PipeWire supplies samples faster than the TUI consumes windows
- **THEN** mbv overwrites old samples and retains only the newest complete stereo samples

#### Scenario: Normal shutdown

- **WHEN** local playback ends or artwork is selected
- **THEN** mbv disconnects capture, stops its loop, joins its worker, and releases the sample buffer

### Requirement: Unsupported playback paths remain unchanged

The visualizer SHALL NOT start system-output capture for attached Emby Session playback, playback on an attached cast target, or audio-pipe playback. Playback hosted by a same-host Local daemon SHALL NOT be treated as unsupported. Direct remote Player-owner playback SHALL permit local capture because external local forwarding such as Snapcast can make that playback audible on this machine; when no such forwarding exists, the local system-output monitor is simply silent.

#### Scenario: Attached playback bypasses capture

- **WHEN** playback is hosted by an attached Emby Session or an audio pipe
- **THEN** the visualizer does not start system-output capture
- **AND** same-host Local daemon playback and direct remote Player-owner playback retain their stated capture behavior

#### Scenario: Attached cast target bypasses capture

- **WHEN** a cast target is attached
- **THEN** the visualizer does not start system-output capture
- **AND** any capture already running is stopped and its resources released

### Requirement: Stereo PCM renders as a vectorscope

The visualizer SHALL apply a fixed internal display gain before clamping and mapping left-channel amplitude to horizontal displacement and right-channel amplitude to vertical displacement, clear and rebuild the figure from the newest sample window on each frame, deduplicate terminal cells, and suppress points for a silent window. The gain SHALL not change captured samples or add a user-facing configuration setting.

#### Scenario: A non-silent sample window renders

- **WHEN** the newest captured window contains stereo PCM samples
- **THEN** mbv maps the samples to vectorscope positions using the fixed display gain and renders the newest figure without duplicate terminal cells

### Requirement: Vectorscope glyph is configurable

mbv SHALL persist one valid single-cell Unicode vectorscope glyph and SHALL fall back to a built-in single-cell default when the setting is missing, empty, a control character, or does not occupy exactly one terminal cell.

#### Scenario: An invalid glyph setting is loaded

- **WHEN** the persisted glyph is missing, empty, a control character, or not exactly one terminal cell
- **THEN** mbv uses a built-in single-cell default glyph

### Requirement: Vectorscope favors fresh frames

During steady capture, mbv SHALL target 60 visual frames per second and SHALL skip stale visualization windows rather than replaying queued frames. On a terminal capable of sustaining the cadence, at least 50 frames per second SHALL use the newest sample window available at render time.

#### Scenario: Capture produces stale windows

- **WHEN** capture supplies more visualization windows than rendering can consume
- **THEN** mbv skips stale windows and renders the newest available window rather than replaying the queue

### Requirement: A hidden visual slot suspends the artwork and visualizer selection

While the user has hidden the queue's visual slot, pressing `v` SHALL have no effect: the
artwork/visualizer selection SHALL NOT change. While hidden, mbv SHALL NOT start or keep
system-audio capture and SHALL NOT fetch or prefetch card artwork. When the slot is shown again
during active playback, the selection in effect before hiding SHALL render, and capture or
artwork fetching SHALL resume as that selection requires.

#### Scenario: `v` while hidden does nothing

- **WHEN** the visual slot is hidden with artwork selected and the user presses `v`
- **THEN** the selection SHALL remain artwork, and showing the slot again SHALL display artwork

#### Scenario: Hiding the visualizer stops capture

- **WHEN** the visualizer is displayed during supported local playback and the user hides the slot
- **THEN** mbv SHALL stop system-audio capture and SHALL NOT repaint on the visualizer's frame cadence

#### Scenario: Showing the visualizer resumes capture

- **WHEN** the visualizer is selected, the slot is hidden, supported local playback is active, and
  the user shows the slot
- **THEN** mbv SHALL resume system-audio capture and display the visualizer

#### Scenario: Hidden slot fetches no artwork

- **WHEN** the visual slot is hidden with artwork selected and the now-playing item changes
- **THEN** mbv SHALL NOT fetch card artwork for it until the slot is shown again

# mouse-input Specification

## Purpose
Defines how raw terminal mouse events reach interactive components, how
overlapping hit claims between stacked surfaces are arbitrated, how pointer
gestures are recognized, and the mouse-parity contract every migrated interactive
surface must satisfy — so that mouse is a first-class interaction surface that new
gestures extend additively rather than a per-surface bolt-on.

## Related

- [ADR 0024: Mouse events through component subscriptions](../../../docs/adr/0024-mouse-events-through-component-subscriptions.md)
- [MediaList](../../../CONTEXT.md#medialist)
- [Row flow](../../../CONTEXT.md#row-flow)
- [Wheel step](../../../CONTEXT.md#wheel-step)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Selector row](../../../CONTEXT.md#selector-row)
- [Wide hero](../../../CONTEXT.md#wide-hero)
- [Hero pane](../../../CONTEXT.md#hero-pane)
- [Resize drag hold](../../../CONTEXT.md#resize-drag-hold)
- [Queue scope](../../../CONTEXT.md#queue-scope)
- [interactive-component-framework](../interactive-component-framework/spec.md)
- [shared-list-components](../shared-list-components/spec.md)
- [canonical-media-lists](../canonical-media-lists/spec.md)
- [context-menu](../context-menu/spec.md)
- [right-panel-arrangements](../right-panel-arrangements/spec.md)
- [20 Resize drag never re-encodes images inline](../../../docs/invariants/20-resize-drag-never-reencodes-images-inline.md)
- [23 Viewport re-anchor](../../../docs/invariants/23-viewport-re-anchor.md)

## Requirements

### Requirement: Library navigation targets show presentation-only pointer hover

When the terminal delivers pointer movement, each visible tab label and each pill in the Library panel's main Selector row SHALL show a hover appearance while the pointer is inside that target's geometry from the most recently painted frame. The hover appearance SHALL be visually stronger than the target's resting appearance and SHALL NOT replace or weaken its selected appearance.

Hover SHALL be transient presentation state only. Moving the pointer SHALL NOT select, focus, activate, scroll, persist state, or dispatch external work. Workspace-selector pills, selection-modal pills, list controls, Queue and playback controls, and media rows SHALL retain their existing appearance and behavior.

#### Scenario: Pointer enters an unselected tab label

- **WHEN** the terminal delivers a pointer-movement event inside the latest painted hit region of a visible unselected tab label
- **THEN** that tab label is repainted with the hover appearance
- **AND** tab selection and keyboard focus remain unchanged

#### Scenario: Pointer enters an unselected main Selector-row pill

- **WHEN** the terminal delivers a pointer-movement event inside the latest painted hit region of an unselected pill in the Library panel's main Selector row
- **THEN** that pill is repainted with the hover appearance in both Narrow and Wide Panel modes
- **AND** the pill's selected value and Library content remain unchanged

#### Scenario: Selected appearance remains dominant

- **WHEN** the pointer moves over an already-selected tab label or main Selector-row pill
- **THEN** the target retains its selected appearance rather than being replaced by the unselected hover appearance
- **AND** no selection action is emitted

#### Scenario: Pointer leaves a target

- **WHEN** the pointer moves from a hovered target to a gap, another target, or another visible surface
- **THEN** the previous target returns to its non-hovered appearance
- **AND** a newly pointed in-scope target, if any, receives the hover appearance

#### Scenario: Pointer moves over an excluded target

- **WHEN** the pointer moves over a Workspace-selector pill, selection-modal pill, list control, Queue or playback control, or media row
- **THEN** that target's appearance and behavior remain unchanged by this capability

### Requirement: Every visible interactive surface receives mouse events

An interactive component that is mounted **and painted in the most recent frame**
SHALL receive every terminal mouse event, not only while it holds keyboard focus.
A component that is mounted but was not painted in the most recent frame SHALL
NOT receive mouse events at all — not merely have its resulting message
discarded — because the component framework mutates a component before it
returns a message, so a discarded message does not undo a mutation.

Mouse-event delivery SHALL use the component framework's subscription mechanism;
the shell SHALL NOT introduce a separate mouse event loop, a global
completed-frame hit map, or a global coordinate router.

The mounted destination parent owns gesture recognition for its surface. The
parent SHALL decide whether an event is its own by testing the event coordinates
against the non-list chrome geometry it painted on its most recent render —
pills, scope buttons, the seek bar and transport, overlay and popup regions. For a canonical media-list row whose embedded control has a completed current-frame
retained result, the parent SHALL delegate point resolution by passing only the
point to that result, and SHALL NOT re-derive row coordinates itself. An
unmigrated destination MAY continue to pass its painted list rectangle through its
existing compatibility path until its own retained-result migration. The parent SHALL emit a `Msg` for a
mouse event only when it resolves to a region it painted or to a row the embedded
control claims; otherwise it SHALL ignore the event.

A component that resolves a mouse event SHALL resolve it against geometry it
painted itself. Filtering by mouse event kind SHALL happen inside the component;
no behaviour SHALL depend on the subscription clause filtering by event kind.

#### Scenario: A click lands on a panel that does not hold focus

- **WHEN** keyboard focus is on one panel and the user clicks inside a different
  visible panel
- **THEN** the clicked panel's mounted parent receives the event, resolves the
  target from the non-list chrome geometry it painted or by delegating a list
  point to its embedded control, and acts on it
- **AND** the focused panel's mounted parent, receiving the same event with
  coordinates outside its geometry, produces no message

#### Scenario: Mouse events reach a subscribed component through a live tick

- **WHEN** a mouse event is injected into a mounted `Application` through its
  event listener and `tick()` is called
- **THEN** every eligible mounted parent is given the event, and each resolves
  it against the geometry it painted or its embedded control's rows
- **AND** no parent's message for that event is produced twice

#### Scenario: A destination is mounted but not painted

- **WHEN** several destinations are mounted at once and only one is painted,
  and a mouse event arrives over the painted one
- **THEN** the unpainted destinations' mouse handlers are not invoked at all
- **AND** their cursor, scroll offset, and selection are unchanged

#### Scenario: Chrome that never holds focus is still clickable

- **WHEN** the user clicks a transport control in the playback chrome, or
  double-clicks its seek bar, none of which ever receives keyboard focus
- **THEN** the playback component resolves the gesture against its painted
  control geometry and emits the corresponding transport intent, or a seek
  intent carrying a resolved position fraction
- **AND** the shell handler for that intent does not read the seek bar's
  rectangle

### Requirement: Overlapping hit claims are arbitrated before delivery

The shell SHALL determine which components are mouse-eligible for the current
frame and SHALL deliver mouse events only to those, in this order of precedence:

1. a mounted blocking overlay or modal — exclusively;
2. otherwise, the topmost mounted overlay or popup that paints over panel
   content — exclusively;
3. otherwise, the components painted in the current frame.

Arbitration SHALL take effect **before** a component's event handler runs, so a
losing component is never mutated. The shell SHALL NOT rely on discarding a
component's returned mouse message to prevent that component from acting.

At most one component's mouse message SHALL be applied for a single event. The
eligible components' painted regions do not overlap, so two claims for one event
indicate a geometry defect; the shell SHALL surface that as a failure in debug
builds rather than silently ranking them.

A component that holds keyboard focus receives events outside this eligibility
set as a framework property. A mounted blocking overlay SHALL therefore hold
keyboard focus, so that no surface beneath it can be both focused and obscured.

A popup that is not blocking SHALL still receive mouse events outside its own
geometry, so its dismissal policy applies; surfaces beneath it SHALL NOT act on
those events.

#### Scenario: A click falls where an overlay covers a panel

- **WHEN** an overlay is mounted over a panel and the user clicks a point inside
  both the overlay's and the panel's painted geometry
- **THEN** only the overlay's mouse handler runs and only its message is applied
- **AND** the panel's handler is not invoked, so the panel's state is unchanged

#### Scenario: A click outside a blocking modal

- **WHEN** a blocking modal is mounted and the user clicks outside it
- **THEN** the underlying surfaces' mouse handlers are not invoked and their
  state is unchanged
- **AND** the modal's own dismissal policy, if any, still applies

#### Scenario: A blocking overlay is mounted without keyboard focus

- **WHEN** a blocking overlay is mounted and the shell's synchronisation pass
  completes
- **THEN** the overlay holds keyboard focus
- **AND** a test asserts this, so a future change that mounts a blocking overlay
  without focusing it fails rather than leaking clicks to obscured surfaces

#### Scenario: Simultaneous Queue and Library are both pointable

- **WHEN** both the Queue and a Library destination are visible with no overlay
  mounted, and the user clicks first one then the other
- **THEN** each click is resolved and applied by the component that painted the
  region under it, independently, with focus following the click

### Requirement: Pointer gestures are recognized by the mounted parent

Each mounted destination parent SHALL recognize click, double-click, right-click,
wheel, and drag gestures from the raw mouse events it receives, using a private
`MouseGestureState`. The double-click interval SHALL NOT be held as
shell-global state keyed by screen position. Wheel recognition SHALL NOT
throttle, coalesce or drop wheel events: every vertical wheel event the parent
receives SHALL produce exactly one scroll gesture in its direction. An embedded
canonical media-list control SHALL NOT recognize gestures — it only resolves a
point from its completed current-frame retained geometry to a stable target,
and the parent delegates list-point resolution to it. An unmigrated destination
MAY retain its existing painted-rectangle compatibility path until its own
migration.

A drag SHALL be recognized as a left-button press that arms a drag anchor at the
press position, followed by pointer motion while the button is held, and ended
by the button release. The recognizer SHALL report the anchor position and the
current pointer position with each motion, and SHALL report the end of the drag
so the parent can release any state it holds for it. Recognizing a drag SHALL
NOT suppress the click the press already produced: a press remains a click, and
a drag is an additional gesture that follows it. A press that is released
without intervening motion SHALL produce no drag gesture at all.

Drag anchor state SHALL be private to the recognizing parent, in the same way
the double-click interval is. A parent that does not interpret drag SHALL be
unaffected by the gesture's existence.

Hit geometry for a migrated uniform row flow SHALL be resolved from the completed
current-frame result the control retains, not from a separately stored per-row
rectangle list. An unmigrated destination MAY retain its existing compatibility
flow until its own migration. A stored rectangle registry is for irregular painted controls — pills,
scope buttons, transport controls, group selectors, overlay rows — whose owner
populates it in the same code that paints those rectangles.

A mounted parent SHALL translate a recognized gesture into a semantic typed `Msg`
carrying the resolved target (a child-returned row identity, a control, a pill
index, a seek fraction), never raw coordinates for the shell to re-resolve. The
shell handler for that `Msg` SHALL accept the resolved target as an argument, and
SHALL NOT read the painted geometry of the component that emitted it. A drag
gesture SHALL be translated the same way: the parent resolves both the anchor
and the current position to stable targets before emitting, and SHALL NOT emit
positions for the shell to resolve.

The gesture vocabulary SHALL remain open to hover (`enter`, `leave`) gestures
without changing the delivery or arbitration mechanism; those gestures are out
of scope for this capability but SHALL NOT be precluded by its design.

#### Scenario: A double-click activates the pointed row

- **WHEN** the user clicks the same row twice within the double-click interval
- **THEN** the mounted parent recognizes a double-click, delegates row resolution
  to the embedded list control, and emits the activation intent for that row's
  child-returned identity
- **AND** a single click on the same row emits only a focus/selection intent

#### Scenario: A wheel event scrolls the pointed list

- **WHEN** the user turns the wheel over a scrollable canonical list in any panel
- **THEN** the mounted parent recognizes the scroll gesture, and the embedded
  list control scrolls its own viewport and keeps its own selection, whether or
  not the list holds keyboard focus

#### Scenario: Rapid wheel events are all recognized

- **WHEN** several wheel events in the same direction reach a parent in quick
  succession
- **THEN** the parent recognizes one scroll gesture for each event
- **AND** none is dropped because it arrived soon after the previous one

#### Scenario: A right-click opens the context menu at the pointer

- **WHEN** the user right-clicks a selectable row on any migrated interactive
  surface that paints selectable rows
- **THEN** the row is focused and the context menu opens anchored at the click
  position

#### Scenario: A press and drag is recognized as a drag

- **WHEN** the user presses the left button over a surface and moves the pointer
  while holding it
- **THEN** the parent recognizes a click at the press position, and then a drag
  gesture for each motion, carrying both the press position and the current
  position
- **AND** releasing the button ends the drag

#### Scenario: A press without motion is only a click

- **WHEN** the user presses and releases the left button without moving the
  pointer
- **THEN** the parent recognizes a click and no drag gesture

#### Scenario: A parent that does not interpret drag is unaffected

- **WHEN** the user drags over a surface whose parent has no drag behaviour
- **THEN** the surface behaves exactly as it did before drag recognition existed

### Requirement: Every migrated interactive surface has verified mouse parity

Every row in `docs/architecture/interactive-surface-ledger.md` SHALL record its
mouse ownership and the verification behind it, in the same way keyboard, state,
rendering, and geometry ownership are recorded. A row SHALL NOT be considered
complete while its mouse gestures are unverified.

For each surface the ledger SHALL state which component owns mouse hit-testing,
which gestures that surface supports, and the test or explicit manual validation
that confirms them. Panels SHALL support click-to-focus, click-to-select,
double-click-to-activate, wheel-scroll, and right-click-to-menu where the surface
has a corresponding keyboard action; overlays and popups SHALL support
click-to-select and click-to-dismiss where they have a corresponding keyboard
action. A surface with no meaningful pointer gesture SHALL say so explicitly.

A surface that renders at more than one breakpoint SHALL have its mouse
behaviour verified at each breakpoint it renders at, since its hit geometry
differs between them. A surface that exists at only one breakpoint SHALL record
which.

#### Scenario: A surface renders at both breakpoints

- **WHEN** a surface paints pointable regions in both the wide and narrow
  arrangements
- **THEN** its ledger row records mouse verification for both
- **AND** a verification at one breakpoint alone does not satisfy the row

#### Scenario: The ledger is checked for mouse completeness

- **WHEN** the change that restores mouse support is complete
- **THEN** every ledger row has a filled mouse ownership/verification cell
- **AND** no row defers mouse verification to a later pass

#### Scenario: A surface gains a keyboard action after mouse restoration

- **WHEN** a new keyboard-driven action is added to a migrated interactive
  surface
- **THEN** the equivalent pointer gesture is added in the same change, or the
  ledger row records why the action has no pointer equivalent

### Requirement: Mouse gesture recognition is verifiable without a terminal

The seams that make cross-surface mouse behaviour testable SHALL match those
already required for keyboard: the event-listener configuration substitutable at
`Model` construction, and the run loop's synchronisation sequence a single
callable unit. Cross-surface mouse properties — delivery set, arbitration
outcome, and blocking-overlay suppression — SHALL be verified by exercising
`Application::tick()` against the shell's own synchronisation order, not by
calling a component handler directly or hand-building the message list.

#### Scenario: The three deferred precedence proofs are executed

- **WHEN** the mouse-restoration change is complete
- **THEN** tests exercise, through `tick()`: a click routed to the correct one of
  two simultaneously visible panels, a blocking overlay suppressing a click on
  obscured content, and a component resolving a click from the same geometry it
  painted
- **AND** each test drives the real synchronisation order rather than a
  reconstructed one

### Requirement: Wheel behavior is verified for each scrollable surface

Every scrollable interactive surface recorded in the interactive-surface ledger SHALL identify its uniform one-step viewport wheel behavior, whether its wheel claim is pointer-gated or focus-owned as the sole eligible overlay, and its verification. A surface rendered at more than one breakpoint SHALL verify wheel behavior at every breakpoint where its scroll region can differ.

#### Scenario: A multi-breakpoint list receives a wheel gesture

- **WHEN** a list surface is rendered in each of its supported breakpoints and the user turns the wheel over its painted list region
- **THEN** the owning component performs the same one-step viewport scroll at each breakpoint
- **AND** the ledger records the verification for each breakpoint

#### Scenario: An obsolete wheel relay is removed

- **WHEN** a component can apply an accepted wheel gesture entirely within its own local interaction state
- **THEN** it does not emit a shell request solely to relay that movement
- **AND** verification confirms the local state changes without a shell-side wheel handler

**Verification record: affected surfaces**

The implementation and interactive-surface ledger record the following affected
scrollable surfaces. Each uses the normalized signed gesture directly, claims
the listed painted region, and retains only the stated semantic boundary:

| Surface | Local owner and painted claim | Breakpoint evidence | Semantic boundary |
| --- | --- | --- | --- |
| Emby library (plain kinds: Movies / Home videos / Generic) | `EmbyLibraryContent` over the Library panel's canonical list; `WideMediaList` in Wide or `InlineMediaBrowser` in Normal/Narrow | Wide and Normal/Narrow owner paths; panel tick coverage | resolved viewport reach for pagination and resolved scroll for persistence only |
| Wide TV | `TvContent`; painted series rail claimed by its embedded list | Wide workspace tests; narrow ownership is TV's own content owner | none for wheel; no relay |
| Home | `HomeComponent`; canonical list or inline-hero claim | Wide and Normal/Narrow | none for wheel |
| Queue | `QueueComponent`; painted `WideMediaList` queue region | Wide and narrow | none for wheel |
| Music | `MusicWorkspaceComponent`; Wide rail or Normal/Narrow inline list | Wide and Normal/Narrow | resolved viewport reach for pagination |
| Feeds | `FeedsComponent`; active canonical list region | Wide and Normal/Narrow | none for wheel |
| Audiobookshelf podcast | `PodcastContent` over the Library panel's canonical list; painted episode-row geometry | Wide and Normal/Narrow | none for wheel |
| Audiobookshelf books | `AudiobookshelfBookComponent`; painted book- or chapter-row geometry | Wide and Normal/Narrow | panel focus only |
| Inline Search | active host component; painted results `left_area`, first refusal | Emby library, Music, and TV host paths | local results viewport only |
| Global Search sidebar | `SearchSidebarComponent`'s shared list owner (`MediaListCarrier`) over the filtered results; claim through painter-published result-row hit regions | fixed overlay geometry (breakpoint-invariant) | local results viewport only |
| Settings | `SettingsComponent`; focus-owned wheel while sole eligible overlay | fixed overlay geometry (breakpoint-invariant) | none for wheel |
| Help | `HelpComponent`; focus-owned wheel while sole eligible overlay | fixed overlay geometry (breakpoint-invariant) | none for wheel |
| Sessions | `SessionsComponent`; focus-owned wheel while sole eligible overlay | fixed overlay geometry (breakpoint-invariant) | none for wheel |
| Playlists | `PlaylistsComponent`'s shared list owners (`MediaListCarrier`, one for the saved playlists and one for the open playlist); focus-owned wheel while sole eligible overlay scrolls the visible list | fixed overlay geometry (breakpoint-invariant) | none for wheel |

Focused verification names and geometry evidence are maintained with the rows in
`docs/architecture/interactive-surface-ledger.md`; canonical-list proofs retain
pointed-region rejection, while focused-sidebar proofs cover down/up direction,
boundaries, and an off-panel pointer. These records do not add a second
interaction policy or require a shell wheel handler.

### Requirement: The Queue panel boundary supports precise column resizing

When both panels are visible, the single full-height terminal column at the outer right edge of the Queue-side column SHALL be a mouse resize target. This is the root Queue column's trailing edge next to the Library panel, not the inset queue frame or list edge. Pressing the left button on that column and dragging horizontally SHALL resize the queue column live at one-column precision. The resulting width SHALL place the grabbed edge at the pointer column, subject to the same minimum and maximum bounds as keyboard resizing.

The resize target SHALL use the existing visual edge without adding a divider, gutter, hover treatment, or wider invisible hit region. A left press and release without drag motion SHALL leave the width unchanged. The final width SHALL be persisted when the drag ends, not once per drag event.

A dedicated Interactive Component SHALL be the sole painter and gesture owner of the boundary column. Root chrome and Queue destination hit geometry SHALL exclude that column. The boundary owner SHALL receive mouse events through normal component subscriptions, recognize the gesture locally, and emit resolved widths. The shell SHALL NOT re-resolve raw pointer coordinates. Queue row dragging and other panel mouse gestures SHALL remain independently owned and SHALL NOT activate from the boundary column.

#### Scenario: Drag resizes by one column

- **WHEN** both panels are visible and the user presses the Queue panel's right-edge column and drags it by one terminal column within the allowed range
- **THEN** the queue column becomes exactly one column wider or narrower during the drag
- **AND** the existing visual boundary follows the pointer without adding new chrome

#### Scenario: Drag is clamped to the existing bounds

- **WHEN** an active boundary drag moves beyond the minimum or maximum queue-column width
- **THEN** the live width remains at the existing bound nearest the pointer
- **AND** further motion beyond that bound does not exceed it

#### Scenario: Click without motion does not resize

- **WHEN** the user presses and releases the Queue panel boundary without drag motion
- **THEN** the queue-column width and persisted preference remain unchanged

#### Scenario: Final width is persisted once

- **WHEN** a boundary drag produces one or more live width changes and then ends
- **THEN** the final clamped width is persisted
- **AND** intermediate drag positions are not persisted individually

#### Scenario: Press outside the exact boundary does not arm resize

- **WHEN** the user presses in either panel outside the Queue panel's single-column right edge and then drags
- **THEN** queue-column resizing is not armed
- **AND** the component that owns that panel remains free to interpret the gesture normally

#### Scenario: Overlay suppresses boundary resizing

- **WHEN** an overlay or popup has exclusive mouse eligibility over the panels
- **THEN** the boundary owner does not receive the press or drag
- **AND** the queue-column width is unchanged

#### Scenario: Live tick delivers the complete resize gesture

- **WHEN** boundary press, drag, and release events are injected through the event listener and processed by the application's real tick and synchronization sequence
- **THEN** the boundary owner applies the resolved live width and persists the final width on release
- **AND** no Queue or Library destination handles the same gesture

### Requirement: The Wide hero split supports precise pane resizing

When a Wide hero surface is actively painting its two-pane split, the existing gap columns between the browser (list) pane and the hero pane SHALL be a mouse resize target. A surface that fits the wide breakpoint but does not paint the split (empty, loading, or no-selection states) SHALL NOT expose a resize target. Pressing the left button on those gap columns and dragging horizontally SHALL resize the list pane live at one-column precision, with the hero pane taking the remainder. The list-pane width SHALL resolve as the pointer column minus the pane origin: the gap column nearest the browser pane is the exact edge, so grabbing it without motion changes nothing, and the outer gap column resolves one column wider before exact-edge tracking resumes. Once a drag has changed the width, tracking SHALL continue while the pointer moves outside the gap. The resolved width SHALL be clamped to the shared arrangement's minimum pane widths — neither pane may fall below the minimum — against the active surface's content area.

The resize target SHALL use the existing gap without adding a divider, gutter, hover treatment, or wider invisible hit region. A left press and release without drag motion SHALL leave the split unchanged. The split SHALL be mouse-only: no keyboard binding SHALL move it.

A dedicated Interactive Component SHALL be the sole painter and gesture owner of the gap columns. The panes' hit geometry SHALL exclude the gap. The boundary owner SHALL receive mouse events through normal component subscriptions, follow the same overlay arbitration as other panel surfaces, recognize the gesture locally, and emit resolved widths. The shell SHALL NOT re-resolve raw pointer coordinates. Pane row dragging and other pane mouse gestures SHALL remain independently owned and SHALL NOT activate from the gap columns.

The resulting split SHALL be a single width shared by every Wide hero surface: switching between wide surfaces SHALL apply the same split, clamped to each surface's valid range. When a split drag ends, the resolved width SHALL be written to preferences; intermediate drag positions SHALL NOT be written. After the application restarts, the split SHALL be restored from preferences, clamped to the valid range at the current size. Refreshing the current library view SHALL revert the split to the default ratio AND clear the persisted value, so a subsequent restart stays at the default. When the terminal is resized, the split SHALL be clamped to the valid range at the new size each time it is applied, not reverted.

#### Scenario: Drag resizes by one column

- **WHEN** a Wide hero surface is painting its two-pane split and the user presses the gap columns between the list and hero panes and drags by one terminal column within the allowed range
- **THEN** the list pane becomes exactly one column wider or narrower during the drag and the hero pane takes the remainder
- **AND** grabbing either gap column resolves within one column of the pointer, with continued tracking exact, and the existing visual gap follows the pointer without adding new chrome

#### Scenario: Drag is clamped to the shared pane bounds

- **WHEN** an active split drag moves beyond the minimum or maximum list-pane width implied by the shared minimum pane widths
- **THEN** the live width remains at the bound nearest the pointer
- **AND** further motion beyond that bound does not exceed it

#### Scenario: Click without motion does not resize

- **WHEN** the user presses and releases the gap columns without drag motion
- **THEN** the split width remains unchanged

#### Scenario: No keyboard binding moves the split

- **WHEN** the user presses any keyboard chord while a Wide hero surface is active
- **THEN** the split stays at its current width
- **AND** keyboard resizing remains defined only for the queue column

#### Scenario: The split is shared across wide surfaces

- **WHEN** the user drags the split on one wide surface and switches to another wide surface
- **THEN** the other surface shows the same split
- **AND** if that surface's valid range is narrower, the split is clamped to it for that surface without changing the session width

#### Scenario: Refresh reverts to the default split

- **WHEN** the user refreshes the active library view
- **THEN** the split returns to the default arrangement ratio on that surface
- **AND** the session width override is cleared
- **AND** the persisted value is cleared, so a subsequent restart stays at the default ratio

#### Scenario: Refreshing the queue leaves the split alone

- **WHEN** the user refreshes while the Queue panel holds focus
- **THEN** the wide split is unchanged

#### Scenario: No resize target where no split is painted

- **WHEN** a wide surface shows an empty, loading, or no-selection state that paints without the two-pane split
- **THEN** the gap columns do not arm split resizing
- **AND** pane gestures behave normally in those states

#### Scenario: The split is never persisted

- **WHEN** a split drag is in progress through intermediate pointer positions
- **THEN** no preference or config value is written until the drag ends
- **AND** only the resolved width at drag end is persisted

#### Scenario: The split persists across restarts

- **WHEN** a split drag ends
- **THEN** the resolved width is written to preferences
- **AND** after the application restarts the split is restored from preferences, clamped to the valid range at the current size

#### Scenario: Terminal resize clamps and preserves

- **WHEN** the terminal is resized while a split override is active
- **THEN** the override is clamped to the valid range at the new size
- **AND** the override is not reverted to the default

#### Scenario: Press outside the gap does not arm resize

- **WHEN** the user presses inside either pane and then drags
- **THEN** split resizing is not armed
- **AND** the component that owns that pane remains free to interpret the gesture normally

#### Scenario: Overlay arbitration suppresses the boundary

- **WHEN** an overlay that arbitrates panel surfaces is mounted while the pointer drags across the gap columns
- **THEN** the boundary owner receives no gesture and the split does not change

### Requirement: Mouse capture follows the mouse_support setting

Mouse capture at the terminal SHALL be gated on a `mouse_support` setting
whose default value is `true` (mouse on). When the setting is `false`, the
TUI SHALL NOT enable terminal mouse capture at launch, and consequently no
mouse events SHALL be delivered to any component; keyboard behavior and all
non-mouse terminal setup (raw mode, alternate screen, focus-change,
keyboard-enhancement flags) SHALL be unaffected. Terminal teardown SHALL
remain unchanged: disabling capture on restore is unconditional and SHALL
remain a harmless no-op when capture was never enabled.

Changing the setting from the Settings panel's Display section SHALL apply
the new value to the live session immediately without a restart: enabling
starts mouse-event delivery, disabling stops it. The changed setting SHALL
persist through the existing settings-save path so it survives restart.

#### Scenario: Launch with mouse support disabled

- **WHEN** the TUI launches with `mouse_support = false`
- **THEN** terminal mouse capture is not enabled
- **AND** no mouse events are delivered to any component
- **AND** keyboard navigation behaves as it does when mouse support is on

#### Scenario: Default is mouse support enabled

- **WHEN** the TUI launches and no `mouse_support` value is configured
- **THEN** terminal mouse capture is enabled and mouse events are delivered
  exactly as before this capability existed

#### Scenario: Toggle off from the Settings panel

- **WHEN** the user toggles the mouse-support row in the Settings panel's
  Display section to off during a live session
- **THEN** mouse capture is disabled immediately without a restart
- **AND** no further mouse events are delivered for the remainder of the
  session
- **AND** the keyboard remains fully functional
- **AND** the new value is persisted to configuration

#### Scenario: Toggle on from the Settings panel

- **WHEN** the user toggles the mouse-support row in the Settings panel's
  Display section to on during a live session that started with mouse
  support off
- **THEN** mouse capture is enabled immediately without a restart
- **AND** subsequently delivered mouse events reach components under the
  existing delivery rules
- **AND** the new value is persisted to configuration

### Requirement: Wheel scrolling moves the viewport by a uniform step

Every scrollable interactive surface SHALL interpret an accepted wheel gesture as a scroll of its viewport by one fixed step of three rows or text lines, toward the preceding rows for ScrollUp and the following rows for ScrollDown, clamped at the flow bounds. A wheel gesture SHALL NOT move, select or extend the selection or cursor. No surface SHALL use its own wheel step or a page-sized wheel movement.

#### Scenario: Wheel scrolls a canonical list by one step

- **WHEN** the user turns the wheel down once over a painted canonical media list with at least three rows below the viewport
- **THEN** the list's owning component moves its viewport down by three rows
- **AND** its selection, multi-selection and live range are unchanged

#### Scenario: Wheel scrolls the selection out of view

- **WHEN** the user turns the wheel until the selected row is outside the viewport
- **THEN** the selected row stays selected and is not painted
- **AND** the detail, hero and resting-position effects that follow the selection do not run

#### Scenario: Wheel moves a text viewport by one step

- **WHEN** the user turns the wheel up once over a painted text viewport with at least three preceding lines
- **THEN** the viewport's owning component moves its local offset back by three lines
- **AND** its cursor or selection remains unchanged

#### Scenario: A boundary clamps wheel movement

- **WHEN** the user turns the wheel toward the start or end of a scrollable surface whose viewport is already at, or fewer than three rows from, that boundary
- **THEN** the viewport stops at the boundary
- **AND** at the end boundary of a list that has been painted, the last flow row is the last row the viewport shows, never the first
- **AND** every list surface stops at the same position, whether or not the list repainted between wheel notches

### Requirement: The owning component applies the wheel scroll

The component that owns the pointed list or text viewport SHALL apply the scroll locally. It SHALL send a message beyond that component only when the resolved viewport requires an existing shell-owned effect such as pagination or scroll persistence. The shell SHALL NOT recompute the wheel step or re-resolve the pointed surface.

#### Scenario: No shell-side wheel movement

- **WHEN** the user turns the wheel over a painted canonical media list
- **THEN** the list's owning component scrolls its viewport
- **AND** no shell-side wheel movement is calculated for that list

### Requirement: A wheel gesture is claimed only by its painted surface

A migrated canonical media list SHALL accept a wheel gesture only when its embedded list control claims the pointed region from its completed current-frame retained result; an unmigrated destination MAY keep its compatibility claim path. A competing text viewport or irregular-row surface SHALL accept it only inside geometry its own painter published. A sole eligible focused overlay SHALL accept it regardless of pointer position.

#### Scenario: A competing surface ignores an outside wheel gesture

- **WHEN** the user turns the wheel over painted chrome or blank space outside a competing surface's relevant list or viewport region
- **THEN** that competing surface does not change its selection, cursor, or viewport offset

#### Scenario: A focused sole overlay accepts wheel independently of pointer

- **WHEN** a focused sidebar is the sole eligible overlay and the user turns the wheel with the pointer outside its painted content
- **THEN** the sidebar scrolls its local viewport by one step
- **AND** focus does not follow the pointer

#### Scenario: The Playlists overlay wheel scrolls the visible list

This scenario changes meaning. Before this change, the Playlists wheel moved the visible list's cursor by one row.

- **WHEN** the Playlists overlay is the focused sole eligible overlay, showing either the saved-playlists list or an open playlist, and the user turns the wheel
- **THEN** the visible list's viewport scrolls by one step through the shared list owner
- **AND** that list's cursor is unchanged

#### Scenario: The Global Search sidebar wheel scrolls the results

This scenario changes meaning. Before this change, the wheel over a result row moved the result cursor by one row.

- **WHEN** the user turns the wheel over a painted Global Search sidebar result row
- **THEN** the results viewport scrolls by one step through the shared list owner
- **AND** the selected result is unchanged
- **AND** a wheel over the query row, the type-filter chips or blank space changes nothing

### Requirement: Wheel scrolling loads further library pages

A lazily paged library list SHALL treat the last row painted in its viewport as a paging position, in addition to its selection. When a wheel scroll brings that last painted row within the list's existing prefetch distance of the loaded edge, the next page SHALL be requested immediately, with no navigation-idle gate.

#### Scenario: Scrolling toward the loaded edge fetches the next page

- **WHEN** a paged library list has more items on the server than are loaded and the user wheel-scrolls until the last painted row is within the prefetch distance of the loaded edge
- **THEN** the next page is requested
- **AND** the selection is unchanged

#### Scenario: A fully loaded list requests nothing

- **WHEN** the user wheel-scrolls a list whose items are all loaded
- **THEN** no page request is made

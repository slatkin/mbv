# client-interaction-core Specification

## Purpose

Defines the Client core that the GUI Client builds on, so that each shared interaction rule lives once and outside the window toolkit.

## Related

- [ADR 0023: One central keyboard router](../../../docs/adr/0023-one-central-keyboard-router.md)
- [ADR 0040: GUI key target follows the pointer](../../../docs/adr/0040-gui-key-target-follows-the-pointer.md)
- [ADR 0042: The Client core names no Client](../../../docs/adr/0042-the-client-core-names-no-client.md)
- [ADR 0043: Clients are separate crates over one Client core](../../../docs/adr/0043-clients-are-separate-crates-over-one-client-core.md)
- [Client](../../../CONTEXT.md#client)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Client core](../../../CONTEXT.md#client-core)
- [Client capability](../../../CONTEXT.md#client-capability)
- [Surface state](../../../CONTEXT.md#surface-state)
- [Panel](../../../CONTEXT.md#panel)
- [Pointer target](../../../CONTEXT.md#pointer-target)
- [GUI Library panel](../../../CONTEXT.md#gui-library-panel)
- [Queue playback panel](../../../CONTEXT.md#queue-playback-panel)
- [Keyboard Router](../../../CONTEXT.md#keyboard-router)
- [semantic-input-arbitration](../semantic-input-arbitration/spec.md)
- [33 Window keyboard survives a click](../../../docs/invariants/33-window-keyboard-survives-a-click.md)

## Requirements

### Requirement: Shared interaction rules live in the Client core

For the player panel (the Queue and the Queue playback panel) and the Status bar, the interaction rules SHALL exist once, in the Client core and its Surface state: cursor movement, selection, marks, paging, viewport clamping, overlay stacking, and chord resolution. For these surfaces the GUI Client SHALL own only painting, its own geometry, and the translation of raw input into neutral events, and it SHALL NOT reimplement an interaction rule. A surface that the GUI Client presents alone SHALL keep its interaction state and rules in that Client: the Library panel keeps them in its window content.

#### Scenario: A cursor rule changes

- **WHEN** a queue cursor movement rule changes in the Client core
- **THEN** the window shows the new behaviour with no change to the window content's code

#### Scenario: A Library panel rule changes

- **WHEN** a Library panel interaction rule changes in the window content
- **THEN** no code in the Client core changes

### Requirement: Surface state is independent of any toolkit

The interaction state of each shared surface (cursor, selection, marks, viewport, drafts) SHALL be held as Surface state. Surface state SHALL NOT depend on a GUI toolkit. Its viewport SHALL be counted in items, not in pixels.

#### Scenario: Surface state is built alone

- **WHEN** the Surface state crate is built alone
- **THEN** its dependency graph contains no GUI toolkit

### Requirement: The core focus stack is the one focus authority

The Client core SHALL own the focus stack and the overlay stack. The GUI Client SHALL present no Panel focus: for each key it routes, the Client core SHALL set the stack's focus from the key's pointer target before the keyboard router resolves the key. The window toolkit SHALL NOT decide the focus.

#### Scenario: An overlay closes

- **WHEN** a blocking overlay is dismissed
- **THEN** the core focus stack returns focus to the surface that held it before the overlay opened

#### Scenario: A key sets the focus from its target

- **GIVEN** the last routed key had the Queue list box as its target
- **WHEN** the next key arrives with no target
- **THEN** the core focus stack records the Library before the router resolves that key
- **AND** the Queue surface receives no part of the key

### Requirement: Keys and pointer events are neutral

The GUI Client SHALL translate the raw key and pointer events that it routes to the Client core into neutral events before routing. The one keyboard router SHALL resolve chords only from neutral key events. A key that a Client-owned surface takes, such as a Library panel key, SHALL NOT reach the router.

#### Scenario: A bound chord reaches the router

- **WHEN** the user presses the chord bound to remove a queue slot with the Queue as the pointer target
- **THEN** the router resolves it from the neutral event to the remove command

### Requirement: The window reports capacity in items

The GUI Client SHALL report to the Client core how many whole items of each shared list are visible in the current frame. The core SHALL use that capacity as the one source of paging stride and viewport clamping.

#### Scenario: A page-down

- **GIVEN** the GUI Client reports that 14 queue rows are fully visible
- **WHEN** the user pages down
- **THEN** the queue cursor moves by the stride that the core derives from 14 visible rows

### Requirement: A pointer act names its semantic target

For the shared surfaces, the painted element under the pointer SHALL name its semantic target, and the window SHALL send the Client core that target with the act. The Client core SHALL NOT compute a target from coordinates.

#### Scenario: A press on a painted row

- **WHEN** a pointer press lands on the element painted for a queue slot
- **THEN** the act that reaches the core names that slot's stable identity

### Requirement: Shared Client state uses neutral values

Shared Client state SHALL use neutral values only: positions in logical units or items, never toolkit types. The GUI Client SHALL keep its own size facts and its own placement of shared content, such as where a context menu opens.

#### Scenario: A context menu opens at the pointer

- **WHEN** the user opens a context menu with a pointer press
- **THEN** the Client core builds the menu entries for the target
- **AND** the window places the menu from the pointer position

### Requirement: The Client core names no Client

The Client core SHALL NOT branch on which Client runs, and SHALL hold no state that only the window reads or writes. Where a rule depends on what a Client presents, the Client core SHALL read a neutral capability that the Client declares when it attaches.

#### Scenario: A rule depends on a capability

- **WHEN** a shared rule applies only to a Client that shows one picked queue entry at a time
- **THEN** the Client core gates it on that capability, not on which Client runs

#### Scenario: A window-only fact is not shared state

- **WHEN** a value is read or written by the window only, such as the Library panel collapse
- **THEN** the GUI Client holds the value, and the shared Client state has no field for it

### Requirement: The Client core is built without any Client toolkit

The Client core (the shared Client state, command dispatch, keyboard router, Client tick, and Owner find, start, and attach) SHALL build as its own unit. Its dependency graph SHALL contain no GUI toolkit and no Client crate.

#### Scenario: The Client core is built alone

- **WHEN** the Client core is built alone
- **THEN** its dependency graph contains no GUI toolkit and no Client crate

# canonical-media-lists Specification

## Purpose

Defines the shared media-list row model and the one list owner that holds a flat list's cursor, viewport, and marks. The Queue is its user in the window; the Library panel's lists keep their interaction state in the window content (`gui-client`).

## Related

- [ADR 0023: One Central Keyboard Router](../../../docs/adr/0023-one-central-keyboard-router.md)
- [MediaList](../../../CONTEXT.md#medialist)
- [Media-list row](../../../CONTEXT.md#media-list-row)
- [Row flow](../../../CONTEXT.md#row-flow)
- [Structural row](../../../CONTEXT.md#structural-row)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Mark](../../../CONTEXT.md#mark)
- [shared-list-components](../shared-list-components/spec.md)
- [queue-canonical-list](../queue-canonical-list/spec.md)
- [playback-resume](../playback-resume/spec.md)
- [gui-client](../gui-client/spec.md)

## Requirements

### Requirement: Shared rows are provider-neutral and bounded

The row model SHALL accept selectable item rows and non-selectable Heading and Spacer rows. An item row SHALL carry a stable opaque target, primary text, an optional secondary title, a media kind (navigable container or playable leaf), an optional duration, and a semantic state: ordinary, played, active with optional progress `0..=100`, now-playing with optional progress `0..=100`, or disabled. `Active` SHALL mean that playing the item would resume from a saved position, as `playback-resume` defines; `NowPlaying` SHALL mean live playback. A container row SHALL carry no duration. A now-playing row with unknown runtime SHALL carry no progress. The model SHALL hold no provider client, `App`, callback, or effect.

#### Scenario: Active follows the resume decision

- **WHEN** a parent projects a played item whose saved position Play would resume from
- **THEN** the row carries the active state, not the played state

#### Scenario: Now-playing with unknown runtime

- **WHEN** a now-playing row carries no progress
- **THEN** no percentage shows

#### Scenario: Structural rows cannot be selected

- **WHEN** the cursor moves through a list that holds Heading or Spacer rows
- **THEN** it lands only on item rows

### Requirement: Stable targets cross every canonical boundary

Every selectable row SHALL use a stable opaque target whose identity survives reorder and ordinary refresh. A request caused by a row SHALL carry that target, never a cursor or a row index that the receiver must resolve again. A target that is unique only within a parent SHALL include the parent identity.

#### Scenario: Refresh reorders the rows

- **WHEN** an ordinary refresh reorders rows while the selected target remains present
- **THEN** the list keeps that target selected and translates no old numeric position

### Requirement: Row-local input uses one delegation contract

Row-local keys and pointer acts that reach the shared list owner SHALL go through one operation contract. The owner SHALL return one transition with independent facts: whether the input was consumed, whether the selected target changed, whether the marks changed, and whether a row intent was requested. A pointer act and a key that express the same selection operation SHALL give the same result.

#### Scenario: One operation has several consequences

- **WHEN** one operation consumes input, changes the marks, and requests a row intent
- **THEN** one transition reports all three facts

### Requirement: Selection summaries do not duplicate list authority

The list owner SHALL be the only owner of its marks and their anchor. A summary for another surface, such as a marked count, SHALL be read-only and SHALL NOT be used to rebuild the marks. An action on a multi-selection SHALL clear only the list it came from.

#### Scenario: A summary cannot restore marks

- **WHEN** a content change prunes marked targets
- **THEN** an earlier summary cannot restore them, and the next summary shows the owner's state

### Requirement: Selection intents preserve list order and origin

An intent over a multi-selection SHALL carry the marked targets in list order and the identity of the originating list. A target that is missing when the action resolves SHALL be rejected or reported, and SHALL NOT be replaced by the cursor's row or another occurrence.

#### Scenario: Marks resolve in list order

- **WHEN** rows were marked in an order different from their displayed order
- **THEN** the intent carries them in displayed order

#### Scenario: A marked target disappears before the action resolves

- **WHEN** an emitted target is absent from the content that the action resolves against
- **THEN** the action does not substitute another row

### Requirement: The window raise keeps a group's label visible

When the list owner raises its viewport to bring the selection back into view, it SHALL continue the raise over the contiguous Heading and Spacer rows directly above the selection. The raise SHALL stop at the first selectable row above them.

#### Scenario: Scrolling back up shows the group heading

- **WHEN** the cursor moves up to a group's first selectable row and enters the viewport from above
- **THEN** the viewport's first row is that group's Heading

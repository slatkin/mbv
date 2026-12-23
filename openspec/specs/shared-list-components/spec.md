# shared-list-components Specification

## Purpose

Defines the one reusable seam every mbv list shape satisfies — flat and tree alike — so that row flow, cursor, viewport, retained paint geometry, point resolution, and ordered multi-selection have exactly one implementation site rather than one per list shape.

## Related

- [Row flow](../../../CONTEXT.md#row-flow)
- [Structural row](../../../CONTEXT.md#structural-row)
- [Viewport anchor](../../../CONTEXT.md#viewport-anchor)
- [Viewport reach](../../../CONTEXT.md#viewport-reach)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Mark](../../../CONTEXT.md#mark)
- [Group heading](../../../CONTEXT.md#group-heading)
- [Artist root](../../../CONTEXT.md#artist-root)
- [Zebra stripe](../../../CONTEXT.md#zebra-stripe)
- [Selected-row bar](../../../CONTEXT.md#selected-row-bar)
- [Title reveal](../../../CONTEXT.md#title-reveal)
- [canonical-media-lists](../canonical-media-lists/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)
- [media-list-multi-select](../media-list-multi-select/spec.md)
- [playlist-management](../playlist-management/spec.md)
- [23 Viewport re-anchor](../../../docs/invariants/23-viewport-re-anchor.md)
- [38 Repeated GUI shapes have one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)

## Requirements

### Requirement: Every list is one ordered row flow addressed by stable target

A list SHALL present its content as one ordered sequence of rows in paint order. Each row SHALL be either selectable and carrying a stable opaque target, or structural and carrying none. A list's ordering SHALL be the order its rows paint, so that row position, viewport offset, and point resolution all address the same sequence. Supporting structural rows in the abstraction SHALL NOT require a shape to synthesize structural rows its current implementation cannot produce.

A stable target's identity SHALL survive reorder and ordinary refresh. A target that is unique only within a parent SHALL include that parent identity. A nesting shape with heterogeneous row kinds SHALL use one closed stable-target type that distinguishes those kinds; its internal node handles SHALL remain private. The flow SHALL impose no fixed nesting depth and SHALL NOT require any row to carry optional decoration such as a metadata gutter.

#### Scenario: Structural rows occupy the flow without being selectable
- **WHEN** a list's content includes structural rows among its selectable rows
- **THEN** those structural rows occupy positions in the painted flow
- **AND** they carry no stable target and cannot become the selection

#### Scenario: A flow imposes no depth
- **WHEN** a list shape presents nested rows
- **THEN** the flow accepts any nesting depth without a shape-specific limit
- **AND** a list with no nesting satisfies the same flow contract

### Requirement: Shared list mechanics have exactly one implementation site

Cursor movement, viewport resolution and clamping, retained paint geometry, point resolution, and ordered multi-selection membership SHALL each have one shared algorithm or state-carrier implementation over the row flow and SHALL NOT be reimplemented per list shape. A list shape SHALL supply only primitive access to its existing state owner, how its rows and completed-paint geometry are produced, and any behavior its shape defines differently where the seam names an explicit policy. A shape adapter SHALL NOT reproduce the shared arithmetic.

Adding or correcting one of these shared mechanics without changing its primitive adapter contract SHALL be possible by changing the shared implementation alone, without editing either list shape's own code.

#### Scenario: A shared mechanic has one change site
- **WHEN** a developer changes cursor movement, viewport clamping, or retained point resolution behavior
- **THEN** the production change is confined to the shared implementation
- **AND** no list shape's own production code changes
- **AND** every list shape receives the change through the seam

#### Scenario: A shape supplies only shape-determined behavior
- **WHEN** a list shape is implemented against the seam
- **THEN** it supplies row and paint production, primitive state access, and its explicitly named policy choices
- **AND** it supplies no cursor, viewport, retained-geometry, point-resolution, or ordered-membership arithmetic of its own

### Requirement: Public list surfaces address rows by stable target

A list's public surface SHALL address rows by stable opaque target. It SHALL NOT expose an internal row index, node handle, arena identifier, or any other position- or storage-derived value by which a caller could address a row.

A request a list emits because of a row SHALL carry that stable target. Internal identifiers a list uses to store or project its rows SHALL remain private to that list's implementation.

#### Scenario: A caller cannot address a row by internal identity
- **WHEN** a destination selects a row, resolves a point to a row, or requests an effect for a row
- **THEN** it names that row by its stable target
- **AND** no internal index, node handle, or arena identifier is available to it

#### Scenario: Internal identity does not cross the boundary
- **WHEN** a list projects rows from an internal store that identifies them by its own handles
- **THEN** those handles remain private to that list
- **AND** the list's selection, point-resolution, and request surfaces expose only stable targets

### Requirement: Cursor movement addresses only selectable rows

Cursor movement SHALL move between selectable rows and SHALL NOT rest on a structural row. Movement past the first or last selectable row SHALL clamp rather than wrap. First and last selection SHALL resolve to the first and last selectable rows in the flow.

Movement SHALL be defined over the rows currently present in the flow, so that rows absent from the flow are not reachable and remain unreachable until they return to it.

#### Scenario: Movement skips structural rows
- **WHEN** the cursor moves across a run of rows containing structural rows
- **THEN** it lands only on selectable rows
- **AND** the structural rows remain painted in place

#### Scenario: Movement clamps at the ends
- **WHEN** the cursor is on the first selectable row and moves backward, or on the last and moves forward
- **THEN** the selection stays where it is
- **AND** no wrap to the opposite end occurs

#### Scenario: Rows absent from the flow are unreachable
- **WHEN** rows leave the flow
- **THEN** cursor movement cannot reach them
- **AND** the selection and viewport remain valid over the remaining flow

### Requirement: The viewport keeps the selection visible and clamps at bounds

A list SHALL keep its selection visible in its viewport while the viewport follows the selection. A viewport the user scrolled freely SHALL NOT be pulled back to the selection until it follows the selection again. When the selection survives a content or geometry change, the list SHALL preserve its prior viewport offset where bounds permit, and otherwise apply only the minimum scroll needed to bring it into view, clamping at flow bounds.

A geometry change SHALL clamp the existing viewport in place and SHALL NOT transfer viewport or cursor state into a second control. Paging distance SHALL be an explicitly named policy a list shape selects, because shapes differ in what a page means over their flow.

#### Scenario: A surviving selection keeps its viewport row
- **WHEN** content is replaced and the selected target is still present
- **THEN** its prior viewport offset is preserved where bounds permit
- **AND** otherwise the viewport scrolls the minimum needed to keep it visible

#### Scenario: Geometry change clamps in place
- **WHEN** a list's available area changes
- **THEN** the same list retains its cursor, viewport, and selection
- **AND** the viewport is clamped to the new bounds without copying state elsewhere

#### Scenario: Paging is a named shape policy
- **WHEN** two list shapes page their viewports
- **THEN** each applies its own explicitly named paging policy
- **AND** neither inherits the other's paging behavior implicitly

#### Scenario: A freely scrolled viewport stays where the user left it
- **WHEN** the user has scrolled the viewport so that the selection is out of view, and the list repaints, is resized, or receives refreshed content that keeps the selected target
- **THEN** the viewport offset stays where the user left it, clamped to the flow bounds
- **AND** the selection is not brought back into view

### Requirement: Multi-selection stores addition order and emits action order explicitly

A list that supports multi-selection SHALL retain its selected targets in the order they were added. Removing a target SHALL preserve the relative order of the rest. Multi-selection membership SHALL be expressed in stable targets. Read-only presentation state that depends on mark history MAY use this addition order.

An action or context intent SHALL emit selected targets in the current visible row-flow order, preserving the canonical list-order contract independently of addition order. Aggregating a multi-selection across nested rows SHALL belong to the list shape that has nesting, and SHALL NOT be required of a shape without it.

#### Scenario: Stored addition order survives addition and removal
- **WHEN** rows are added to and removed from a multi-selection
- **THEN** the stored membership order matches the order the remaining rows were added
- **AND** membership is stored as stable targets

#### Scenario: An action emits display order rather than click order
- **WHEN** rows are marked in an order different from their current visible row-flow order
- **AND** the list emits an action or context intent for them
- **THEN** the intent carries those stable targets in current visible row-flow order
- **AND** changing action order does not rewrite the stored addition order

#### Scenario: A flat shape needs no aggregation
- **WHEN** a list shape without nesting supports multi-selection
- **THEN** it provides membership and order without any aggregate parent state

### Requirement: Content replacement preserves selection by stable identity

Replacing a list's content SHALL preserve the selection when its stable target is still present, along with that list's row-local state for surviving rows. When the selected target is absent from the replacement, the list SHALL resolve to a deterministic selection over the new flow rather than an arbitrary one.

A list SHALL NOT translate a prior numeric position into the replacement flow to recover its selection.

#### Scenario: Reorder preserves the selection
- **WHEN** replacement content reorders rows and still contains the selected target
- **THEN** that target remains selected
- **AND** no numeric position from the prior flow is used to find it

#### Scenario: A vanished selection resolves deterministically
- **WHEN** replacement content no longer contains the selected target
- **THEN** the list resolves to a deterministic selection over the new flow
- **AND** the viewport is clamped to the new bounds

### Requirement: A nesting list shape owns expansion

A list shape whose flow nests SHALL own which rows are expanded, and its flow SHALL contain exactly the rows its current expansion makes visible. Collapsing a row SHALL remove its descendants from the flow, leaving selection, viewport, and later point resolution valid over the remaining flow.

Expansion state SHALL survive content replacement by stable identity. A list shape without nesting SHALL NOT be required to implement expansion.

#### Scenario: Collapse removes descendants from the flow
- **WHEN** an expanded row with visible descendants is collapsed
- **THEN** those descendants leave the flow
- **AND** selection, viewport, and point resolution remain valid

#### Scenario: Expansion survives replacement
- **WHEN** content is replaced and previously expanded rows are still present
- **THEN** their expansion state is still in use
- **AND** rows absent from the replacement carry no stale expansion state

#### Scenario: A flat shape implements no expansion
- **WHEN** a list shape has no nesting
- **THEN** it satisfies the seam without providing expansion behavior

### Requirement: A selection change makes the viewport follow the selection again

A freely scrolled viewport SHALL return to following the selection on the next keyboard operation on the list, or the next operation that moves or sets the selection: a click, a select, a restore, or a shell re-anchor. Once following, the list SHALL apply the minimum scroll that brings the selection into view. The operation SHALL then act on the selection as it would without the earlier scroll.

#### Scenario: A key after a scroll brings the selection back
- **WHEN** the selection is out of view after a wheel scroll and the user presses the move-down key
- **THEN** the selection moves to the next row
- **AND** the viewport applies the minimum scroll that shows the new selection

#### Scenario: Activate after a scroll acts on the selection
- **WHEN** the selection is out of view after a wheel scroll and the user presses the activate key
- **THEN** the selected item is activated
- **AND** the viewport shows the selected row

#### Scenario: A click after a scroll selects the pointed row
- **WHEN** the user wheel-scrolls and then clicks a painted row
- **THEN** that row becomes the selection
- **AND** the viewport does not move

### Requirement: The wheel scroll and the non-selection operations keep a free viewport

A freely scrolled viewport SHALL stay free under the wheel scroll and under an operation that does not act on the row selection as navigation: a filter query edit, a filter clear, a mark clear, the pointer expansion toggle, and the pointer context click. A filter operation MAY reconcile the selection to a filtered or restored target without re-anchoring.

#### Scenario: A pointer context click after a scroll keeps the free viewport
- **WHEN** the user wheel-scrolls a list until its selection is out of view and then right-clicks a painted row
- **THEN** the context menu opens for that row
- **AND** the selection and the viewport offset are unchanged

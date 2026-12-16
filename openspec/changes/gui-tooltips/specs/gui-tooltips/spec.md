# Spec Delta

## Purpose

How the GUI Client provides an app-wide hover tooltip framework that any element can opt into, and how every clickable icon across the window exposes a short action tooltip on hover.

## ADDED Requirements

### Requirement: Any GUI element can opt into a hover tooltip

The GUI Client SHALL provide one window-wide tooltip mechanism that any rendered element in any surface, panel, list, bar, screen, or overlay can attach a tooltip to without wrapping its layout or registering per-element timers. When the pointer hovers a descendant of a tooltipped element, the nearest tooltipped ancestor SHALL supply the tooltip text and anchor geometry.

#### Scenario: Resting on a child inside a tooltipped element

- **GIVEN** a button carries a tooltip and contains an icon child element
- **WHEN** the pointer rests on the icon child for the hover delay
- **THEN** the tooltip for the button appears anchored to the button

#### Scenario: Nested elements with different tooltips

- **GIVEN** an outer container carries a tooltip and an inner control carries its own tooltip
- **WHEN** the pointer rests on the inner control for the hover delay
- **THEN** the inner control's tooltip appears rather than the outer container's

### Requirement: Tooltips appear after a hover delay

A tooltip SHALL NOT appear immediately on pointer entry. Resting the pointer on a tooltipped element for 500 ms SHALL reveal its tooltip, and leaving the element before 500 ms SHALL cancel the pending reveal. At most one tooltip SHALL be visible at a time.

#### Scenario: Hovering briefly does not show a tooltip

- **GIVEN** no tooltip is visible and the tooltip session is cold
- **WHEN** the pointer enters a tooltipped icon and leaves after 200 ms
- **THEN** no tooltip appears then or at 500 ms

#### Scenario: Resting on an icon reveals its tooltip

- **GIVEN** no tooltip is visible and the tooltip session is cold
- **WHEN** the pointer rests on a tooltipped icon for 500 ms
- **THEN** that icon's tooltip appears

### Requirement: Warm tooltip sessions switch immediately between targets

While a tooltip is visible, moving onto another tooltipped element SHALL switch the tooltip immediately. After leaving a visible tooltip, entering another tooltipped element within a 300 ms grace window SHALL also reveal it immediately; after 300 ms off any tooltipped element, the 500 ms delay SHALL apply again.

#### Scenario: Sliding across adjacent toolbar icons shows immediately

- **GIVEN** a tooltip is currently visible on one toolbar icon
- **WHEN** the pointer moves onto an adjacent tooltipped icon
- **THEN** the adjacent icon's tooltip replaces the previous tooltip immediately without waiting 500 ms

#### Scenario: Returning within the grace window stays warm

- **GIVEN** a tooltip was visible and the pointer left its target 150 ms ago
- **WHEN** the pointer enters another tooltipped icon
- **THEN** the new tooltip appears immediately

#### Scenario: Returning after the grace window resets the delay

- **GIVEN** a tooltip was visible and the pointer left its target 400 ms ago
- **WHEN** the pointer enters another tooltipped icon
- **THEN** the new tooltip does not appear until the pointer rests on it for 500 ms

### Requirement: Tooltips dismiss immediately on leave or interaction

A visible or pending tooltip SHALL dismiss immediately when the pointer leaves the hovered target or window, when the user presses a pointer button or key, scrolls, starts a drag, when the window loses focus, or when the hovered target unmounts or moves from under the pointer. After dismissal by click or key press, the same element SHALL NOT re-trigger a tooltip until hover moves off it.

#### Scenario: Clicking an icon dismisses its tooltip

- **GIVEN** a tooltip is visible on a clickable icon
- **WHEN** the user clicks the icon
- **THEN** the tooltip hides immediately and does not reappear while the pointer remains stationary on that icon

#### Scenario: Pressing a key dismisses a tooltip

- **GIVEN** a tooltip is visible or pending
- **WHEN** the user presses a key
- **THEN** the tooltip hides immediately and any pending reveal timer is cancelled

#### Scenario: Scrolling a list under a still pointer updates or dismisses the tooltip

- **GIVEN** a tooltip is visible on a hovered row action inside a scrolling list
- **WHEN** the list scrolls so the action moves out from under the pointer
- **THEN** the tooltip hides immediately

### Requirement: Tooltips float above all surfaces without taking input

The GUI Client SHALL render the active tooltip in one root-level floating layer above all panels, scroll containers, popups, modals, and toasts, without shifting layout beneath it. A tooltip SHALL take no pointer input so clicks, hovers, and scrolls pass through to what lies underneath.

#### Scenario: Tooltip on a scrolled row action is not clipped

- **GIVEN** a list row's hover action sits inside an overflow-clipped scroll container
- **WHEN** the pointer rests on the hover action for 500 ms
- **THEN** its tooltip paints unclipped over the list and surrounding panels

#### Scenario: Tooltip takes no pointer input

- **GIVEN** a tooltip is visible over another control
- **WHEN** the user presses or moves the pointer over the tooltip's area
- **THEN** the event reaches the underlying surface rather than the tooltip

### Requirement: Tooltips flip and clamp within the window bounds

A tooltip SHALL prefer placement below its anchor element, SHALL flip above the anchor when insufficient space remains below, and SHALL clamp horizontally within the window bounds, including inside a narrow pinned window.

#### Scenario: Tooltip near the bottom edge flips above its anchor

- **GIVEN** a tooltipped icon sits in a footer bar near the bottom edge of the window
- **WHEN** its tooltip appears
- **THEN** the tooltip is placed above the icon so it remains inside the window bounds

#### Scenario: Tooltip near a side edge stays within the window

- **GIVEN** a tooltipped icon sits near the left or right edge of the window, or inside a narrow pinned rail
- **WHEN** its tooltip appears
- **THEN** the tooltip is clamped horizontally inside the window bounds

### Requirement: Disabled tooltipped icons still identify themselves

When a clickable icon is disabled, resting the pointer on it SHALL still reveal its tooltip after the hover delay so the user can identify the unavailable action.

#### Scenario: Hovering a disabled icon

- **GIVEN** a clickable icon is currently disabled (for example, Close queue on the sole local queue)
- **WHEN** the pointer rests on the disabled icon for 500 ms
- **THEN** its tooltip appears

### Requirement: Every clickable icon carries a short action tooltip without keybind hints

Every clickable icon across the GUI Client SHALL carry a concise one-to-two-word tooltip describing the action clicking the icon performs, with no keyboard shortcut hints. Stateful toggle icons SHALL update their tooltip to match the action clicking them will perform in the current state. Dead legacy HTML `title` tooltip attributes on GUI controls SHALL NOT be retained.

#### Scenario: Hovering any clickable icon shows a concise action label

- **GIVEN** any clickable icon is painted in the GUI Client
- **WHEN** the pointer rests on it for 500 ms
- **THEN** a tooltip of one to two words describing what clicking the icon will do appears
- **AND** the tooltip contains no keybind hint

#### Scenario: Stateful icon updates its tooltip with state

- **GIVEN** the player transport is playing
- **WHEN** the user pauses playback and later hovers the play/pause icon for 500 ms
- **THEN** the tooltip reflects the play action rather than the pause action

#### Scenario: Row play hover action tooltip stays concise

- **GIVEN** a Library or Queue row with a long item title is hovered and its row hover actions appear
- **WHEN** the pointer rests on the row's Play hover action for 500 ms
- **THEN** the tooltip shows the concise play action without embedding the item's title

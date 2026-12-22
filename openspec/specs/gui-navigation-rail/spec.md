# gui-navigation-rail Specification

## Purpose

Lets the user reach every section of the GUI from the miniview through a vertical icon rail that is always visible, keeps the sections the user pins in view, and copes with more sections than fit.

## Related

- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [Navigation rail](../../../CONTEXT.md#navigation-rail)
- [Mini browse](../../../CONTEXT.md#mini-browse)
- [Queue view](../../../CONTEXT.md#queue-view)
- [Full view](../../../CONTEXT.md#full-view)
- [Home view](../../../CONTEXT.md#home-view)
- [Settings screen](../../../CONTEXT.md#settings-screen)
- [Service](../../../CONTEXT.md#service)
- [gui-client](../gui-client/spec.md)
- [gui-pin-window](../gui-pin-window/spec.md)
- [gui-library-icons](../gui-library-icons/spec.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)

## Requirements

### Requirement: The miniview shows a navigation rail

While the GUI is in the Mini arrangement or in the pinned Queue view, it SHALL show one vertical rail of icon buttons at the left of the shown panel, under the toolbar. In the player panel's compact strip state the rail SHALL take the full height beside the strip and the toolbar. The rail SHALL NOT show in the Narrow and Wide arrangements, in the Full view, on the Settings screen, or while the panel is collapsed to its own rail.

#### Scenario: The Queue shows

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the window paints
- **THEN** the rail shows beside the Queue, and both are visible

#### Scenario: The Mini browse shows

- **GIVEN** the Mini browse shows Music
- **WHEN** the window paints
- **THEN** the rail shows beside the Music list

#### Scenario: The Full view shows

- **WHEN** the pinned window opens the Full view
- **THEN** no rail shows and the full tab bar shows

### Requirement: The rail lists every section

The rail's sections SHALL be Queue, then each presented destination tab in tab order, then Playlists. The number, names, and types of the libraries SHALL NOT be fixed. A press on a section SHALL show it as `gui-client` "The top bar shows the sections and Search" and `gui-pin-window` "A section press browses in place in the Queue view" state. Each button SHALL have the section's full name as its accessible name and its hover tooltip.

#### Scenario: A library is added

- **GIVEN** the rail shows Queue, Movies, and Playlists
- **WHEN** the catalog gains a Music library
- **THEN** the rail lists Queue, Movies, Music, and Playlists

#### Scenario: A full name

- **WHEN** the pointer rests on a library's button
- **THEN** the tooltip shows that library's full name

### Requirement: The rail marks the shown section

The rail SHALL mark the button of the shown section as current. When the shown section is in a set that is out of view, the overflow button SHALL carry the mark instead. While no section of the rail shows, such as on Home, nothing SHALL carry the mark.

#### Scenario: The shown section is out of view

- **GIVEN** Movies shows and is in the first set
- **WHEN** the user presses the overflow button and the next set shows
- **THEN** the overflow button carries the mark and no section does

### Requirement: The user pins sections

A right-click on a section SHALL pin it, or unpin it when it is pinned. Pinned sections SHALL show first, in the order the user pinned them, each with a pin mark, and a divider SHALL separate them from the rest. With no pinned section shown, no divider SHALL show. Unpinned sections SHALL keep the section order. A pin or an unpin SHALL return the rail to its first set, and SHALL NOT change the shown section.

#### Scenario: Pin a section

- **GIVEN** nothing is pinned and the Queue shows
- **WHEN** the user right-clicks Music, then right-clicks Movies
- **THEN** Music and then Movies show at the top with pin marks, above a divider
- **AND** the Queue still shows

#### Scenario: Unpin the last pin

- **GIVEN** only Music is pinned
- **WHEN** the user right-clicks Music
- **THEN** Music returns to its place in the section order and no divider shows

### Requirement: Overflow stays inside the rail

Let N be the slots that fit, T the sections, and K the pinned sections. When T is at most N, the rail SHALL show every section and no overflow button. Otherwise the last slot SHALL be the overflow button, the rail SHALL show the first min(K, N - 2) pinned sections, and each set SHALL hold N - 1 less that number of the other sections. Pinned sections that do not fit SHALL stay pinned and SHALL lead the rotating sections. A press on the overflow button SHALL show the next set and wrap to the first; the pinned sections that show SHALL NOT move. No rail action SHALL open a panel, a menu, or a list outside the rail.

The rail SHALL always have at least two slots. A slot SHALL be as tall as the Queue header bar, so a rail button and the bar it leads share one height, and the rail SHALL make its slots shorter only while fewer than three of those fit. It SHALL count again when its height or the sections change, and SHALL keep the shown set within the sets that exist.

#### Scenario: Everything fits

- **GIVEN** 9 sections, 3 pinned, and 9 slots
- **WHEN** the rail paints
- **THEN** all 9 sections show and no overflow button shows

#### Scenario: A button is as tall as the Queue header bar

- **GIVEN** the pinned Queue view shows the Queue column
- **WHEN** the rail paints its sections
- **THEN** each button is as tall as the queue header bar
- **AND** the first button's top edge is flush with the bar's top edge

#### Scenario: Three pins and seven slots

- **GIVEN** 9 sections, 3 pinned, and 7 slots
- **WHEN** the rail paints
- **THEN** 3 pinned sections, 3 others, and the overflow button show, and there are 2 sets

#### Scenario: More pins than room

- **GIVEN** 9 sections, 6 pinned, and 7 slots
- **WHEN** the rail paints
- **THEN** 5 pinned sections, 1 other, and the overflow button show, and there are 4 sets

#### Scenario: The set wraps

- **GIVEN** the rail shows its last set
- **WHEN** the user presses the overflow button
- **THEN** the first set shows

#### Scenario: The window grows

- **GIVEN** the rail shows the last of 6 sets
- **WHEN** the window grows and only 2 sets exist
- **THEN** the rail shows the second set

### Requirement: Pins persist

The GUI SHALL save the pins and their order when they change, by stable Service library identity, and SHALL restore them at the next start. A saved pin whose library is not presented SHALL show nothing and cause no error, and SHALL show again when its library returns. Reset UI State SHALL remove the pins.

#### Scenario: Restart

- **GIVEN** the user pinned Music and then Queue
- **WHEN** the GUI starts again
- **THEN** Music and then Queue show as pinned

#### Scenario: A removed library

- **GIVEN** a pinned library was removed from the server
- **WHEN** the GUI starts
- **THEN** the other pins show in their order and no error shows

# Spec Delta

## ADDED Requirements

### Requirement: The top bar shows the sections and Search

The window SHALL show a top bar with a Home icon and the destination tabs as its global header. Once Search is presented, the top bar SHALL show the Search control at its right end, and a press on the control SHALL open the Search field there. A press on a tab SHALL make its destination active. In Mini the top bar SHALL show no tab strip, no dropdown, and no Playlists icon: the tab strip's place SHALL show a title that names Queue while the Queue shows, otherwise the current tab or Playlists (or `Libraries` while none of them is current), and the navigation rail (`gui-navigation-rail`) SHALL list the sections. A press on the rail's Queue section SHALL show the Queue, and a press on any other section SHALL act as a press on that tab or on the Playlists icon. The Home icon SHALL stay beside the title. The Search field SHALL search all libraries, show the results above the field, and activate a result by Enter or a press. In a pinned window, a destination press SHALL follow `gui-pin-window` "A section press browses in place in the Queue view".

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

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Library shows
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

## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: The top bar shows the destination tabs and Search

**Reason**: The navigation rail replaces the destination dropdown.

**Migration**: "The top bar shows the sections and Search" replaces it in this spec.

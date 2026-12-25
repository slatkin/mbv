# Spec Delta

## MODIFIED Requirements

### Requirement: The window arrangement follows the Library column width

The GUI Client SHALL arrange the panels from the measured Library column width (the window width minus the Queue panel's current width), with thresholds from the canvas sizes: Mini below 480 px, Narrow from 480 px, and Wide from 880 px with at least 600 px of height. The Queue panel SHALL keep its own four states inside each arrangement. In Mini one panel SHALL show at a time: the Queue panel, or the Library panel in its place by "The top bar shows the sections and Search" and, in a pinned window, by `gui-pin-window` "A section press browses in place in the Queue view". In Narrow the Library panel SHALL show the list beside the 52 px right-edge Navigation rail (`gui-navigation-rail`), with the Hero opening as an overlay. In Wide the list SHALL sit at the left edge, with the 240 px Library sidebar (`gui-library-sidebar`) at the right edge without a Hero, the Hero pane beside the 52 px right-edge Navigation rail with an expanded Hero, or the 52 px right-edge Navigation rail alone with a collapsed Hero.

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
- **THEN** both panels show, the Library panel shows its list beside the right-edge Navigation rail without a Hero pane, and picking an item opens the Hero as an overlay over the list

#### Scenario: The window is Wide

- **WHEN** the Library column width is Wide and the height guard holds
- **THEN** both panels show, and a picked item opens the Hero pane beside the list with the right-edge Navigation rail beside the Hero pane

#### Scenario: The Wide list is at the left edge of the Library panel

- **GIVEN** the Library column width is Wide, the height guard holds, and the section carries no Hero
- **WHEN** the window paints
- **THEN** the list starts at the left edge of the Library panel and fills the width left by the 240 px right-edge Library sidebar

#### Scenario: The Wide Hero pane is at the right edge of the Library panel

- **GIVEN** the Library column width is Wide, the height guard holds, and the section carries an expanded Hero
- **WHEN** the window paints
- **THEN** the Hero pane sits directly to the right of the list, followed by the 52 px right-edge Navigation rail
- **AND** the list fills the width the Hero pane and Navigation rail leave

#### Scenario: The window is resized across a threshold

- **GIVEN** a collection pill is selected and the Hero shows an item
- **WHEN** the Library column width crosses a threshold
- **THEN** the arrangement changes and the selected pill and the Hero's item do not change

### Requirement: The top bar shows the sections and Search

Outside Mini, the window SHALL show a top bar with the non-library route icons (Home and Playlists) at its leading edge and the Search, Snapcast, Settings, and window pin controls at its trailing edge, with no horizontal destination tab strip; presented library destinations SHALL be reached through the Library sidebar (`gui-library-sidebar`) and the Navigation rail (`gui-navigation-rail`). Once Search is presented, pressing the Search control SHALL open the Search field at the bar's trailing edge. In Mini the top bar SHALL show no tab strip, no dropdown, and no Playlists icon: the title slot SHALL name Queue while the Queue shows, otherwise the current destination or Playlists (or `Libraries` while none of them is current), and the left-edge Navigation rail (`gui-navigation-rail`) SHALL list the sections. A press on the rail's Queue section SHALL show the Queue, and a press on any other section SHALL open that destination or toggle the Playlists screen. The Home icon SHALL stay beside the title. The Search field SHALL search all enabled Services (or the single Service selected in its attached Service scope dropdown), show results grouped under Service Group headings below the field, and activate a result by Enter or a press. In a pinned window, a destination press SHALL follow `gui-pin-window` "A section press browses in place in the Queue view" and "The active tab closes the Full view".

#### Scenario: A tab is pressed

- **WHEN** the user presses Music in the Library sidebar or right-edge Navigation rail
- **THEN** Music becomes the active destination and is marked current

#### Scenario: The Narrow and Wide top bar shows no destination tabs

- **GIVEN** the arrangement is Narrow or Wide and Movies and Shows are presented
- **WHEN** the window paints the top bar
- **THEN** the top bar shows the Home, Playlists, Search, Snapcast, and Settings controls
- **AND** no destination tab strip or overflow chevron shows in the top bar

#### Scenario: The rail holds the tabs in Mini

- **GIVEN** the arrangement is Mini and the Library shows Shows in the Queue's place
- **WHEN** the window paints the top bar
- **THEN** the Home icon shows, then the title Shows, and no tab strip and no dropdown
- **AND** the left-edge Navigation rail marks Shows

#### Scenario: The title names Queue while the Queue shows

- **GIVEN** the arrangement is Mini and the Queue shows
- **WHEN** the window paints the top bar
- **THEN** the title is Queue
- **AND** the left-edge Navigation rail marks Queue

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

### Requirement: The Hero pane width stays in its range

The Wide Hero pane SHALL be 368 px wide by default and SHALL NOT be narrower: a drag SHALL hold its width between 368 px and 568 px, and never wider than the Library column width less the 52 px right-edge Navigation rail and 320 px, so a narrow Library column gives the pane its minimum. A double-click on the Hero divider SHALL reset the width to 368 px, and a saved width SHALL re-clamp when the Library column narrows. The Playlists screen's tree column SHALL keep its 260 px default and 220..368 px range under the same rail reserve.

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

#### Scenario: The Hero pane leaves room for the list and right Navigation rail

- **GIVEN** the Library column is 880 px wide
- **WHEN** the user drags the Hero divider as wide as it goes
- **THEN** the Hero pane stops at 508 px so the list keeps 320 px and the right Navigation rail keeps 52 px

### Requirement: The Hero pane is absent without a Hero

In Wide without a Hero, the Hero pane and divider SHALL be absent and the 240 px Library sidebar (`gui-library-sidebar`) SHALL take the right edge. A destination SHALL carry no Hero until a row is picked, and a stale pick SHALL leave no Hero. While a Wide Hero is collapsed, the Hero pane and divider SHALL hide and the 52 px right Navigation rail SHALL hold the Hero expand control at its floor. The Hero pane SHALL scroll on its own.

#### Scenario: An empty Shows destination

- **GIVEN** the arrangement is Wide
- **WHEN** a Shows destination holds no series and no recent episode
- **THEN** no Hero pane and no Hero divider show, and the list fills the width left by the 240 px Library sidebar

#### Scenario: The Hero scrolls alone

- **GIVEN** the Hero shows an album with a long tracklist
- **WHEN** the user scrolls over the Hero pane
- **THEN** the Hero pane scrolls and the list does not

#### Scenario: Collapsing a Wide Hero merges into the right Navigation rail

- **GIVEN** the arrangement is Wide and the Hero pane is open beside the right Navigation rail
- **WHEN** the user presses the Hero footer's collapse control
- **THEN** the Hero pane and divider hide, the list expands up to the 52 px right Navigation rail, and the rail carries the Hero expand control at its floor

#### Scenario: Expanding a collapsed Wide Hero restores the Hero pane

- **GIVEN** the arrangement is Wide and the Hero is collapsed into the right Navigation rail
- **WHEN** the user presses the Hero expand control at the rail's floor
- **THEN** the Hero pane reopens beside the list with the right Navigation rail at its right edge

# Spec Delta

## MODIFIED Requirements

### Requirement: The miniview shows a navigation rail

In Mini and the pinned Queue view, the GUI SHALL show the 52 px Navigation rail at the left under the toolbar (full height beside the compact strip), except on Mini Settings or the collapsed Queue rail. Outside Mini and the pinned Queue view, the GUI SHALL show the 52 px Navigation rail at the right edge whenever the Library sidebar (`gui-library-sidebar`) does not show, except in Reader focus mode or on the collapsed Queue rail.

#### Scenario: The Queue shows

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the window paints
- **THEN** the Navigation rail shows at the left beside the Queue, and both are visible

#### Scenario: The Mini browse shows

- **GIVEN** the Mini browse shows Music
- **WHEN** the window paints
- **THEN** the Navigation rail shows at the left beside the Music list

#### Scenario: The Full view shows

- **WHEN** the pinned window opens the Full view
- **THEN** no left Navigation rail shows, and library navigation appears at the right edge as the Library sidebar or right Navigation rail

#### Scenario: Wide with a Hero open shows the right Navigation rail

- **GIVEN** the window is Wide and shows a Movies Hero pane
- **WHEN** the window paints
- **THEN** the 52 px Navigation rail shows at the right edge of the Hero pane

#### Scenario: Wide without a Hero shows the Library sidebar instead

- **GIVEN** the window is Wide and Movies has no picked item
- **WHEN** the window paints
- **THEN** no right Navigation rail shows and the 240 px Library sidebar shows

#### Scenario: Narrow shows the right Navigation rail

- **GIVEN** the window is Narrow and Movies shows
- **WHEN** the window paints
- **THEN** the 52 px Navigation rail shows at the right edge beside the list

#### Scenario: Settings outside Mini shows the right Navigation rail

- **GIVEN** the window is Narrow or Wide and the Settings screen is open
- **WHEN** the window paints
- **THEN** the 52 px Navigation rail shows at the right edge beside the Settings content
- **AND** pressing a destination in the rail closes Settings and opens that destination

#### Scenario: Ebook Reader focus mode hides the right Navigation rail

- **GIVEN** the Ebook Reader is open in focus mode
- **WHEN** the window paints
- **THEN** no Navigation rail shows

#### Scenario: Pressing a destination in the Ebook Reader closes the reader

- **GIVEN** the Ebook Reader is open in normal mode
- **WHEN** the user presses a library destination in the right-edge Navigation rail
- **THEN** the Ebook Reader reports its reading position and closes, and that destination shows

### Requirement: The rail lists every section

In Mini and the pinned Queue view, the left rail SHALL list Queue, each presented destination in catalog order, and Playlists. Outside them, the right rail SHALL list presented destinations in catalog order (omitting Queue and Playlists), and while a Wide Hero is collapsed it SHALL carry the Hero expand control at its floor. Each button SHALL carry its full name as accessible name and hover tooltip and open its section on press.

#### Scenario: A library is added

- **GIVEN** the left Navigation rail shows Queue, Movies, and Playlists
- **WHEN** the catalog gains a Music library
- **THEN** the left Navigation rail lists Queue, Movies, Music, and Playlists

#### Scenario: A full name

- **WHEN** the pointer rests on a library's button
- **THEN** the tooltip shows that library's full name

#### Scenario: Right Navigation rail omits Queue and Playlists

- **GIVEN** the window is Narrow and presents Movies and Music
- **WHEN** the right Navigation rail paints
- **THEN** it lists Movies and Music, and omits Queue and Playlists

#### Scenario: Collapsed Wide Hero adds the Hero expand control at the rail floor

- **GIVEN** the window is Wide and a Movies Hero is collapsed
- **WHEN** the right Navigation rail paints
- **THEN** it lists the presented library destinations and carries the Hero expand control at its floor

### Requirement: Overflow stays inside the rail

Let N be the slots that fit in the rail's section area (excluding the floor band when the collapsed Hero expand control is shown), T the sections in that rail, and K the pinned sections that belong to that rail. When T is at most N, the rail SHALL show every section and no overflow button. Otherwise the last slot SHALL be the overflow button, the rail SHALL show the first min(K, N - 2) pinned sections, and each set SHALL hold N - 1 less that number of the other sections. Pinned sections that do not fit SHALL stay pinned and SHALL lead the rotating sections. A press on the overflow button SHALL show the next set and wrap to the first; the pinned sections that show SHALL NOT move. No rail action SHALL open a panel, a menu, or a list outside the rail.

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

#### Scenario: Saved Queue or Playlists pins are ignored in the right Navigation rail

- **GIVEN** the user pinned Queue and Music in the left Navigation rail and five libraries fit in the right Navigation rail
- **WHEN** the right Navigation rail paints in Narrow or Wide
- **THEN** Music leads as pinned, all five libraries show with no overflow button, and the Queue pin adds no section and consumes no slot

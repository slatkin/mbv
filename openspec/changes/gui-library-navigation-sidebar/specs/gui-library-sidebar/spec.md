# Spec Delta

## Purpose

Provides a vertical 240 px Library sidebar on the right edge of the GUI in Wide arrangements when no Hero pane shows, listing every presented library destination with conditional Service headings so large multi-Service catalogs stay directly accessible without horizontal tab overflow.

## ADDED Requirements

### Requirement: Wide shows a Library sidebar when no Hero paints

While the arrangement is Wide and no Hero pane is mounted — on a destination or Home with no picked item, or on the Snapcast screen — the GUI Client SHALL show a 240 px vertical Library sidebar at the right edge of the Library column. The Library sidebar SHALL NOT show while a Hero pane is open or collapsed, in Narrow or Mini, or on the Playlists, Ebook Reader, or Settings screens.

#### Scenario: Wide destination with no picked item

- **GIVEN** the arrangement is Wide and Movies is open with no item picked
- **WHEN** the window paints
- **THEN** the Library sidebar shows at the right edge of the Library column beside the Movies list
- **AND** no Hero pane shows

#### Scenario: Wide Snapcast screen

- **GIVEN** the arrangement is Wide and the Snapcast screen is open
- **WHEN** the window paints
- **THEN** the Library sidebar shows at the right edge of the Library column beside the Snapcast screen

#### Scenario: Picking an item switches to the Hero and Navigation rail

- **GIVEN** the arrangement is Wide and the Library sidebar shows beside the Movies list
- **WHEN** the user picks a movie row
- **THEN** the Library sidebar closes and the Hero pane shows beside the list with the Navigation rail at its right edge

#### Scenario: Narrow shows no Library sidebar

- **GIVEN** the arrangement is Narrow and Movies is open with no item picked
- **WHEN** the window paints
- **THEN** no Library sidebar shows and the Navigation rail shows at the right edge of the Library column

### Requirement: The Library sidebar lists every presented library in catalog order

The Library sidebar SHALL list every presented library destination in catalog order with its resolved icon and full name, and SHALL mark the active destination as current. Pressing a destination SHALL open that destination. While no listed library is active, such as on Home or Snapcast, no entry SHALL carry the current mark. When the destinations exceed the sidebar height, the sidebar SHALL scroll vertically.

#### Scenario: Pressing a destination opens it

- **GIVEN** the Library sidebar shows Movies and Shows with Movies active
- **WHEN** the user presses Shows in the Library sidebar
- **THEN** Shows becomes the active destination and carries the current mark

#### Scenario: Home marks no sidebar entry

- **GIVEN** the arrangement is Wide and Home shows with no item picked
- **WHEN** the window paints the Library sidebar
- **THEN** no destination in the Library sidebar carries the current mark

#### Scenario: Long catalog scrolls vertically

- **GIVEN** more destinations are presented than fit the Library sidebar height
- **WHEN** the user scrolls over the Library sidebar
- **THEN** the Library sidebar scrolls vertically without scrolling the Library list

### Requirement: The Library sidebar groups multi-library Services under headings

When a Service presents more than one destination, the Library sidebar SHALL show a non-selectable Service heading above that Service's destinations. When a Service presents only one destination, the Library sidebar SHALL show that destination directly with no Service heading and separated from any preceding headed group. Pressing a Service heading SHALL do nothing.

#### Scenario: Service with multiple libraries shows a heading

- **GIVEN** Emby presents Movies and Shows
- **WHEN** the Library sidebar paints
- **THEN** an Emby Service heading appears above Movies and Shows

#### Scenario: Service with a single library shows no heading

- **GIVEN** OPDS presents only Books and Feeds presents only Feeds
- **WHEN** the Library sidebar paints
- **THEN** Books and Feeds appear without Service headings

#### Scenario: Single-library destination after a headed Service group

- **GIVEN** Audiobookshelf presents Audiobooks and Podcasts, followed by OPDS Books
- **WHEN** the Library sidebar paints
- **THEN** Audiobooks and Podcasts appear under an Audiobookshelf heading
- **AND** Books appears outside that group with no heading

#### Scenario: Pressing a Service heading does nothing

- **GIVEN** the Library sidebar shows an Emby Service heading above Movies and Shows
- **WHEN** the user presses the Emby Service heading
- **THEN** the active destination does not change

### Requirement: The Library sidebar does not support pinning

The Library sidebar SHALL keep every destination in its Service group in catalog order and SHALL NOT pin, unpin, or reorder destinations on right-click or show a pinned section. Saved Navigation rail pins SHALL NOT change the order of the Library sidebar.

#### Scenario: Right-clicking a sidebar entry does not pin it

- **GIVEN** the Library sidebar shows Movies and Shows
- **WHEN** the user right-clicks Shows in the Library sidebar
- **THEN** no pin changes and the Library sidebar order stays unchanged

#### Scenario: Saved Navigation rail pins do not reorder the Library sidebar

- **GIVEN** the user pinned Shows in the Navigation rail ahead of Movies
- **WHEN** the Library sidebar paints in Wide with no Hero
- **THEN** Movies still appears before Shows in catalog order

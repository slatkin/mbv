## ADDED Requirements

### Requirement: A parent with one child opens to its grandchildren

A Shows series row whose series holds exactly one season SHALL open directly to that season's episode rows, with no season row. A Music artist row whose collection lists exactly one album for that artist SHALL open directly to that album's track rows, with no album row. A parent with more than one child SHALL keep its child rows. Opening such a parent SHALL load its grandchildren when they are not loaded yet. A series whose one season is known to hold no episode SHALL show no open control.

#### Scenario: A single-season series opens

- **GIVEN** a closed series row whose series holds one season of eight episodes
- **WHEN** the user opens the series row
- **THEN** its eight episode rows show directly under it
- **AND** no season row shows

#### Scenario: A multi-season series opens

- **GIVEN** a closed series row whose series holds two seasons
- **WHEN** the user opens the series row
- **THEN** its two season rows show under it, closed

#### Scenario: A single-album artist opens before its tracks load

- **GIVEN** a closed artist row whose one album has no loaded tracklist
- **WHEN** the user opens the artist row
- **THEN** the artist row shows open while the tracklist loads
- **AND** the album's track rows show directly under the artist row when they arrive

### Requirement: Rows under a parent with one child act as before

An episode or track row directly under a parent with one child SHALL take the same press, double-click, hover controls, menu, drag, and movement keys as it does under a season or album row. The parent row's own press, hover controls, and menu SHALL act on the series or artist as before.

#### Scenario: A track under a single-album artist is pressed

- **GIVEN** an open single-album artist row and its track rows
- **WHEN** the user presses a track row
- **THEN** the Hero shows that track's album, as a press on a track under an album row does

#### Scenario: Left on an episode of a single-season series

- **GIVEN** the cursor is on an episode row directly under an open series row
- **WHEN** the user presses Left
- **THEN** the cursor moves to the series row

## MODIFIED Requirements

### Requirement: A tree parent row shows its child count

A tree parent row SHALL show the number of its children at its right end, in the singular for one: a Music artist row its albums, a Shows series row its seasons, a playlist row its items, a Music album row its tracks, and a Shows season row its episodes. A parent that opens to its grandchildren SHALL show their number instead, and its child count until that number is known. A single-album artist row SHALL show its album's title under the artist name. The count SHALL show while the row is closed, and no count SHALL show while no number is known.

#### Scenario: A closed series

- **GIVEN** a closed series row whose series has four seasons
- **WHEN** the list paints
- **THEN** the row shows `4 seasons`

#### Scenario: A closed single-season series

- **GIVEN** a closed series row whose series has one season of eight episodes
- **WHEN** the list paints
- **THEN** the row shows `8 episodes`

#### Scenario: A single-season series whose episode count is not known

- **GIVEN** a closed series row whose series has one season and no episode count from the Service
- **WHEN** the list paints
- **THEN** the row shows `1 season`

#### Scenario: A closed artist

- **GIVEN** a closed artist row that holds two albums
- **WHEN** the list paints
- **THEN** the row shows `2 albums`

#### Scenario: A closed single-album artist

- **GIVEN** a closed artist row that holds one album, Kind of Blue, of five tracks
- **WHEN** the list paints
- **THEN** the row shows `5 tracks`
- **AND** it shows `Kind of Blue` under the artist name

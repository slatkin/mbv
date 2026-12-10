## ADDED Requirements

### Requirement: The artist page shows each album as a section

The artist page's list band SHALL show each album of the artist as one section: an album header, then the album's track rows. The header SHALL show the album's name, its release year while the Service names one, and whether the section is open. The album's name SHALL show in the colour of that album's Branch swatch in the Music list. The header SHALL show no Branch swatch, artwork, or hover controls.

#### Scenario: Each album has a header

- **GIVEN** the artist page shows an artist with three albums
- **WHEN** the list band paints
- **THEN** it shows three album headers in the list's album order, each with the album's name and release year, and each followed by its section

#### Scenario: A yearless album shows no year

- **GIVEN** the Service names no release year for an album of the artist
- **WHEN** the album's header paints
- **THEN** the header shows the album's name and its open state, and no year

#### Scenario: The header colour matches the album's swatch

- **GIVEN** the Music list shows the artist open with no filter, and its second album row shows a Branch swatch
- **WHEN** the artist page shows the same artist
- **THEN** the second album header shows the album's name in the colour of that album row's Branch swatch

#### Scenario: A filter keeps the header colour

- **GIVEN** the artist page shows an artist with three albums
- **WHEN** the user types a Music list filter that shows only the artist's third album
- **THEN** the third album row's Branch swatch and the third album header show the same colour as before the filter

#### Scenario: The header shows no swatch

- **WHEN** the artist page shows an album header
- **THEN** the header shows no Branch swatch, no artwork, and no hover controls

### Requirement: A press on an album header opens or closes its section

A press on an artist page album header SHALL close the section while it is open, and open it while it is closed. A section that opens SHALL close the open section of the page. An open section SHALL show the album's track rows. A closed section SHALL show its header and no track rows. The press SHALL NOT pick a row, start playback, change the queue, or change the Music list. A section's open state SHALL NOT change the artist page's Play, Shuffle, or Enqueue.

#### Scenario: A press opens a closed section

- **GIVEN** an album section of the artist page is closed
- **WHEN** the user presses its album header
- **THEN** the section opens and shows the album's track rows, and the header shows that the section is open

#### Scenario: Opening a section closes the open one

- **GIVEN** the first album section of the artist page is open
- **WHEN** the user presses the third album's header
- **THEN** the third section opens and the first section closes

#### Scenario: A press closes an open section

- **GIVEN** an album section of the artist page is open
- **WHEN** the user presses its album header
- **THEN** the section closes, its track rows do not show, and its header stays

#### Scenario: A header press changes no playback

- **GIVEN** a track plays and the queue holds three items
- **WHEN** the user presses an album header of the artist page
- **THEN** the same track plays, the queue holds the same three items, and the Music list's picked row does not change

#### Scenario: Play ignores the open state

- **GIVEN** the artist page shows an artist with two albums, both sections closed
- **WHEN** the user presses Play
- **THEN** the queue is replaced with every track of the first album followed by every track of the second album

### Requirement: Artist page sections start from defaults and keep their state for the session

When the artist page first shows an artist in a session, the album of the playing track SHALL start open if the artist has it. Else, one album SHALL start open, and several albums SHALL start closed. A later track change SHALL NOT open or close a section. When the page shows the artist again in the session, its sections SHALL be as the user left them. A restart SHALL apply the defaults again.

#### Scenario: Several albums start closed

- **WHEN** the user picks an artist with four albums
- **THEN** the artist page shows four album headers, every section is closed, and no track row shows

#### Scenario: One album starts open

- **WHEN** the user picks an artist with one album
- **THEN** the artist page shows that album's header with its section open and its track rows showing

#### Scenario: The playing album starts open

- **GIVEN** a track of an artist's second album plays
- **WHEN** the user picks that artist, with four albums, for the first time in the session
- **THEN** the second album's section is open and every other section is closed

#### Scenario: A track change opens no section

- **GIVEN** the artist page shows the second album open
- **WHEN** playback moves to a track of the artist's third album
- **THEN** the second album's section stays open and the third album's section stays closed

#### Scenario: The sections stay as the user left them

- **GIVEN** the user opened the artist page's third album section
- **WHEN** the user picks another artist and then picks the first artist again
- **THEN** the third album's section is open and every other section is closed

#### Scenario: A restart applies the defaults

- **GIVEN** the user opened the third album section of an artist with four albums
- **WHEN** the GUI Client starts again, no track plays, and the user picks that artist
- **THEN** every section of the artist page is closed

### Requirement: Music Hero track rows show number, title, and duration with no column header

A track row of the artist page and of the album Hero's tracklist SHALL show the track's number, its title, and its duration. Neither list band SHALL show a column header row. The album Hero's tracklist SHALL show no album header.

#### Scenario: No column header on the artist page

- **WHEN** the artist page shows an open album section
- **THEN** the list band shows the album header and the track rows, and no column header row above them

#### Scenario: A track row's cells

- **WHEN** an artist page track row paints in a Hero pane wide enough for every column
- **THEN** the row shows the track's number, its title, and its duration

#### Scenario: The album Hero shows tracks only

- **WHEN** the Hero shows a picked album
- **THEN** its tracklist shows the album's track rows, no album header, and no column header row

## MODIFIED Requirements

### Requirement: A picked Music artist shows an artist page

A press on a Music artist row SHALL pick the artist, and the Hero SHALL show the artist page for it. The press SHALL NOT open or close the row. The artist page SHALL paint in the Hero's stacked column: the artist's artwork, the artist name as its title, and a meta line with the artist's album count, the span of the artist's release years, and the artist's track count and total time once every album of the artist has loaded its tracks. Its actions SHALL be Play, Shuffle, and Enqueue. Its list band SHALL show the artist's tracks grouped by album, in the order of the albums in the list and then in disc and track order, with one album section for each album, as the requirement "The artist page shows each album as a section" states. The artist page SHALL offer no More actions control.

Play, Shuffle, and Enqueue SHALL act on the whole artist: every album of the artist that the list holds under the artist row's collection, in the list's album order. The artist page's Shuffle SHALL therefore play the whole artist, unlike the album Hero's Shuffle, which plays its one album. A double-click on a track row of the page, its hover Play control, or Enter while the pointer rests on it SHALL replace the queue and start playback from that track through the rest of the tracks that the page shows, in the page's order, and it SHALL NOT stop at the end of the track's album. A track row's hover Enqueue control SHALL append only that track. A press on a track row SHALL change nothing. A press on an album header SHALL open or close its section and change nothing else.

The artist page SHALL load the tracks of every album of the artist when the artist is picked, and SHALL show each album's group as its tracks arrive. An album whose tracks have not loaded SHALL show its header and no rows, and SHALL NOT be part of a played sequence. The artist's row SHALL stay marked in the list while the Hero shows its page. A press on an album row or a track row of the list SHALL end the artist page and show that album. The artist page SHALL NOT be saved in the launch location.

#### Scenario: An artist row is pressed

- **GIVEN** the Hero shows an album
- **WHEN** the user presses a Music artist row
- **THEN** the Hero shows the artist page for that artist, and the artist row is marked
- **AND** the artist row does not open or close

#### Scenario: The page fills in as the tracks load

- **GIVEN** the user presses an artist whose albums have not loaded their tracks, and every album section is open
- **WHEN** the tracks of the albums arrive
- **THEN** each album's group shows its tracks as they arrive, and the track count and total time show in the meta line once every album has loaded

#### Scenario: A track is played from the artist page

- **GIVEN** the artist page shows three loaded albums
- **WHEN** the user double-clicks the first track of the second album
- **THEN** the queue is replaced and playback starts at that track
- **AND** the queue holds that track, the rest of the second album, and every track of the third album, in order

#### Scenario: Enter plays the hovered artist page track

- **WHEN** the pointer rests on a track row of the artist page and the user presses Enter
- **THEN** the track plays as a double-click on the row plays it

#### Scenario: Play acts on the whole artist

- **WHEN** the artist page shows an artist with two albums and the user presses Play
- **THEN** the queue is replaced with every track of the first album followed by every track of the second album, and playback starts at the first track

#### Scenario: Enqueue acts on the whole artist

- **WHEN** the artist page shows an artist with two albums and the user presses Enqueue
- **THEN** every track of the first album followed by every track of the second album is appended to the queue, and the queue's current item does not change

#### Scenario: Shuffle acts on the whole artist

- **GIVEN** the artist page shows an artist with two albums
- **WHEN** the user presses the artist page's Shuffle control
- **THEN** the queue is replaced with every track of the first album and of the second album, in shuffled order

#### Scenario: An album row ends the artist page

- **GIVEN** the Hero shows an artist page
- **WHEN** the user presses an album row of the list
- **THEN** the Hero shows that album

#### Scenario: A track row of the list ends the artist page

- **GIVEN** the Hero shows an artist page
- **WHEN** the user presses a track row of the list
- **THEN** the Hero shows the album of that track

#### Scenario: A selection that drops the artist

- **GIVEN** the Hero shows the artist page of an artist in Hip-Hop
- **WHEN** a refresh lands and the destination no longer holds that artist
- **THEN** the Hero shows an album, as the requirement "Music keeps its last picked album" states

#### Scenario: A selection that keeps the artist

- **GIVEN** the Hero shows the artist page of an artist in Hip-Hop
- **WHEN** the user opens Soul and Hip-Hop closes
- **THEN** the Hero still shows the artist page

#### Scenario: The artist page is not kept across a restart

- **GIVEN** the GUI Client quit while the Hero showed an artist page
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Hero shows the album it last showed in Music, and no artist page

#### Scenario: The overlay shows the artist page

- **GIVEN** the arrangement is Narrow
- **WHEN** the user presses a Music artist row and then chooses View Detail from the row's menu
- **THEN** the Hero overlay opens and shows the artist page

### Requirement: Library lists and Workspace tables paint through shared parts

The Library's pills, the Hero's meta line, letter headings, scrollers, Workspace tables, and Hero action buttons SHALL each have one painter that every destination in scope uses. Every list of data in the GUI (each Library list, the Playlists tree, the Queue, and each Hero Workspace table, the Music artist page included) SHALL paint through the one list component, and no list SHALL paint a row of its own. A Library list row and a Playlists row SHALL have one of three levels, and every row of one level SHALL look the same in every list that paints the same List layout, with the look of that level in the Music list:

- A top-level row (the Music artist row's look) is every row of a flat list and the top-level row of every tree list (a Music artist, a Shows series, a Playlists playlist). It SHALL paint through the flat row, with its art thumb (`library-row-artwork`) when the item has art.
- A branch row (the Music album row's look) is a Music album or a Shows season. It SHALL paint as the list's branch row.
- A leaf row (the Music track row's look) is a Music track, a Shows episode, or a Playlists item. It SHALL paint as the list's leaf row.

A destination SHALL supply the row's data and the meaning of its acts, and SHALL NOT supply or restate the row's look, its structure, or its handlers. The Queue and each Workspace table SHALL keep their own look through their own values of the list's look tokens, and SHALL share the list's mechanics: scrolling, the visible-row window, selection, hover, the hover controls, the row menu, and the play marks. The list rows and the Workspace table rows SHALL carry one play state, and the played title tone and the resume percent SHALL come from one derivation shared by both; no destination SHALL convert the play state into a second state of its own. A plain Emby library's row SHALL carry the play state its item carries, derived by the one shared Emby derivation the TUI's rows use, in plain mode and in feed-group mode alike. A row whose item carries a play state SHALL show its played or unplayed mark and look, as the requirement "Rows mark their played state" states; a row whose item carries no play state SHALL show neither. A Workspace table SHALL paint a number cell, a title, a duration, and a progress run. Every Workspace table but a Music Hero's (the album Hero's tracklist and the artist page's list band) SHALL paint a header row. When the Hero pane is too narrow for every column, the Workspace table SHALL drop the progress run first and the duration next, and SHALL keep the number cell and the title. The row that plays at the playhead SHALL show as the playing row over its whole width, with its title emphasised and a playing mark in place of its number. In a Music Hero's Workspace table, the playing row SHALL show only the playing mark in place of its number. The playing mark SHALL move while playback plays, and SHALL stand still while playback is paused. A highlight that is not the playing row SHALL still mark focus only. An Audiobooks chapter row SHALL show its number when it is not the playing row. The Music artist page's album headers SHALL be heading rows of its Workspace table, which no press selects; a press on one SHALL open or close its section.

#### Scenario: A list row looks the same in every destination

- **WHEN** a Home, Emby, Music artist, Shows series, Shows New, Shows Upcoming, Audiobooks, Podcasts, Feeds, or Playlists playlist row paints in the Compact list layout or in a tree list
- **THEN** it paints through the flat row with the same height, title, subtitle, trailing text, and selection fill as a Music artist row

#### Scenario: Continue watching shows the time left

- **WHEN** a Home Continue watching row paints
- **THEN** its trailing text is the time left in that item

#### Scenario: A nested row keeps its look

- **WHEN** a Shows season row, a Shows episode row, or a Playlists item row paints
- **THEN** a season paints as the branch row and an episode or a Playlists item paints as the leaf row, each without a thumb
- **AND** a season looks as a Music album row looks, and an episode or a Playlists item looks as a Music track row looks

#### Scenario: The Queue keeps its look on the shared list

- **WHEN** the Queue paints its rows
- **THEN** each row keeps its ordinal, its title, its duration, its progress ring, its now-playing fill, its marked fill, and its divider as before this change
- **AND** its scrolling, hover, hover Play control, and row menu follow the same rules as a Library list's

#### Scenario: A played row mutes its title

- **GIVEN** a list row's item carries a play state
- **WHEN** the item is played
- **THEN** the row shows the played mark and the played look

#### Scenario: An Emby library row carries the shared play state

- **GIVEN** a plain Emby library row whose item is played, partly played with a resumable position, or not played
- **WHEN** the row paints, in plain mode or in feed-group mode
- **THEN** a played item's row shows the played mark and the played look
- **AND** a partly played item's row shows the unplayed mark and the unplayed look
- **AND** a row of an item that is not played shows the unplayed mark
- **AND** a collection row (a folder, a boxset, or a series) carries the same state by the same derivation
- **AND** a music item's row is ordinary, whatever its stored played or resume facts

#### Scenario: A row with no play state shows no mark

- **GIVEN** a Music track row or a Playlists item row, whose item carries no play state
- **WHEN** the row paints
- **THEN** the row shows no played or unplayed mark and keeps its present look

#### Scenario: A Workspace row carries the shared play state

- **GIVEN** a Workspace destination carries a play state on its rows, as the Shows episodes Workspace and the Feeds entries Workspace do
- **WHEN** a Workspace row paints
- **THEN** the row carries the play state the list rows carry, and no second state or percent beside it
- **AND** a played row shows the played mark and look, a partly played row shows the unplayed mark and paints its progress run at its resume percent, and an ordinary row shows the unplayed mark and paints no progress run

#### Scenario: The playing Workspace row keeps its own mark

- **GIVEN** a Workspace row outside a Music Hero is the one playing at the playhead
- **WHEN** the row paints
- **THEN** the whole row shows as the playing row, its title is emphasised, and the playing mark shows in place of its number
- **AND** the row's carried play state does not change that look, and the row shows no played or unplayed mark

#### Scenario: A Music Hero's playing row shows only the mark

- **GIVEN** a track row of the album Hero or the artist page is the one playing at the playhead
- **WHEN** the row paints
- **THEN** the playing mark shows in place of its number, and the row shows no playing fill and no emphasised title

#### Scenario: The playing mark moves only while playback plays

- **GIVEN** a Hero list shows the row that plays at the playhead
- **WHEN** playback plays, and then the user pauses it
- **THEN** the playing mark moves while playback plays, and stands still while it is paused

#### Scenario: A playing episode or entry shows the playing mark

- **GIVEN** a Shows episode or Feeds entry in a Hero list is the one playing at the playhead
- **WHEN** its Workspace row paints
- **THEN** the row shows the playing mark in place of its number

#### Scenario: A partly played row with no percent stays ordinary

- **GIVEN** a Workspace row is partly played and carries no resume percent
- **WHEN** the row paints
- **THEN** the row paints no progress run and shows the unplayed mark

#### Scenario: An artist page album label is a heading

- **WHEN** the Hero shows the Music artist page
- **THEN** each album header paints as a heading row of the artist page's Workspace table, and a press on it opens or closes its section and selects no row

#### Scenario: A Music Hero paints no header row

- **WHEN** the Hero shows a picked album or an artist page
- **THEN** its Workspace table paints no header row above the track rows

#### Scenario: A narrow Hero pane keeps the track titles

- **GIVEN** the Hero shows an album and the Hero pane is at its minimum width
- **WHEN** the tracklist paints
- **THEN** each track row shows its number and its title, and the columns that do not fit are absent

### Requirement: Sibling branch rows are told apart by a swatch

Each branch row SHALL show a Branch swatch. The swatch's colour SHALL follow the row's position among all the branch rows under the same parent, so two adjacent sibling rows never show one colour while no filter narrows the list. The colour SHALL NOT change when the list scrolls or when a filter narrows it. A Music album's swatch colour SHALL also name the album on the artist page. A branch row SHALL load no artwork. Collection, root, and leaf rows SHALL show no swatch.

#### Scenario: Adjacent albums show different swatches

- **GIVEN** an open artist shows four album rows
- **WHEN** the list paints
- **THEN** each album row shows a swatch, and no two adjacent album rows show the same swatch colour

#### Scenario: A scroll keeps the swatch colours

- **GIVEN** an open series shows twelve season rows and the list shows only some of them
- **WHEN** the user scrolls the list
- **THEN** each season row keeps the swatch colour it showed before the scroll

#### Scenario: A filter keeps the swatch colours

- **GIVEN** an open series shows four season rows
- **WHEN** the user types a filter that shows only the third season
- **THEN** the third season row keeps the swatch colour it showed before the filter

#### Scenario: A playlist tree shows no swatch

- **WHEN** the Playlists screen shows an open playlist
- **THEN** no row of the playlist's group shows a swatch

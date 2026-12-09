# Spec Delta

## MODIFIED Requirements

### Requirement: The first GUI slice presents the player panel of the design canvas

The GUI Client SHALL present one player panel whose content, arrangement, and states follow the design canvas. The TUI layout SHALL NOT be the reference. The window SHALL show the top bar as one global header across the full window width, above the Library panel and the Queue column, in every arrangement; the Settings screen SHALL show no global header. The panel SHALL show no header row above its artwork: the artwork SHALL be the panel's topmost content, directly under the global header. The footer line SHALL show the playback-target chooser and the collapse control at its left edge. The GUI Client SHALL paint no now-playing status word on any surface. No GUI surface SHALL show the prefix-armed state. No status line SHALL show toasts: they show as floating cards (`gui-toasts`). The footer line SHALL show the total time of the shown queue and, while rows are marked, the total time of the marked rows. A surface, or a Library destination, that the GUI Client does not yet present SHALL be absent, with no stub and no placeholder: the top bar carries only the destination tabs that the GUI Client presents, and the Search control only once Search is presented.

#### Scenario: The queue has slots

- **GIVEN** the Owner process holds a Bound queue with slots
- **WHEN** the GUI Client window is open
- **THEN** the expanded panel shows, from top to bottom, the artwork with its overlays, the title, the queue header, the queue rows, and a footer line
- **AND** the footer line's left shows the playback target with a chooser and the collapse control
- **AND** the artwork shows the active item, with the track chips at its top left, the season and episode badge at its top right, and the player controls at its bottom
- **AND** the player controls have two rows: the scrubber alone across the full width, and under it play/pause, previous, back 10 s, forward 30 s, and next at the left and the elapsed and remaining clocks at the right
- **AND** the queue lists the slots in canonical order, marks the start slot, and numbers every row with its 1-based position in the queue

#### Scenario: The Status bar projection holds a toast

- **WHEN** a toast is presented
- **THEN** the GUI Client shows it as a floating card, and the footer line does not show it

#### Scenario: The prefix is armed while a toast shows

- **GIVEN** a toast shows
- **WHEN** the user arms prefix mode
- **THEN** the toast card stays, and the footer line does not show the armed state

#### Scenario: The prefix is armed

- **WHEN** the user arms prefix mode
- **THEN** no surface shows the armed state, and the next chord resolves in the prefix namespace

#### Scenario: The queue is empty

- **GIVEN** the Owner process holds an empty queue
- **WHEN** the GUI Client window is open
- **THEN** the panel shows an empty-queue state in the type, colour, and spacing of the canvas

#### Scenario: A surface is not yet ported

- **WHEN** the user presses a key bound to a surface that the GUI Client does not present
- **THEN** no surface opens and no placeholder appears

#### Scenario: A destination is not yet presented

- **GIVEN** the GUI Client presents only the Music destination
- **WHEN** the top bar paints
- **THEN** it shows no tab for another destination, and a digit key for one opens nothing

#### Scenario: The artwork has a still slot

- **WHEN** the expanded panel paints the artwork of the active item
- **THEN** a loaded image fills the panel's width and takes its height from the artwork's aspect, as the TUI's visual slot paints at full column width
- **AND** no placeholder image and no source caption paint
- **AND** the season and episode badge sits at the top right of the artwork

#### Scenario: The footer paints the queue's source text

- **WHEN** the expanded panel paints the footer line
- **THEN** the left line shows the playback-target chooser and the collapse control, then the queue's existing source text — the playlist text the frame carries — without a leading icon, the right line shows the shown queue's total time, and the line uses the canvas footer's type and border
- **AND** the footer shows no Player-owner label and no liveness dot
- **AND** the autosave and dirty states still paint in the footer line when they are active and the Library panel does not show

#### Scenario: The footer's target chooser opens above the band

- **WHEN** the user presses the playback-target control in the footer line
- **THEN** the chooser's popover opens above the footer band, anchored to the pressed control, and lists the live choice list with the attached output marked
- **AND** Esc and a press outside the popover close it

#### Scenario: No now-playing status word paints

- **WHEN** the window paints at any playback state
- **THEN** no surface paints a now-playing status word

#### Scenario: The footer totals the marked rows

- **GIVEN** three rows of the shown queue are marked
- **WHEN** the footer line paints
- **THEN** it shows the total time of the three marked rows beside the total time of the queue

#### Scenario: No row is marked

- **WHEN** no row of the shown queue is marked
- **THEN** the footer shows only the total time of the queue

#### Scenario: A runtime is unknown

- **GIVEN** the shown queue holds a slot whose runtime is unknown
- **WHEN** the footer line paints
- **THEN** the total shows the sum of the known runtimes and marks it as a lower bound

#### Scenario: The filter narrows the rows

- **GIVEN** the Queue filter narrows the shown queue
- **WHEN** the footer line paints
- **THEN** the total time still covers every slot of the shown queue

#### Scenario: The header spans both columns

- **GIVEN** the Library panel and the Queue column show, or the Queue column is collapsed to its rail
- **WHEN** the window paints
- **THEN** the top bar spans the full window width, and the Library column and the Queue column or its rail start below it

#### Scenario: The Settings screen shows

- **WHEN** the Settings screen shows
- **THEN** no global header paints

### Requirement: GUI keyboard interaction matches the TUI Client

For every action that the player panel and the Status bar present, each key chord SHALL have the same effect as in the TUI Client, and these surfaces SHALL use the same `[keys]` configuration and the same keyboard router. The key hints that the canvas shows for them are the default bindings. The canvas chords `z` (collapse), `q` (queue fold), and `c` (cycle subtitle) bind in a GUI-only key context; the TUI Client's default bindings SHALL NOT change. The Library panel's keys are GUI keys that the requirement "The Library keys act on the hovered row" defines; a key that the Library panel does not take SHALL reach the keyboard router.

#### Scenario: A configured binding is used in both Clients

- **GIVEN** the user rebinds a queue action in `[keys]`
- **WHEN** the user presses the new chord in the GUI Client
- **THEN** the GUI Client runs that queue action, as the TUI Client does

#### Scenario: Prefix mode

- **WHEN** the user arms prefix mode in the GUI Client
- **THEN** the next chord resolves in the prefix namespace, as in the TUI Client
- **AND** no GUI surface shows the armed state

### Requirement: A collection dropdown selects the collections

Podcasts, Feeds, and an Emby library in feed-group mode SHALL each show one collection dropdown in the list header while the destination's view is All. The dropdown SHALL offer All and one entry per collection: a Podcast show, a Feeds subscription, or an Emby folder. The list SHALL show the de-duplicated union of the checked collections, or every collection while All is selected. No other destination SHALL show a collection dropdown.

#### Scenario: Collections per destination

- **WHEN** a destination with collections paints its list
- **THEN** the dropdown offers All and the Podcast shows, the Feeds subscriptions, or the folders of an Emby library in feed-group mode

#### Scenario: A destination without collections

- **WHEN** Shows, Audiobooks, or a plain Emby library paints its list
- **THEN** no collection dropdown shows
- **AND** Shows and a plain Emby library paint their single-choice view dropdown, which is not a collection filter

#### Scenario: Music paints no view dropdown

- **WHEN** a Grouped Music destination paints its list
- **THEN** no collection dropdown and no view dropdown show in the header

#### Scenario: Two collections are checked

- **GIVEN** Tifo Football and Off Menu are checked in Feeds, and one entry is in both
- **WHEN** the list paints
- **THEN** the list shows the entries of Tifo Football and Off Menu sorted as one list, and that entry shows one time

#### Scenario: Space over the trigger plays or pauses

- **GIVEN** the dropdown is closed and the pointer rests on its trigger
- **WHEN** the user presses Space
- **THEN** playback plays or pauses and the selection does not change

### Requirement: The selection is All or checked collections

The selection SHALL be All or a non-empty set of checked collections, never both. A press on an unchecked collection SHALL check it and clear All. A press on a checked collection SHALL uncheck it; when no collection stays checked, the selection SHALL become All. A press on All SHALL uncheck every collection. A destination SHALL start on All when it holds no saved selection.

#### Scenario: The first collection is checked

- **GIVEN** All is selected
- **WHEN** the user presses Tifo Football
- **THEN** only Tifo Football is checked and All is not

#### Scenario: A second collection is checked

- **GIVEN** Tifo Football is checked
- **WHEN** the user presses Off Menu
- **THEN** Tifo Football and Off Menu are checked

#### Scenario: The last collection is unchecked

- **GIVEN** only Tifo Football is checked
- **WHEN** the user presses Tifo Football
- **THEN** All is selected and no collection is checked

#### Scenario: All is pressed

- **GIVEN** Tifo Football and Off Menu are checked
- **WHEN** the user presses All
- **THEN** All is selected and no collection is checked

#### Scenario: A failed collection is fetched again on a press

- **GIVEN** a Music collection whose albums failed to load
- **WHEN** the user opens its collection row
- **THEN** the collection's albums are requested again and its artist rows show once they load
- **AND** a repaint alone does not request them again

#### Scenario: A checked collection no longer exists

- **GIVEN** Tifo Football and Off Menu are checked, and Feeds no longer has Tifo Football
- **WHEN** the list paints
- **THEN** only Off Menu is checked
- **AND** when Feeds has none of the checked collections, All is selected

### Requirement: The collection selection persists per destination

Each destination SHALL keep its own selection while the GUI Client runs. Every collection dropdown selection SHALL persist across a restart through the same launch-location entry, keyed by collection target: Podcast shows, Feeds subscriptions, or Emby feed-group folders. The Music entry of that file SHALL hold the open Music collection (`gui-tree-navigation`). An entry written before targets existed SHALL load as Music. A destination with no saved selection SHALL start on All. The list's sort SHALL persist by the requirement "The list sort persists per destination", not through this entry.

#### Scenario: The user changes destination and returns

- **GIVEN** Tifo Football and Off Menu are checked in Feeds
- **WHEN** the user opens another destination and then Feeds again
- **THEN** Tifo Football and Off Menu are still checked

#### Scenario: The GUI starts again

- **GIVEN** the GUI Client quit with Tifo Football and Off Menu checked in Feeds
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens with Tifo Football and Off Menu checked

#### Scenario: A saved collection no longer exists

- **GIVEN** the GUI Client quit with only Tifo Football checked, and Feeds no longer has Tifo Football
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens on All

#### Scenario: Non-Music selections survive a restart

- **GIVEN** the GUI Client quit with a show checked in Podcasts, a subscription checked in Feeds, and a folder checked in an Emby feed-group library
- **WHEN** the GUI Client starts again
- **THEN** Podcasts, Feeds, and that Emby library open with those collections checked

#### Scenario: Saved ids restore to their own dropdown

- **GIVEN** a launch entry names the Feeds target with a saved subscription
- **WHEN** the GUI Client starts again
- **THEN** Feeds opens with that subscription checked and no other dropdown reads it

#### Scenario: An old launch entry loads as Music

- **GIVEN** the GUI Client quit with only Soul saved as a Music group before launch entries named a collection target
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Soul collection row shows open

#### Scenario: A destination with no saved selection starts on All

- **GIVEN** the GUI Client quit with no saved Podcasts or Feeds selection
- **WHEN** the GUI Client starts again
- **THEN** Podcasts and Feeds open on All

#### Scenario: The Shows view survives a restart

- **GIVEN** the GUI Client quit with Upcoming selected in a Shows destination
- **WHEN** the GUI Client starts again
- **THEN** that Shows destination opens with Upcoming selected

#### Scenario: An old launch file has no Shows view

- **GIVEN** the GUI Client quit before the launch file held a Shows view
- **WHEN** the GUI Client starts again
- **THEN** Shows opens on All

### Requirement: The GUI Client keeps its own launch location

At orderly exit the GUI Client SHALL save its launch location: the open collection of each Grouped Music destination, the album the Music Hero last showed in each, and the other per-destination selections it keeps. It SHALL save no Panel focus. At start it SHALL restore each destination's saved selection; a Music destination with no saved open collection SHALL open with every collection closed. Every start SHALL open on Home, whatever destination the GUI Client was on at exit; the saved destination SHALL change nothing, and a destination the user has not opened SHALL still hold its restored selection when the user opens it. A launch location saved before this change SHALL still load, and its saved Panel focus SHALL change nothing. The GUI Client SHALL NOT read or write the TUI launch state, and SHALL NOT save its launch location while the window is open.

#### Scenario: The GUI and the TUI exit in turn

- **GIVEN** the TUI exits on Shows, and the GUI Client later exits on Music
- **WHEN** the TUI and the GUI Client each start again
- **THEN** the TUI starts on Shows and the GUI Client starts on Home

#### Scenario: An older launch location loads

- **GIVEN** a launch location that an earlier GUI Client saved on Music with Queue focus
- **WHEN** the GUI Client starts
- **THEN** it opens on Home, Music still holds its saved open collection, and no panel shows as focused

#### Scenario: A saved selection waits behind Home

- **GIVEN** the GUI Client exited on Shows after the user opened a Music collection
- **WHEN** the GUI Client starts and the user opens Music
- **THEN** Home was the first page shown, and Music opens with that collection open

### Requirement: The Music list is the canvas tree

The Music list SHALL show the artists of each open collection as a tree of artist rows, album rows, and track rows, with a letter heading above the first artist of each letter, under that collection's row (`gui-tree-navigation`). A press on an artist row SHALL pick the artist and the Hero SHALL show its artist page, as the requirement "A picked Music artist shows an artist page" states. A press on an album row SHALL pick the album. Neither press SHALL open or close its row. A double-click on an artist or album row SHALL open or close it, as every GUI tree parent row does. A press on a track row SHALL pick its album. A double-click on a track row SHALL play that track as the Enter play does.

#### Scenario: A track is double-clicked

- **WHEN** the user double-clicks a track row of the list
- **THEN** the queue is replaced and the track plays
- **AND** with autoload on the queue holds that track's album in disc and track order starting at the track, and with autoload off the track alone

#### Scenario: An album is opened

- **WHEN** the user double-clicks an album row whose tracks are not loaded
- **THEN** the album opens, its tracks appear when they load, and the Hero shows the album

#### Scenario: An album is pressed

- **GIVEN** an album row is closed
- **WHEN** the user presses the album row once
- **THEN** the Hero shows the album
- **AND** the album row stays closed

#### Scenario: A track row is pressed

- **WHEN** the user presses a track row
- **THEN** the Hero shows the track's album
- **AND** no row becomes selected

#### Scenario: An artist row is pressed

- **GIVEN** an artist row is closed
- **WHEN** the user presses the artist row once
- **THEN** the Hero shows the artist page
- **AND** the artist row stays closed

#### Scenario: The rows show their facts

- **WHEN** the list paints an album row and a track row
- **THEN** the album row shows the album's year and the track row shows the track number

#### Scenario: The list is loading or empty

- **WHEN** the destination's collections are loading or hold no artists
- **THEN** the list paints a loading state or an empty text

### Requirement: A picked Music artist shows an artist page

A press on a Music artist row SHALL pick the artist, and the Hero SHALL show the artist page for it. The press SHALL NOT open or close the row. The artist page SHALL paint in the Hero's stacked column: the artist's artwork, the artist name as its title, and a meta line with the artist's album count, the span of the artist's release years, and the artist's track count and total time once every album of the artist has loaded its tracks. Its actions SHALL be Play, Shuffle, and Enqueue. Its list band SHALL show the artist's tracks grouped by album, in the order of the albums in the list and then in disc and track order, with one label for each album that shows the album's name and release year. The artist page SHALL offer no More actions control.

Play, Shuffle, and Enqueue SHALL act on the whole artist: every album of the artist that the list holds under the artist row's collection, in the list's album order. The artist page's Shuffle SHALL therefore play the whole artist, unlike the album Hero's Shuffle, which plays its one album. A double-click on a track row of the page, its hover Play control, or Enter while the pointer rests on it SHALL replace the queue and start playback from that track through the rest of the tracks that the page shows, in the page's order, and it SHALL NOT stop at the end of the track's album. A track row's hover Enqueue control SHALL append only that track. A press on a track row, and a press on an album label, SHALL change nothing.

The artist page SHALL load the tracks of every album of the artist when the artist is picked, and SHALL show each album's group as its tracks arrive. An album whose tracks have not loaded SHALL show its label and no rows, and SHALL NOT be part of a played sequence. The artist's row SHALL stay marked in the list while the Hero shows its page. A press on an album row or a track row of the list SHALL end the artist page and show that album. The artist page SHALL NOT be saved in the launch location.

#### Scenario: An artist row is pressed

- **GIVEN** the Hero shows an album
- **WHEN** the user presses a Music artist row
- **THEN** the Hero shows the artist page for that artist, and the artist row is marked
- **AND** the artist row does not open or close

#### Scenario: The page fills in as the tracks load

- **GIVEN** the user presses an artist whose albums have not loaded their tracks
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

### Requirement: The letter rail jumps a name-sorted list

A Library list sorted by name SHALL show letter headings and a letter rail from A to Z. A flat list SHALL count as sorted by name exactly while its active sort is Title or Author. In a Music tree with collection rows, the rail SHALL show and jump only inside the open collection (`gui-tree-navigation`). A letter with no rows SHALL be disabled. A press on a letter SHALL scroll the list to the first row whose sort key starts with that letter; it SHALL pick and select nothing. The rail's keyboard path SHALL be the list's `/` filter. A list sorted by date SHALL show no letter headings and no rail. A Favourites view SHALL show no letter headings and no rail. An Emby library that is not a feed-group library SHALL show no collection dropdown: the rail replaces the TUI's letter-range pill row, as it does for Shows.

#### Scenario: A plain Emby library paints the rail and no collection dropdown

- **WHEN** a Movies library paints its list sorted by Title
- **THEN** the list is flat and sorted by name, it shows the letter rail, no collection dropdown shows, and the view dropdown marks All

#### Scenario: A date sort hides the rail

- **WHEN** the user sorts a Movies library by Newest
- **THEN** the list shows no letter headings and no rail

#### Scenario: A title sort shows the rail on a feed list

- **WHEN** the user sorts Feeds by Title
- **THEN** the list shows letter headings and the rail over the entry titles

#### Scenario: A letter is pressed

- **WHEN** the user presses the letter B on the rail of a Music artist list with no collection rows
- **THEN** the list scrolls so that the first artist whose sort name starts with B is fully visible
- **AND** the Hero does not change

#### Scenario: A letter without rows is pressed

- **WHEN** the user presses a disabled letter
- **THEN** the list does not change

#### Scenario: A Favourites view shows no rail

- **WHEN** a Movies library paints its Favourites view
- **THEN** the list shows no letter headings and no rail

### Requirement: The top bar shows the destination tabs and Search

The window SHALL show a top bar with a Home icon and the destination tabs as its global header. Once Search is presented, the top bar SHALL show the Search control at its right end, and a press on the control SHALL open the Search field there. A press on a tab SHALL make its destination active. In Mini the destination tabs SHALL show as one dropdown in the tab strip's place: its trigger SHALL name the current tab (or `Libraries` while no tab is current), its rows SHALL be the tabs in their order, and a row press SHALL act as a press on that tab and close the dropdown. The Home and Playlists icons SHALL stay beside it. Esc and a press outside SHALL close the dropdown. The Search field SHALL search all libraries, show the results above the field, and activate a result by Enter or a press. In a pinned window, a destination press SHALL move between the Queue view and the Full view by `gui-pin-window` "The header moves between the views", and SHALL NOT show the Library in place of the Queue.

#### Scenario: A tab is pressed

- **WHEN** the user presses the Music tab
- **THEN** Music becomes the active destination and its tab is marked current

#### Scenario: The tabs are a dropdown in Mini

- **GIVEN** the arrangement is Mini and Shows is the active destination
- **WHEN** the window paints the top bar
- **THEN** the Home and Playlists icons show, then one dropdown named Shows, and no tab strip
- **AND** opening the dropdown lists the destination tabs in order with Shows marked

#### Scenario: A tab is pressed in Mini while the Queue shows

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Queue shows
- **WHEN** the user presses a destination tab
- **THEN** that destination becomes active and the Library shows in place of the Queue

#### Scenario: The active destination's tab is pressed again in Mini while the Library shows

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Library shows for an active destination
- **WHEN** the user presses that destination's tab again, or the Home icon while the Home content is present
- **THEN** the Library's press flips the view back to the Queue

#### Scenario: A different destination's tab is pressed in Mini while the Library shows

- **GIVEN** the window is not pinned, the arrangement is Mini, and the Library shows
- **WHEN** the user presses a destination tab whose destination is not active
- **THEN** that destination becomes active and the Library stays showing

#### Scenario: A tab is pressed in a pinned Queue view

- **GIVEN** the window is pinned and shows the Queue view
- **WHEN** the user presses a destination tab
- **THEN** that destination becomes active and the window opens the Full view
- **AND** the Library does not show in the Queue column's place

#### Scenario: Search opens from the keyboard

- **GIVEN** the Library panel shows
- **WHEN** the user presses `Ctrl+K`
- **THEN** the Search field in the top bar has focus

#### Scenario: A Search result is activated

- **WHEN** the user activates a Search result
- **THEN** the GUI Client opens the result's destination on that item

### Requirement: GUI tree parent rows open and close on double-click

A GUI tree parent row is a row that opens to child rows in the same list: a Music collection, artist, or album, a Shows series or season in the All view, and a Playlists screen playlist. On every screen, a press on a parent row SHALL pick it, a Music collection row excepted, and SHALL NOT open or close it. An opening parent row SHALL close its open siblings. A double-click on a parent row SHALL open it when closed and close it when open, and SHALL NOT play it.

#### Scenario: A series is double-clicked

- **GIVEN** the Shows list shows the All view with a closed series row
- **WHEN** the user double-clicks the series row
- **THEN** the series opens and its season rows show under it
- **AND** the Hero shows the series

#### Scenario: A series is pressed

- **GIVEN** a series row is open
- **WHEN** the user presses the series row once
- **THEN** the series stays open and the Hero shows the series

#### Scenario: An open artist is double-clicked

- **GIVEN** an artist row is open
- **WHEN** the user double-clicks the artist row
- **THEN** the artist closes and its album rows no longer show

#### Scenario: A playlist is double-clicked

- **GIVEN** the Playlists screen shows a closed playlist row and the queue holds other items
- **WHEN** the user double-clicks the playlist row
- **THEN** the playlist opens and its item rows show under it
- **AND** the queue does not change and nothing starts to play

#### Scenario: A playlist plays from its Play control

- **GIVEN** the Playlists screen has a playlist row picked
- **WHEN** the user presses the playlist's Play control or the Play entry of its right-click menu
- **THEN** the playlist plays

#### Scenario: A node the filter opened is double-clicked

- **GIVEN** the Library filter shows an artist row open because one of its albums matches
- **WHEN** the user double-clicks the artist row
- **THEN** the artist closes while the filter text stays

### Requirement: An open GUI tree parent joins its child rows as one group

A GUI tree root row (a Music artist, a Shows series in the All view, a Playlists playlist) that is open SHALL show that it is open. When it shows at least one child row, those rows SHALL show as one group joined to the root, from its first child row to the last row of its subtree. A closed root, and the rows after a group, SHALL show as ordinary top-level rows. The artist rows of an open Music collection SHALL be the roots here.

#### Scenario: An open artist shows its group

- **GIVEN** the Music list shows an open artist with three album rows, one of them open with its track rows
- **WHEN** the list paints
- **THEN** the artist row shows that it is open
- **AND** the album rows and the track rows show as one group joined to the artist row, which ends at the last track or album row of the artist
- **AND** the next artist row shows as an ordinary top-level row

#### Scenario: A scrolled list keeps the group whole

- **GIVEN** an open series whose group is taller than the list
- **WHEN** the user scrolls so that only rows inside the group are in view
- **THEN** every row in view still shows as part of the group, with no break between rows

#### Scenario: An open parent with no child rows shows no group

- **GIVEN** an open album whose tracklist has not loaded, or an open playlist with no items
- **WHEN** the list paints
- **THEN** the parent row shows that it is open and no group shows under it

#### Scenario: A flat list shows no group

- **WHEN** a Home, Emby, Audiobooks, Podcasts, Feeds, or Shows New or Upcoming list paints
- **THEN** no row shows as open and no group shows

### Requirement: Sibling branch rows are told apart by a swatch

Each branch row SHALL show a Branch swatch. The swatch's colour SHALL follow the row's position among the branch rows that the list shows under the same parent, so two adjacent sibling rows never show one colour. The colour SHALL NOT change when the list scrolls. A change of sort or filter MAY change it. The swatch SHALL carry no meaning of its own, and a branch row SHALL load no artwork. Collection, root, and leaf rows SHALL show no swatch.

#### Scenario: Adjacent albums show different swatches

- **GIVEN** an open artist shows four album rows
- **WHEN** the list paints
- **THEN** each album row shows a swatch, and no two adjacent album rows show the same swatch colour

#### Scenario: A scroll keeps the swatch colours

- **GIVEN** an open series shows twelve season rows and the list shows only some of them
- **WHEN** the user scrolls the list
- **THEN** each season row keeps the swatch colour it showed before the scroll

#### Scenario: A playlist tree shows no swatch

- **WHEN** the Playlists screen shows an open playlist
- **THEN** no row of the playlist's group shows a swatch

### Requirement: Every GUI Library list header shows a refresh button

The list header of every GUI Library destination SHALL show a refresh button on its title line: Home, Music, Shows in all three views, each plain Emby library, an Emby library in feed-group mode, Audiobooks, Podcasts, and Feeds. It SHALL sit directly to the left of the dropdown trigger, or of the sort control where there is no trigger, or at the right end of the title line where there is neither, as in Music. Where the title line also carries a List layout switch, the switch SHALL sit directly to the right of the refresh button and every dropdown trigger and the sort control SHALL follow it.

#### Scenario: Home title line

- **WHEN** Home paints
- **THEN** the refresh button sits directly to the left of the List layout switch

#### Scenario: Shows Upcoming title line

- **WHEN** the Shows destination paints its Upcoming view
- **THEN** the refresh button sits directly to the left of the view dropdown trigger


## ADDED Requirements

### Requirement: Music keeps its last picked album

Each Music destination SHALL keep the album its Hero last showed, across a restart too. An artist page SHALL NOT replace the kept album. Opening or closing a collection SHALL NOT change the Hero. When the Hero's album is no longer in the destination, the Hero SHALL show the first album of the first collection. The Hero SHALL never be blank while the albums are loaded.

#### Scenario: Another collection opens

- **GIVEN** the Hero shows Paul's Boutique from Hip-Hop
- **WHEN** the user opens Soul and Hip-Hop closes
- **THEN** the Hero still shows Paul's Boutique

#### Scenario: The kept album survives a restart

- **GIVEN** the GUI Client quit while the Music Hero showed Paul's Boutique
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Hero shows Paul's Boutique

#### Scenario: The kept album is gone

- **GIVEN** the Hero kept an album that the library no longer holds
- **WHEN** the user opens Music
- **THEN** the Hero shows the first album of the first collection

### Requirement: The Library column shows no bottom bar

The Library column SHALL show no bar under its list in any destination: no location, no key hints, and no prefix state.

#### Scenario: Music shows no bottom bar

- **GIVEN** Music is active with an album picked
- **WHEN** the Library column paints
- **THEN** the list reaches the bottom of the column, and no bar shows under it

### Requirement: Open Shows rows in view load their children

In the Shows All view, an open series row in view whose seasons are not loaded SHALL load them, and an open season row in view whose episodes are not loaded SHALL load them. The loads SHALL start without a pick and SHALL NOT change the Hero. Only a few such loads SHALL run at one time; the rest SHALL wait, and a row that leaves the view before its load starts SHALL NOT load.

#### Scenario: Scrolling after a filter opened many series

- **GIVEN** the Library filter opened many series rows in a Shows library
- **WHEN** the user scrolls the list
- **THEN** the open series rows that come into view show their seasons when the seasons load
- **AND** no load starts for a series that never came into view

#### Scenario: A row scrolled past

- **GIVEN** an open series row is waiting for its seasons to load
- **WHEN** the user scrolls the row out of view before its load starts
- **THEN** no load starts for that series

## REMOVED Requirements

### Requirement: An open Shows row in view loads its children

**Reason**: Its scenario used Expand all, which this change removes. The requirement "Open Shows rows in view load their children" holds the same rule.
**Migration**: None; the behaviour does not change.

### Requirement: Each Music group keeps its last picked album

**Reason**: Music has no checked-group selection any more; collections are tree rows that open and close.
**Migration**: The requirement "Music keeps its last picked album" keeps one album per Music destination. A saved per-group pick loads as the destination's kept album.

### Requirement: The Library Status bar shows hints and the location

**Reason**: The user removed the bar at the bottom of the Library column. Its location breadcrumb was not needed, and the GUI shows no keyboard hints or prefix state.
**Migration**: None. The Search control is in the top bar. The Hero names the picked item.

### Requirement: A GUI tree list header shows Expand all and Collapse all

**Reason**: Accordion keeps one open node among siblings, so Expand all cannot hold, and the user removed both buttons.
**Migration**: Open and close nodes one at a time; a press on a pinned row closes its node (`gui-tree-navigation`).

### Requirement: Expand all opens every top-level parent row the list shows

**Reason**: Expand all is removed with accordion.
**Migration**: None.

### Requirement: Collapse all closes every open parent row

**Reason**: Collapse all is removed from the tree list header.
**Migration**: A press on a pinned row or a double-click on an open row closes its node.

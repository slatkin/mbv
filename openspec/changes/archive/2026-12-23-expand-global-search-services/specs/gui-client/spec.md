# Spec Delta

## MODIFIED Requirements

### Requirement: The top bar shows the sections and Search

The window SHALL show a top bar with a Home icon and the destination tabs as its global header. Once Search is presented, the top bar SHALL show the Search control at its right end, and a press on the control SHALL open the Search field there. A press on a tab SHALL make its destination active. In Mini the top bar SHALL show no tab strip, no dropdown, and no Playlists icon: the tab strip's place SHALL show a title that names Queue while the Queue shows, otherwise the current tab or Playlists (or `Libraries` while none of them is current), and the navigation rail (`gui-navigation-rail`) SHALL list the sections. A press on the rail's Queue section SHALL show the Queue, and a press on any other section SHALL act as a press on that tab or on the Playlists icon. The Home icon SHALL stay beside the title. The Search field SHALL search all enabled Services (or the single Service selected in its attached Service scope dropdown), show results grouped under Service Group headings below the field, and activate a result by Enter or a press. In a pinned window, a destination press SHALL follow `gui-pin-window` "A section press browses in place in the Queue view".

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

## ADDED Requirements

### Requirement: Global Search queries all enabled Services asynchronously

Global Search SHALL query every enabled, available searchable Service (Emby, Audiobookshelf, Subsonic, Feeds), even when Emby is disabled or not configured, and SHALL exclude Management Services. Remote Services SHALL run asynchronously and independently; Feeds SHALL match synchronously. Superseded query responses SHALL be discarded. A failure state SHALL appear only when every queried Service fails; partial failures SHALL keep hits from succeeding Services. When no searchable Service is available, Search SHALL show its empty state without error.

#### Scenario: Multiple Services return matches asynchronously

- **GIVEN** Emby, Subsonic, Audiobookshelf, and Feeds are enabled and available
- **WHEN** the user enters a search query with scope set to All
- **THEN** each Service searches independently without blocking the others
- **AND** matching results appear progressively as each Service completes

#### Scenario: Global Search works without Emby

- **GIVEN** Emby is disabled or not configured, and Subsonic and Feeds are enabled and available
- **WHEN** the user enters a search query
- **THEN** Subsonic and Feeds are queried and their matching results are shown

#### Scenario: Superseded query response is discarded

- **GIVEN** the user typed an earlier query and then changed it to a newer query before the earlier query finished
- **WHEN** a Service response for the earlier query arrives
- **THEN** the earlier response is discarded and the displayed results continue to reflect the newer query

#### Scenario: One Service fails while others succeed

- **GIVEN** Emby and Subsonic are queried for the same search term
- **WHEN** Subsonic fails and Emby returns matching results
- **THEN** Emby's results remain displayed under its heading and no full-list failure notice replaces them

#### Scenario: Every queried Service fails

- **GIVEN** every queried Service returns an error for the active query
- **WHEN** all in-flight queries finish
- **THEN** the Search results list shows its failure state

#### Scenario: No searchable Services are enabled

- **GIVEN** no searchable Service is enabled and available
- **WHEN** the user enters a search query
- **THEN** no remote search request is sent and the Search results list shows its empty state

### Requirement: Global Search groups results under Service headings

Global Search results SHALL be grouped under Service Group headings (Structural rows) in canonical Service order, omitting any Service with no hits. Each result row SHALL carry media-kind and context metadata distinguishing its item kind. Keyboard highlight navigation over Search results SHALL step over Structural rows and rest only on selectable result rows.

#### Scenario: Services with no matches omit their heading

- **GIVEN** Emby and Feeds return matches and Subsonic returns none
- **WHEN** the Search results list paints
- **THEN** Group headings appear for Emby and Feeds only, with their matching rows beneath each heading

#### Scenario: Highlight navigation skips Service headings

- **GIVEN** Search results are displayed under one or more Service Group headings
- **WHEN** the user moves the highlight up or down with the keyboard
- **THEN** the highlight moves only between selectable result rows and never lands on a Group heading

### Requirement: Global Search attaches an icon-only Service scope dropdown to the search input

When two or more searchable Services are available, the expanded Search control SHALL attach a pointer-only, icon-only dropdown button to the search textbox showing only the active Service mark (or an all-Services icon by default) with no text label, plus an accessible name and tooltip. This dropdown is pointer-only and carries no keyboard chord. When fewer than two searchable Services are available, the button SHALL be omitted. Its menu SHALL list All and each enabled searchable Service with its Service mark and name. Interacting with the dropdown SHALL NOT collapse Search, clicking outside SHALL close the menu, and pressing Escape while the menu is open SHALL close only the menu first. Selecting a Service SHALL restrict queries and results to it, reusing already-landed results without re-querying, and widening back to All SHALL query only unqueried Services. If the selected Service becomes unavailable while Search is open, scope SHALL reset to All.

#### Scenario: Icon-only scope button appears with multiple Services

- **GIVEN** Emby and Audiobookshelf are enabled and available
- **WHEN** the user expands the Search control
- **THEN** an icon-only dropdown button is attached to the search input showing the all-Services icon with no text label

#### Scenario: Scope button is omitted with one Service

- **GIVEN** only one searchable Service is enabled and available
- **WHEN** the user expands the Search control
- **THEN** no Service scope dropdown button is shown

#### Scenario: Restricting search to a single Service before typing

- **GIVEN** Emby and Subsonic are enabled and available
- **WHEN** the user opens the scope dropdown, selects Subsonic, and types a query
- **THEN** the attached dropdown button shows the Subsonic Service mark with no text
- **AND** only Subsonic is queried and only Subsonic results are displayed

#### Scenario: Narrowing an already-loaded All search to one Service

- **GIVEN** a search under All has returned results from Emby and Feeds
- **WHEN** the user selects Feeds from the scope dropdown without changing the query
- **THEN** only Feeds results remain displayed and no new remote search request is sent

#### Scenario: Widening from one Service back to All queries only missing Services

- **GIVEN** the user searched under Subsonic only and Subsonic results have landed while Emby is also available
- **WHEN** the user switches the scope dropdown to All without changing the query
- **THEN** Emby is queried for the active query while Subsonic's landed results are kept without re-querying Subsonic

#### Scenario: Selected Service becomes unavailable while Search is open

- **GIVEN** Search is open and restricted to Subsonic
- **WHEN** Subsonic becomes disabled or unavailable
- **THEN** the Service scope resets to All

#### Scenario: Escape closes the open scope menu before dismissing Search

- **GIVEN** the Search control is expanded and the Service scope menu is open
- **WHEN** the user presses Escape once
- **THEN** the scope menu closes and the Search input remains expanded with focus
- **WHEN** the user presses Escape a second time
- **THEN** the Search control dismisses

### Requirement: Global Search state is non-persistent

Global Search SHALL NOT persist queries, results, or Service scope across sessions or dismissals. Dismissing Search or activating a result by pointer press or keyboard SHALL clear the query and results, collapse the Search control, and reset the Service scope to all Services.

#### Scenario: Dismissing or activating by pointer or keyboard resets scope to All

- **GIVEN** the user restricted Global Search to Audiobookshelf and results are shown
- **WHEN** the user dismisses Search or clicks or activates a result, and later expands Search again
- **THEN** the Search control collapses after activation, the query is empty on reopen, and the Service scope is reset to all Services

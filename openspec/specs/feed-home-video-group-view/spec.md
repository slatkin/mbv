# feed-home-video-group-view Specification

## Purpose
Defines what the Emby homevideos feed view's folder groups contain, how folder group membership is decided, and when group contents load, so the view lists a library's video history as a tree of folder bands instead of filtering around watched state. Its newest videos and its favourites paint in the Recent and Favourites tabs of the Library summary panel above the tree.

## Related

- [Emby homevideos feed view](../../../CONTEXT.md#emby-homevideos-feed-view)
- [Collection row](../../../CONTEXT.md#collection-row)
- [Tree list](../../../CONTEXT.md#tree-list)
- [Group heading](../../../CONTEXT.md#group-heading)
- [Mark](../../../CONTEXT.md#mark)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Destination Latest mode](../../../CONTEXT.md#destination-latest-mode)
- [Library summary panel](../../../CONTEXT.md#library-summary-panel)
- [destination-latest-modes](../destination-latest-modes/spec.md)
- [feed-subscriptions](../feed-subscriptions/spec.md)
- [gui-library-summary-panel](../gui-library-summary-panel/spec.md)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)

## Requirements

### Requirement: The Recent tab lists videos within the active window regardless of watched state

An Emby homevideos feed view's Recent tab SHALL list every video under the library root, watched or unwatched, whose date added falls within the active rolling window (7, 14, or 30 days, defaulting to 7), without filtering on played state. Recent SHALL order rows newest-first by date added with no age-group or letter headings, and videos without a parseable date added SHALL be excluded from Recent.

#### Scenario: Watched video appears in Recent

- **WHEN** a video added within the active window under the library root has been marked played
- **THEN** it appears in the Recent tab

#### Scenario: Ordering ignores played state

- **WHEN** the Recent tab loads from a library with both watched and unwatched videos within the active window
- **THEN** rows order newest-first by date added, and played state does not reorder or drop any row

#### Scenario: Age groups match Feeds criteria

- **WHEN** Recent rows paint for videos across multiple days within the active window
- **THEN** rows stay flat in newest-first date-added order in the Recent tab with no age-group headings, and videos without a parseable date added are excluded

#### Scenario: The Recent tab never letter-groups

- **WHEN** Recent holds enough videos for a large library's letter grouping
- **THEN** its rows stay in newest-first date-added order in the Recent tab, and no letter heading or alphabetical reordering appears

#### Scenario: Loose root videos appear in Recent

- **WHEN** a video added within the active window sits directly under the library root rather than inside any folder
- **THEN** it appears in the Recent tab

### Requirement: Every folder holding videos gets a group band

The group view SHALL include one top-level group band for every folder directly under the library root that contains at least one video, regardless of watched state, and no band for any other row. A folder group's list SHALL stay flat in newest-first date-added order, with no age-group headings.

#### Scenario: Folder band lists keep their order

- **WHEN** a folder group's list loads
- **THEN** its rows stay flat in newest-first date-added order with no age-group headings

#### Scenario: Watched-only folder keeps its band

- **WHEN** every video inside a folder is marked played
- **THEN** the folder keeps its group band and its list shows those played videos

#### Scenario: Empty folder gets no band

- **WHEN** a folder directly under the library root contains no videos
- **THEN** no group band appears for that folder

### Requirement: Group membership is decided without fetching the library's videos

The view SHALL decide folder group membership and closed folder counts from folder-level video counts carried by, or derived alongside, the library's folder listing. The view SHALL NOT fetch the library's videos merely to classify folders into group bands.

#### Scenario: Folder bands appear without a full-library video fetch

- **WHEN** the folder listing and folder counts complete
- **THEN** the folder group bands appear without the view having fetched all videos under the root

### Requirement: Group contents load lazily on open

The view SHALL fetch a folder group's videos when that group band is opened, not before. Opening the library SHALL load the library-wide videos the Recent tab holds and the library's favourites, so both tabs paint while every folder group stays closed. Opening a group whose previous fetch failed SHALL clear its failure mark and retry the fetch.

#### Scenario: Folder band loads on open

- **WHEN** the user opens a folder group band for the first time
- **THEN** the view fetches that folder's videos and lists them, and no fetch for that folder happened before the open

#### Scenario: Recent and Favourites load when the library opens

- **WHEN** the user opens a library whose videos and favourites are not cached
- **THEN** the view fetches the library's videos for the Recent tab and the library's favourites at that point

#### Scenario: Refresh keeps the lazy shape

- **WHEN** the user refreshes the view after group contents have loaded
- **THEN** the Recent tab's videos, the favourites, and only the currently open group refetch in place, and closed groups remain unloaded

### Requirement: Marking played keeps the row
Marking a video played SHALL NOT remove it from the group view's lists, whether marked from the video's context menu, from a multi-selection, or by the video's playback completing. A later refresh SHALL update the video's played state in place.

#### Scenario: Context-menu mark played keeps the row
- **WHEN** the user marks the selected video played from its context menu
- **THEN** the video stays in the list and shows its played state after refresh

#### Scenario: Playback completion keeps the row
- **WHEN** a video's playback completes and its played state is recorded
- **THEN** the video stays in the group view's lists

### Requirement: The New pill stays independent of the group lists
The group view SHALL keep the destination Latest behavior defined in `destination-latest-modes` for its New pill. The group view's lists SHALL NOT change what the New pill shows, and the New pill SHALL NOT depend on any group list being loaded.

#### Scenario: New pill works before any group load
- **WHEN** the view opens on the New pill and no group list has loaded yet
- **THEN** the New pill still shows its Latest content

# Spec Delta

## MODIFIED Requirements

### Requirement: Left-panel destinations dispatch exhaustively by browse target

Every selected left-panel destination SHALL resolve to exactly one of Home, an Emby library, an Audiobookshelf library, a Subsonic library, a Filesystem library, OPDS Books, or Feeds before destination-specific behavior executes. A destination-specific action SHALL NOT be selected by excluding the other destination kinds.

#### Scenario: Keyboard input reaches its selected destination

- **WHEN** the library panel has focus and the user invokes a destination-specific keyboard action
- **THEN** mbv SHALL dispatch the action only to the selected Home, Emby, Audiobookshelf, Subsonic, Filesystem, OPDS Books, or Feeds handler
- **THEN** no other destination's cursor, selection, or browse state SHALL change

#### Scenario: Mouse input reaches its selected destination

- **WHEN** the user scrolls, clicks, double-clicks, or right-clicks a destination-specific left-panel surface
- **THEN** mbv SHALL interpret the gesture using only that destination's hit targets and actions
- **THEN** no numeric row or library index SHALL be interpreted as belonging to a different destination kind

#### Scenario: Destination has no applicable action

- **WHEN** the user invokes an action that the selected destination does not support
- **THEN** mbv SHALL leave destination, queue, playback, and Service state unchanged
- **THEN** the action SHALL NOT fall through to an Emby operation

### Requirement: Mixed tab positions preserve destination identity

Tab navigation SHALL map each visible Home, Emby library, Audiobookshelf library, Subsonic library, Filesystem library, OPDS Books, and Feeds destination to a unique position in the displayed order.

#### Scenario: User navigates a mixed tab strip

- **WHEN** Home, one or more Emby libraries, one or more Audiobookshelf libraries, Subsonic libraries, Filesystem libraries, OPDS Books, and Feeds are visible
- **THEN** keyboard and mouse navigation SHALL select the same destination at each displayed position
- **THEN** no two destinations SHALL share a position

### Requirement: Browse models remain Service-specific until explicit playback submission

Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, and Feed catalog identities and browse state SHALL remain concrete and separate. Shared playback state SHALL be entered only by an explicit supported play or enqueue action that constructs the corresponding Service-native queue item. The Music rows that the shared Music flow reads are projections that name their Service, and are not a shared catalog.

#### Scenario: User navigates Service-specific content

- **WHEN** the user navigates, filters, refreshes, or selects in an Emby, Audiobookshelf, Subsonic, Filesystem, OPDS Books, or Feeds destination
- **THEN** mbv SHALL retain that Service's native browse identity and state
- **THEN** it SHALL NOT convert the selection into another Service's browse model or a queue item

#### Scenario: Audiobookshelf episode activation precedes playback support

- **WHEN** the user activates or requests enqueue for an Audiobookshelf episode before its playback capability is applied
- **THEN** mbv SHALL consume the request while retaining the selected episode and leaving destination, queue, playback, and Service state unchanged
- **THEN** mbv SHALL NOT quit or enter Emby or Feed handling

## ADDED Requirements

### Requirement: A Filesystem library is a browse destination
A Filesystem folder SHALL be a left-panel destination of its own kind, resolved with the explicit Service and folder path before any destination-specific behavior runs. Its tab position SHALL follow every Subsonic library and precede OPDS Books and Feeds, and SHALL be unique. Refresh on it SHALL reread its shown groups, albums, and tracks. A folder that is no longer added or can no longer be read SHALL normalize to Home.

#### Scenario: Input reaches a Filesystem destination
- **WHEN** a Filesystem Music destination is selected and the user invokes a destination-specific action
- **THEN** mbv dispatches the action only to that Filesystem destination's handler and no Emby, Audiobookshelf, Subsonic, OPDS, or Feeds state changes

#### Scenario: A mixed tab strip includes Filesystem
- **WHEN** Home, Emby libraries, Audiobookshelf libraries, Subsonic folders, Filesystem folders, OPDS Books, and Feeds are visible
- **THEN** each destination has one unique position and the same destination is selected at that position by keyboard and by mouse

#### Scenario: The selected folder is removed
- **WHEN** the user removes the selected Filesystem folder on the Filesystem page
- **THEN** mbv selects Home and performs no destination-specific part of the triggering operation

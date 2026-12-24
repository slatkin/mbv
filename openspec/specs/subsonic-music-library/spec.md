# subsonic-music-library Specification

## Purpose

Defines how a Subsonic music folder appears and behaves as a Music library destination: its shape from folder levels, its groups, albums, and tracks, its artist grouping, artwork, playback actions, refresh, aggregation, and identity.

## Related

- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [Library layout](../../../CONTEXT.md#library-layout)
- [Music row](../../../CONTEXT.md#music-row)
- [Artist root](../../../CONTEXT.md#artist-root)
- [Aggregate destination](../../../CONTEXT.md#aggregate-destination)
- [Member library](../../../CONTEXT.md#member-library)
- [Collection row](../../../CONTEXT.md#collection-row)
- [Library route](../../../CONTEXT.md#library-route)
- [Tab selection](../../../CONTEXT.md#tab-selection)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Audiobookshelf library](../../../CONTEXT.md#audiobookshelf-library)
- [subsonic-service](../subsonic-service/spec.md)
- [music-library-model](../music-library-model/spec.md)
- [stable-music-library-grouping](../stable-music-library-grouping/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [music-library-hero](../music-library-hero/spec.md)
- [service-library-config](../service-library-config/spec.md)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [emby-library-aggregation](../emby-library-aggregation/spec.md)
- [40 Every art surface names each Service's own cover source](../../../docs/invariants/40-every-art-surface-names-each-services-cover-source.md)

## Requirements

### Requirement: Each Subsonic music folder is a Music destination
While Subsonic is Ready, each music folder that the server lists SHALL be one Music library destination. Its tab SHALL sit after every Audiobookshelf library and before Feeds, in the server's folder order, and SHALL be labelled with the folder name. Its identity SHALL be the Service, the server's folder id, and the Music kind. A stored position for a folder id that the server no longer lists SHALL restore Home.

#### Scenario: Two folders are listed
- **WHEN** the server lists two music folders and Subsonic is Ready
- **THEN** two Music destinations appear after the Audiobookshelf libraries and before Feeds

#### Scenario: A stored folder is gone
- **WHEN** the launch state names a Subsonic folder id that the server no longer lists
- **THEN** mbv opens Home

### Requirement: The folder shape comes from the Subsonic levels setting
A Subsonic Music library SHALL read `levels` from `[subsonic.music]`. `["album"]` SHALL make the folder's own children the albums of one implicit group. `["group", "album"]` SHALL make the folder's children the groups and each group's children the albums. An absent value SHALL mean `["group", "album"]`. Any other value SHALL log one warning and mean `["group", "album"]`.

#### Scenario: Album-only shape
- **WHEN** `levels` is `["album"]`
- **THEN** the folder's children are albums and the Music tree shows no collection row

#### Scenario: Group shape
- **WHEN** `levels` is absent or is `["group", "album"]`
- **THEN** the folder's children are the groups, each group is one collection row of the Music tree, and each group's children are its albums

#### Scenario: Unsupported shape
- **WHEN** `levels` is `["artist", "album"]`
- **THEN** mbv logs one warning and uses `["group", "album"]`

### Requirement: The Subsonic page sets the library layout

The Subsonic setup form SHALL carry a Library layout pick with two choices: groups, then albums (`levels` `["group", "album"]`), and albums only (`levels` `["album"]`). The pick SHALL show the layout in force. A new choice SHALL change only the form, and a successful Save of the form SHALL write it to `[subsonic.music]`. The Subsonic Music libraries SHALL show the new layout with no restart. A disabled Subsonic page SHALL show the layout as a read-only value.

#### Scenario: Choosing the group layout

- **GIVEN** Subsonic is Ready and the layout is albums only
- **WHEN** the user picks groups, then albums on the Subsonic page and presses Save
- **THEN** `[subsonic.music]` sets `levels` to `["group", "album"]`
- **THEN** each Subsonic Music library shows its groups as collection rows with no restart

#### Scenario: The pick shows the saved layout

- **GIVEN** `[subsonic.music]` sets `levels` to `["group", "album"]`
- **WHEN** the user opens the Subsonic page
- **THEN** the Library layout pick shows groups, then albums

#### Scenario: A first setup carries the layout

- **GIVEN** Subsonic is Not configured
- **WHEN** the user types a server URL, username, and password, picks groups, then albums, and presses Save, and the check succeeds
- **THEN** the setup is saved and `[subsonic.music]` sets `levels` to `["group", "album"]`

### Requirement: Albums, groups, and tracks come from folders
An album or group row SHALL be a folder entry of the listing above it, and a track row SHALL be an audio entry of an album folder. At the group level a folder that reports no child folder SHALL NOT be a group. A folder row of the album level SHALL always be listed, because folder view reports no child count for it. An album's tracks SHALL be the tracks of its folder and of its immediate sub-folders, in disc and track order.

#### Scenario: A multi-disc album
- **WHEN** an album folder holds sub-folders named for its discs
- **THEN** the album lists the tracks of every disc folder in disc and track order

#### Scenario: A stray folder at the group level
- **WHEN** a group-level folder reports no child folder
- **THEN** it is not shown as a group

### Requirement: Album artists come from the album's tags before the track vote
The artist of a Subsonic album SHALL be the album artist its tags name: the `displayArtist` credit when it names one, else the `artist` tag. Those tags SHALL be read for the folder that directly holds the album's tracks: the album folder when it holds audio children, else its first sub-folder that does, because a multi-disc album's tags sit on its disc folders. An album whose tags name no album artist, whose tag read fails, or whose server does not know the folder SHALL take the artist named most often by its first five tracks, the first one seen winning a tie. With no usable artist, the album SHALL take the artist parsed from its folder name, and then `Unknown Artist`. Each album's folder listing and tag read SHALL be loaded for this in the background with a bounded number of requests in flight, and a failed listing SHALL leave the album on its fallback artist. A failed tag read SHALL NOT change the album's track count and SHALL NOT fail the level.

#### Scenario: A compilation
- **WHEN** an album's tracks name different artists and its tags name an album artist
- **THEN** the album belongs to the album artist its tags name, not to the artist of its tracks

#### Scenario: A multi-disc album's tags
- **WHEN** an album's tracks sit only in its disc folders
- **THEN** the album artist comes from the first disc folder that holds a track

#### Scenario: One mistagged track
- **GIVEN** an album whose tags name no album artist
- **WHEN** four of its first five tracks name one artist and one names another
- **THEN** the album belongs to the artist that four tracks name

#### Scenario: A failed tag read
- **WHEN** the tag read of one album's folder fails
- **THEN** the album falls back to the track vote, keeps its track count, and the level's other albums still resolve

#### Scenario: A listing fails
- **WHEN** the listing of one album's folder fails
- **THEN** the album shows under its fallback artist and browsing stays usable

### Requirement: Artist roots are keyed by name
A Subsonic artist root SHALL be keyed by its display name, because folder view supplies no artist id. It SHALL carry the fallback artist identity of the Grouped Music spec, and SHALL request no artist artwork.

#### Scenario: Two albums of one artist
- **WHEN** two albums resolve to the same display name
- **THEN** they share one artist root, and the root shows the media-kind placeholder in place of artwork

### Requirement: Album artwork comes from the folder cover
A Subsonic album row and its Hero SHALL show the album's cover art, which the server names on the folder entry, in the square shape. An album with no cover art SHALL show the media-kind placeholder and SHALL NOT be fetched again until its list is reloaded.

#### Scenario: An album has a cover
- **WHEN** a folder entry names cover art
- **THEN** the album row and the Hero show that image

### Requirement: Play, enqueue, and shuffle act on tracks in album order
Play, Enqueue, and Shuffle on a Subsonic artist, album, or track SHALL act on the tracks of the target's albums, in album order and then in disc and track order. Play SHALL start the sequence at the named track, or at its first track. Shuffle SHALL randomise the whole sequence. The library route SHALL follow the folder's name through `[library_routes]`.

#### Scenario: Play an album
- **WHEN** the user plays a Subsonic album
- **THEN** the queue is replaced by that album's tracks in disc and track order and playback starts at the first track

#### Scenario: Shuffle an artist
- **WHEN** the user shuffles a Subsonic artist root
- **THEN** the queue holds every track of the artist's albums in random order

#### Scenario: A routed folder
- **WHEN** `[library_routes]` names the folder
- **THEN** play and enqueue go to the routed Player owner

### Requirement: Refresh reloads the shown content
Refresh on a Subsonic Music destination SHALL reload the shown groups, album lists, and track lists. The destination SHALL keep painting the content it holds until the reloaded content replaces it, and a failed reload SHALL keep the held content and report the failure.

#### Scenario: Refresh while content is shown
- **WHEN** the user refreshes a destination that shows albums
- **THEN** the albums stay visible while the reload runs and then update in place

### Requirement: Subsonic music folders aggregate on their own
`[subsonic.music]` SHALL accept `aggregate_libraries` (a boolean, default on) and `aggregate_name` (text, default `Subsonic`). When aggregation is on and two or more Subsonic music folders are listed, they SHALL form one destination whose members take the role of groups and whose shape is album-only. A Subsonic folder SHALL NOT aggregate with an Emby library.

#### Scenario: Two Subsonic folders aggregate
- **WHEN** two Subsonic music folders are listed and aggregation is on
- **THEN** one destination holds both, labelled with the aggregate name

#### Scenario: Aggregation is off
- **WHEN** `aggregate_libraries` is `false`
- **THEN** each folder keeps its own destination and its configured shape

#### Scenario: An Emby and a Subsonic Music library
- **WHEN** one Emby Music library and one Subsonic music folder exist
- **THEN** they stay two destinations

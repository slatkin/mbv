# filesystem-music-library Specification

## Purpose

Defines how a Filesystem folder is a Music library destination: its list-view toggle between plain
folder view (default) and grouped view, its folder-view shape, how mbv reads tracks, artists, and
artwork from the files, and how play, enqueue, shuffle, refresh, aggregation, and routes act on it,
with the same Music behaviour as an Emby or Subsonic library.

## Related

- [ADR 0047: Music Libraries Share a Service-Neutral Row Model](../../../docs/adr/0047-music-libraries-share-a-service-neutral-row-model.md)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [Filesystem library](../../../CONTEXT.md#filesystem-library)
- [Music library reference](../../../CONTEXT.md#music-library-reference)
- [Music row](../../../CONTEXT.md#music-row)
- [Artist root](../../../CONTEXT.md#artist-root)
- [Tree list](../../../CONTEXT.md#tree-list)
- [Library list](../../../CONTEXT.md#library-list)
- [Aggregate destination](../../../CONTEXT.md#aggregate-destination)
- [Library route](../../../CONTEXT.md#library-route)
- [filesystem-service](../filesystem-service/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [service-library-config](../service-library-config/spec.md)

## Requirements

### Requirement: A Filesystem destination toggles between plain folder view and grouped view
Each Filesystem destination's Library list header SHALL offer a view toggle between **Folders**
(plain folder view) and **Grouped** (the `levels`-driven Music view). **Folders** SHALL be the
default view. Switching the toggle SHALL change the active view immediately without changing
`[filesystem.music] levels` or the other view's settings.

#### Scenario: Default view on a Filesystem destination
- **WHEN** the user opens a Filesystem destination with no saved view override
- **THEN** the list shows the **Folders** (plain folder) view and the header toggle allows switching to **Grouped**

#### Scenario: Switching to grouped view and back
- **GIVEN** a Filesystem destination is open in **Folders** view
- **WHEN** the user toggles to **Grouped** and then back to **Folders**
- **THEN** the list switches between the grouped artist/album tree and the plain folder tree without changing `[filesystem.music] levels`

### Requirement: Plain folder view shows folders as top-level branches in the tree
In **Folders** view, the Library list SHALL still render as a tree list. Each immediate sub-folder
of the defined folder SHALL be a top-level branch (depth 0), in name order, followed by any loose
audio files in the defined folder. Expanding a folder branch SHALL lazily read and list its
immediate sub-folders (nested branches to arbitrary depth) and its audio files (ordered by disc and
track number, then file name). Hidden entries (starting with a dot) and non-audio files SHALL be
skipped. Plain folder view SHALL NOT group by artist, SHALL NOT require a folder to hold
sub-folders, and SHALL NOT flatten disc sub-folders. Selecting a folder row SHALL populate the Hero
with that folder's cover image (or embedded picture of its first audio file, or placeholder) and its
audio files.

#### Scenario: Top-level branches in plain folder view
- **WHEN** a Filesystem folder holds sub-folders `Ambient` and `Soundtracks` and a loose audio file `intro.flac`
- **THEN** in **Folders** view the tree lists `Ambient` and `Soundtracks` as expandable top-level branches and `intro.flac` as a top-level track

#### Scenario: Expanding nested folders
- **WHEN** the user expands `Ambient` and then expands a sub-folder inside it
- **THEN** each expanded folder lists its own sub-folders and audio files in the tree without grouping by artist

#### Scenario: Hidden and non-audio entries in plain folder view
- **WHEN** an expanded folder holds `.hidden`, `cover.jpg`, `notes.txt`, and audio files
- **THEN** only the non-hidden sub-folders and audio files appear in the tree

### Requirement: Each readable Filesystem folder is a Music destination
While the Filesystem Service is enabled, each added folder that mbv can read SHALL be one Music library destination. Its tab SHALL sit after every Subsonic library and before OPDS Books and Feeds, in the order the folders were added, and SHALL be labelled with `[filesystem] name` when set, else the folder name. Its identity SHALL be the Service, the folder's absolute path, and the Music kind. A folder that cannot be read SHALL have no tab.

#### Scenario: Two folders are added
- **WHEN** two readable folders are added and the Filesystem Service is enabled
- **THEN** two Music destinations appear after the Subsonic libraries and before OPDS Books and Feeds

#### Scenario: A folder cannot be read
- **WHEN** an added folder is on a mount that is not present
- **THEN** that folder has no tab and the other folders keep theirs

#### Scenario: A stored folder is gone
- **WHEN** the launch state names a Filesystem folder that is no longer added or cannot be read
- **THEN** mbv opens Home

### Requirement: The folder shape comes from the Filesystem levels setting
In **Grouped** view, a Filesystem Music library SHALL read `levels` from `[filesystem.music]`. `["album"]` SHALL make the folder's own sub-folders the albums of one implicit group. `["group", "album"]` SHALL make the folder's sub-folders the groups and each group's sub-folders the albums. An absent value SHALL mean `["group", "album"]`. Any other value SHALL log one warning and mean `["group", "album"]`.

#### Scenario: Album-only shape
- **WHEN** `levels` is `["album"]`
- **THEN** the folder's sub-folders are albums and the Music tree shows no collection row

#### Scenario: Group shape
- **WHEN** `levels` is absent or is `["group", "album"]`
- **THEN** the folder's sub-folders are the groups, each group is one collection row of the Music tree, and each group's sub-folders are its albums

#### Scenario: Unsupported shape
- **WHEN** `levels` is `["artist", "album"]`
- **THEN** mbv logs one warning and uses `["group", "album"]`

### Requirement: Albums, groups, and tracks come from folders
In **Grouped** view, a group or album row SHALL be a sub-folder of the level above it, and a track row SHALL be an audio file of an album folder. Hidden entries, whose names start with a dot, SHALL be skipped. At the group level a folder that holds no sub-folder SHALL NOT be a group. An album's tracks SHALL be the audio files of its folder and of its immediate sub-folders. A file that is not audio SHALL NOT be a track.

#### Scenario: A multi-disc album
- **WHEN** an album folder holds sub-folders named for its discs
- **THEN** the album lists the tracks of every disc folder

#### Scenario: A stray folder at the group level
- **WHEN** a group-level folder holds no sub-folder
- **THEN** it is not shown as a group

#### Scenario: Images and text files in an album folder
- **WHEN** an album folder holds a cover image, a cue sheet, and audio files
- **THEN** only the audio files are tracks

### Requirement: Track facts come from the file tags
A track's title, artist, album, disc number, track number, and duration SHALL come from its tags and its audio properties. A track with no title tag SHALL take its file name without the extension. An album's tracks SHALL be in disc and then track number order. Tracks with no number SHALL follow the numbered tracks of their disc, in file name order.

#### Scenario: Tagged tracks
- **WHEN** an album folder holds tracks tagged with disc and track numbers
- **THEN** the album lists them in disc and then track number order with their tag titles

#### Scenario: Untagged tracks
- **WHEN** an album folder holds files with no tags
- **THEN** each track takes its file name as its title and the tracks are in file name order

### Requirement: Artists are resolved from track tags
In **Grouped** view, the artist of a Filesystem album SHALL be the artist named most often by its first five tracks, the first one seen winning a tie. With no usable track artist, the album SHALL take the artist parsed from its folder name, and then `Unknown Artist`. Each album's tags SHALL be read for this in the background with a bounded number of reads in flight, and a failed read SHALL leave the album on its fallback artist.

#### Scenario: One mistagged track
- **WHEN** four of an album's first five tracks name one artist and one names another
- **THEN** the album belongs to the artist that four tracks name

#### Scenario: An album folder cannot be read
- **WHEN** the read of one album's folder fails
- **THEN** the album shows under its fallback artist and browsing stays usable

### Requirement: Artist roots are keyed by name
A Filesystem artist root SHALL be keyed by its display name. It SHALL carry the fallback artist identity of the Grouped Music spec, and SHALL show no artist artwork.

#### Scenario: Two albums of one artist
- **WHEN** two albums resolve to the same display name
- **THEN** they share one artist root, and the root shows the media-kind placeholder in place of artwork

### Requirement: Album artwork comes from the folder image, then the embedded picture
A Filesystem album row and its Hero SHALL show, in the square shape, the album folder's cover image when the folder holds one, and otherwise the embedded picture of the album's first track. A cover image is a file named `cover`, `folder`, or `front` with an image extension, in any letter case. An album with neither SHALL show the media-kind placeholder and SHALL NOT be read again until its list is reloaded.

#### Scenario: The folder holds a cover image
- **WHEN** an album folder holds `Cover.jpg` and its first track has an embedded picture
- **THEN** the album row and the Hero show `Cover.jpg`

#### Scenario: Only an embedded picture
- **WHEN** an album folder holds no cover image and its first track has an embedded picture
- **THEN** the album row and the Hero show the embedded picture

#### Scenario: No art
- **WHEN** an album folder holds no cover image and its first track has no embedded picture
- **THEN** the album row shows the media-kind placeholder

### Requirement: Play, enqueue, and shuffle act on tracks in album order
In **Grouped** view, Play, Enqueue, and Shuffle on a Filesystem artist, album, or track SHALL act on the tracks of the target's albums, in album order and then in disc and track order. In **Folders** view, Play, Enqueue, and Shuffle on a folder branch SHALL recursively collect all audio files under that folder in tree order (immediate audio files and nested sub-folders' audio files, skipping symlink loops). Play SHALL start the sequence at the named track, or at its first track. Shuffle SHALL randomise the whole sequence. The library route SHALL follow the folder's name through `[library_routes]`.

#### Scenario: Play an album
- **WHEN** the user plays a Filesystem album
- **THEN** the queue is replaced by that album's tracks in disc and track order and playback starts at the first track

#### Scenario: Play a folder branch in plain folder view
- **WHEN** the user plays a folder branch in **Folders** view that holds nested sub-folders and audio files
- **THEN** the queue is replaced by all audio files under that folder in tree order and playback starts at the first track

#### Scenario: Shuffle an artist
- **WHEN** the user shuffles a Filesystem artist root
- **THEN** the queue holds every track of the artist's albums in random order

#### Scenario: A routed folder
- **WHEN** `[library_routes]` names the folder
- **THEN** play and enqueue go to the routed Player owner as shared tracks

### Requirement: Refresh rereads the shown content
Refresh on a Filesystem Music destination SHALL reread the shown groups, album lists, and track lists (in **Grouped** view) or the root and expanded folders (in **Folders** view) from disk. The destination SHALL keep painting the content it holds until the reread content replaces it, and a failed reread SHALL keep the held content and report the failure.

#### Scenario: Refresh after files change
- **GIVEN** the user copied a new album into a shown group folder
- **WHEN** the user refreshes the destination
- **THEN** the albums stay visible while the reread runs and then the new album shows in place

### Requirement: Filesystem folders aggregate on their own
`[filesystem.music]` SHALL accept `aggregate_libraries` (a boolean, default on) and `aggregate_name` (text, default `Files`). `[filesystem]` SHALL accept `name` (optional text) to override the Filesystem destination label for both a single folder and an aggregated destination. When aggregation is on and two or more readable Filesystem folders are added, they SHALL form one destination labelled with `[filesystem] name` if set, else `aggregate_name` (default `Files`): in **Folders** view each added folder is a top-level branch (depth 0), and in **Grouped** view the members take the role of groups with album-only shape. A Filesystem folder SHALL NOT aggregate with an Emby or Subsonic library.

#### Scenario: Two folders aggregate
- **WHEN** two readable Filesystem folders are added and aggregation is on with no name override
- **THEN** one destination holds both, labelled `Files`

#### Scenario: Custom library name override
- **WHEN** `[filesystem] name` is set to `Local Audio`
- **THEN** the Filesystem destination is labelled `Local Audio` whether one folder or multiple aggregated folders are added

#### Scenario: Aggregation is off
- **WHEN** `aggregate_libraries` is `false`
- **THEN** each folder keeps its own destination and its configured shape

#### Scenario: A Subsonic and a Filesystem Music library
- **WHEN** one Subsonic music folder and one Filesystem folder exist
- **THEN** they stay two destinations

### Requirement: The list header names a Filesystem destination with text
The Library list header of a Filesystem destination SHALL show a text title, the folder name or the aggregate name, in place of a Service mark.

#### Scenario: A Filesystem destination is shown
- **WHEN** the user selects a Filesystem destination
- **THEN** the list header shows the destination's name as text and no brand mark

# Design

## Context

See `proposal.md` for the motivation. The facts below come from the code.

- `mbv-music-model` owns the rows, `MusicKey { service: ServiceKind, id }`, and `MusicLibraryRef { service: ServiceKind, library_id }`. `ServiceKind` (`mbv-queue`) has `Emby`, `Audiobookshelf`, and `Subsonic`. Audiobookshelf never has a Music library, so the core and the GUI carry about 30 arms that say so.
- `MusicTarget` (`crates/mbv-client-core/src/app/music/intents.rs`) has `Albums`, `AlbumTrack`, and `Tracks { tracks: Vec<EmbyItem>, start_idx }`. The Emby arm logs and ignores `AlbumTrack`. The Subsonic arm logs and ignores `Tracks`. The GUI (`gui_library/item_actions/music.rs`) picks the variant by Service, reads the Emby autoload setting, and builds the Emby track sequences.
- `App.album_only_music_libraries` is a `HashSet<String>` of bare library ids. Emby libraries and Subsonic folders share it.
- `aggregate::music_members(app, dest)` gives the members of a Music destination for each Service. `stored_album_destination` does not use it. It calls `aggregate::members`, which reads the Emby catalog only. `music_row_known` reads only the store of the destination that the command names, which is the first member.
- `App::subsonic_folder_index` and `App::subsonic_folder_index_of` have identical bodies.

Constraints: ADR 0018 and ADR 0047 (exhaustive dispatch, no provider trait), ADR 0042 and ADR 0043 (the core names no Client; `App` fields stay `pub(in crate::app)`), and invariant 14 (one contract, one test, at the narrowest layer).

## Goals / Non-Goals

**Goals:**

- A third Music Service is one new `MusicService` variant plus the arms that the compiler names.
- No `EmbyItem` in `MusicTarget`.
- One Service-qualified store for the album-only shape.
- Show, menu, play, and enqueue work for each member of an aggregate.
- The Music rules and the Subsonic lookups live in `app/music/`.

**Non-Goals:**

- A provider trait, a `MusicSource` trait, or a shared Music catalog.
- The move of `SubsonicMusicCache` or of the `App.subsonic_music` field. `colocate-service-runtimes` owns it.
- The addition of `Filesystem` to any type. `add-filesystem-service` owns it.
- A change to group switching, letter controls, or the other Emby navigation code in `app/dispatch/music.rs`.
- A change to the ids that a Service gives its rows.

## Decisions

### D1. `mbv-music-model` owns a closed `MusicService`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MusicService {
    Emby,
    Subsonic,
}

impl MusicService {
    pub const fn kind(self) -> ServiceKind { /* exhaustive match */ }
}
```

- `MusicKey.service` and `MusicLibraryRef.service` have the type `MusicService`. The serde derives are there because those two structs derive serde. No code writes these types to a file or a socket, so no format changes.
- `kind()` is the only conversion. No `ServiceKind -> Option<MusicService>` exists, because no caller needs one: code that holds a tab's `ServiceKind` already has an exhaustive match, and its Emby and Subsonic arms call `MusicDestination::emby` and `MusicDestination::subsonic`.
- These also change from `ServiceKind` to `MusicService`: `MusicDestination.service`, `LibraryFindTarget::Music.service`, `music_key`, `music_generation_accepts`, `clear_level_artist_state`, `store_music_track_counts`, and the Hero producers `music_album_source`, `music_album_artwork`, and `hero_content_music_album`.
- Code that needs the queue's kind calls `.kind()`: `MusicDestination::list_id` (its text stays `music:{secret_name}:{lib_idx}`), `library_identity`, `TabSelection::library`, and the display name.
- The matches over a tab's `ServiceKind` keep their Audiobookshelf arm: `active_destination` in `gui_library/tabs.rs`, the tab identity matches in `gui_library/launch.rs`, and `App::tab_sections`. A tab can be an Audiobookshelf library.

The enum lives in `mbv-music-model` because the two identity types that hold it live there, and `mbv-emby`, `mbv-subsonic`, `mbv-ui-model`, the core, and the GUI all depend on that crate. The core cannot own it: the model crate cannot depend on the core.

*Alternatives:* Keep `ServiceKind` (rejected: each new Service that has no Music adds dead arms at each site, and those arms hide a wrong path). A trait for each Service (rejected by ADR 0018 and ADR 0047).

### D2. `MusicTarget` holds ids only

```rust
pub enum MusicTarget {
    /// Albums in the caller's order.
    Albums(Vec<String>),
    /// A track row of one album.
    AlbumTrack { album_id: String, track_id: String },
    /// A track row of an artist page, with the page's albums in the shown order.
    ArtistTrack { album_ids: Vec<String>, track_id: String },
}
```

| Target | Emby | Subsonic |
| --- | --- | --- |
| `Albums` | As today: the routed album fan-out. | As today. |
| `AlbumTrack` | The cached playable tracks of the album. With autoload on, the album from the named track. With autoload off, the named track alone. | The album from the named track, as `subsonic-music-library` states. |
| `ArtistTrack` | The cached playable tracks of all the albums, in the given order, from the named track. An album with no cached tracks is logged and skipped. | The album whose cached listing holds the track, from that track. |

- One private Emby function turns `AlbumTrack` or `ArtistTrack` into `Option<(Vec<EmbyItem>, usize)>`. Play sends the result to `play_artist_tracks_routed`. Enqueue appends the tracks from the start index on. `None` logs and does nothing, as the GUI does today.
- `AlbumTrack` uses the existing `resolve_playable_album_tracks` and `autoload_enabled`.
- `subsonic_music_items` first turns `ArtistTrack` into the `AlbumTrack` it means, and then runs its present code. A track that no cached listing holds logs and does nothing.
- `shuffle` reorders `Albums` only on a play, as today.
- The GUI maps a row to a target with no Service branch: `Album` and `Artist` give `Albums`, `Track` gives `AlbumTrack`, and the artist page gives `ArtistTrack`. `play_subsonic_artist_track` and the sequence code in `play_artist_track` go away.
- `App::play_artist_tracks_in_library` has one caller, a test of the old path. The test changes, so the method is deleted.

*Alternatives:* `Tracks { track_ids }` (rejected: the GUI would still build sequences and read a playback rule for each Service). `Tracks` with `QueueItem` values (rejected: the GUI would build queue items, which ADR 0047 gives to each Service).

### D3. Equality tests on the Music Service become matches

These branches become an exhaustive `match`, with no wildcard arm:

| File (`crates/mbv-gui/src/gui_core/gui_library/`) | Place |
| --- | --- |
| `projection.rs` | artist artwork from the first album cover |
| `refresh.rs` | the Emby catalog refresh (`matches!` with a guard) |
| `item_actions.rs` | `show_gui_music_album`, `show_gui_music_track` |
| `item_actions/music.rs` | `intent_target`, `play_artist_track` (D2 removes both) |
| `artwork.rs` | the album artwork source |
| `music/neutral.rs` | the default section artwork |
| `music/resolve.rs` | `rows_in_view`, `collection_action` |
| `find.rs` | the find destination |
| `find/music.rs` | `disc_album_step` |

A comparison inside an arm that already names its Service stays, for example the cache filters in `app/music/reads.rs`. A comparison of two Service values also stays, for example the `retain` calls in `clear_level_artist_state`.

### D4. The album-only set holds `MusicLibraryRef`

- `App.album_only_music_libraries` becomes `HashSet<MusicLibraryRef>`.
- `set_library_music_album_only` and `clear_library_music_album_only` take `&MusicLibraryRef`.
- One private read, `is_album_only(&self, service: MusicService, library_id: &str) -> bool`, scans the set. The set holds only aggregate members, so the scan is short, and a read makes no new `String`. `music_levels_for` asks for `Emby`. `subsonic_album_only_for` keeps its `&str` parameter, because its name states the Service, and asks for `Subsonic`.
- `clear_subsonic_catalog` keeps the entries of the other Services: `retain(|library| library.service != MusicService::Subsonic)`.
- `clear_destination_state` in `gui_library/aggregate.rs` takes the former members as `&[MusicLibraryRef]` and the live members as `&HashSet<MusicLibraryRef>`.

### D5. One lookup finds the member that holds an album

`stored_album_destination` in `item_actions/music.rs` becomes the one lookup. It walks `aggregate::music_members(app, dest)` and gives the first member whose store holds the album.

- `music_row_destination` and `artist_destination` use it as today, so play, enqueue, and shuffle name the correct `MusicLibraryRef` and route for each Service.
- `music_row_known` takes `&App` and asks the same lookup, so show and menu accept an album of each member.
- The pick keeps the destination that the command names. An aggregate has one selection, kept under its first member. Only the action's library changes.

*Alternative:* Put the member in each row command when the tree is built (rejected: it changes the row keys, the commands, and the saved selection, to give a fact that the store already has).

### D6. The Music rules live in `app/music/`

- `app/music/shape.rs` gets, from `app/dispatch/music.rs`: `album_only_music_levels`, `is_implicit_group_levels`, `grouped_music_depth`, `is_grouped_music_path`, `set_library_music_album_only`, `clear_library_music_album_only`, `music_levels_for`, `music_levels_for_library`, `is_grouped_music_library`, and `implicit_music_group`. From `app/music.rs` it gets `subsonic_shape_album_only` and `subsonic_album_only_for`.
- `app/music/subsonic.rs` gets, from `app/state/shell_reads/browse.rs`: `subsonic_folder_index_of`, `subsonic_music_folder_count`, `subsonic_music_folder_id`, `subsonic_music_folder_name`, `subsonic_music_folder_ids`, `subsonic_music_client_ready`, `subsonic_artist_album_ids`, and `subsonic_folder_album_artists`. From `app/music.rs` it gets `subsonic_music_library_ref`. From `intents.rs` it gets `subsonic_folder_name`.
- `subsonic_folder_index` is deleted. Its two callers use `subsonic_folder_index_of`.
- The methods keep their names and their visibility, so a Client changes only at the two callers above. The navigation code in `app/dispatch/music.rs` stays there and calls the shape rules.
- The moved doc comments drop their text about other Clients, because the core names no Client (ADR 0042).

*Order with `colocate-service-runtimes`:* that change moves the state. This change moves the methods that read it. The change that lands second only changes the field path inside the methods. No type or field moves here.

### D7. `GlobalSearchHit::menu_item` stays

`GlobalSearchHit` (`mbv-ui-model`) is a hit of the Search sidebar. It can be a film, a series, a book, a podcast, a feed entry, or a Music hit, so it is not a Music row and ADR 0047 does not own it. Only an Emby hit has a `menu_item`, and only the Emby arm of the row menu reads it, to run the Emby item menu. A Subsonic hit already names ids only and its menu runs through a `MusicRowTarget`. `add-filesystem-service` adds no Search sidebar hits, so the field does not block it.

*Alternative:* Move the item into an Emby-only variant of the hit, so an Emby hit without an item cannot exist (rejected here: about 12 sites change, no behaviour changes, and no Music code reads the field).

### D8. Alignment with `add-filesystem-service`

- **Its D1** writes `MusicLibraryRef { service: ServiceKind::Filesystem, .. }`. The text becomes `MusicService::Filesystem`. `ServiceKind::Filesystem` stays correct for queue items, tabs, and ctrl.
- **Its D3** adds `ServiceKind::Filesystem` and fills each exhaustive match. It now also adds `MusicService::Filesystem`. The Music matches are now the matches on `MusicService`, and D3 above removes the branches that the compiler could not report.
- **Its D4** adds an aggregation mapping. The mapping is an arm of `music_members`, so D5 above gives show, menu, play, and enqueue for each member with no more code.
- **Its D11** adds a play and enqueue arm. All the targets are ids, so the arm can list the albums. No target holds an item of another Service.

One contract is important for that change. `MusicKey` has no library, so **an id must be unique in its Service**. Emby and Subsonic ids are. The design of `add-filesystem-service` uses paths relative to the library root, so two folders that both hold `Artist/Album` give equal ids. This change writes the contract on `MusicKey`. It does not change the id decision of the other change.

### D9. Tests

| Contract | Test and layer |
| --- | --- |
| Equal ids of two Services give different keys | `mbv-music-model/tests/music_model.rs`, existing test, now Emby and Subsonic |
| An Emby `AlbumTrack` play follows autoload | `app/music/intents/tests.rs`, one new `#[case]` table: on, off |
| An Emby `AlbumTrack` enqueue starts at the track | `app/music/intents/tests.rs`, one new test |
| An `ArtistTrack` play starts at the named track, in the library's route | `app/music/intents/tests.rs`, existing `music_artist_track_play_starts_at_the_targets_slot`, changed to the new target |
| An uncached album is skipped | The GUI test `play_artist_track_skips_an_uncached_album_and_still_plays` moves to `app/music/intents/tests.rs` |
| A Subsonic `ArtistTrack` plays the album that holds the track | `app/music/intents/tests/subsonic.rs`, one new test |
| The shape is Service-qualified (regression) | `app/music/tests/shape.rs`, two new tests: equal ids, and a Subsonic catalog clear |
| An aggregate acts on each member (regression) | `tests/gui_library/aggregate_members.rs`, a new GUI core test file: show, menu, and the member that a play names |

`artist_page.rs` keeps `play_artist_track_queues_the_spanning_sequence_from_the_picked_track` unchanged. It is the proof that the press still gives the same queue after the sequence code moves. The new GUI tests go into a new file because `subsonic_music.rs` has 704 lines and the limit is 800.

### D10. Dependencies

None added and none upgraded.

## Risks / Trade-offs

- [The type change touches many files at once, and the workspace does not build from the end of task 1.1 to the end of task 1.4.] → The tasks name the gap. The compiler lists each site.
- [The Emby sequence code moves between crates and could change the queue.] → The existing GUI sequence test stays unchanged, and the core tests own each rule.
- [`music_members` gives no member for an Emby destination that no longer leads.] → That is a stale command. The spec states the result: nothing changes.
- [Other changes in progress edit the same files.] → This change moves methods, not state. The change that lands second resolves the imports and the field paths.

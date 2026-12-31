# Tasks

Each task names its design decision. The paths `gui_library/` and `app/` are short for `crates/mbv-gui/src/gui_core/gui_library/` and `crates/mbv-client-core/src/app/`. The workspace does not build between the end of task 1.1 and the end of task 1.4.

## 1. The `MusicService` type (D1)

- [x] 1.1 In `crates/mbv-music-model/src/lib.rs`, add `MusicService { Emby, Subsonic, Filesystem }` with `kind()`, and use it for `MusicKey.service` and `MusicLibraryRef.service`. Write on `MusicKey` that an id must be unique in its Service. Change `tests/music_model.rs` and its test `music_keys_with_equal_ids_and_different_services_hash_apart` to Emby and Subsonic. Verify: `make test PKG=mbv-music-model` passes. The other crates do not build until task 1.4.
- [x] 1.2 In `crates/mbv-ui-model/src/library_hero/producers/`, make `music_album_source`, `music_album_artwork`, and `hero_content_music_album` take `MusicService`, and delete their Audiobookshelf arms. Verify: `make test PKG=mbv-ui-model` passes.
- [x] 1.3 In `mbv-client-core`, use `MusicService` in `app/music.rs`, `app/music/{fetch,fill,intents,reads}.rs`, `LibraryFindTarget::Music`, `store_music_track_counts`, `handle_album_artist_level_fetched`, `clear_level_artist_state`, `filesystem_music_library_ref`, and their callers. Delete each Audiobookshelf arm in `app/music.rs` and `app/music/`. Correct the tests that name the type, there (including `app/tests/filesystem_*.rs` and `app/music/intents/tests/filesystem.rs`) and in `crates/mbv-subsonic/tests/subsonic/music.rs`. Verify: `make test` passes for `mbv-subsonic` and `mbv-client-core`.
- [x] 1.4 In `mbv-gui`, make `MusicDestination.service` a `MusicService` and delete the Audiobookshelf arms of the Music matches in `tabs.rs`, `projection.rs`, `projection/music_sources.rs`, `item_actions.rs`, `item_actions/music.rs`, `ensure.rs`, `store.rs`, `aggregate.rs`, `find/music.rs`, `library_icon.rs`, `artwork.rs`, and `music/neutral.rs`. Keep the Audiobookshelf arms of the matches over a tab's `ServiceKind` in `tabs.rs` and `launch.rs`. Use `.kind()` where a tab, a library identity, or the list id needs a `ServiceKind`. Verify: `make checks` and `make test PKG=mbv-gui` pass, and the existing list-id tests pass with no change to their expected text.

## 2. Exhaustive matches in the GUI (D3)

- [x] 2.1 Replace the equality tests on the Music Service with exhaustive matches in `projection.rs` (two places), `refresh.rs` (three places), `music/neutral.rs` (three places), and `music/resolve.rs` (five places). Verify: `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` pass with no test changed.
- [x] 2.2 Do the same in `item_actions.rs` (`show_gui_music_album`, `show_gui_music_track`), `find.rs`, and `find/music.rs` (two places). Leave `item_actions/music.rs` (`matches!` branches) for task 5.2. Verify: `make test PKG=mbv-gui` passes with no test changed, and `rg "service (==|!=)" crates/mbv-gui/src/gui_core/gui_library` has no result.

## 3. The Music shape (D4, D6)

- [x] 3.1 Create `app/music/shape.rs` and move the shape functions and methods that D6 names (including `filesystem_music_levels`, `filesystem_album_only`, and `filesystem_album_only_for`) into it, with no change to their behaviour. Correct the callers in `app/dispatch/library/cursor.rs`, `app/dispatch/library/browse/navigation.rs`, and `app/dispatch/music.rs`. Remove the text about other Clients from the moved doc comments and from the doc comment of the field `album_only_music_libraries`. Verify: `make checks PKG=mbv-client-core` and `make test PKG=mbv-client-core` pass with no test changed.
- [x] 3.2 Make `album_only_music_libraries` a `HashSet<MusicLibraryRef>`. Add `is_album_only`, make the set and clear methods take `&MusicLibraryRef`, update `filesystem_album_only_for`, `clear_subsonic_catalog`, and `filesystem_folders_changed` (`app/dispatch/filesystem/folders.rs`) as D4 states. Change the GUI callers in `ensure.rs` (two places) and `aggregate.rs` (`clear_destination_state` and its two callers), and the test calls in `app/tests/filesystem_folders.rs` and `tests/gui_library/subsonic_find_in_library.rs`. Verify: `make checks` passes, and the existing tests `a_folder_that_leaves_an_aggregate_keeps_the_configured_shape` and `a_member_the_aggregation_left_keeps_its_configured_shape_again` pass.
- [x] 3.3 Add `app/music/tests/shape.rs` with two regression tests that name this change as their provenance: an album-only Subsonic folder leaves an Emby library with an equal id in its configured shape, and `clear_subsonic_catalog` keeps the album-only shape of an Emby library with an equal id. Verify: both tests pass, and both fail when `is_album_only` ignores the Service and the clear removes by bare id.

## 4. The Subsonic lookups (D6)

- [x] 4.1 Create `app/music/subsonic.rs` and move the lookups that D6 names into it, with the same names and visibility. Do not move `SubsonicMusicCache` or a field of `App`. If `colocate-service-runtimes` is already merged, use its field path. Verify: `make checks` passes.
- [x] 4.2 Delete `subsonic_folder_index`, and use `subsonic_folder_index_of` in `app/dispatch/library/browse/find.rs` and `gui_library/item_menu/search.rs`. Verify: `make checks` passes, `rg "subsonic_folder_index\b" crates` has no result, and `make test` passes for `mbv-client-core` and `mbv-gui`.

## 5. The neutral `MusicTarget` (D2)

- [x] 5.1 In `app/music/intents.rs` and `app/music/intents/filesystem.rs`, add `MusicTarget::ArtistTrack`, make the Emby, Subsonic, and Filesystem arms resolve `AlbumTrack` and `ArtistTrack` as the table in D2 states, and include `ArtistTrack` in `play_subsonic_music`'s `names_track` check. Keep `Tracks` until task 5.2. Add the tests to `app/music/intents/tests.rs`, `intents/tests/subsonic.rs`, and `intents/tests/filesystem.rs` that D8 names for the Emby `AlbumTrack` play (autoload on, off), the Emby `AlbumTrack` enqueue, the Subsonic `ArtistTrack` play, and the Filesystem `ArtistTrack` play. Verify: `make test PKG=mbv-client-core` passes.
- [x] 5.2 In `gui_library/item_actions/music.rs`, build the target with no Service branch, and delete `play_folder_artist_track` and the sequence code of `play_artist_track`. Verify: `make test PKG=mbv-gui` passes with `play_artist_track_queues_the_spanning_sequence_from_the_picked_track` unchanged, and `rg "service (==|!=)" crates/mbv-gui/src/gui_core/gui_library` has no result.
- [x] 5.3 Delete `MusicTarget::Tracks` and its arms, and `App::play_artist_tracks_in_library`. Change `music_artist_track_play_starts_at_the_targets_slot` to seed the track cache, use `ArtistTrack`, and state its expected queue directly. Move the test `play_artist_track_skips_an_uncached_album_and_still_plays` from the GUI to `app/music/intents/tests.rs`. Verify: `make checks` passes, `make test` passes for `mbv-client-core` and `mbv-gui`, and the `MusicTarget` definition names no `EmbyItem`.

## 6. Aggregate members (D5)

- [ ] 6.1 Make `stored_album_destination` walk `aggregate::music_members(app, dest)`, and make `music_row_known` take `&App` and use that lookup. Change its callers in `item_menu.rs` (two places) and `item_actions.rs` (two places). Make `load_music_album_tracks` take `gui: &GuiClientState` and resolve each album's own member via `stored_album_destination` (updating its callers in `item_actions.rs`, `ensure.rs`, and `find/music.rs`), and do the same per open album in `refresh_music` (`refresh.rs`) before `music_refetch_album_tracks`. Verify: `make checks PKG=mbv-gui` passes, and the existing tests of `aggregate_music.rs` and `subsonic_music.rs` pass with no change.
- [ ] 6.2 Add `crates/mbv-gui/src/gui_core/tests/gui_library/aggregate_members.rs`, with this change as the provenance of its tests, over two aggregated Subsonic folders whose second folder holds the album: a show command picks the album, and `music_row_destination` names the second folder for a play or enqueue of the album. Add a Filesystem test over two aggregated folders verifying that loading and playing a track from the second folder resolves the second folder's library ref and starts at the track. Verify: all tests pass, and fail without task 6.1.
- [ ] 6.3 In the same file, add one test: the row menu of an album of the second Emby member holds the entries that the menu of an album of the first member holds. Verify: the test passes, and it fails without task 6.1.

## 7. Docs

- [ ] 7.1 Amend `docs/adr/0047-music-libraries-share-a-service-neutral-row-model.md` under the rules of `docs/adr/README.md`: the identities hold a `MusicService`, a play target holds ids only, and an id is unique in its Service. Verify: `make docs-links` passes.
- [ ] 7.2 In `CONTEXT.md`, add the term *Music Service* (a Service that supplies a Music library) after *Music row*, and change *Music row* and *Music library reference* to use it. In `docs/architecture/gui-client.md`, change the paragraph on `MusicDestination` to name the Music Service and to state that an action finds the member that holds the album. Verify: `make docs-links` passes.

## 8. Integration checks

- [ ] 8.1 Run `make format`, `make checks`, `make format-check`, and `make test`. Fix each red gate, whatever its origin. Verify: all pass.
- [ ] 8.2 Run `make check-code-file-lines`, and split a file over 800 lines along a responsibility seam. Verify: the target passes.

## Workflow follow-up

- When the user approves the PR for merge, sync the `music-library-model` delta into `openspec/specs/`, update its `## Related` section, run `make docs-links`, and archive the change as the last commit before the merge.

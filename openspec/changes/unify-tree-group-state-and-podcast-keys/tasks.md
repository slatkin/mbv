# Tasks

Paths are under `crates/mbv-gui/src/gui_core/gui_library/` unless a path says
otherwise. Run `make format` after each Rust change. A group may leave later
groups' call sites unbuilt only when its last task says so. Each test names the
contract it owns (`docs/invariants/14-test-ownership.md`) and adds no test that
asserts a font, a colour, or any style.

## 1. Typed Podcasts row keys (item 3)

- [x] 1.1 In `podcasts_projection.rs`, add `GuiPodcastEpisodeId::encode_parts(show: &str, episode: &str) -> String` that writes the length prefix and both ids into one pre-sized buffer, and make `encode` call it. Verify: the existing encode and decode tests still pass.
- [x] 1.2 In `podcasts_projection/keys.rs`, add `PodcastRowKey { Show(GuiPodcastEpisodeId), Recent(GuiPodcastEpisodeId) }` with one `Display` (branch prefix, then the encoded identity, one buffer) and one `FromStr` (strip the branch prefix, decode once, no scan), and `PodcastGroupKey` with `row()` (`podcast-group:show:{show}`) and `saved()` (`show:{show}`) plus their parses. Verify: a table test in `keys.rs` round-trips a plain id and an id that holds `:`, and rejects a key in a dropped form (the doubled show, a raw episode id, a band key read as an episode). Contract: one parse, no legacy form.
- [x] 1.3 Replace `keys::{episode_of, show_episode, recent_episode, group_row, group_of}`, `episode_of_row`, and `saved_row` at every caller (`podcasts.rs`, `podcasts_projection.rs`, `podcasts_projection/{neutral,resolve}.rs`, `podcasts_projection/neutral/summary.rs`, `find/other.rs`, `rows_in_view.rs`, `launch/picks.rs`) with the typed keys, and delete the old functions and the legacy fallback. A pick whose string does not parse restores nothing. Verify: `rg "podcast-show:|podcast-group:|podcast-recent:" crates/mbv-gui/src` finds those literals only in `keys.rs` (and its tests).
- [x] 1.4 In `launch/podcasts.rs`, make `saved_show` accept only `show:{id}` through `PodcastGroupKey` and drop the raw-show-id fallback; keep `incoming` and any other shape opening no band. Verify: a launch-restore test (`rstest` table, one case per outcome) shows `show:{id}` opens the band and a raw id, `incoming`, and several keys open none.
- [x] 1.5 Replace the hand-built key in `test_support.rs` and the string literals in the tests under `tests/gui_library_podcasts*`, `tests/gui_library/launch*.rs`, `tests/gui_library/find_in_library.rs`, and `tests/gui_library/audiobooks_podcasts_feeds_resolve.rs` with the typed key. Add one launch test: a saved pick in the dropped forms restores no pick (the `gui-client` delta's scenarios). Verify: `make test PKG=mbv-gui` passes for these files.

## 2. One writer of the Podcasts detail scope (item 4)

- [x] 2.1 In `crates/mbv-ui-model/src/audiobookshelf_browse/podcast.rs`, delete the `show_scope_present` block from the catalog commit, delete the test that asserts the reset, and rewrite the `PodcastDetailScope` docs so they say the GUI commits the scope and the core only reads it. Verify: a model test shows a committed `Show(id)` scope is left unchanged when the catalog replacement drops that show.
- [x] 2.2 In `podcasts.rs`, rewrite the `commit_podcast_group_scope` and module docs so they no longer say the core reset the scope. Keep its vanish test. Verify: a GUI test shows a show that leaves the landed catalog closes the open group and the saved entry stops naming it, while the scope stays `AllShows`; and that a pending catalog closes nothing.
- [x] 2.3 Fix the docs in `crates/mbv-client-core/src/app/state/client_writes.rs` (`set_audiobookshelf_podcast_scope`) and `crates/mbv-client-core/src/app/dispatch/audiobookshelf/browse.rs` (`podcast_scope_required_shows`) that name an `Incoming` group or a core reset. Verify: `make checks PKG=mbv-client-core` and `make checks PKG=mbv-ui-model` pass.

## 3. One open-group store and one launch codec (item 2)

- [x] 3.1 Add `tree_group.rs` with `OpenGroups<K>`, the `GroupKey` bound, `TreeGroupKind` (with `Listing = Listed | Gone | Pending`), the shared `entry`, `restore`, `single_key`, and the `prefix:{key}` codec, as in design D2. Register it in `gui_library.rs`. Verify: unit tests for `OpenGroups` (`decided` is false until `set`, `set(None)` is decided, `clear` undecides) and one `rstest` table for `restore` over a fake kind: `Listed` opens and returns true, `Gone` opens nothing and returns true, `Pending` returns false, and a decided session opens nothing. Contract: the user's own open wins, and a restore retries only while a listing is pending.
- [x] 3.2 Move the Podcasts tree onto it: `GuiClientState.podcast_open_groups` becomes `OpenGroups<String>`-backed through a `PodcastShow` key, `podcasts::open_group` and `gui_launch_podcasts_entry` and `restore_gui_launch_podcasts_entry` call the shared code, and `listing` maps `show_catalog_pending` to `Pending`, a listed show to `Listed`, and the rest to `Gone`. `find/other.rs` and `gui_settings/reset.rs` use the store methods. Verify: the existing Podcasts launch and open tests pass unchanged.
- [x] 3.3 Move the feed tree onto it: `emby_feed_open_groups` becomes `OpenGroups<GuiEmbyFeedGroup>`, `emby_feed::open_group`, `gui_launch_feed_entry`, and `restore_gui_launch_feed_entry` call the shared code, the feed `listing` returns `Listed` while the root listing has not landed and `Gone` when a landed listing lacks the folder, and the legacy raw-folder and moved-band handling stays in the feed's own parse. `find/emby.rs` and `reset.rs` use the store methods. Verify: the existing feed launch, open, and fetch-gate tests pass unchanged.
- [ ] 3.4 Delete the code the move orphaned (the two raw map fields, the two private entry builders, the two guard blocks, and their duplicated doc comments) and update `docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md` with the open-group lifecycle owner. Verify: `make checks PKG=mbv-gui` passes with no unused item.

## 4. Podcasts frame trims (#1146 Part B and the trims)

- [ ] 4.1 In `podcasts_projection/neutral.rs` and `neutral/summary.rs`, compute the row art once per show (a local map from show id to the art) and pass the precomputed art through `EpisodeRow`, so `episode_row` no longer calls `row_art` or `catalog_show_row_source`. Mint each row key through `PodcastRowKey` without cloning the ids first. Verify: a frame test shows every episode row under a band and every Recent card of one show carry that show's art, equal to the value the old per-row call gave, and that each band's children keep the order and keys they had.
- [ ] 4.2 Add a frame test that names the filter contract: with one band open, the frame still holds the child rows of every closed band, in the same order as before. Verify: the test passes and names the window filter in its comment.
- [ ] 4.3 In `crates/mbv-ui-model/src/audiobookshelf_browse/podcast.rs`, change `progress` to a nested map behind `episode_progress`, `set_episode_progress`, and `has_episode_progress`, and move every reader and writer onto them (`podcasts_projection/neutral.rs`, `crates/mbv-client-core` `drains.rs`, `event_reconcile.rs`, `service.rs`, the test stubs, and the model's own methods near lines 196 to 241). Verify: a model test shows set, read, and has agree for two shows that share an episode id, and `make test PKG=mbv-ui-model` and `make test PKG=mbv-client-core` pass.

## 5. Docs and gates

- [ ] 5.1 In `docs/architecture/performance.md`, add the section from design D7 (the frame keeps every band's children; why the filter and `RowsInView` need them; what D5 trims). Verify: `make docs-links` passes.
- [ ] 5.2 Run `make format`, then `make checks`, `make format-check`, and `make test` for `mbv-gui`, `mbv-client-core`, and `mbv-ui-model` (`PKG=` each). Fix every red gate whoever introduced it. Verify: all three pass.
- [ ] 5.3 Run `make check-code-file-lines` and split any file over 800 lines along its responsibility seam. Verify: the target passes.

## Workflow follow-up

- Sync the `gui-client` delta into `openspec/specs/gui-client/spec.md`, update its `## Related` section, and archive the change only when the user approves the PR for merge, as the last commit before the merge.

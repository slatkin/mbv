# Design

## Context

Paths are under `crates/mbv-gui/src/gui_core/` unless a path says otherwise. See
`proposal.md` for the motivation and for what code reading found already done.

Observed state, 2026-12-21:

- Two open-group stores with the same shape: `emby_feed_open_groups:
  HashMap<usize, Option<GuiEmbyFeedGroup>>` and `podcast_open_groups:
  HashMap<usize, Option<String>>` (`gui_client_state/state.rs`). `Some(None)`
  means "the session closed every band"; a missing entry means "the session has
  not decided", which the launch restore reads as "free to restore". Both
  getters (`emby_feed::open_group`, `podcasts::open_group`) are the same
  two-line lookup.
- Both launch entries (`launch/feed.rs`, `launch/podcasts.rs`) build a
  `GuiDestinationCollections` with one `group_ids` key and no order or picks, and
  both restores start with the same guard: the session already decided, so the
  restore never clobbers it.
- The two trees differ on purpose in four places, and these stay:
  1. Restore against an unlanded listing. Podcasts returns `false` so the caller
     retries (`show_catalog_pending`); the feed tree lets the saved folder
     stand while the root listing has not landed, and its fetch gate drops it
     later (`saved_folder`).
  2. A group whose item vanished. Podcasts closes it in
     `commit_podcast_group_scope`; the feed tree drops it in its fetch gate
     (`emby::ensure_emby_feed_fetch`).
  3. What an open does. Feeds clear the refresh queue and the target's failure
     mark, then load the target; Podcasts clear the show's failure mark and commit
     the detail scope.
  4. Legacy saved forms. The feed tree migrates a raw root-folder id and ignores
     the retired `incoming` and `favourites` keys; Podcasts ignores the retired
     `incoming` key.
- The Podcasts row key today: show band `podcast-group:show:{show}`, saved form
  `show:{show}`, episode row `podcast-show:{show}:{len}:{show}{episode}`, Recent
  card `podcast-recent:{len}:{show}{episode}`. `keys::episode_of` scans every `:`
  and decodes at each, because the show is named twice.
- `PodcastDetailScope` is written by the GUI only as `AllShows` (from
  `commit_podcast_group_scope`) or `None` (from `close_podcast_groups`). The core
  resets a `Show(id)` scope to `None` in the catalog commit
  (`mbv-ui-model/.../podcast.rs`), but the core's only `Show` writer has no
  caller, so for the GUI that reset cannot fire. The GUI's own vanish test is
  the live rule.
- The window's `/` filter and open nodes run over the frame's rows
  (`window/components/list/library/tree/rows.rs`), and the frame's own doc says
  it "carries every row the tree builds". The window owns the filter text.

## Goals / Non-Goals

**Goals:**

- One store, one entry builder, one restore guard, and one `prefix:{key}` codec
  for the two group trees; each Service keeps only the four differences above.
- One typed Podcasts row key with one parse and no scan.
- One writer of the Podcasts detail scope.
- One art computation per show per frame, and fewer allocations per episode row.
- Each item's contract has one test at the layer that owns it.

**Non-Goals:**

- Item 1 (nothing to change). No new `ServiceKind` store.
- Closing child rows of closed bands (#1146 Part A). The filter needs them.
- Any change to the feed tree's legacy migration, or to what an open does in
  either tree.
- Touching `select_audiobookshelf_show_target` (dead, noticed only).

## Decisions

### D1. The group is `Option<K>`, not a new `TreeGroup<K>` enum

`Incoming` no longer exists in either tree, so `Incoming | Item(K)` would be
`Option<K>` with a name. The store holds `Option<K>` as today. The feed tree
keeps `GuiEmbyFeedGroup` because it also carries `target()`.

### D2. A generic `OpenGroups<K>` store and one `TreeGroupKind` trait

A new module `gui_library/tree_group.rs` (one file, no `mod.rs`) holds:

- `OpenGroups<K>`: `open(lib_idx) -> Option<&K>`, `set(lib_idx, Option<K>)`,
  `decided(lib_idx) -> bool`, `clear()`. `GuiClientState` holds one per tree in
  place of the two raw maps; `gui_settings/reset.rs` calls `clear()`; the Find
  sites (`find/emby.rs`, `find/other.rs`) call `set`.
- `trait TreeGroupKind`: `type Key` (with `id(&self) -> &str` and
  `from_id(String) -> Self` through a small `GroupKey` bound), `TARGET`
  (`GuiLaunchCollectionTarget`), `ROW_PREFIX`, `SAVED_PREFIX`,
  `store(gui) -> &mut OpenGroups<Key>`,
  `listing(app, lib_idx, &Key) -> Listing`, and `open(app, gui, lib_idx,
  Option<Key>)`. `Listing` is `Listed | Gone | Pending`.
- `entry(gui, lib_idx, destination)`: builds the launch entry from the open
  group's saved key; `restore(core, lib_idx, entry) -> bool`: the guard, the
  parse, the `listing` match, then `open`. `Pending` returns `false` (retry);
  `Gone` returns `true` and opens nothing; `Listed` runs `open` and returns
  `true`.
- `saved_key` and `row_key` codec functions over the two prefixes, and
  `single_key(keys)` for the "exactly one key, else no band" rule both trees
  share today.

The four differences map onto the trait: (1) is `listing` (the feed tree
returns `Listed` while its root listing has not landed; Podcasts returns
`Pending`), (2) stays in each Service's own gate, (3) is `open`, and (4) is a
parse step each Service runs before it calls the shared `restore`. The feed
tree's `names_moved_summary_band` and `is_feed_home_video_library` checks stay
in `launch/feed.rs` before the shared call.

*Alternative:* one `TreeGroup<K>` enum with `Incoming`. Rejected: no `Incoming`
group exists.

*Alternative:* make the feed tree retry like Podcasts. Rejected: that is an
observable change to when a saved folder opens, and nobody asked for it.

### D3. `PodcastRowKey` names the episode once

```
enum PodcastRowKey { Show(GuiPodcastEpisodeId), Recent(GuiPodcastEpisodeId) }
```

`Display` writes `podcast-show:{encoded}` or `podcast-recent:{encoded}` into one
buffer. `FromStr` strips the branch prefix and calls `GuiPodcastEpisodeId::decode`
once; no scan. The show is `episode.library_item_id()`, so the doubled show id
goes. A second type, `PodcastGroupKey(show_id)`, owns both forms of a band:
`row()` is `podcast-group:show:{show}` and `saved()` is `show:{show}`. Both
types live in `podcasts_projection/keys.rs`, so the key format is known in one
file. `keys::episode_of`, `episode_of_row`, `saved_row`, `show_episode`,
`recent_episode`, `group_row`, and `group_of` are replaced by these types; the
callers (`resolve.rs`, `find/other.rs`, `rows_in_view.rs`, `launch/picks.rs`,
`podcasts.rs`, `neutral.rs`, `neutral/summary.rs`) and `test_support.rs` use the
typed key and build no key string by hand.

The saved open-show form `show:{id}` and the Recent key keep their bytes, so a
saved open show and every Recent pick from the current build restore. The
episode row key changes shape, so a saved row pick from the current build does
not restore.

**Legacy keys are dropped (user decision).** `saved_row` and the raw
`GuiPodcastEpisodeId::decode(row)` fallback go. `saved_show` stops accepting a
raw show id (it accepts only `show:{id}`), and a saved set of any other size or
shape opens no band, as today. No `from_saved` function exists.

*Alternative:* keep the doubled key bytes. Rejected by the user: it keeps the
quadratic scan.

### D4. The GUI is the only writer of `detail_scope` (item 4, option A)

The `show_scope_present` block in the catalog commit
(`mbv-ui-model/src/audiobookshelf_browse/podcast.rs`) is deleted, with the core
test that asserts it. `commit_podcast_group_scope` keeps its vanish test
(`!show_listed && !show_catalog_pending`) and then commits the scope; its doc
comment no longer says the core already reset the scope. The `PodcastDetailScope`
docs say that the GUI commits it and the core only reads it. This follows the
one-way projection rule (`AGENTS.md`, Key Concepts: Projection) and the core
rule that `App` changes through intent methods.

A `Show(id)` scope that outlives its show would now fetch a show the catalog no
longer lists. No caller writes `Show`, so this is unreachable today;
`podcast_scope_required_shows` already reads only the committed value.

*Alternative (option B):* the core returns "scope was cleared". Rejected by the
user.

### D5. Art once per show; identity and key in one buffer

`row_art(...)` depends on `(app, layout, show source)`. `EpisodeRow` takes the
precomputed art in place of `show` for art, and `tree_rows` and the Recent
card compute it once per show id and clone it per row. `GuiPodcastEpisodeId`
gains `encode_parts(show: &str, episode: &str) -> String` that writes the length
prefix and both ids into one buffer sized once; `encode` calls it. The typed
key's `Display` writes the branch prefix and the encoded identity into one
buffer. The episode rows and the Recent card mint their keys without cloning the
ids first.

`recent_episodes` already filters before it sorts, so that trim needs no work.

### D6. Progress lookup without an owned key

`AudiobookshelfBrowseState.progress` is `HashMap<(String, String), _>`, so every
read allocates two `String`s. It becomes `HashMap<String, HashMap<String, _>>`
behind three methods on the state — `episode_progress(&str, &str)`,
`set_episode_progress(show, episode, progress)`, and
`has_episode_progress(&str, &str)` — and the writers in `mbv-client-core`
(`drains.rs`, `event_reconcile.rs`, `service.rs`, the test stubs) call them. No
caller reads the map directly afterwards.

*Alternative:* leave the tuple key and accept two allocations per row. Rejected:
the issue lists the lookup, and the nested map costs one hash per level.

### D7. The closed-band children stay in the frame; the answer is documented

`docs/architecture/performance.md` gets a short section: the frame carries every
episode row of every band because the window's filter and open nodes run over
the frame and the core cannot see the filter; `RowsInView` reports the ids the
window painted, so it never asks for a closed band's rows; a saved pick that
names a closed band's row resolves against the frame rows. The cost this leaves
(one build of every cached episode per frame) is what D5 trims.

## Risks / Trade-offs

- [One start after upgrade loses the saved episode pick and any dropped legacy
  open show] → Stated in the proposal and the `gui-client` delta; the library
  opens as one with no saved entry.
- [The shared restore hides a Service difference] → The four differences are
  named in Context and map to named trait members; the existing feed and Podcasts
  launch tests stay and must pass unchanged.
- [Removing the core reset leaves a `Show` scope on a missing show] →
  Unreachable (no writer); D4 records it.
- [The progress map change touches `mbv-ui-model` and `mbv-client-core`] → The
  methods keep the call sites one line each; `make test` for both crates is a
  done-when gate.
- [A cloned art value per row costs more than a recompute for tiny shows] →
  The value is a small frame struct; the clone replaces a cache lookup and a
  source build.

## Migration Plan

No file migration. The launch file keeps `version` 1 and every field name. A
saved key in a dropped form is ignored on restore and is not written again; the
next save writes the current form. Rollback is a revert: an older build reads
the current forms except the new episode row key, which it treats as a pick of
no episode.

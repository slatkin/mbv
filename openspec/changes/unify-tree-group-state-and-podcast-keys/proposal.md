# Proposal

## Why

The podcasts grouped tree (PR #1144) left four structural follow-ups (GitHub
issue #1145) and one performance follow-up (issue #1146). The Emby feed tree and
the Podcasts tree keep the same open-group lifecycle in two copies, so a fix in
one can miss the other. A Podcasts episode row key names its show twice and every
reader scans for it. The open show has two owners (the core and the GUI). The
tree frame builds the same episode art once per row.

Code read on 2026-12-21 shows that parts of the issues are already done or
stale:

- **Item 1 (one window store) is already landed.** `GuiClientState.incoming_windows`
  is one table with one getter and one setter, and the launch file field is
  `incoming_windows` with `feed_incoming_windows` kept as a serde alias. This
  change adds no work for it.
- **Item 2 is smaller than the issue says.** `GuiPodcastGroup` and the `Incoming`
  group variants are gone: Podcasts keeps `Option<String>` per library and the
  feed tree keeps `Option<GuiEmbyFeedGroup::Folder>`. The copies that remain are
  the open-group store and its getter, the restore guard, the launch entry
  codec, and the row-key codec.
- **#1146 Part A cannot be built as written.** The window's filter runs over the
  frame's rows and matches episode titles under closed bands; the core cannot
  see the filter text. Part A is skipped (user decision) and the answer is
  written down. `incoming_episodes` already filters before it sorts.

## What Changes

- **One open-group store and one launch codec for the two group trees** (item 2).
  A generic `OpenGroups<K>` store replaces `emby_feed_open_groups` and
  `podcast_open_groups` and their two getters. One shared entry builder, one
  restore guard ("the user's own open wins"), and one `prefix:{key}` codec serve
  both trees. A small per-Service trait keeps only what differs: the key type,
  the saved and row prefixes, how a saved group is checked against the landed
  listing, and how to open it.
- **One typed Podcasts row key** (item 3). `PodcastRowKey` has one `Display` and
  one `FromStr`. The episode is named once, so the parse strips the branch
  prefix and decodes once. `episode_of`, `episode_of_row`, `saved_row`, and the
  hand-built key in `test_support.rs` go away. One typed group key owns both the
  band's row-key form and its saved form.
- **BREAKING (saved state, once):** the legacy podcast keys are dropped (user
  decision). A saved Podcasts pick written by the current build (the show named
  twice), a saved pick that is a raw episode id from before the tree, and a
  saved open show that is a raw show id from the dropdown era no longer restore.
  The library opens with no episode picked and every show closed, which is how a
  library with no saved entry opens. The saved `show:{id}` open-show key and the
  Recent card key do not change.
- **One owner for the open show's scope** (item 4, option A, user decision). The
  core stops resetting `detail_scope` when a show vanishes from the catalog.
  `commit_podcast_group_scope` is the only writer, and the GUI keeps the one
  "show is listed / catalog is pending" test.
- **Podcasts tree frame trims** (#1146 Part B and the optional trims). One
  thumbnail is computed per show and cloned to its rows. The episode identity
  and the row key are written into one buffer. The per-row progress lookup stops
  allocating a `(String, String)` key.
- **Docs.** `docs/architecture/performance.md` records why a closed band's child
  rows stay in the frame (filter and `RowsInView`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-client`: adds one requirement. A saved Podcasts launch entry restores only
  the pick and the open show that the current build writes; an entry from before
  restores nothing for that library.

## Impact

- `crates/mbv-gui/src/gui_core/gui_library/`: `emby_feed.rs`, `podcasts.rs`,
  `podcasts_projection.rs`, `podcasts_projection/{keys,neutral,neutral/summary,resolve}.rs`,
  `launch/{feed,podcasts,picks}.rs`, `find/{emby,other}.rs`, a new shared tree
  group module, `test_support.rs`, and their tests.
- `crates/mbv-gui/src/gui_core/gui_client_state/state.rs` and
  `gui_core/gui_settings/reset.rs`: the two open-group fields become one store
  type.
- `crates/mbv-ui-model/src/audiobookshelf_browse/podcast.rs`: the scope reset in
  the catalog commit is removed, and the episode progress map gets a lookup that
  needs no owned key.
- `crates/mbv-client-core`: the progress map writers and the scope docs follow
  the model change.
- `docs/architecture/performance.md` and `docs/invariants/`.
- No new dependency. The launch file keeps `version` 1 and no field is renamed.

Noticed and left alone: `App::select_audiobookshelf_show_target` is the core's
only writer of `PodcastDetailScope::Show` and has no caller.

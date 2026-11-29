# Tasks

## 1. Config

- [ ] 1.1 In `crates/mbv-config`, add the per-type aggregation setting (`aggregate_libraries` default true, `aggregate_name` default none) to `Config`, parse it from `[library.<type>]` in `parse.rs`, and write it in `save.rs` only when it differs from the default. Verify with `make test PKG=mbv-config`: one test that an absent section yields the defaults, one that a set value round-trips through save and parse (guards the "Aggregation settings per collection type" requirement).

## 2. Membership in the core

- [ ] 2.1 In `mbv-client-core`, add a new module that groups the visible, eligible Emby libraries by collection type and builds the aggregate list (lead index, member indexes, label) after `hidden_libraries` and `feed_view_libraries` apply. Verify with `make test PKG=mbv-client-core`: tests for two members aggregate, one member is a no-op, hidden library excluded, feed-view library excluded, aggregation off keeps one per library.
- [ ] 2.2 Exclude libraries with no collection type, and clear the nav stacks of an affected destination when a runtime rebuild changes its membership. Verify with tests for a typeless pair staying separate and a hide edit dissolving an aggregate. Build the aggregate list where `libs` is built (`dispatch/library/load.rs`), and add the read model `aggregate_members(lead)` and `destination_of(lib_idx)`. Verify with a test that `destination_of` maps every member to its lead and a lone library to itself.
- [ ] 2.3 Make `tab_count`, tab-position mapping and tab cycling in `app/input.rs` and the nearby tab code skip non-lead members. Verify with a test that three Emby libraries with two aggregated give the expected count and that Audiobookshelf and Feeds positions do not collide.
- [ ] 2.4 Expose the aggregate label and lead-only tab list to Clients through the existing tab read (`shell_reads/browse.rs`), so a Client gets one entry per destination. Verify with a test that the read returns the aggregate name once and the member names never.

## 3. Music

- [ ] 3.1 Generalise `implicit_music_group` and `install_implicit_music_group_root` to build one group item per member (item ID = member library ID) for an aggregate, in a new sibling module so `dispatch/music.rs` stays under 800 lines. Verify with a test that two members give two group items whose IDs are the library IDs.
- [ ] 3.2 Make `is_implicit_group_levels` and `grouped_music_depth` treat an aggregate as album-only when `levels` holds `"group"`. Verify with a test that `["group","album"]` on an aggregate yields the album-only depth and on a non-aggregate keeps its depth.
- [ ] 3.3 Reset a saved group selection that names a non-member library to All (core selection state and GUI `library_groups`). Verify with a test that a stale ID falls back to All.

## 4. Other types

- [ ] 4.1 For an aggregate of a non-Music type, make the lead's root level the union of the checked members' root items: fan-out load per checked member, merge, sort by the current list sort. Verify with a test using mocked loads that two members' rows appear in one sorted list.
- [ ] 4.2 Make next-page loading go only to checked members that have unloaded rows. Verify with a test that an exhausted member is not asked again.
- [ ] 4.3 Add the checked-member selection state for non-Music aggregates, default All, in the core, with intent methods for the Clients. Verify with a test that checking one member narrows the union to that member.

## 5. Saved state and navigation

- [ ] 5.1 Key saved positions by the lead member's library ID. Make launch restore (`cw_library_tab.rs`) discard a saved ID that names a non-lead member. Store the sorted member library IDs with each saved Library position and launch snapshot of an aggregate, and restore only on a match; discard otherwise. Verify with tests for a saved non-lead ID resetting to defaults, match restores, mismatch discards without error, and a one-member destination restoring as before.
- [ ] 5.2 First, settle from Emby API docs and OSS clients (`ketch docs`, `ketch code`) how an item's own library ID is found, and record the answer in design.md D7. Then change the Go to library and Search activation target lookup to find the item's own library, then `destination_of`, and check only that member in the selector; remove the "first music library" lookup. Verify with a test for a track from the second of two music libraries (guards issue #1076).
- [ ] 5.3 Resolve play and enqueue routes from the item's own library inside an aggregate (`resolve_library_play_route`, `route_for_active_library_view`). Verify with tests for both scenarios of the routing requirement.
- [ ] 5.4 Update `docs/invariants/` only if a queue or progress rule changes; otherwise record in the commit that none did. Verify by `rg` that no invariant text names tab index equal to library index.

## 6. GUI Client

- [ ] 6.1 Build the GUI tab frames (`gui_library/section.rs`) and the Mini destination dropdown from the lead-only tab list. Verify with a core-thread test that one frame with the aggregate name is produced.
- [ ] 6.2 Add the `EmbyLibraries(lead)` collection target and its noun, and feed the Collection dropdown the member libraries for non-Music aggregates; Music aggregates already read groups from D4. Verify with a GUI test that the dropdown lists the members and All, and that a checked set narrows the list.
- [ ] 6.3 Run `make checks PKG=mbv-gui` and `make test PKG=mbv-gui`; fix any red gate.

## 7. TUI Client

- [ ] 7.1 Build the TUI tab strip (`tui/tab_strip.rs`) and chrome panels (`chrome_panels.rs`) from the lead-only tab list. Verify with a TUI test that the strip shows the aggregate name once.
- [ ] 7.2 Show member libraries as the selector pills for aggregates of every type, using the core selection state from 4.3 and the group state from 3.1. Verify with a TUI test that pills list the members and that selecting one narrows the list.
- [ ] 7.3 Run `make checks PKG=mbv-tui` and `make test PKG=mbv-tui`; fix any red gate.

## 8. Docs and integration

- [ ] 8.1 Add *Aggregate destination* and *Member library* to `CONTEXT.md` with *Avoid* lines, and extend the *Collection dropdown* entry. Verify by reading the entries against the spec's words.
- [ ] 8.2 Run `make format`, `make checks`, `make test`, and `make check-code-file-lines` over the workspace; fix every red gate.

## Workflow follow-up

- Sync the delta specs into `openspec/specs/` and archive the change only when the user approves the PR for merge, as the last commit before the merge.

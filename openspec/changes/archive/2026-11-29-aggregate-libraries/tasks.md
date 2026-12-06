# Tasks

**Guard: the TUI is out of scope.** No task touches `crates/mbv-tui/`, and no task adds or edits a TUI test. A core change must leave TUI behaviour identical: new core intents are inert unless the GUI calls them. The one approved exception is task 4.1: the core navigation target becomes the item's own library, so the TUI also lands on the correct tab. No other TUI-visible change is allowed. If a task seems to need a TUI change, stop and report it; do not make it.

## 1. Config

- [x] 1.1 In `crates/mbv-config`, add the per-type aggregation setting (`aggregate_libraries` default true, `aggregate_name` default none) to `Config`, parse it from `[library.<type>]` in `parse.rs`, and write it in `save.rs` only when it differs from the default. Verify with `make test PKG=mbv-config`: an absent section yields the defaults, and a set value round-trips through save and parse.

## 2. GUI destination mapping

- [x] 2.1 In `mbv-gui`, add a new module that builds the destination list from the core's library catalog and the config: group by collection type after `hidden_libraries`, exclude `feed_view_libraries` and typeless libraries, aggregate when two or more members remain and the type's setting is on. Provide `members(lead)` and `destination_of(lib_idx)`. Verify with `make test PKG=mbv-gui`: two members aggregate, one is a no-op, hidden and feed-view and typeless libraries are excluded, aggregation off keeps one per library.
- [x] 2.2 Build `gui_library_tabs()` and the Mini destination dropdown rows from the destination list, so an aggregate has one frame labelled with its name at the first member's position. Verify with a core-thread test that one frame with the aggregate name is produced and positions stay count-aware.
- [x] 2.3 Clear an aggregate's per-destination GUI state when its member set changes at runtime. Verify with a test that hiding one of two members reverts to a single-library destination with no member selector.

## 3. Music aggregate

- [x] 3.1 In `mbv-client-core`, add a Client-neutral intent that sets one library's music shape to album-only, ignoring a `"group"` level in `levels`. Verify with a core test that the library is a grouped music library with the album-only depth, and that an unset library keeps its configured shape.
- [x] 3.2 Add the aggregate Music collection site: it lists the members (library ID and name) where `GuiMusicCollectionSite` lists groups, and the projection unions the checked members' loaded albums and artists. Verify with a GUI test that the dropdown lists the members and All, and that a checked set narrows the list to those members' albums.
- [x] 3.3 Open every checked member through the existing library-open intents when the selection changes. Verify with a test that checking a member starts its load once.

## 4. Navigation and routing

- [x] 4.1 First settle, from Emby API documentation and OSS clients (`ketch docs`, `ketch code`), how an item's own library ID is found, and record the answer in design.md D6. Then change the core navigation target lookup (`navigation.rs`) to the item's own library and remove the "first library of the type" lookup. Verify with a core test for a track whose library is the second of two music libraries (guards issue #1076).
- [x] 4.2 Map the navigation target through `destination_of` in the GUI and check only the item's member in the selector. Verify with a GUI test that the aggregate destination opens with one checked member.
- [x] 4.3 Resolve play and enqueue routes from the item's own library for items from an aggregate destination (`resolve_library_play_route`, `route_for_active_library_view`). Verify with tests for both scenarios of the routing requirement.

## 5. Other types

- [x] 5.1 Add the `EmbyLibraries(lead)` collection target and noun, and the checked-member selection state (default All) for Movies, TV shows and home videos aggregates. Verify with a GUI test that the dropdown lists the members and that checking one narrows the list.
- [x] 5.2 Merge the checked members' root rows in the destination projection and sort them by the current list sort; load next pages only for checked members that have unloaded rows. Verify with tests using mocked loads: two members' rows in one sorted list, and an exhausted member not asked again.
- [x] 5.3 Make TV Latest and Upcoming show the union of the checked members' shelves. Verify with a test that two members' Latest rows appear in one list.

## 6. Launch state

- [x] 6.1 Name an aggregate destination in the GUI launch file by its lead member's library ID; discard a saved ID that names a non-lead member, and reset a saved selection that names a non-member to All. Verify with tests for a non-lead ID opening defaults, a stale selection falling back to All, and a one-library destination restoring as before.

## 7. Docs and gates

- [x] 7.1 Add *Aggregate destination* and *Member library* to `CONTEXT.md` with *Avoid* lines and extend the *Collection dropdown* entry. Verify by reading the entries against the spec's words.
- [x] 7.2 Verify `git diff main --stat` lists no path under `crates/mbv-tui/`, and that `make test PKG=mbv-tui` passes with no TUI test changed.
- [x] 7.3 Run `make format`, `make checks`, `make test` and `make check-code-file-lines`; fix every red gate.

## Workflow follow-up

- Sync the delta specs into `openspec/specs/` and archive the change only when the user approves the PR for merge, as the last commit before the merge.

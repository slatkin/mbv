# Tasks

Read `proposal.md`, `design.md`, and every spec under `specs/` before a task. Design sections are
cited as D1 to D13. Run `make format` and `make checks PKG=<package>` for each Rust change. A test
names the contract it owns (`docs/invariants/14-test-ownership.md`); add no test that another test
already covers.

## 1. Configuration

- [ ] 1.1 Add `Service::Filesystem` to `mbv_config::Service` after `Subsonic` in `Service::ALL`, so that `[services]` reads and writes `filesystem` (D2). Verify with one `mbv-config` test: a config with no `filesystem` key reads it as enabled, and a save writes it after `subsonic`.
- [ ] 1.2 Add `FilesystemSettings { folders, revision, music }` and read `[filesystem]` (`folders`, `revision`) and `[filesystem.music]` (`levels`, `aggregate_libraries` default on, `aggregate_name` default `Filesystem`) with the `[subsonic.music]` helpers (D2). A relative path or non-text entry is logged by name and skipped. Verify with `#[case]` tests for: folders in order, a relative path skipped, defaults when absent.
- [ ] 1.3 Add the save of `[filesystem]` and `[filesystem.music]`: `folders` and `revision` are written in one save, and unknown keys are kept (D2). Verify with one round-trip test that keeps an unknown key.

## 2. The `mbv-filesystem` crate

- [ ] 2.1 Create `crates/mbv-filesystem/` (workspace member and default member) with `FilesystemError` (`NotFound`, `PermissionDenied`, `NotADirectory`, `Io(io::ErrorKind)`) and add `lofty = "0.26.0"` (default features) as its dependency (D1). Verify `make checks PKG=mbv-filesystem` passes.
- [ ] 2.2 Implement `list_folder` (skip dot names, follow symlinks, no recursion) and `is_audio` (`lofty::file::FileType::from_path`) (D1). Verify with tests on a temporary directory: a dot entry is skipped, a `.cue` and a `.jpg` are not audio, a `.flac` is.
- [ ] 2.3 Implement `read_track` for title, artist, album, disc, track number, and duration, with the path facts on a read failure (D1, spec `filesystem-music-library` *Track facts come from the file tags*). Verify with a test that a file with no readable tags gives its file stem as title. Use small tagged fixture files written by `lofty` in the test setup, not binary files in the repository.
- [ ] 2.4 Implement `album_cover`: the `cover`, `folder`, `front` image stems in that order, any letter case, `jpg`/`jpeg`/`png`; then the embedded picture of the first track (`CoverFront` first) (D1). Verify with `#[case]` tests: `Cover.JPG` wins over an embedded picture; embedded only; neither.
- [ ] 2.5 Implement the `music` module: folder-view mapping to neutral Music rows with `levels`, the no-sub-folder group rule, disc sub-folders, and track order (disc, then track number, then unnumbered tracks in file name order), copying the Subsonic shape rules (D1). Verify with tests for the album-only shape, the group shape, a multi-disc album, and the order of unnumbered tracks.
- [ ] 2.6 Implement `audio_content_type` and `this_machine` (MD5 of `/etc/machine-id` text plus `mbv-filesystem`, hostname fallback, `md-5` from the workspace) with the machine-id path injected for the test (D1). Verify with one test that the same input text gives the same id and that the id is not the raw machine-id text.
- [ ] 2.7 Implement `play_target(item, this_machine)` returning `File`, `Url`, or `None` (D6). This task depends on task 3.2 for the item type; do it after 3.2. Verify with `#[case]` tests: origin match with a readable file gives `File`; origin match with an unreadable file and a share gives `Url`; another origin with a share gives `Url`; another origin with no share gives `None`.

## 3. Service kind, queue item, and ctrl transport

- [ ] 3.1 Add `ServiceKind::Filesystem` to `mbv_queue::ServiceKind` (D3). This leaves the workspace unbuildable until task 3.3 fills every exhaustive match.
- [ ] 3.2 Add `crates/mbv-queue/src/filesystem.rs` with `FilesystemQueueItem` and `FilesystemShare` (hand-written `Debug` that redacts the token), `QueueItem::Filesystem(Box<..>)`, `QueueItemKind::Filesystem`, and `QueueItemContentId::Filesystem { origin, library, path }`, serde tag `"Filesystem"`; audio, music, requires `ServiceKind::Filesystem`, no position (D5). Verify with one serde round-trip test and one test that the `Debug` text of a shared item holds no token.
- [ ] 3.3 Fill every exhaustive match on `ServiceKind` and `QueueItem` across the workspace with an explicit Filesystem arm and no wildcard; `resume_source` is `Beginning` (D3, D5). Verify `make checks` passes for the whole workspace. This task restores the build that 3.1 broke.
- [ ] 3.4 Add `CTRL_CAP_FILESYSTEM_QUEUE = "filesystem-queue"` to `CtrlHello::current()` beside `subsonic-queue`, gate the Filesystem slot in queue state and the rejection of a submitted Filesystem item on it, following `docs/recipes.md` *Add a ctrl protocol variant*, and re-bless the `protocol/ctrl/v10/` fixtures (D8). Verify with the tests of spec `ctrl-protocol` *Filesystem item transport is additively negotiated*: an older peer gets the slot omitted, and its submitted item is rejected.

## 4. Admission and Owner playback

- [ ] 4.1 Add the Filesystem field to the `daemon_admits` params struct and the Filesystem reason to `missing_service_reason`, both through `play_target` (D6). Verify with tests: packaged `mbvd` admits a shared item with no Queue credential; a remote owner rejects an unshared item from another origin with a reason that names Filesystem.
- [ ] 4.2 Add the Filesystem arm to `prepare_source` in `mbv-player`: file path or share URL, start 0; `None` is a load failure with the item name on the existing failed-load path (D6, spec `filesystem-playback` *A failed fetch of a shared track is reported*). Verify with one test that a `None` target reports the item by name and loads nothing else on an explicit play.
- [ ] 4.3 Make the Emby Session load refuse a Filesystem item through its existing non-Emby arm, with a reason that names Filesystem (D6). Verify with one test in the existing Emby Session load test family.

## 5. The share registry and listener

- [ ] 5.1 Add `tiny_http = "0.12.0"` (no features) to `mbv-daemon` and create `crates/mbv-daemon/src/filesystem_share.rs` with `ShareRegistry`, constructed only for `DaemonRole::Local` (D7). Verify `make checks PKG=mbv-daemon` passes and the packaged role holds no registry.
- [ ] 5.2 Implement `ShareRegistry::share`: the inside-a-current-folder check on canonical paths, the regular-audio-file and readable checks, token reuse for a path already shared, and 16-byte `rand::rng()` hex tokens (D7). Verify with `#[case]` tests: a path outside every folder, a `..` escape, and a symlink out of the folder are refused; a second share of one path returns the same URL.
- [ ] 5.3 Implement `ShareListener` on `tiny_http`, bound on the given IP at port 0: `GET` and `HEAD` on `/fs/<32 hex>` only, 404 for anything else, `Content-Type` from `audio_content_type`, `Accept-Ranges`, single-range 206 with `Content-Range`, 416 for an unsatisfiable range, full 200 for a multi-range request; no path is built from the request (D7). Verify with tests against a listener on `127.0.0.1` with a mocked registry: a range answers 206 with that range; an unknown token answers 404 with no body bytes; a non-token path answers 404.
- [ ] 5.4 Implement `ShareRegistry::apply(folders, enabled)` and Owner-exit drop: end the tokens of removed folders, and close all listeners and end all tokens when no folder remains or the Service is disabled; no listener is bound before the first share (D7). Verify with tests: after a folder removal its token answers 404; after `apply` with no folder no listener is open; a fresh registry has no listener.
- [ ] 5.5 Make share and request logging print counts, addresses, methods, statuses, and byte counts only, never a token, URL, or request path (D7). Verify with one test that captures the share log line and finds no token in it.

## 6. The share ctrl command

- [ ] 6.1 Add `CTRL_CAP_FILESYSTEM_SHARE`, advertised only by the Local role on a Unix connection; add `CtrlCmd::ShareFilesystemTracks { op, addr, tracks }`, `CtrlEvent::FilesystemTracksShared`, and `CtrlEvent::FilesystemShareRejected` per the recipe, and re-bless the fixtures (D8). Verify with tests: the TCP hello of the Owner and the hello of packaged `mbvd` omit `filesystem-share`.
- [ ] 6.2 Dispatch `ShareFilesystemTracks` in the Owner to `ShareRegistry::share`: all-or-nothing answer in request order, `CommandRejected` on a TCP connection (D8). Verify with tests: a TCP request is rejected and binds no listener; one refused track rejects the request and keeps no token of it.
- [ ] 6.3 Accept `ApplyServiceSetup { kind: Filesystem }` on the Owner's Unix socket, reread `[filesystem]` and the enabled flag, and call `ShareRegistry::apply`; packaged `mbvd` answers `UnsupportedService` (D8, spec `ctrl-protocol` *Packaged owner-service reconciliation is local-only*). Verify with the two tests of that requirement's Filesystem scenarios.

## 7. The Client Service runtime, Settings page, and folder picker

- [ ] 7.1 Add `filesystem_runtime` to `App` with state, generation, and `FolderStatus` list; start it after the first frame with one off-frame `metadata` read for each folder; derive the Service state per spec `filesystem-service` (D3). Verify with `#[case]` tests on mocked folder reads: no folder is Not configured; one of two readable is Ready; none readable is Unavailable.
- [ ] 7.2 Wire enablement: `set_service_enabled(Service::Filesystem, ..)` starts or stops the runtime and sends `ApplyServiceSetup { kind: Filesystem, revision }` to the local Owner; `should_open_services` counts an enabled Filesystem with a folder (D3). Verify with tests for the start rule scenario *Only Filesystem folders are set up* and for the ctrl message on disable.
- [ ] 7.3 Add `pick_folder` to `mbv-desktop` through the workspace zbus 5.19.0 (`FileChooser.OpenFile` with `directory` and `modal`, wait for `Response`, decode the `file://` URI with `percent-encoding`) and the `PortalError` type (D9). Verify with unit tests of the response mapping (0 with a URI, 1, 2) and the URI decode; the D-Bus call itself is not tested live.
- [ ] 7.4 Add the folder add and remove intents to the core: duplicate drop, save with `revision` raised, generation raised, folder reread, `ApplyServiceSetup` sent, and Home for a removed selected tab (D3). Verify with tests for the duplicate pick, the cancel (no change), and the removed selected folder normalizing to Home.
- [ ] 7.5 Add the Filesystem page to the GUI Settings: the sidebar child between Subsonic and Feeds, the Sources overview row with state and Enable toggle, the folder list with readable state and Remove, the Add action calling `pick_folder` off the frame with a failure toast on `PortalError`, the Library layout pick that writes `[filesystem.music]` at once, and the inactive paint while disabled (spec `gui-settings-screen` and `service-enablement` deltas). Verify with GUI core tests for the sidebar order and for the disabled page refusing Add; add no style test.
- [ ] 7.6 Update `CONTEXT.md` (*Service* six kinds; new *Filesystem Service*, *Filesystem library*, *Shared track*; *Owner admission* and *Content identity* gain the Filesystem rule) and the Settings part of `docs/architecture/gui-client.md`, then run `make docs-links` (D12). Verify `make docs-links` passes.

## 8. The Filesystem Music destination

- [ ] 8.1 Add `TabSelection::FilesystemLibrary(usize)` after the Subsonic libraries, the panel key `LibraryKey::Service { service: Filesystem, kind: Music }`, launch restore through `TabIdentity::ServiceLibrary`, and the stale-folder normalization to Home (D4, spec `service-browse-dispatch` delta). Verify with the existing mixed-tab-strip test family extended by one Filesystem case and one test that a stored unreadable folder restores Home.
- [ ] 8.2 Connect browse: off-frame folder reads through `mbv-filesystem`, the `levels` shape, the artist fill through `fetch_bounded` with `MAX_LEVEL_ALBUM_LISTINGS`, and refresh that keeps held content until the reread lands (D4). Verify with tests: an artist resolves from four of five tracks; a failed album read keeps the fallback artist; a failed refresh keeps the held content.
- [ ] 8.3 Add the Filesystem Music destination mapping for aggregation from `[filesystem.music]`; no mapping mixes Services (D4). Verify with `#[case]` tests: two folders aggregate under `Filesystem`; aggregation off gives two destinations; a Subsonic and a Filesystem library stay two.
- [ ] 8.4 Add `ImageSource::File` and `ImageSource::EmbeddedPicture` to `mbv-images` with the `fs:<path>:<size>` cache key, the album row and Hero art through `album_cover`, the miss recorded until reread, and queue-row art only for items whose origin is this machine (D4). Verify with one test that an item of another origin asks for no image.
- [ ] 8.5 Show the text title in the Library list header for a Filesystem destination through the Home branch (D4). Verify with one GUI core test that the header model for a Filesystem destination carries its name and no Service mark.
- [ ] 8.6 Add the Filesystem arm to `App::play_music` and `App::enqueue_music`: list albums with one disc level, read facts, build items with `origin: this_machine()` and no share, submit through `replace_queue_on_owner` and `append_on_owner`, route by folder name (D11). Verify with tests: play of an album replaces the queue in disc and track order; a routed folder goes to the route's endpoint.
- [ ] 8.7 Add Find in Library for a Filesystem item from `library`, `path`, and `levels`, landing through `GuiLibraryCommand::MusicOpenInView`, with the library-error feedback for another origin or a missing folder (D4, spec `item-library-navigation` delta). Verify with tests for the landing, the removed folder, and the other-origin item.

## 9. Share before send and Cast

- [ ] 9.1 Expose `local_ip()` on the `mbv-remote-player` link (TCP `local_addr` IP; loopback for a Unix endpoint) (D10). Verify with one test on a loopback TCP pair.
- [ ] 9.2 Add `App::share_filesystem_items` and call it before the Queue credential step in `queue_op`, the cold start of a queue play, and the Queue handoff path, only when the target is not the local Owner (D10). On a rejection, a missing `filesystem-share`, or a timeout it sends nothing and flashes the failure with the track name. Verify with tests: a play to a peer sends shared items; a handoff replacement carries shares; a refused share sends nothing to the peer; an edit to the local Owner sends no share request.
- [ ] 9.3 Expose the local address of the Cast connection in `mbv-cast`. Add the registry to `DaemonOwnerContext` and a Filesystem share result to `CastResolveContext`. In `dispatch_cast_load` and `spawn_handoff_resolve`, on the loop before the resolve thread starts, resolve the item with `play_target`: share a `File` target through the Owner's registry on the Cast IP, keep a `Url` target as it is, and record `None` as a refusal. The Filesystem arm of `prepare_cast_source` maps the result to the URL with `audio_content_type(extension)`, or to uncastable (D10, spec `cast-media-dispatch` delta). Verify with tests: a slot whose file is on this machine yields a new share URL and content type; a slot shared from another machine yields its own share URL and binds no listener; a removed folder yields uncastable.
- [ ] 9.4 Write ADR 0053, *The Owner serves Filesystem tracks for playback only* (D12), after reading `docs/adr/README.md`, and update `docs/recipes.md` where a recipe lists Service kinds. Verify `make docs-links` passes.

## 10. Integration check

- [ ] 10.1 Run `make checks`, `make test`, and `make format-check` for the whole workspace and fix every failure. Verify all three pass.

## Workflow follow-up

- Sync the deltas into `openspec/specs/` and archive the change only when the user approves the PR for merge, as the last commit before the merge.

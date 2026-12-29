# Tasks

Read `docs/recipes.md` (*Add a ctrl protocol variant*) before groups 1 and 2. Groups 3 to 5 can
leave the workspace unbuildable until group 6 is done; each task names the package that must build.

## 1. Protocol vocabulary (design D5, D9)

- [x] 1.1 In `mbv-ctrl`, add `CtrlCmd::FollowRemoteOwner { endpoint: Option<String> }` with its pinned wire tag, its arms in `requires_owner` (`OwnerGate::Any`) and `mutates_owner_queue` (`false`), the constants `CTRL_CAP_REMOTE_FOLLOW` (`remote-follow`) and `CTRL_CAP_PLAYBACK_FOLLOWER` (`playback-follower`) with doc comments and re-exports, and the `CtrlHello` builders `with_remote_follow` and `with_playback_follower`. Add the command to the pinned-tag and round-trip table in `tests/ctrl/wire.rs`. Verify with `make test PKG=mbv-ctrl` (the conformance test can fail until 1.2).
- [x] 1.2 Add the command fixture and a `playback-follower` hello fixture under `protocol/ctrl/v10/fixtures/`, regenerate the schemas with `MBV_PROTOCOL_BLESS=1 cargo nextest run -p mbv-ctrl conformance`, and review the diff: only additions are correct. Verify with `make test PKG=mbv-ctrl`.

## 2. The follower role on the Player owner (design D9)

- [x] 2.1 In `mbv-daemon`, move the admission code of `core_ctrl_spawn.rs` (`AdmissionOutcome`, `send_admission_refusal`, `owner_action_refused_over_tcp`, `restricted_command_rejection`) into a child module `core_ctrl_spawn/admission.rs` with no behavior change. Verify with `make test PKG=mbv-daemon`.
- [x] 2.2 Add `CtrlConnectionRole::Follower`, select it in `connection_role_from_hello` from `playback-follower`, and reject a Hello that also claims an admin capability. In `restricted_command_rejection`, allow only `PlayerCmd`, `Stop`, and a `PlaybackIntent` whose action is not `Play`. Add one `#[case]` table for the contract *a follower sends transport commands and nothing else* (one accepted command, one rejected queue edit). Verify with `make test PKG=mbv-daemon`.
- [x] 2.3 In `CtrlClients`, make `notify_last_client_gone` and the release of `Ctrl` authority ignore followers, and add `has_status_reader` (a Client or a follower) for `spawn_status_broadcast` in `run.rs`. `has_driver` does not change. Add tests in `ctrl/tests.rs` for the contracts *the last Client's exit is reported while a follower stays* and *a follower never takes the one Client place*. Verify with `make test PKG=mbv-daemon`.
- [x] 2.4 In `mbv-remote-player`, add `HandshakeRole::Follower` and `RemotePlayer::connect_follower(&DaemonEndpoint)`. It sends the plain Client hello with the queue-transport capabilities plus `playback-follower`, and no window claim. Verify with a test on the in-memory stream pair for the contract *the follower hello claims `playback-follower` and no window capability*, and `make test PKG=mbv-remote-player`.

## 3. The follow command on the local Owner (design D5)

- [x] 3.1 In `mbv-daemon`, add `follow_remote: Box<dyn Fn(Option<String>) + Send>` to `LocalOutputHooks`, its `Debug` field, and a field on `DaemonLoop`. Advertise `remote-follow` through `DaemonHelloCaps` only when the Local hooks exist. Put the new code in a child module and keep `run.rs` under 800 lines. Verify with `make checks PKG=mbv-daemon`.
- [x] 3.2 Handle `FollowRemoteOwner` in the event loop before `dispatch_ctrl_command`: call the hook for a local connection, ignore the command from a TCP connection, and give `dispatch_ctrl_command` a documented no-op arm. Add one test for the contract *only a local connection changes what the Owner follows* (local and TCP cases). Verify with `make test PKG=mbv-daemon`.

## 4. The publisher (design D2, D3, D4)

- [x] 4.1 In `mbv-desktop`, replace `client_publishes` with `remote_publishes(remote: Option<&PlayerStatus>, local: &PlayerStatus)` in `mpris/rule.rs`, and replace the `publishing_rule` case table with cases for: no link, remote stopped, remote paused with local paused, remote playing with local playing. Verify with `make test PKG=mbv-desktop`.
- [x] 4.2 Replace `start`, `rebind`, `start_owner`, `MprisHandle`, the `disconnected` closure, and `instance_name` with one `start_publisher(PublisherConfig)` that takes the bus name and the `status`, `send`, `publish`, and `art` closures. Export the names `org.mpris.MediaPlayer2.mbv` and `org.mpris.MediaPlayer2.mbv.remote` as constants. `tick.rs` and `metadata.rs` read the path from `art` and build the `file://` URI, with `tick.rs` calling `art` only when `status.active && !status.title.is_empty()` (matching `metadata.rs`) so a stopped player never resolves or fetches artwork. Remove `resolve_art_url`, drop the now-unused `mbv-images` dependency from `crates/mbv-desktop/Cargo.toml`, and move its regression test to task 5.2. Update the module comments. Verify with `make checks PKG=mbv-desktop`.

## 5. The Owner's link, art, and second player (design D7, D8)

- [x] 5.1 In `mbv-player`, add `PlayerArtworkHandle::cached_path_for_item(&QueueItem) -> Option<PathBuf>`, and derive the cache key of each Service in one private function that `fetch_for_item` also uses. In `mbv-daemon`, give `DaemonArtworkHandle` a public read of the active `QueueItem` with no start-slot fallback, and pass-through methods for `cached_path_for_item` and `fetch_for_item`. Verify with `make checks PKG=mbv-daemon`.
- [x] 5.2 Add `crates/mbv-owner/src/art_resolver.rs` with the order and the one-fetch-per-item rule of design D8, and add the path dependencies `mbv-queue` and `mbv-images` to `crates/mbv-owner/Cargo.toml` so it uses the shared Emby card/landscape cache-key builders. Inject the cache lookup and the fetch as closures. Add tests for the contracts *a new item never answers the previous item's art*, *a failed fetch is not repeated for the same item*, and the moved regression *a Movie cached only under its landscape key resolves*. Verify with `make test PKG=mbv-owner`.
- [x] 5.3 Add `crates/mbv-owner/src/remote_follow.rs` with the thread of design D7, and add the path dependency `mbv-remote-player` in `crates/mbv-owner/Cargo.toml`. Keep the state change and the retry schedule in pure functions. Accept only `DaemonEndpoint::Tcp(_)`; `Local`, `Unix`, and text that does not parse mean no target. Drain the event receiver while linked. Add tests for the contracts *the same endpoint keeps the link*, *a different endpoint or none drops it*, and *the retry wait doubles to 30 seconds and resets after a link*. No test uses a socket or a sleep. Verify with `make test PKG=mbv-owner`.
- [x] 5.4 In `local_daemon.rs`, supply the `follow_remote` hook and start both publishers from `owner_player_ready_hook`: local playback with `publish` always true, and the followed player with `remote_publishes`. Each has its own `ArtResolver`. Verify with `make checks PKG=mbv-owner`, and with `cargo tree -p mbv-owner` that no Client crate and no GUI toolkit is present.

## 6. The Client reports and stops publishing (design D6)

- [x] 6.1 In `mbv-client-core`, remove `App::mpris`, `start_mpris`, `rebind_mpris_to_current_player`, `mpris_publish_rule`, and their comments. Keep the `mbv-desktop` dependency, which `owner_link/start.rs` uses. Verify that `rg -i mpris crates/mbv-client-core/src` shows no MPRIS code.
- [x] 6.2 Add `App::report_followed_owner`, which sends `FollowRemoteOwner` on `local_owner_link` when that link supports `remote-follow`. Call it from `attach_remote_owner` and from the reattach in `session/connect.rs` with the remote endpoint. Verify with `make checks PKG=mbv-client-core`.
- [x] 6.3 Add the `RemoteExit` argument to `restore_local_mode` and `finish_local_mode`. Pass `Lost` from the three callers in `player_event.rs` and `Left` from every other caller. Report none only for `Left`. Keep `switch.rs` under 800 lines. Add one test module on the existing link stubs for the contracts *a connect reports the endpoint on the home link*, *a disconnect by the user reports none*, *a lost connection reports nothing*, and *teardown reports nothing*. Verify with `make test PKG=mbv-client-core`.

## 7. Documents (design D10)

- [x] 7.1 Add the *Followed owner* and *Follower* terms to `CONTEXT.md`, and state in *Direct remote control* that the local Owner follows the connected Player owner for MPRIS only. Verify with `make docs-links`.
- [x] 7.2 Read `docs/adr/README.md`, then amend ADR 0044 with the three added crates (`mbv-remote-player`, `mbv-queue`, `mbv-images`) and the reason. Update the MPRIS statements in `docs/invariants/40-*.md` and `docs/invariants/41-*.md`, and the MPRIS comments in `crates/mbv-daemon/src/lib.rs`, `crates/mbv-client-core/src/app/owner_link.rs`, `crates/mbv-config/src/image_cache.rs`, and `crates/mbv-ctrl/src/player.rs`. Verify with `make docs-links` and with `rg "instance<pid>|client_publishes|resolve_art_url" crates docs CONTEXT.md`, which must find nothing.

## 8. Integration

- [x] 8.1 Run `make format`, `make checks`, `make checks PKG=mbv-gui`, `make checks PKG=mbvd`, `make test`, and `make check-code-file-lines`, and fix every failure.

## Workflow follow-up

- At archive, change the Purpose of `local-owner-mpris` in the main spec: the local Owner publishes both local playback and the followed Player owner, and no Client publishes.

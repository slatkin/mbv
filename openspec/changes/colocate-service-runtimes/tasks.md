# Tasks

Read `proposal.md` and `design.md` before a task. Design sections are cited as D1 to D9. Paths are
under `crates/mbv-client-core/src/app/` unless they start with `crates/` or `docs/`.

- This is a refactor. Change no behaviour, no log event, and no toast text. Keep each doc comment with
  the item it describes, and correct the links in it that name a moved item.
- A moved field loses its Service prefix (D1). D3 gives the Emby names.
- "The slots" of a Service means each slot that `ServiceSetup` holds for it when the task starts. If
  `collapse-service-setup-lifecycle` already removed a slot or a closure, there is nothing to move (D7).
- Run `make format` after each Rust change. Unless a task says that it leaves the build broken, its
  proof is `make checks PKG=<package>` and `make test PKG=<package>` for the packages it names.
- Add no test other than the ones that a task names (D9).

## 1. Secrets keyed by `mbv_config::Service`

- [ ] 1.1 In `crates/mbv-config/src/types_paths.rs`, add `impl From<mbv_queue::ServiceKind> for Service`. In `credentials.rs`, make every per-Service secret function take a `Service`, name the file from `Service::key()`, and add the private `secret_field(Service)` (`password` for OPDS, `token` for the others). Add `save_service_secret_at(service, secret, path)` and `clear_service_secret_at(path)`, whose errors name the path (D6). Update the Emby, Audiobookshelf, and Subsonic lifecycle modules and the crate's own tests. Leave the OPDS functions for 1.2. This breaks the other crates until 1.4. Verify: `make test PKG=mbv-config` passes.
- [ ] 1.2 Delete `OpdsSecret`, `opds_secret_path`, `save_opds_secret`, `load_opds_secret`, `clear_opds_secret_result`, and their `_at` bodies. Fold `save_opds_setup_at` and `remove_opds_setup_at` into `save_opds_setup` and `remove_opds_setup` over the `Service::Opds` functions. Correct the comments that say OPDS cannot use the per-Service path (D6). Extend `an_opds_save_keeps_the_password_in_a_0600_secret_file` to assert that the file body is `{"password":"opds-pw"}` (D9). Verify: `make test PKG=mbv-config` passes, and `rg "opds_secret|OpdsSecret" crates/mbv-config/src` finds nothing.
- [ ] 1.3 In `service_lifecycle.rs`, add `service_transaction(service, operation)` and use it in the Audiobookshelf, Subsonic, and OPDS lifecycle modules. Delete `audiobookshelf_transaction` and `subsonic_transaction`, and point the two tests that call them at the new function (D6). Verify: `make checks PKG=mbv-config` and `make test PKG=mbv-config` pass.
- [ ] 1.4 Update every caller outside `mbv-config` to name `mbv_config::Service`: `mbv-client-core`, `mbv-daemon`, `mbvd`, `mbv-gui`, `mbv-emby`, `mbv-audiobookshelf`, and `crates/mbv-core/examples/cast_spike.rs`. Use `Service::from(kind)` only in `with_secret` (`queue_credentials.rs`). Use `load_service_secret(Service::Opds)` and `service_secret_saved(Service::Opds)` for OPDS. Remove the `mbv-queue` dev-dependency from `crates/mbv-emby/Cargo.toml` and `crates/mbv-core/Cargo.toml`. This restores the build that 1.1 broke. Verify: `make checks` passes, `make test` passes for each crate named here, and `rg "opds_secret" crates` finds nothing.
- [ ] 1.5 Rename `ServiceKind::secret_name` to `key` in `crates/mbv-queue/src/kinds.rs`, keep its three values, and rewrite its doc comment: it is the stable name in saved keys. Update its two GUI callers, `gui_library/tabs.rs` and `gui_library/library_icon.rs` (D6). Verify: `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` pass, and `rg secret_name crates` finds nothing.

## 2. The services module and Snapcast

- [ ] 2.1 Create `state/services.rs` with its module doc (D1). Move `SetupGate`, `initial_service_state`, `startup_disconnect_state`, and their unit tests to `state/services/setup_gate.rs`, and move `StartupRequest` from `state/service_setup.rs` to `services.rs`. The `*Runtime` types stay in `state/service_runtime.rs` for now. Verify for `mbv-client-core`.
- [ ] 2.2 Move `SnapcastRuntime` to `state/services/snapcast.rs` as `SnapcastService`, with the Snapcast slots in `setup` and its construction test. Rename `App.snapcast_runtime` to `App.snapcast` at every use, in `AppInit` too. Delete its forwarding methods and use the gate; keep `remove_setup`, and say on the `gate` field that a removal goes through it (D2). Verify for `mbv-client-core`, and check with `rg "snapcast\.gate\.remove_setup"` that no code outside the module calls it.
- [ ] 2.3 Add `SnapcastAdapters` with `live()` and `detached()`, and move `snapclient_setup_signal`, `snapcast_setup_validation`, and `snapcast_setup_test` into it as `signal_owner`, `validate_setup`, and `test_setup` (D4). `detached()` has no `cfg` gate. `apply_app_stub_defaults` installs it in place of the three single closures. Verify for `mbv-client-core`.
- [ ] 2.4 Add the `start_worker` adapter and call it in `start_snapcast_worker` (D4). Delete the `start_network` parameter, `apply_snapcast_setup_completion_without_network`, and its `_for_test` wrapper; tests call `apply_snapcast_setup_completion` on a stub `App`. Verify for `mbv-client-core`, and check that `rg "snapcast.*without_network" crates` finds nothing.

## 3. Subsonic

- [ ] 3.1 Create `state/services/subsonic.rs` with `SubsonicService` (gate, `folders`, `music`, `setup`), and move `state/app_struct/subsonic_music.rs` to `state/services/subsonic/music_cache.rs`. Move the file whole and change nothing in it but paths. Rename `subsonic_runtime` and `subsonic_music` on `App` to the new paths at every use; `Config::subsonic_music` is a different field and stays. Delete the forwarding methods and keep `remove_setup`, with the same note as 2.2 (D2). Verify for `mbv-client-core`, and check with `rg "subsonic\.gate\.remove_setup"` that no code outside the module calls it.
- [ ] 3.2 Add `SubsonicAdapters` (`signal_owner`, `validate_setup`, `test_setup`, `load_folders`) with `live()` and `detached()`, move the four closures and their type aliases into the module, and install `detached()` in `apply_app_stub_defaults`. The detached `load_folders` answers an empty folder list at once under its generation (D4). A test that needs folders keeps `answer_subsonic_folder_load_for_test`. Verify for `mbv-client-core` and `mbv-gui`.

## 4. OPDS

- [ ] 4.1 Create `state/services/opds.rs` with `OpdsService` (`gate: SetupGate<OpdsConnection>`, `catalog`, `library`, `setup`). Delete the separate `kosync` field and every wrapper method, and add the reads `client()` and `kosync_available()` (D2). Rename `opds_runtime`, `opds_catalog`, and `opds_library` on `App` at every use. Tests that set the client or the KOSync answer install one `OpdsConnection`. Verify for `mbv-client-core`.
- [ ] 4.2 Move `state/opds_catalog.rs` to `state/services/opds/catalog.rs` and `state/opds_library.rs` to `state/services/opds/library.rs`. Move the files whole and change nothing in them but paths. Update the `pub use` in `crates/mbv-client-core/src/app.rs`, the doc links under `dispatch/opds/`, and the path in `docs/invariants/48-a-settled-position-never-moves-a-reading.md`. Verify for `mbv-client-core`, and run `make docs-links`.
- [ ] 4.3 Add `OpdsAdapters` (`validate_setup`, `test_setup`, `worker`) with `live()` and `detached()`, move the two closures, their type aliases, and the worker into it, and install `detached()` in `apply_app_stub_defaults`. The detached `worker` stays `spawn_opds_job` (D4). Verify for `mbv-client-core` and `mbv-gui`.

## 5. Audiobookshelf

- [ ] 5.1 Create `state/services/audiobookshelf.rs` with `AudiobookshelfService`: the gate, the slots, `catalog_rx`, `mark_rx`, and the three socket fields as `socket_rx`, `socket_tx`, and `socket_generation`. Rename them at every use, and delete the alias `AudiobookshelfRuntime` (D1, D2). The four catalog fields stay on `App` until 5.2. Verify for `mbv-client-core`.
- [ ] 5.2 Move `audiobookshelf_libraries`, `audiobookshelf_shelf_cache`, `audiobookshelf_browse`, and `audiobookshelf_book_browse` into `AudiobookshelfService` as `libraries`, `shelf_cache`, `browse`, and `book_browse`. `clear_audiobookshelf_catalog` clears the same fields as before and still does not clear `shelf_cache` (D8). Verify for `mbv-client-core`.
- [ ] 5.3 Add `AudiobookshelfAdapters` with `live()` and `detached()`: move `audiobookshelf_setup_test` in as `test_setup`, and add `signal_owner`, `open_socket`, and `load_catalog` (D4). Use them in `signal_running_local_daemon`, `start_audiobookshelf_socket`, and `start_audiobookshelf_after_ready`. The detached `load_catalog` answers an empty catalog at once under its generation. Install `detached()` in `apply_app_stub_defaults`. Verify for `mbv-client-core` and `mbv-gui`; `a_first_setup_commit_starts_the_socket_under_the_committed_generation` passes with its assertions unchanged (D9).

## 6. Emby

- [ ] 6.1 Create `state/services/emby.rs` with `EmbyService`: the gate, the slots, `ws_rx`, `ws_send_tx`, `last_keepalive`, `last_capabilities`, and `pending_auto_reconnect`. Rename them at every use, and delete the alias `EmbyRuntime` and the now empty `state/service_runtime.rs` and `state/service_setup.rs` (D1, D3). Verify for `mbv-client-core`, and check that `rg "ServiceSetup\b" .` finds only `ApplyServiceSetup`.
- [ ] 6.2 Add `EmbyAdapters` with `live()` and `detached()`: move `emby_setup_test` in as `test_setup`, and add `open_connection` with `EmbyConnection` (D4). Delete the `start_network` parameter from `start_emby_after_ready`, `replace_emby_setup`, and the completion, and delete `apply_emby_setup_completion_without_network`. Rename its `_for_test` wrapper to `apply_emby_setup_completion_for_test`. Install `detached()` in `apply_app_stub_defaults`. Verify for `mbv-client-core` and `mbv-gui`, and check that `rg without_network crates` finds nothing.
- [ ] 6.3 Add `EmbyAlbumTracks` in `state/services/emby/album_tracks.rs` and move the five album-track fields into it with the names in D3. Move `artist_name_item_ids` and `artist_name_lookups` to `EmbyService`. Verify for `mbv-client-core`.
- [ ] 6.4 Add `EmbySeriesDetails` in `state/services/emby/series.rs` and `EmbyUpcoming` in `state/services/emby/upcoming.rs`, and move the ten fields into them with the names in D3. Verify for `mbv-client-core`.
- [ ] 6.5 Add `EmbySessions` in `state/services/emby/sessions.rs` and `EmbyPlaylists` in `state/services/emby/playlists.rs`, and move the nine fields into them with the names in D3. Verify for `mbv-client-core`.
- [ ] 6.6 Move `album_indexes`, `library_route_cache`, `music_levels`, and `hidden_libraries` to `EmbyService`. `Config` has fields named `music_levels` and `hidden_libraries`; those stay. Verify for `mbv-client-core`.
- [ ] 6.7 Move `libs` to `EmbyService` and rename `self.libs` to `self.emby.libs` in the code outside `tests/`, `app_stub/`, and the `*_tests.rs` files. Correct the doc comment in `crates/mbv-ui-model/src/tab_selection.rs` that names `App::libs` and `App::audiobookshelf_libraries`. This leaves the test target of `mbv-client-core` unbuilt until 6.8. Verify: `cargo check -p mbv-client-core --lib` passes.
- [ ] 6.8 Rename `app.libs` to `app.emby.libs` in `tests/`, `app_stub/`, and the `*_tests.rs` files. This restores the build that 6.7 broke. Verify for `mbv-client-core`.
- [ ] 6.9 Add `EmbyService::clear_content` and move into it the clears of `clear_emby_memory` that touch only `EmbyService` fields. It clears exactly the fields that are cleared now, and its doc comment names the ones it keeps (D8). Verify for `mbv-client-core`.

## 7. Construction

- [ ] 7.1 Give each of the five Service types `from_config`, with the startup conditions in D5, and call all five in `App::build` after the test state directory guard. Remove the five runtimes, `ws_rx`, `ws_send_tx`, the three Audiobookshelf socket fields, `hidden_libraries`, and `music_levels` from `AppInit`, and add `emby_client`. Update `app_stub/built.rs`. Verify for `mbv-client-core`.
- [ ] 7.2 In `state/construct/remote.rs`, delete `StartupPlan`, `RemoteServices`, `remote_services`, and `initialize_service_startup`. Keep the `open_services_settings` call after the auto-reconnect. Delete constructors and helpers that nothing calls now, for example `detached_socket_rx` (D5). Correct the count in the `reason` text of the existing `struct_excessive_bools` attribute on `App`. Verify for `mbv-client-core`: `daemon_lifecycle_local_daemon_is_independent_of_emby_setup_requests_startup_when_configured_without_client` passes, and `App` has no field that names one Service other than the five.

## 8. Final gates

- [ ] 8.1 Run `make checks`, `make format-check`, `make test`, and `make docs-links` for the whole workspace, and fix every failure, whoever introduced it. Verify: all four pass.
- [ ] 8.2 Run `make check-code-file-lines` and split any file over 800 lines along its responsibility seam. Verify: the target passes.

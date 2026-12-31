# Tasks

Each task leaves the workspace building. The full gate runs in group 6. Before you start, read design
D9 and check which sibling changes are on `main`. "Tests pass" means `make test PKG=<package>`. Tests
that only change a type name or a constructor keep their contract. Add no test other than the ones named
here.

## 1. Library and Playlists commands

- [ ] 1.1 Make `CoreLink::playlists` take `gui_core::GuiPlaylistsCommand`, change the window call sites (`window/app/pinned_pick.rs`, `window/components/playlists.rs`, `window/components/library_section.rs`), and delete `bridge/playlists.rs`. Verify: `rg "bridge::playlists" crates` finds nothing, and `mbv-gui` tests pass.
- [ ] 1.2 Make `CoreLink::library` take `gui_core::GuiLibraryCommand`, change the call sites in `window/library/`, `navigation_rail.rs`, and `hero/meta.rs`, the tests in `tests/core_thread/`, and `benches/sections.rs`, and delete `bridge/library.rs` (D1). In `crates/mbv-gui/AGENTS.md`, state that the window sends only `OpenDestination`, `MenuEntry`, `RowMenuClose`, `SearchQuery`, `SearchClose`, `OpenUrl`, and `ToggleRailPin`, and correct *The `library` command* in `docs/architecture/gui-client.md`. Verify: `rg "bridge::library|bridge/library" crates docs` finds nothing, `mbv-gui` tests pass, and `make docs-links` passes.

## 2. Settings frame types

- [ ] 2.1 Move the Service types and builders (setup, Snapcast, KOSync, OPDS, Service state) from `gui_core/gui_settings/projection.rs` to a new `projection/services.rs`, with no other change. Verify: `mbv-gui` tests pass with no test edit.
- [ ] 2.2 Replace the bridge feed, filesystem, key, and Library types with `GuiSettingsFeedProjection`, `GuiSettingsFolderProjection` (moving `state_label(&self)` onto it), `GuiSettingsKeyRowProjection`, `GuiSettingsKeyRefusalProjection`, `GuiSettingsRouteProjection`, `GuiSettingsRouteDeviceProjection`, and `GuiSettingsLibraryIconProjection` in `GuiSettingsContent`, the window, and the tests. Delete `bridge/frame/settings/{feeds,filesystem,keys,library}.rs`. Verify: `mbv-gui` tests pass.
- [ ] 2.3 Replace `GuiSettingRow`, `GuiSettingRowKind`, `GuiSettingChoice`, and `GuiChoicesKind` with the projection types and `MultiSelectKind`, and delete `bridge/frame/settings/rows.rs`. Hold a `SettingKey` in the entries, the choice marks, `PickMenuState`, `step_panel_row`, and `save_panel`, and change the `setting` fields of the bridge command to `SettingKey` in the same task. Entry ids and DOM attributes use `SettingKey::name()` (D2). Delete `is_gui_panel_key`, then `SettingKey::from_name`; the tests name the constants. Verify: the entry-id tests pass with their expected ids unchanged, and `rg "SettingKey::from_name" crates` finds nothing.
- [ ] 2.4 Delete the bridge `GuiSettingsSection` and its two conversions, and use the `gui_core` type in the frame, the window, and the tests. Verify: `mbv-gui` tests pass.
- [ ] 2.5 Move `SavedSetup`, `enabled`, `wire()`, and the `Default` values to the projection types (D3). Replace the bridge `GuiSettingsSetup`, `GuiSettingsKosync`, `GuiSettingsSnapcast`, and `GuiSettingsSnapcastSetup` with the projection types. Delete the test `the_snapcast_card_carries_the_local_snapclient_options`, which checks only the deleted copy. Verify: the other tests in `tests/bridge/frame/settings_screen.rs` pass with the same expected values.

## 3. Settings commands

- [ ] 3.1 Make `CoreLink::settings` take `gui_core::GuiSettingsCommand`, and remove its drop path. The window builds `SetupSecret` at the setup sends, sends the `GuiLibraryIcon`, and calls `neutral_key` in `send_keys_capture` (D2). `SetupCard::setup_service` returns the core's `SetupService`. Delete the bridge `GuiSetupService` and `GuiServiceActionIntent`, and delete `bridge/settings.rs` and `tests/bridge/settings.rs`, which checks only the translation; `tests/bridge/keys.rs` keeps the key contract. Verify: `rg "bridge::settings" crates` finds nothing, and `mbv-gui` tests pass.
- [ ] 3.2 Correct *The Settings screen* in `docs/architecture/gui-client.md` (no `src/bridge/settings.rs`, typed fields, no unknown-name drop, `keysCapture` translated in the window) and the module text of `src/bridge.rs`. Verify: `rg "bridge/settings.rs" docs crates` finds nothing, and `make docs-links` passes.

## 4. Service state and removal in the core

- [ ] 4.1 In `mbv-config`, make `Service::key` public, add `Service::name`, and remove `ServiceEntry` from the type's comment. In `mbv-client-core`, add `SetupService::service()` and make `SetupService::name` return `self.service().name()`. Use `Service::name` in `service_enable.rs` and delete its `service_name`. Verify: `mbv-config` and `mbv-client-core` tests pass.
- [ ] 4.2 Add `App::service_state(Service)` and change all callers of the six state reads (`emby`, `audiobookshelf`, `subsonic`, `filesystem`, `opds`, `snapcast`), `App::service_state_label`, and `snapcast_state_label`; then delete those (D8). `GuiCore::gui_settings_service` takes a `Service`. Verify: `rg "_service_state\(&self\)|snapcast_state\(|service_state_label" crates` finds nothing, and the tests of both crates pass.
- [ ] 4.3 Replace the four `*_setup_committed` reads with `setup_committed(Service)` (keeping `App::setup_status(SetupService)` from `collapse-service-setup-lifecycle`, D8). Replace the four setup builders with `GuiCore::gui_settings_setup(SetupService)`, and delete `GuiSettingsOpdsProjection` (D4). Verify: the tests of both crates pass with the same expected values.
- [ ] 4.4 Add `ConfirmAction::RemoveService(Service)`, `App::request_service_removal`, `App::remove_service_confirmed`, and one Enter handler in `confirm_keys.rs` (`Feeds` and `Filesystem` are documented no-ops). Delete the five old actions, requests, and handlers (D6). The prompt texts do not change. Add `GuiSettingsCommand::RemoveService`, delete `ServiceAction`, `Snapcast`, and `RemoveOpds`, and delete `gui_core/gui_settings/snapcast.rs`. `remove_service_footer` sends the new command for each card. Add one `#[case]` test in `app/input/confirm_keys/tests.rs`: with all five Services set up, a confirmed removal leaves only the named Service Not configured. Verify: that test, the present removal tests, and `a_remove_emby_action_raises_the_removal_confirm` pass.

## 5. Service identity in the window

- [ ] 5.1 Replace `GuiServiceEntry` with `mbv_config::Service` in the entries, the Service pages, the Feeds page, and the tests. Use `key()` in the entry ids and `name()` in the texts, and delete `service_entry_name` and the window's `service_name`. Delete `bridge/frame/settings/services.rs`, which then holds nothing. Verify: `src/bridge/frame/settings/` is gone, and the entry-id tests pass with their expected ids unchanged.
- [ ] 5.2 Replace `SetupCard` with the core's `SetupService`, reduce `SettingsForm` to `Setup(SetupService)`, `Feed`, and `FilesystemName`, and replace the four setup accessors of `GuiSettingsContent` with `setup(SetupService)` (D4, D5). Verify: `rg "SetupCard|SettingsForm::EmbySetup" crates` finds nothing, and `mbv-gui` tests pass.
- [ ] 5.3 Delete `ServiceEntry`, `SERVICE_ENTRIES`, `ServiceActionIntent`, `App::route_service_action`, `retry_emby`, and the two retry tests in `services_settings_lifecycle.rs` (`unavailable_emby_retry_is_one_bounded_generation`, `unavailable_emby_without_secret_moves_to_needs_authentication`, D7). Verify: `rg "ServiceEntry|ServiceActionIntent|route_service_action" crates docs` finds nothing, and the workspace tests pass.

## 6. Integration check

- [ ] 6.1 Run `make format`, `make checks`, `make test`, `make docs-links`, and `make check-code-file-lines`, and fix each failure. Verify: all five pass.

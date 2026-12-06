# Tasks

## 1. Config: the `[services]` enabled table

- [x] 1.1 Add `ServicesEnabled { emby, audiobookshelf, feeds, snapcast: bool }` to `mbv-config` (`types_paths.rs` Config field + `parse.rs`/`save.rs`), every key defaulting to `true` and an absent `[services]` table parsing as all-enabled. Verify: `make test PKG=mbv-config` passes, including new parse/save round-trip cases for absent table, absent key, and explicit false.
- [x] 1.2 Add a read/write accessor pair on `Config` (e.g. `service_enabled(entry)` / `set_service_enabled(entry, bool)`) so no caller matches on the table directly. Verify: `make checks PKG=mbv-config` clean.

## 2. Client core: Disabled state, startup gating, set-enabled action

- [x] 2.1 Add `ServiceState::Disabled` with its label in `mbv-core/src/service_runtime.rs`. Verify: `make test PKG=mbv-core` passes with a label-mapping case.
- [x] 2.2 Gate Service startup in `crates/mbv-client-core/src/app/dispatch/session/client_startup.rs` on `config.service_enabled(entry)` in addition to "configured"; a disabled Service is seeded `Disabled` and no worker starts. Verify: `make test PKG=mbv-client-core` passes with a disabled-Emby-starts-nothing case.
- [x] 2.3 Add `App::set_service_enabled(entry, enabled)`: persist the flag via the config save path first, bump the Service's `SetupGeneration`, then start or stop the worker using the existing startup/stop halves (Snapcast via the existing config-reread signal). Verify: `make test PKG=mbv-client-core` passes with persist-then-act ordering and stale-generation discard cases.
- [x] 2.4 Teach the daemon the Snapcast enabled flag (design D9): `mbv-config` exposes a committed `[services]` read beside `committed_snapcast_setup`, and `mbv-daemon` consults it at the startup Snapclient launch, the `ApplySnapclientSetup` reread reconciliation, and the tray Connect/Disconnect toggle — a disabled Snapcast applies as play-here off and a tray Connect while disabled starts nothing. Verify: `make test PKG=mbv-daemon` passes with disabled-means-no-Snapclient cases at each of the three sites.
- [x] 2.5 Extend the Service projections with `enabled: bool` and the state label mapping for Disabled (`service_state_label` and friends). Verify: projection unit tests show Disabled and the flag.

## 3. GUI section model: overview + four Service pages

- [x] 3.1 Add `ServiceEmby`, `ServiceAudiobookshelf`, `ServiceFeeds`, `ServiceSnapcast` to the core `GuiSettingsSection` and the bridge `GuiSettingsSection` with 1:1 `From` arms; remove `Feeds`/`Snapcast` from the top-level `ALL` and keep `Services` as the overview. Verify: `make checks PKG=mbv-gui` compiles with exhaustive matches.
- [x] 3.2 Make `shown_sections()` return the top-level list plus the four Service pages nested under Sources; extend `GuiSettingsSectionSlot` with the group/depth fact and update `enabled()` (pages always selectable; Snapcast no longer greyed-until-setup). Verify: sidebar projection tests list Sources with four children and no top-level Feeds/Snapcast.
- [x] 3.3 Extend `GuiSettingsCommand::SelectSection` handling and `load_gui_settings_section` for the four pages (Feeds/Snapcast loads move from their old variants; Emby/ABS pages need no load). Verify: `make test PKG=mbv-gui` section-switch tests pass.

## 4. Frame and projections: overview carries toggles, pages carry forms

- [x] 4.1 Shrink `GuiSettingsServicesProjection` to the overview (services with `enabled`, no setup forms) and add page projections: `ServiceEmby`/`ServiceAudiobookshelf` carrying the existing setup projection, `ServiceFeeds` carrying the old Feeds payload, `ServiceSnapcast` carrying the old Snapcast payload. Verify: `make test PKG=mbv-gui` projection tests; no credential in any frame (secrets test).
- [x] 4.2 Split `GuiSettingsContent` the same way: `Services { services }` plus `ServiceEmby { .. }`, `ServiceAudiobookshelf { .. }`, `ServiceFeeds { .. }`, `ServiceSnapcast`, and route them in `for_section`. Verify: frame build tests for each new variant.

## 5. Window components: overview and pages

- [x] 5.1 Turn `settings_services.rs` into the Sources overview: one row per Service with state pill and Enable toggle entry (`entry_id::service_toggle`), no wells/footers. Verify: painted-structure tests assert one toggle entry per Service and no setup fields on the overview.
- [x] 5.2 Create the Emby and Audiobookshelf pages reusing the setup well + footer actions (move `SetupCard` machinery into a `settings_service_pages/` module), connection-only. Verify: painted-structure tests show the form on each page; `make test PKG=mbv-gui` passes.
- [x] 5.3 Relocate the Feeds and Snapcast painters to their Service pages (`content_pane` routes to them); remove the old top-level Feeds/Snapcast sections. Verify: navigation tests open Feeds/Snapcast pages only under Sources.
- [x] 5.4 Render the sidebar group: Sources row plus four indented child rows, selection and cursor working on both levels. Verify: sidebar painted-structure tests.

## 6. Commands and entries wiring

- [x] 6.1 Add `GuiSettingsCommand::SetServiceEnabled { service, enabled }` end to end: window toggle press → bridge command → `apply_gui_settings_request` arm → `App::set_service_enabled`. Verify: `make test PKG=mbv-gui` command-mapping test plus a core dispatch test.
- [x] 6.2 Extend `current_settings_entries` in `window/settings/entries.rs` for the overview rows (toggle entries) and the four pages (their existing entries); keep Enter-on-entry == pointer-press parity. Verify: entries tests list the new entry ids in paint order.

## 7. Startup routing rule

- [x] 7.1 Update the "open at Sources when nothing is set up" rule to key on enabled Services (no enabled configured Remote Service, and Feeds disabled or empty → open at Sources). Verify: `make test PKG=mbv-gui` startup-routing tests, including the configured-but-disabled case.

## 8. Gates

- [x] 8.1 Run `make format`, then `make checks` and `make test` for the workspace; fix any failure this change introduced. Verify: all gates green.
- [x] 8.2 Run `make check-code-file-lines` before push. Verify: no file over the cap; split along the module seams if one is (settings_services.rs, entries.rs, projection.rs are the likely candidates).

## Workflow follow-up

- Sync the applied delta specs into `openspec/specs/` and archive this change only when the user approves the PR for merge, as the last commit before the merge.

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

## 3. GUI section model: Services heading + four Service pages

- [x] 3.1 Add `ServiceEmby`, `ServiceAudiobookshelf`, `ServiceFeeds`, `ServiceSnapcast` to the core `GuiSettingsSection` and the bridge `GuiSettingsSection` with 1:1 `From` arms; remove `Feeds`/`Snapcast` from the top-level `ALL`; keep `Services` as the heading's identity only — `open_gui_settings_at` and `selectSection` refuse it (revision 2026-12-05: no selectable overview). Verify: `make checks PKG=mbv-gui` compiles with exhaustive matches.
- [x] 3.2 Make `shown_sections()` return the four Service pages (no Services slot — the sidebar paints the heading itself); the pages keep their `parent_section()` fact and are always selectable (Snapcast no longer greyed-until-setup). Verify: sidebar projection tests list the four pages under Services and no top-level Feeds/Snapcast.
- [x] 3.3 Extend `GuiSettingsCommand::SelectSection` handling and `load_gui_settings_section` for the four pages (Feeds/Snapcast loads move from their old variants; Emby/ABS pages need no load). Verify: `make test PKG=mbv-gui` section-switch tests pass.

## 4. Frame and projections: pages carry state, toggle, and settings

- [x] 4.1 Drop the overview content variant and the overview row type; shrink the per-Service projection to state + enabled flag, and add page contents: `ServiceEmby`/`ServiceAudiobookshelf` carrying state and the existing setup projection, `ServiceFeeds` carrying state plus the old Feeds payload, `ServiceSnapcast` carrying the old Snapcast payload. Verify: `make test PKG=mbv-gui` projection tests; no credential in any frame (secrets test).
- [x] 4.2 Route the four page variants in `for_section`; the Services heading's arm shares the rows arm (it never opens). Verify: frame build tests for each new variant.

## 5. Window components: the pages paint the Enable row first

- [x] 5.1 Delete the overview painter (`settings_services.rs`); move the Snapcast page card and the shared helpers (Enable row, state pill, disabled well) into `settings_service_pages/` (revision 2026-12-05). Verify: `make checks PKG=mbv-gui` compiles with no overview component.
- [x] 5.2 Create the Emby and Audiobookshelf pages reusing the setup well + footer actions (`service_setup.rs`'s `SetupCard` machinery), connection-only, each with its Enable row and state badge. Verify: painted-structure tests show the form on each page; `make test PKG=mbv-gui` passes.
- [x] 5.3 Relocate the Feeds and Snapcast painters to their Service pages (`content_pane` routes to them); remove the old top-level Feeds/Snapcast sections. Verify: navigation tests open Feeds/Snapcast pages only under the Services heading.
- [x] 5.4 Render the sidebar: the non-selectable Services heading over the four indented child rows, selection and cursor working on the child rows and skipping the heading (revision 2026-12-05). Verify: sidebar painted-structure tests.
- [x] 5.5 Move each Enable toggle onto its Service's page (revision 2026-12-05): every page paints the Enable row first; a disabled Service's page keeps the toggle as its one live entry, and the disabled notice names the toggle. Verify: entries tests walk the toggle first on every page, disabled pages included.

## 6. Commands and entries wiring

- [x] 6.1 Add `GuiSettingsCommand::SetServiceEnabled { service, enabled }` end to end: page toggle press → bridge command → `apply_gui_settings_request` arm → `App::set_service_enabled`. Verify: `make test PKG=mbv-gui` command-mapping test plus a core dispatch test.
- [x] 6.2 Extend `current_settings_entries` in `window/settings/entries.rs` for the four pages (the toggle first, then each page's entries); keep Enter-on-entry == pointer-press parity. Verify: entries tests list the new entry ids in paint order.

## 7. Startup routing rule

- [x] 7.1 Update the "open at Services when nothing is set up" rule to key on enabled Services (no enabled configured Remote Service, and Feeds disabled or empty → open at the Services group's first page, Emby) (revision 2026-12-05: no overview to land on). Verify: `make test PKG=mbv-gui` startup-routing tests, including the configured-but-disabled case.

## 8. Shared Settings shapes (design D10, invariant 38)

- [x] 8.1 Add the one page container to `settings_screen.rs`: items as data (a card or a checkbox grid) and a one- or two-column count. Move Rows to a shared rows-to-items function that Library calls too. Paint Rows, Keys, Library, Feeds, and the Service pages through the container; delete `CONNECTION_STACK_STYLE` and the inline page stacks. Verify: no Settings page component paints its own container `div`; `make test PKG=mbv-gui` passes.
- [x] 8.2 Add the one Service-page card builder to `settings_service_pages.rs` (the Service, its enabled fact, its settings blocks, its disabled values, its optional trail, its actions; no card title). Make Emby, Audiobookshelf, Snapcast, and Feeds use it; move the Feeds Enable row out of the subscriptions card; make `enable_row` take the Service only. Revisits tasks 5.2, 5.3, 5.5. Verify: painted-structure tests show the Enable row first on all four pages; the entries order (task 6.2) is unchanged.
- [x] 8.3 Replace `setup_well` and `snapcast_setup_well` with one setup well function, and `disabled_well`, `disabled_setup_well`, and `disabled_feeds_well` with one disabled view function. Verify: `make checks PKG=mbv-gui` clean; the existing setup-error, setup-success, and disabled-page tests pass unchanged.
- [x] 8.4 Add one `SettingsWellField` constructor with chained options (placeholder, secret, mount focus); delete `SetupField`, `PreferenceField`, and the literal field structs in the Emby, Audiobookshelf, and Feeds forms. Verify: `make checks PKG=mbv-gui` clean.
- [x] 8.5 Add one pick-menu entry builder (chosen and current flags) and use it in the Feeds kind pick, the Snapclient picks, and the Rows pick. Verify: the existing pick tests pass unchanged.
- [x] 8.6 Name the Settings page owners in `docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md` (*How the code upholds it today*). Verify: every owner listed is the one the code uses.

## 9. Required fields and form validation (design D11)

- [x] 9.1 Add the `mbv-client-core` forms module: `FormFieldRule`, `Requirement` (`Optional`, `Required`, `RequiredUnlessSaved`), `FormRefusal` (moved from `snapcast_setup_input.rs`), and `check_required`. Verify: `make test PKG=mbv-client-core` passes with cases for an empty required field, a saved credential, a changed connection, and the first refused field in order.
- [x] 9.2 Run `check_required` first in the Emby, Audiobookshelf, and Snapcast Save and Test paths; make Snapcast's format checks return the same `FormRefusal`; remove the form-wide "... are required" strings and the index-based `form.focus`. Verify: `make test PKG=mbv-client-core` passes with the updated refusal tests.
- [x] 9.3 Carry each field's required fact and the refusal (field and message) on the setup frames and their bridge mapping; keep server answers as the form-wide `error`. Verify: frame build tests show the required facts and a refusal.
- [x] 9.4 Teach FIELD BASE (`components/field`) the `required` and `error` props: the ` *` mark with `aria-required` and `data-field-required`, and the error line with the destructive ink, the invalid border token, `aria-invalid`, and `data-field-invalid`; add the tokens to `assets/app.css`. Verify: field painted-structure tests for the mark and the error.
- [x] 9.5 Make the `SettingsWellField` constructor (task 8.4) take the field's rule and pass `required` and the frame's refusal to the field; declare the rules for every Settings form field. Verify: the Emby, Audiobookshelf, and Snapcast pages paint the marks the rules name.
- [x] 9.6 Run `check_required` in `submit_feed_form` before `FeedAdd` and `FeedEdit` (URL required on an add, Name optional); keep the refusal in `FeedFormDraft` and the form open. Verify: `make test PKG=mbv-gui` passes with an empty-URL add case.
- [x] 9.7 Clear a field's refusal at its next keystroke, and move the content cursor and the DOM focus to the first refused field. Verify: `make test PKG=mbv-gui` passes with clear-on-type and cursor-to-refused-field cases.

## 10. Gates

- [x] 10.1 Run `make format`, then `make checks` and `make test` for the workspace; fix any failure this change introduced. Verify: all gates green.
- [x] 10.2 Run `make check-code-file-lines` before push. Verify: no file over the cap; split along the module seams if one is (entries.rs, projection.rs, tests are the likely candidates).

## Workflow follow-up

- Sync the applied delta specs into `openspec/specs/` and archive this change only when the user approves the PR for merge, as the last commit before the merge.

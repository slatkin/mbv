# Design

## Context

The Settings screen's section model today (`crates/mbv-gui/src/gui_core/gui_settings.rs:47`) is a flat `GuiSettingsSection` enum of 13 variants, mirrored as a wire enum in `crates/mbv-gui/src/bridge/frame/settings.rs`, rendered by `settings_sidebar.rs`, and routed to a `GuiSettingsContent` variant in `content_pane` (`settings_screen.rs`). The Services variant paints one card per Service with the always-visible setup forms (`settings_services.rs`), plus the Snapcast card; Feeds and Snapcast also have their own top-level variants. Config has per-Service `Option<Setup>` records (`mbv-config/src/types_paths.rs:14`) and no enabled flag; Service startup gates on "configured" in `crates/mbv-client-core/src/app/dispatch/session/client_startup.rs`. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- A non-selectable Services heading in the sidebar, with one selectable page per Service beneath it: Emby, Audiobookshelf, Feeds, Snapcast; no overview page between the heading and the pages.
- One Enable toggle per Service, on that Service's page, beside the Service's state badge.
- A persisted per-Service enabled flag that gates startup and runtime connection, effective immediately.
- No config reorganization beyond the new `[services]` flags; no ctrl protocol change; no new external dependencies.

**Non-Goals:**
- Moving each Service's whole config into its own table — later work along this model.
- Emby/Audiobookshelf pages get anything beyond connection settings (library routing stays in the Library section, etc.).
- Subsonic (in-progress `add-subsonic-service`) is designed to slot in as a fifth Service later; the pages are built from `SERVICE_ENTRIES`, so it extends without a spec change.

## Decisions

### D1: Section model — a non-selectable Services heading, four Service-page variants
`GuiSettingsSection` keeps `Services` as the group's identity only — the parent fact and the sidebar wire name — and gains `ServiceEmby`, `ServiceAudiobookshelf`, `ServiceFeeds`, `ServiceSnapcast`; the existing `Feeds` and `Snapcast` variants become those pages (renamed/merged into the Service pages) and leave the top-level `ALL` list. `Services` is never the open section: `open_gui_settings_at` and `selectSection` refuse it, and `shown_sections()` returns the four pages without a Services slot — the sidebar paints the heading itself, before the pages, as a plain non-interactive caption. Four explicit variants instead of a parameterized `Service(ServiceEntry)`: the enum stays `Copy`, every match site keeps its exhaustive-arm style, and the bridge wire enum maps 1:1 by name as today. The sidebar slot (`GuiSettingsSectionSlot`) keeps its parent fact so the window paints the four Service pages indented under the heading.

### D2: The enabled flags live in one new `[services]` config table
`Config` gains `services: ServicesEnabled { emby, audiobookshelf, feeds, snapcast: bool }` parsed from a `[services]` TOML table, every key defaulting to `true` and an absent table meaning all enabled. Rationale: one obvious home for the four flags that matches the future per-Service config model without moving any existing table now; avoids touching the `Option<Setup>` records and the Snapcast manual parse/write; zero migration. Alternative considered: an `enabled` field inside each setup struct. Rejected: Feeds has no setup struct (its config is a subscription list), and a configured-but-disabled Service still needs the flag persisted somewhere its setup record does not exist.

### D3: `ServiceState` gains `Disabled`, and startup gates on enabled + configured
`mbv_core::service_runtime::ServiceState` gains a `Disabled` variant with its label. `client_startup.rs` starts each Service's worker only when its enabled flag is true and a setup exists; otherwise the Service is seeded `Disabled`. The state machine otherwise unchanged — a disabled Service holds no worker, so every existing "not running" path applies.

### D4: Enable toggle is one command, effective immediately
One new `GuiSettingsCommand::SetServiceEnabled { service, enabled }`, sent from each Service page's Enable row. The `App` arm persists the flag through the config save path first, then starts or stops the Service's worker using the existing startup/stop halves (Emby/ABS worker start in `service_startup.rs`, Snapcast via the existing config-reread signal `ApplySnapclientSetup`-style revision bump, Feeds by starting/stopping its fetches). Rationale: the flag is the source of truth; persisting before acting means a crash cannot leave the runtime contradicting the disk. Alternative considered: effective at next start only. Rejected: the page's state pill would then lie about a running connection.

### D5: Frame and projection split — pages carry state, toggle, and settings
`GuiSettingsContent` loses the overview variant and gains the four page variants: `ServiceEmby { state, setup }`, `ServiceAudiobookshelf { state, setup }`, `ServiceFeeds { state, subscriptions, adding, enabled }` (the old `Feeds` payload with the state), `ServiceSnapcast` (the old `Snapcast` payload, which already carries state and enabled). The per-Service core projection (`gui_settings_service`) shrinks to the facts the pages read — state and enabled flag. The Emby/ABS setup projections (`gui_settings_emby_setup` etc.) ride the page contents unchanged, so the secrets rule (no credential crosses the frame) is untouched.

### D6: Window components — the pages paint the Enable row first
`settings_services.rs` (the old overview) is deleted; `settings_service_pages/` owns the connection pages and the shared helpers — the Enable row (`entry_id::service_toggle`), the state pill, and the disabled read-only well — and the Snapcast page's card (`snapcast.rs`). Every page paints the Enable row first, so a disabled Service's page keeps it as the one live entry and the keyboard can turn the Service back on. The Feeds page reuses `settings_feeds.rs` with the Enable row and state badge added; the Snapcast page reuses `settings_snapcast.rs` and `settings_service_pages/snapcast.rs`. `entries.rs::current_settings_entries` carries one arm per page, each with the toggle first; `content_pane` routes the four variants.

### D7: Naming — specs, code, and the UI label all say "Services"
Per `CONTEXT.md`, the code, the specs, and the UI label all keep the name Service. "Sources" is gone from the Settings label (a later 2026-12-05 user decision): Snapcast is not a media source but a playback output, so a group named Sources would misname it, and the code and specs already use Service everywhere else. The pages are labelled by Service name (Emby, Audiobookshelf, Feeds, Snapcast).

### D8: Snapcast page availability replaces the "greyed until setup exists" rule
Today the Snapcast sidebar entry paints greyed until a saved setup exists (`GuiSettingsSection::enabled`). Under the new model the Snapcast page is always selectable; its host/connection settings paint inactive while the Service is disabled or not configured, and the play-here control additionally requires enabled + configured. The in-progress `snapclient-local-options` change adds its fields to this relocated page, not to the old top-level section.

### D9: The daemon treats a disabled Snapcast as play-here off
The local Snapclient is owner-side, so the enabled flag must reach `mbv-daemon`, not only the Client. `mbv-config` gains a committed read of the `[services]` flags beside `committed_snapcast_setup`. Every daemon path that decides the Snapclient — the startup launch, the `ApplySnapclientSetup` reread reconciliation, and the tray Connect/Disconnect toggle — consults it: a disabled Snapcast applies as play-here off whatever the committed setup says, and a tray Connect while disabled starts nothing. The saved `[snapcast]` record is untouched, so re-enabling restores the previous behavior on the next reread. The spec already pins the visible outcomes ("no local Snapclient SHALL be launched", "disabling SHALL stop … the local Snapclient"); no ctrl protocol change is needed because the daemon rereads committed config as today.

### D10: One owner per Settings page shape (invariant 38)
The SETTINGS ROW level already owns the card, the row, the well, the entry row, and the checkbox grid. The page level above it does not: the four Service pages compose those parts in four bespoke ways. A 2026-12-05 audit found these copies:

- Four page containers: the connection pages' `CONNECTION_STACK_STYLE` column, the Snapcast page's inline column, the Feeds, Rows, and Keys grid, and the Library stack.
- Three Service-card shapes: label and no title (Emby, Audiobookshelf), title and label plus its own marker (Snapcast), and the Enable row inside a "Subscriptions" card (Feeds). Each page writes its own "Enable row, then settings or the disabled view, then actions" logic.
- Two setup wells (`setup_well`, `snapcast_setup_well`) that repeat the field grid, the error and success lines, and the focus handlers.
- Three disabled wells (`disabled_well`, `disabled_setup_well`, `disabled_feeds_well`).
- Four field-build styles: literal `SettingsWellField` structs (Emby, Audiobookshelf, Feeds), `SetupField`, and `PreferenceField`.
- Three pick-menu entry builders (the Feeds kind pick, the Snapclient picks, the Rows pick).

Each shape gets one owner:

- **Page container**: one component in `settings_screen.rs` that takes its items as data (a card or a checkbox grid) and a column count (one or two). Rows, Keys, Library, Feeds, and the Service pages paint through it. Rows and Library share one rows-to-items function, so Library does not paint a second copy of Rows.
- **Service-page card**: one builder in `settings_service_pages.rs` that takes the Service, its enabled fact, its settings blocks, its disabled values, its optional trail (the Feeds count), and its actions. The card paints no title: the page title already carries the Service's mark and state badge. The order is fixed: the Enable row, then the settings or the disabled view, then the actions. All four Service pages use it, so the Feeds Enable row moves out of the subscriptions card. `enable_row` takes the Service only and reads its name from it.
- **Setup well**: one function that takes the fields, the form, the error, and the success lines. Emby, Audiobookshelf, and Snapcast use it.
- **Disabled view**: one function that takes the saved values and the well's marker.
- **Field builder**: one `SettingsWellField` constructor that takes the field's rule (D11), with chained options for the placeholder, the secret fact, and the mount focus. `SetupField`, `PreferenceField`, and the literal structs go.
- **Pick-menu entries**: one helper that builds the menu entries with their chosen and current flags.

Alternative considered: keep per-page compositions because the pages hold different settings. Rejected: invariant 38 rule 5 allows no "different enough" exception. The pages differ in data, not in shape.

### D11: Required fields and form validation are one component
Today each form checks its fields in its own way: Emby and Audiobookshelf set one form-wide error string ("Server URL and username are required") and a field index to focus, Snapcast returns a per-field `FormRefusal`, and the Feed form checks nothing.

- **Rule**: each form field is declared once as `FormFieldRule { name, label, requirement }`, with `Requirement::{Optional, Required, RequiredUnlessSaved}`, in a new `mbv-client-core` forms module. The module is `pub`, because the GUI's Feed form runs it too.
- **Check**: one `check_required(rules, values, saved) -> Result<(), FormRefusal>` refuses the first empty required field in paint order. `FormRefusal { field, message }` moves into the module from `snapcast_setup_input.rs`, and its message reads "<Label> is required". The Emby, Audiobookshelf, and Snapcast submits (Save and Test) run it first. Snapcast's format checks (the port number, the absolute certificate paths) return the same `FormRefusal`. The Feed form's draft lives in the GUI, so the GUI runs the same function before it sends `FeedAdd` or `FeedEdit`, and the form stays open on a refusal.
- **Frame**: the setup frames carry each field's required fact and the refusal (the field and its message). A server's answer (a refused credential, an unreachable host) stays the form-wide `error`.
- **Paint**: FIELD BASE (`components/field`) owns the look. `FieldProps` gains `required: bool` and `error: Option<String>`. A required field paints a ` *` mark after its label with `aria-required="true"` and `data-field-required`. A refused field paints its error line under the input in the destructive ink, an invalid border token, `aria-invalid="true"`, and `data-field-invalid`. `SettingsWellField` takes the rule, so a field's mark and its check cannot disagree.
- **Timing**: a refusal appears at submit (Save, Test, Add). It clears at the next keystroke in that field. The content cursor and the DOM focus move to the first refused field; this replaces the index-based `form.focus`.
- **The rules**: Emby — Server URL and Username Required, Password RequiredUnlessSaved; Audiobookshelf — Server URL Required, API key RequiredUnlessSaved; Snapcast setup — Host and Port Required, the three certificate paths Optional; Feed form — URL Required on an add, Name Optional (the add fetches the feed's title). The core computes the saved fact: a saved credential counts only while the server URL and the account name are unchanged. The Snapclient preference fields save at each keystroke and have no submit, so none is required.

Alternatives considered: a second, GUI-only check — rejected, because it would drift from the core's check (invariant 38); the HTML `required` attribute — rejected, because Blitz runs no form validation.

## Risks / Trade-offs

- **[Risk]** The heading-plus-pages model multiplies match arms across the core enum, bridge enum, frame content, entries, and painters → Mitigation: one `ServiceEntry`-keyed helper per layer (section↔service, content↔page) so each site stays a lookup, not four copies; exhaustive matches keep a miss a compile error.
- **[Risk]** Runtime enable/disable races a setup validation in flight → Mitigation: the set-enabled arm bumps the Service's `SetupGeneration`, so a stale validation completion is discarded exactly as a setup replacement discards one today.
- **[Risk]** `[services]` table collides with a future per-Service config cleanup → Mitigation: the table name is the model's root; later changes fold each Service's settings under it without moving the flags.
- **[Risk]** D11 changes the setup error text ("Server URL and username are required" becomes a per-field "Server URL is required") → Mitigation: update the core tests that assert the old strings in the same commit as the check.
- **[Risk]** D10 rewrites pages whose tasks are already checked (5.2, 5.3, 5.5, 6.2) → Mitigation: tasks 9.x name the rework; the entries order stays as it is, so the cursor tests keep their contracts.
- **[Risk]** Two in-progress changes (`snapclient-local-options`, `add-subsonic-service`) touch the same screens → Mitigation: this change owns the relocation; those changes rebase their deltas onto the relocated pages.

## Migration Plan

No migration: an absent `[services]` table parses as all-enabled, existing setups keep connecting, and the first toggle writes the table. Rollback is deleting the table — every Service returns to enabled.

## Open Questions

- None open. The former overview-context question (a one-line context per Service) is resolved by the per-page model: each page shows its own Service's state, and the Feeds page shows the subscription count in its card head.

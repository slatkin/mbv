# Design

## Context

The Settings screen's section model today (`crates/mbv-gui/src/gui_core/gui_settings.rs:47`) is a flat `GuiSettingsSection` enum of 13 variants, mirrored as a wire enum in `crates/mbv-gui/src/bridge/frame/settings.rs`, rendered by `settings_sidebar.rs`, and routed to a `GuiSettingsContent` variant in `content_pane` (`settings_screen.rs`). The Services variant paints one card per Service with the always-visible setup forms (`settings_services.rs`), plus the Snapcast card; Feeds and Snapcast also have their own top-level variants. Config has per-Service `Option<Setup>` records (`mbv-config/src/types_paths.rs:14`) and no enabled flag; Service startup gates on "configured" in `crates/mbv-client-core/src/app/dispatch/session/client_startup.rs`. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Sources overview page with one row per Service: name, state, Enable toggle; no forms.
- One page per Service under Sources: Emby and Audiobookshelf connection-only, Feeds and Snapcast relocated.
- A persisted per-Service enabled flag that gates startup and runtime connection, effective immediately.
- No config reorganization beyond the new `[services]` flags; no ctrl protocol change; no new external dependencies.

**Non-Goals:**
- Moving each Service's whole config into its own table — later work along this model.
- Emby/Audiobookshelf pages get anything beyond connection settings (library routing stays in the Library section, etc.).
- Subsonic (in-progress `add-subsonic-service`) is designed to slot in as a fifth source later; the overview is built from `SERVICE_ENTRIES`, so it extends without a spec change.

## Decisions

### D1: Section model — keep `Services` as the overview, add four Service-page variants
`GuiSettingsSection` keeps `Services` (the Sources overview) and gains `ServiceEmby`, `ServiceAudiobookshelf`, `ServiceFeeds`, `ServiceSnapcast`; the existing `Feeds` and `Snapcast` variants become those pages (renamed/merged into the Service pages) and leave the top-level `ALL` list. Four explicit variants instead of a parameterized `Service(ServiceEntry)`: the enum stays `Copy`, every match site keeps its exhaustive-arm style, and the bridge wire enum maps 1:1 by name as today. The sidebar slot (`GuiSettingsSectionSlot`) gains a depth/group fact so the window paints the four Service pages indented under the Sources row; `shown_sections()` returns the flat top-level list plus the nested children of Sources.

### D2: The enabled flags live in one new `[services]` config table
`Config` gains `services: ServicesEnabled { emby, audiobookshelf, feeds, snapcast: bool }` parsed from a `[services]` TOML table, every key defaulting to `true` and an absent table meaning all enabled. Rationale: one obvious home for the four flags that matches the future per-Service config model without moving any existing table now; avoids touching the `Option<Setup>` records and the Snapcast manual parse/write; zero migration. Alternative considered: an `enabled` field inside each setup struct. Rejected: Feeds has no setup struct (its config is a subscription list), and a configured-but-disabled Service still needs the flag persisted somewhere its setup record does not exist.

### D3: `ServiceState` gains `Disabled`, and startup gates on enabled + configured
`mbv_core::service_runtime::ServiceState` gains a `Disabled` variant with its label. `client_startup.rs` starts each Service's worker only when its enabled flag is true and a setup exists; otherwise the Service is seeded `Disabled`. The state machine otherwise unchanged — a disabled Service holds no worker, so every existing "not running" path applies.

### D4: Enable toggle is one command, effective immediately
One new `GuiSettingsCommand::SetServiceEnabled { service, enabled }`. The `App` arm persists the flag through the config save path first, then starts or stops the Service's worker using the existing startup/stop halves (Emby/ABS worker start in `service_startup.rs`, Snapcast via the existing config-reread signal `ApplySnapclientSetup`-style revision bump, Feeds by starting/stopping its fetches). Rationale: the flag is the source of truth; persisting before acting means a crash cannot leave the runtime contradicting the disk. Alternative considered: effective at next start only. Rejected: the state pill on the overview would then lie about a running connection.

### D5: Frame and projection split — overview carries toggles, pages carry forms
`GuiSettingsContent::Services` shrinks to the overview: `Vec<GuiSettingsServiceProjection>` where each service projection gains `enabled: bool`, and the setup-form fields move off it. New content variants `ServiceEmby { setup }`, `ServiceAudiobookshelf { setup }`, `ServiceFeeds { .. }` (the old `Feeds` payload), `ServiceSnapcast` (the old `Snapcast` payload, now with the card's facts). The core projections in `gui_settings/projection.rs` follow the same split; the Emby/ABS setup projections (`gui_settings_emby_setup` etc.) move from the Services projection to the page projections unchanged, so the secrets rule (no credential crosses the frame) is untouched.

### D6: Window components — one overview component, pages reuse today's painters
`settings_services.rs` becomes the Sources overview component: one row per Service with state pill and a toggle control, each row a content entry (`entry_id::service_toggle`). The Emby/Audiobookshelf pages reuse the setup well + footer actions that today live in the Services cards (`service_setup.rs`'s `SetupCard` machinery moves to a `settings_service_pages/` module). The Feeds page reuses `settings_feeds.rs` unchanged; the Snapcast page reuses `settings_snapcast.rs` and `settings_services/snapcast.rs` unchanged. `entries.rs::current_settings_entries` gains arms for the overview and the four pages; `content_pane` routes the four new variants.

### D7: Naming — specs and code keep "Service"; the UI label stays "Sources"
Per `CONTEXT.md`, the code and specs keep the name Service; "Sources" is only the Settings label for the section, and the pages are labelled by Service name (Emby, Audiobookshelf, Feeds, Snapcast).

### D8: Snapcast page availability replaces the "greyed until setup exists" rule
Today the Snapcast sidebar entry paints greyed until a saved setup exists (`GuiSettingsSection::enabled`). Under the new model the Snapcast page is always selectable; its host/connection settings paint inactive while the Service is disabled or not configured, and the play-here control additionally requires enabled + configured. The in-progress `snapclient-local-options` change adds its fields to this relocated page, not to the old top-level section.

### D9: The daemon treats a disabled Snapcast as play-here off
The local Snapclient is owner-side, so the enabled flag must reach `mbv-daemon`, not only the Client. `mbv-config` gains a committed read of the `[services]` flags beside `committed_snapcast_setup`. Every daemon path that decides the Snapclient — the startup launch, the `ApplySnapclientSetup` reread reconciliation, and the tray Connect/Disconnect toggle — consults it: a disabled Snapcast applies as play-here off whatever the committed setup says, and a tray Connect while disabled starts nothing. The saved `[snapcast]` record is untouched, so re-enabling restores the previous behavior on the next reread. The spec already pins the visible outcomes ("no local Snapclient SHALL be launched", "disabling SHALL stop … the local Snapclient"); no ctrl protocol change is needed because the daemon rereads committed config as today.

## Risks / Trade-offs

- **[Risk]** The overview and the four pages multiply match arms across the core enum, bridge enum, frame content, entries, and painters → Mitigation: one `ServiceEntry`-keyed helper per layer (section↔service, content↔page) so each site stays a lookup, not four copies; exhaustive matches keep a miss a compile error.
- **[Risk]** Runtime enable/disable races a setup validation in flight → Mitigation: the set-enabled arm bumps the Service's `SetupGeneration`, so a stale validation completion is discarded exactly as a setup replacement discards one today.
- **[Risk]** `[services]` table collides with a future per-Service config cleanup → Mitigation: the table name is the model's root; later changes fold each Service's settings under it without moving the flags.
- **[Risk]** Two in-progress changes (`snapclient-local-options`, `add-subsonic-service`) touch the same screens → Mitigation: this change owns the relocation; those changes rebase their deltas onto the relocated pages.

## Migration Plan

No migration: an absent `[services]` table parses as all-enabled, existing setups keep connecting, and the first toggle writes the table. Rollback is deleting the table — every Service returns to enabled.

## Open Questions

- Whether the Sources overview row also shows a one-line context (e.g. the feed count) or only name, state, and toggle — decided at implementation within the layout rules; the spec pins only name, state, and toggle.

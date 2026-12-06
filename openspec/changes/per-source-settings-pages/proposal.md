# Proposal

## Why

The Settings screen's Sources section today is a wall of cards: every Service's state and its full connection form paint in one pane, and Snapcast and Feeds additionally have top-level sections of their own. Sources should instead be just a way to turn the Services on and off; each Service needs its own configuration page underneath it. This is the first step toward the per-Service config model — the config tables get reorganized along the same model later, which is out of scope here.

## What Changes

- The Sources section becomes an overview: one row per Service (Emby, Audiobookshelf, Feeds, Snapcast) carrying the Service's name, its state, and an Enable toggle. No setup or connection form paints on the Sources overview anymore.
- Each Service gets its own Settings page underneath Sources in the sidebar: Emby and Audiobookshelf get new pages that are connection-only for now (server URL + credential form with Save, Cancel, Test, Clear — the forms the Sources cards paint today), Feeds is its existing subscriptions page relocated, and Snapcast is its existing page relocated.
- The sidebar lists Sources as a group with the four Service pages as child entries underneath it. The top-level Feeds and Snapcast entries are removed; their content lives only on the relocated pages.
- Each Service gains a persisted `enabled` flag in a new `[services]` config table (`emby`, `audiobookshelf`, `feeds`, `snapcast`, all defaulting to enabled). An absent table means all Services are enabled, so existing configurations are unaffected. A disabled Service is not started or connected, its state shows Disabled, and its page's host/connection settings paint inactive; the Enable toggle activates them again.
- Toggling Enable takes effect at once: disabling stops the Service's connection (and the Snapclient for Snapcast), enabling starts it again from the saved setup.
- The startup rule keys on enabled Services: when no enabled, configured Remote Service exists and Feeds has no subscriptions, the GUI Client opens the Settings screen at Sources.

User decisions recorded: the sidebar is a Sources group with Emby, Audiobookshelf, Feeds, Snapcast underneath (Feeds and Snapcast pages relocate; Emby and Audiobookshelf pages are connection-only for now); the config reorganization along this model is later work, so this change adds only the `[services]` enabled flags. Assumed and flagged for review: the flags persist in `[services]` with all-default-enabled, and disabling a Service stops its connection immediately rather than at the next start.

## Capabilities

### New Capabilities
- `service-enablement`: the per-Service enabled state — its persistence in config, its default, its effect on Service startup and runtime (a disabled Service is not connected and reports Disabled), and the Enable toggle that changes it.

### Modified Capabilities
- `gui-settings-screen`: the Sources section becomes the enable/overview page, each Service gets its own page underneath it in the sidebar, the top-level Feeds and Snapcast entries move under Sources, and the screen opens at Sources when nothing is enabled and configured.
- `service-management`: the singleton Service lifecycle gains the enabled state — a disabled Service is not started, shows Disabled, and keeps its saved setup.
- `service-independent-startup`: startup treats a disabled Service as not configured when deciding whether any content Service exists.

## Impact

- `crates/mbv-config`: new `[services]` enabled table — parse, save, defaults, tests.
- `crates/mbv-core`: `ServiceState` gains a Disabled variant and label.
- `crates/mbv-client-core`: startup gating on enabled Services in `dispatch/session/client_startup.rs`; a set-service-enabled action that persists the flag and starts/stops the Service's worker at once; enabled state on the Service projections; new settings commands (select a Service page, set enabled).
- `crates/mbv-gui`: `GuiSettingsSection` gains the four Service-page variants (core and bridge enums); the sidebar renders the Sources group with child entries; the Sources overview frame carries Services with enabled flags and no setup forms; per-Service page contents (Emby/Audiobookshelf setup forms, Feeds, Snapcast); window components for the overview and the pages; settings entries/cursor for the toggles and pages.
- Snapcast: the page relocates under Sources; the `snapclient-local-options` change's preferences well lands on the relocated page.
- `crates/mbv-daemon`: the Snapclient supervisor and the tray consult the Snapcast enabled flag — a disabled Service reads as play-here off at startup, at the `ApplySnapclientSetup` reread, and at a tray toggle.
- No ctrl protocol change: enabling/disabling rereads committed config, as `ApplySnapclientSetup` already does for Snapcast.

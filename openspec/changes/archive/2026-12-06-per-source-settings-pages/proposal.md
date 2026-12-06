# Proposal

## Why

The Settings screen's Services section today is a wall of cards: every Service's state and its full connection form paint in one pane, and Snapcast and Feeds additionally have top-level sections of their own. The Services belong on pages of their own, with one place each to turn the Service on and off. This is the first step toward the per-Service config model — the config tables get reorganized along the same model later, which is out of scope here.

Snapcast is not a media source but a playback output, so the group is named Services, not Sources: the name covers every kind the screen manages, and the code and specs already use it.

## What Changes

- The sidebar's Services section becomes a non-selectable group heading, with one Settings page per Service as a child entry beneath it: Emby, Audiobookshelf, Feeds, Snapcast. Emby and Audiobookshelf get new pages that are connection-only for now (server URL + credential form with Save, Cancel, Test, Clear), Feeds is its existing subscriptions page relocated, and Snapcast is its existing page relocated. No overview page paints between the heading and the pages.
- Each Service's page carries that Service's state and an Enable toggle. A disabled Service's page paints its settings inactive but keeps the toggle live, so the page is where the Service is turned back on.
- The top-level Feeds and Snapcast entries are removed; their content lives only on the relocated pages. The heading takes no press and carries no cursor.
- Each Service gains a persisted `enabled` flag in a new `[services]` config table (`emby`, `audiobookshelf`, `feeds`, `snapcast`, all defaulting to enabled). An absent table means all Services are enabled, so existing configurations are unaffected. A disabled Service is not started or connected, its state shows Disabled, and its page's host/connection settings paint inactive; the Enable toggle activates them again.
- Toggling Enable takes effect at once: disabling stops the Service's connection (and the Snapclient for Snapcast), enabling starts it again from the saved setup.
- The startup rule keys on enabled Services: when no enabled, configured Remote Service exists and Feeds has no subscriptions, the GUI Client opens the Settings screen at the Services group's first page (Emby).
- Every Settings page paints through one set of shared Settings shapes (invariant 38): one page container, one Service-page card (the Enable row first, then the settings or the disabled view, then the actions), one setup well with its error and success lines, one disabled view, one field builder, and one pick-menu builder. The bespoke page compositions (design D10) are removed.
- A form field is marked required in one place: its rule. The field component paints a required mark, and the field's error under the field. One shared check in the core refuses an empty required field at submit, names the field, and the error clears at the field's next keystroke. Every Settings form uses it: Emby, Audiobookshelf, Snapcast setup, and the Feed add/edit form.

User decisions recorded: the sidebar is a Services group heading with Emby, Audiobookshelf, Feeds, Snapcast beneath it (the heading takes no press; Feeds and Snapcast pages relocate; Emby and Audiobookshelf pages are connection-only for now); each Service's Enable toggle lives on that Service's page, not on a shared overview; the label is Services, not Sources, because Snapcast is not a source. The config reorganization along this model is later work, so this change adds only the `[services]` enabled flags. Later user decisions (2026-12-05): every Settings page reuses the same components and functions instead of bespoke designs, as invariant 38 demands; and form fields are easily marked required, clearly marked as such, and checked by form validation, implemented as one component. Assumed and flagged for review: the flags persist in `[services]` with all-default-enabled, and disabling a Service stops its connection immediately rather than at the next start.

## Capabilities

### New Capabilities
- `service-enablement`: the per-Service enabled state — its persistence in config, its default, its effect on Service startup and runtime (a disabled Service is not connected and reports Disabled), and the Enable toggle that changes it.

### Modified Capabilities
- `gui-settings-screen`: the Services section becomes a non-selectable group heading with the four Service pages beneath it, each page carries its Service's state and Enable toggle, the top-level Feeds and Snapcast entries move under the heading, and the screen opens at the group's first page (Emby) when nothing is enabled and configured.
- `service-management`: the singleton Service lifecycle gains the enabled state — a disabled Service is not started, shows Disabled, and keeps its saved setup.
- `service-independent-startup`: startup treats a disabled Service as not configured when deciding whether any content Service exists.

## Impact

- `crates/mbv-config`: new `[services]` enabled table — parse, save, defaults, tests.
- `crates/mbv-core`: `ServiceState` gains a Disabled variant and label.
- `crates/mbv-client-core`: startup gating on enabled Services in `dispatch/session/client_startup.rs`; a set-service-enabled action that persists the flag and starts/stops the Service's worker at once; enabled state on the Service projections; new settings commands (select a Service page, set enabled).
- `crates/mbv-gui`: `GuiSettingsSection` gains the four Service-page variants (core and bridge enums); the sidebar paints the Services heading with the child entries; each page carries its Service's state, Enable toggle, and settings; window components for the pages; settings entries/cursor for the toggles and pages.
- Snapcast: the page relocates under the Services heading; the `snapclient-local-options` change's preferences well lands on the relocated page.
- `crates/mbv-daemon`: the Snapclient supervisor and the tray consult the Snapcast enabled flag — a disabled Service reads as play-here off at startup, at the `ApplySnapclientSetup` reread, and at a tray toggle.
- No ctrl protocol change: enabling/disabling rereads committed config, as `ApplySnapclientSetup` already does for Snapcast.
- `crates/mbv-client-core`: a new forms module holds the field rules, `FormRefusal` (moved from `snapcast_setup_input.rs`), and the one required check that every setup submit runs.
- `crates/mbv-gui`: FIELD BASE gains the required mark and the field error; the setup frames carry each field's required fact and its refusal; the shared page container, Service-page card, setup well, disabled view, field builder, and pick-menu builder replace the per-page compositions; invariant 38 names their owners.

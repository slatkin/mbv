# Design

## Context

See `proposal.md` for the motivation. The facts that shape the approach:

- `bridge/` holds two kinds of code. One kind translates: `bridge/keys.rs` turns a DOM key into a
  `KeyEvent`. It also holds the values that the core assembles for the window (`bridge/sections.rs`,
  `bridge/frame/list.rs`). The other kind copies a `gui_core` type field by field. Only the second kind
  goes.
- `GuiSnapcastCommand` and `GuiReaderCommand` already cross `CoreLink` with no bridge type. This change
  uses that pattern for the other three commands.
- `gui_core/gui_settings/projection.rs` has 792 lines, and the limit is 800. It must split before it
  takes a field.
- `mbv-ui-model` already depends on `mbv-config`, so `ConfirmAction` can name `mbv_config::Service`.
- `set_service_enabled` (`dispatch/session/service_enable.rs`) already matches on
  `mbv_config::Service` with no wildcard. The other Service paths follow it.

## Goals / Non-Goals

**Goals:**

- One type for each command and each Settings fact, from the core to the paint.
- One Service identity, with a compile error at each place that a new Service must answer.
- No change in behaviour, text, entry id, or log event, except that the unknown-name log line goes.

**Non-Goals:**

- A generic Service trait or a table of function pointers. ADR 0018 keeps each Service's work concrete.
- New names for the `*Projection` types. A rename touches each use and removes no copy.
- A merge of the Service page variants of `GuiSettingsContent`. The variants are not copies, and the
  Filesystem page has a content of its own.

## Decisions

### D1. The window sends the `gui_core` command types

`CoreLink::{library, playlists, settings}` take the `gui_core` enums and push them unchanged.

The bridge enums for Library and Playlists are subsets, so today the compiler stops a window file that
tries to send, for example, `OpdsReadBook`. That check goes. The rule itself stays: a list act crosses
as a `GuiListIntent` or `GuiHeroIntent`, and the core's `resolve` functions choose the destination.
`crates/mbv-gui/AGENTS.md` states the rule, and task 1.2 adds the seven Library variants that the
window may send. The Snapcast command has worked under the same review rule since it was added.

Alternative: keep a small window enum and a large core enum. This keeps the compile check, but it keeps
the translation too. Alternative: split the core enum into window requests and resolved acts. That
gives both, but the core enum is used in about 50 files. The gain does not pay for it here.

### D2. The window builds the typed value at its source

| Bridge field today | After | Where the window makes it |
| --- | --- | --- |
| `setting: String` | `SettingKey` | copied from the row's `key` |
| `icon: Option<String>` | `Option<GuiLibraryIcon>` | the entry already holds the icon |
| `fields: Vec<String>` | `Vec<SetupSecret>` | at the send in `window/settings/state/forms.rs` |
| `key: DomKey` | `KeyEvent` | `neutral_key` in `SettingsState::send_keys_capture` |
| `kind: GuiChoicesKind` | `MultiSelectKind` | copied from the row's `choices_kind` |

`PickMenuState.setting` and the choice marks also hold a `SettingKey`. Text stays only where text is
the contract: entry ids and DOM attributes use `SettingKey::name()`, so their values do not change. The
painted pick (`SettingsRowPick.setting`) keeps its text, because the feed form's kind pick has no
`SettingKey`.

`CoreLink::settings` then has no failure path. `SettingKey::from_name` has no caller in production
code, so it goes, and the tests name the constants.

The bridge command derives `Debug` over typed passwords in plain text. With `SetupSecret` no command
type can print one.

### D3. The frame carries the projection types

`GuiSettingsFrame`, `GuiSettingsSectionSlot`, and `GuiSettingsContent` stay in
`bridge/frame/settings.rs`: they assemble a section value and copy no type. Their payloads become the
`gui_core` types. Four facts exist only on the bridge side today, and they move to the core types:

- `GuiSettingsSetupProjection` gains `enabled`, and `saved_setup: SavedSetup` replaces its
  `configured` and `credential_present` flags. `SavedSetup` moves with its methods.
- `GuiSettingsKosyncProjection` gains `wire()`.
- The setup and Snapcast projections gain the `Default` values that the bridge types have. The default
  `GuiSettingsSetupProjection` has `enabled: true`, as today.
- `state` is `&'static str` in each payload.

`projection.rs` splits first: the Service types and builders go to `projection/services.rs`.

### D4. One setup projection for four Services

`GuiCore::gui_settings_setup(GuiSetupService)` replaces the Emby, Audiobookshelf, Subsonic, and OPDS
builders, which differ only in the layout value. A match gives the layout: Emby and Subsonic have one,
and the others give an empty text. The Snapcast page keeps its own projection, because its form has
other fields. `GuiSettingsOpdsProjection` goes: the OPDS page is the shared setup, the state, and the
KOSync fact. On `GuiSettingsContent`, one `setup(GuiSetupService)` accessor replaces the four accessors
with the same body.

### D5. `mbv_config::Service` is the identity, and one subset names the setup forms

| Type | Result |
| --- | --- |
| `mbv_config::Service` | The identity. `key()` becomes public, and `name()` is new |
| `ServiceEntry`, `SERVICE_ENTRIES` (ui-model) | Deleted |
| `GuiServiceEntry` (bridge) | Deleted; `Service` replaces it |
| `ServiceActionIntent` (ui-model), `GuiServiceActionIntent` (bridge) | Deleted (D6, D7) |
| `SnapcastSettingsCommand` (both copies) | Deleted (D6) |
| `GuiSetupService` (bridge), `SetupCard` (window) | Deleted; the `gui_core` type replaces them |
| `GuiSetupService` (gui_core) | Kept: the Services that have a setup form |
| `SettingsForm` (window) | Two variants: `Setup(GuiSetupService)` and `Feed` |
| `SetupService` (client-core) | Not touched: `collapse-service-setup-lifecycle` owns it |
| `mbv_queue::ServiceKind` | Kept: the Services whose items play and hold a credential |
| `SearchService` | Kept: the Services that a search asks |
| `mbv_net::HttpService` | Kept: the HTTP policy |
| `ServiceMark`, `GuiServiceMarkFrame` | Kept: a painted mark, not an identity |
| `ServiceRequest` (ui-msg) | Not touched: a message set of the client tick, which the GUI ignores |

`GuiSetupService` stays because Feeds has no setup form, and Filesystem will have none. With `Service`
in `SetupSave`, each form function would need an arm that cannot run. `GuiSetupService::service()`
gives the identity, and entry ids use `service().key()`. The keys equal the texts that `SetupCard::wire`
and `service_entry_name` give today.

`Service::name()` gives the display name, and replaces the two private `service_name` functions.

### D6. One removal path

```text
Remove -> GuiSettingsCommand::RemoveService { service }
       -> App::request_service_removal(service)   asks, or returns while Not configured
       -> ConfirmAction::RemoveService(service)
       -> Enter: App::remove_service_confirmed(service) -> the Service's own remove_*_confirmed
```

- The prompt text comes from `Service::name()` and one phrase for what goes. OPDS keeps its longer
  phrase ("Service-owned setup, cached books, and reading progress"), and the others share one.
- Feeds has no setup to remove, so its arm in both functions is a documented no-op. The window cannot
  ask for it, because the footer belongs to a `GuiSetupService`.
- The five `remove_*_confirmed` functions stay as they are. Their work differs.

`GuiSettingsCommand::{ServiceAction, Snapcast, RemoveOpds}` go.

### D7. The unused Service actions go

After D6, no removal needs `ServiceActionIntent`. Its other variants have no sender in the window:

- `ManageFeeds` only raises an overlay that the GUI drops. `App::handle_settings_activate` raises the
  same overlay for the `ManageFeeds` row by its own path, and that path does not change.
- `RetryEmby` runs `retry_emby`, which only two core tests reach. No spec names a Retry. The Enable
  toggle and Save both start Emby again. `retry_emby` and its two tests go.
- The five variants that open or test a core form belong to `collapse-service-setup-lifecycle`. If they
  are still there, they go with the enum. `test_audiobookshelf_connection` then has no caller, and that
  change deletes it with its channel and its spec text.

### D8. State and setup reads take a `Service`

- `App::service_state(Service) -> ServiceState` replaces `emby_service_state`,
  `audiobookshelf_service_state`, `subsonic_service_state`, `opds_service_state`, `snapcast_state`,
  `service_state_label`, and the GUI's `snapcast_state_label`. A caller that paints uses
  `ServiceState::label()`. Feeds has no runtime state, so it answers Ready or Disabled from its flag, as
  its label does today.
- `App::setup_committed(Service)` replaces the four `*_setup_committed` reads. Feeds and Snapcast answer
  the empty value, because they hold no server and credential record of that shape. Snapcast keeps
  `snapcast_service_read` and `snapcast_committed_setup_fields`.
- `App::setup_saved_count(Service)` replaces the five counts. Feeds answers 0.
- The four `SetupFormDraft` reads become one read of the attempt's facts (busy, running, refusal), which
  is all that the projection uses. `*_setup_form_present` for Emby, Audiobookshelf, Subsonic, and OPDS
  has no caller and goes.

Each function is one match with no wildcard, over the storage as it is now. This change moves no
storage.

### D9. Order with the other changes

The change works before or after each sibling. The recommended order is after
`collapse-service-setup-lifecycle`, because that change deletes some code that this one would convert.

| Sibling | Shared code | If the sibling is first |
| --- | --- | --- |
| `collapse-service-setup-lifecycle` | the setup reads, five `ServiceActionIntent` variants | Use its attempt read keyed by Service. Skip the part of tasks 4.3 and 5.3 that it did |
| `colocate-service-runtimes` | the fields that `service_state` reads | Use the new field paths |
| `unify-tick-drains-gate-sections` | one line in `bridge/frame/snapcast.rs` that names `snapcast_state_label` | The line may be gone |
| `add-filesystem-service` | `Service`, the Settings pages | Add its arms to the new matches |

If this change is first, the sibling edits the one match in place of the separate functions.

## Risks / Trade-offs

- [The compiler no longer stops the window from sending a destination command] → The rule stays in
  `crates/mbv-gui/AGENTS.md` with the list of permitted variants (D1).
- [A wrong arm in the removal match deletes the setup of another Service] → One core test confirms each
  removal with all five Services set up, and checks that only the named one goes (task 4.4).
- [Entry ids or DOM attributes change, and the cursor or a test loses its row] → The ids keep their
  text through `name()` and `key()`, and the present window tests check them.
- [The `SetupCard` replacement touches about 250 lines] → Task 5.2 does it alone, with no other edit.
- [A sibling lands during the work] → D9 names the shared code for each one.

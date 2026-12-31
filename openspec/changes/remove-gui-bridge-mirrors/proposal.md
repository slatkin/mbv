# Proposal

## Why

The window and the Client core run in one process, and no serialization runs between them (ADR 0039).
The `bridge/` module still holds a second copy of the command and Settings types from the time of the
serialized wire. Each new Settings fact needs the same field in two types and a translation between
them.

The same split exists for Services. `mbv_config::Service` names all six Services, but the older
`ServiceEntry` type names only four. OPDS and Snapcast therefore got their own state, removal, and
setup paths. A seventh Service (`add-filesystem-service`) would need an arm in each of those copies.

## What Changes

- The window sends the `gui_core` command types. `CoreLink::library`, `playlists`, and `settings` take
  `GuiLibraryCommand`, `GuiPlaylistsCommand`, and `GuiSettingsCommand` as they are, in the same way as
  `snapcast` and `reader` do today. `bridge/library.rs`, `bridge/playlists.rs`, and
  `bridge/settings.rs` go.
- The Settings frame carries the `gui_core` projection types. The five files under
  `bridge/frame/settings/` go (648 lines). `bridge/frame/settings.rs` stays, and holds only what it
  assembles: the open section, the sidebar slots, and the content of the open section.
- The window holds typed values where it held text: a `SettingKey` for a setting, a `GuiLibraryIcon`
  for an icon, and a `SetupSecret` for a setup field value that it sends. The path that dropped a
  command with an unknown setting name goes, because the type cannot hold such a name.
- One removal path serves each Service that has a setup: one Settings command, one confirmation action
  (`ConfirmAction::RemoveService(Service)`), and one Enter handler. The work of each removal stays
  concrete for each Service (ADR 0018).
- `App` answers a Service's state, committed setup, and saved count by `mbv_config::Service`. The
  separate reads for each Service go.
- One type names the Services that have a setup form. Today three identical types do.
- Removed: `ServiceEntry`, `ServiceActionIntent`, the core function that runs a `ServiceActionIntent`,
  and the Emby Retry behind it. No control in the window sends an Emby Retry.

The user sees no change: the same pages, confirmations, texts, and results.

### Two corrections to the review finding

- `bridge/library.rs` and `bridge/playlists.rs` are not one-to-one copies. Each one is a **subset**: 7
  of the `GuiLibraryCommand` variants, and 3 of the `GuiPlaylistsCommand` variants. After this change
  the window can name every variant. Design D1 gives the consequence.
- Not every Service enum is a duplicate. Design D5 lists the ones that stay, and the reason for each.

### Not in this change

- The setup attempt, its form storage, and its worker channels (`collapse-service-setup-lifecycle`).
- Where each Service's runtime and caches live (`colocate-service-runtimes`).
- The tick drains, and the two copies of the Snapcast screen's view
  (`unify-tick-drains-gate-sections`).
- The Filesystem Service itself (`add-filesystem-service`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, so `.openspec.yaml` sets `skip_specs: true`. The requirements that this
change must keep are in `gui-settings-screen` (*Every Settings request reaches the Client core*,
*Secrets never return to the window*, *Remove asks before it changes the form*) and in
`service-management` (*Service replacement and removal clear owned state*).

## Impact

- `crates/mbv-gui/`: `src/bridge/`, `src/window/channel.rs`, `src/window/settings/`, the Settings
  components, the Library and Playlists call sites, `src/gui_core/gui_settings/`, tests, and
  `benches/sections.rs`.
- `crates/mbv-client-core/`: the Service state and setup reads in `app/state/`, the removal requests in
  `app/dispatch/`, and `app/input/confirm_keys.rs`.
- `crates/mbv-ui-model/`: `settings.rs` and `confirm.rs`.
- `crates/mbv-config/`: `Service::key` becomes public, and `Service::name` is new.
- Docs: `docs/architecture/gui-client.md` and `crates/mbv-gui/AGENTS.md`.
- No configuration format, ctrl protocol, stored key, or dependency change.
- `add-filesystem-service` gets shorter: its Service adds arms to matches on `mbv_config::Service`, and
  the compiler names each one. It adds no arm to the setup form type, because it has no setup form.

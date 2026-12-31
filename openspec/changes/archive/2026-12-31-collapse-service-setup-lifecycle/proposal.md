# Proposal

## Why

The Client core holds a second copy of each Service setup form. The window holds the typed values, so
the core's copy is a mirror that each Save writes and reads back at once. Around that mirror, five
Services repeat the same attempt state, the same handling of a stopped worker, and the same channel
drain. The copies already differ, and the mirror causes two defects that the user can meet:

- **Test does nothing after a successful Save.** A successful Emby, Audiobookshelf, Subsonic, or OPDS
  Save drops the core form, and `test_*_setup` returns with no message when no form exists. The Test
  button still looks available. It works again only after the user shows another section and returns.
- **A Service disabled during a Save can never be saved again in that run.** The late answer is
  dropped as stale before the form's busy flag clears. The flag then holds Save and Test unavailable
  until mbv restarts.

Both were found in the code, not in a live report. The next Service must not add a sixth copy.

## What Changes

- The core setup form (`SetupForm<N>` and its `fields`) goes, with every function that opens, fills,
  or re-seeds it. Save and Test take the submitted values directly.
- One setup lifecycle module, keyed by Service, owns the attempt: whether one runs, the state to
  restore, the refusal, the saved count, the progress and result toasts, a stopped worker, and a stale
  answer. The 32 flat fields of `ServiceSetup` become one slot for each Service, plus the worker
  receivers.
- One helper replaces the take, try, and put-back code of all the one-shot worker channels.
- Validation, commit, replacement, and the step after Ready stay concrete for each Service (ADR 0018).
- Fixed: Test works after a successful Save, and an attempt ends when its worker ends, whatever
  happened to the Service meanwhile.
- Changed: a first OPDS Save that fails leaves OPDS Not configured, as the other Services do and as
  the `service-management` and `opds-service` specs already say. Today it shows Needs authentication
  or Unavailable with no saved setup, and offers Remove.
- Changed: a Test whose worker stops without an answer shows a failure toast. Today it shows nothing.
- Changed: the Emby and Snapcast toasts for a stopped Save worker use the text that the other three
  Services use.
- Removed: the old Audiobookshelf "Test connection" action and its channel, and the Service actions
  that only opened a core form. No control in the window sends them.

### Not in this change

- Where each Service's runtime, caches, and secrets live (`colocate-service-runtimes`).
- The bridge's copies of the core types (`remove-gui-bridge-mirrors`). This change edits a bridge file
  only where a type or field it names goes away.
- The order and the callers of the tick drains (`unify-tick-drains-gate-sections`).
- The startup result handlers. Each Service keeps its own failure classification at launch.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `service-management`: adds that a setup attempt always ends and frees the form, and that a failed
  Save restores the state the Service had.
- `audiobookshelf-service-setup`: the connection test requirement describes the removed action. It
  changes to the Test that the window has, which checks the typed values and changes nothing.
- `snapcast-service`: the form shows the saved values when the Save succeeds, not when the Service
  reports Ready. The window already does this.

## Impact

- `crates/mbv-client-core/`: `app/state/service_setup.rs`, `app/dispatch/session/` (a new
  `setup_lifecycle.rs` replaces `services_forms.rs`), the Subsonic, OPDS, and Audiobookshelf setup
  modules, the validation workers in `service_startup/`, `app/client_drains.rs`,
  `app/dispatch/run_loop/drains.rs`, and the setup reads and writes in `app/state/shell_reads/` and
  `shell_writes/`.
- `crates/mbv-gui/`: `gui_core/gui_settings/` (projection, commands, form mount) and the bridge lines
  that name a removed type or field.
- `crates/mbv-ui-model/`: five unused `ServiceActionIntent` variants go.
- Docs: no wiki page describes the core form, so only the delta specs change.
- No configuration format, secret file, ctrl protocol, or dependency change.
- `add-filesystem-service`: no conflict. A Filesystem setup is a folder list with no server check, so
  it has no setup attempt and gets no slot here.

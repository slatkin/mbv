# Design

## Context

See proposal.md for the reasons. Paths are under `crates/mbv-client-core/src/app/` unless they name
another crate. The facts the design starts from:

- **The window is the form.** `unify-service-setup-lifecycle` (archived) moved the typed values into
  the window. `SetupSave` and `SetupTest` carry every field. The window fills its fields when a page
  first shows, when Settings opens, and when the saved count rises (`mbv-gui`
  `window/settings/state/sync.rs`). It never reads the core form's fields.
- **The core form is still a mirror.** `gui_core/gui_settings/services.rs` calls `fill_*` and then
  `submit_*`. The projection drops `fields` for four Services. For Snapcast it copies five of the
  eleven fields into the frame (`host`, `port`, `ca_file`, `cert_file`, `key_file`), and nothing in
  the window reads them: `snapcast_values` reads `committed`.
- **Two places read `fields` after the submit.** The Emby completion reads `fields[3]` for the
  Library layout, and `test_snapcast_setup` reads the certificate fields. Both must get the values
  another way.
- **`ensure_services_setup_forms` has a production caller.** `mbv-gui` `gui_core/gui_settings.rs`
  calls it when a connection page shows. Its one visible effect is that `test_*_setup` finds a form.
  A successful Save sets the form to `None` again, which causes the first defect in the proposal.
- **The completions differ only in their payload.** Each carries the generation, the state to restore,
  and a result. The submit sends the first two to the worker and the worker sends them back.
- **The stopped-worker handling differs.** Emby and Snapcast check the generation
  (`cancel_setup`). Audiobookshelf, Subsonic, and OPDS write the state with no check, so a disabled
  Service could show Ready.
- **`OpdsRuntime::cancel_setup` clears the KOSync answer.** A shared failure path that called it would
  lose KOSync for the setup that still works.

ADR 0018 forbids one provider trait. ADR 0042 and 0043 keep `App` fields private to the core.

## Goals / Non-Goals

**Goals:**

- One module decides when an attempt starts, ends, is stale, or failed.
- An attempt that is both a Save and a Test, or that runs with no worker, cannot be written.
- A new Service with a server setup adds one key variant, one slot, and its concrete check, commit,
  and workers.

**Non-Goals:**

- A shared validation, commit, or replacement for the Services.
- A new validation seam for the Emby or Audiobookshelf Save.
- The startup result handlers and `StartupRequest`. They keep their code and field names.
- `RetryEmby` and `ManageFeeds`, which the window also never sends. They were unused before this
  change and stay.
- The Audiobookshelf progress socket after a failed Save. `start_audiobookshelf_socket` records a
  generation, a new Save raises it, and a failed Save does not move the socket to it, so progress
  events are then dropped. It is a separate defect, and this change keeps the behaviour.

## Decisions

### D1. One slot for each Service

`state/service_setup.rs` holds the state types:

```rust
/// The Services whose setup a server check validates.
pub enum SetupService { Emby, Audiobookshelf, Subsonic, Opds, Snapcast }

/// What the form runs, as a Client reads it.
pub enum SetupAttempt { Idle, Saving, Testing }

pub struct SetupStatus { pub attempt: SetupAttempt, pub refusal: Option<FormRefusal>, pub saved: u64 }

/// The part of a slot that needs no payload type.
struct SetupFacts { refusal: Option<FormRefusal>, saved: u64 }

struct SetupSlot<C, E> { attempt: Option<RunningAttempt<C, E>>, facts: SetupFacts }

enum RunningAttempt<C, E> {
    Save { generation: SetupGeneration, previous_state: ServiceState, rx: Receiver<Result<C, E>> },
    Test { rx: Receiver<Result<(), String>> },
}
```

`ServiceSetup` holds `emby`, `audiobookshelf`, `subsonic`, `opds`, and `snapcast` slots. A slot always
exists, so there is no form to mount, and Test works at any time. `SetupService` has a `name()` for
the toast text. `SetupService`, `SetupAttempt`, and `SetupStatus` are public and exported through
`state::shell_reads`, where `SetupFormDraft` was. `SetupAttempt` takes the `running()` and `saving()`
methods of the GUI's `GuiSetupAttempt`.

`close_on_ready` goes. It kept the Snapcast core fields until Ready, and the window fills from the
saved values when the count rises.

*Rejected:* `mbv_config::Service` as the key. It has Feeds, and soon Filesystem, which have no server
check, so each match would need an arm that cannot happen.
*Rejected:* a map from Service to a boxed slot. Each payload type differs, so each read would need a
downcast.

### D2. The lifecycle functions

`dispatch/session/setup_lifecycle.rs` replaces `services_forms.rs`. Its functions are `App` methods:

| Function | Work |
|---|---|
| `setup_attempt_runs(service)` | Whether a Save or Test runs. Each `submit_*` and `test_*` returns at once when it is true. |
| `refuse_setup(service, refusal)` | Keeps the refusal. |
| `begin_setup_save(service, slot, rx)` | Captures the state to restore, raises the generation, stores the attempt, clears the refusal, and shows the progress toast. |
| `begin_setup_test(service, slot, rx)` | The same for a Test, with no generation and no state. |
| `settle_setup(service, completion, commit) -> R` | Drops a stale answer, sends an error to `fail_setup`, and calls `commit` with an accepted candidate. |
| `fail_setup(service, generation, previous_state, message)` | Restores the state and shows the warning toast. |
| `setup_saved(service)` | Raises the saved count and clears the refusal. Each commit, replacement, and confirmed removal calls it. |
| `drain_setup(service, slot, apply) -> Option<R>` | Takes a landed answer out of the slot and settles it. `None` when nothing landed. |

`slot` is a `fn(&mut ServiceSetup) -> &mut SetupSlot<C, E>`, because the payload types differ. The
public functions for a Client are `setup_status(service)` and `clear_setup_refusal(service, field)`.
They replace the five `*_setup_draft`, five `*_setup_saved_count`, five `*_setup_form_present`, and
five `clear_*_setup_refusal`.

`R` is `Option<HomeContent>` for Emby and `()` for the others, with a `Default` bound for the paths
that do not commit.

### D3. The attempt ends before its answer is judged

`drain_setup` takes the attempt out of the slot as soon as the channel answers or closes. Only then
does it check the generation. A stale answer thus frees the form, and no code that disables or
removes a Service has to know about the attempt.

A Save whose worker stopped goes to `fail_setup` with "`{name} setup stopped unexpectedly; retry`".
A Test whose worker stopped shows "`{name} test stopped unexpectedly; retry`" at the same warning
severity. A stale answer or a stale stop shows no toast, and the debug log records it as today.

*Rejected:* clearing the slot in `stop_service_worker` and in each removal. It is the rule a new path
forgets, which is how the second defect started.

### D4. One gate access

`fail_setup`, `begin_setup_save`, and `settle_setup` need the state and the generation of five
runtimes whose `SetupGate<T>` payloads differ. A crate-private trait `AttemptGate` (`state`,
`accepts`, `begin_setup`, `complete`) has one implementation, `impl<T> AttemptGate for SetupGate<T>`,
and `App::setup_gate(service) -> &mut dyn AttemptGate` has the one five-arm match. This is not a
provider trait: it reads the generation counter and the state, and no Service implements it.

`fail_setup` uses `complete`, not `cancel_setup`. `complete` restores the state only while the
generation is current, and it leaves the OPDS KOSync answer alone. No later answer needs refusing,
because the worker is gone. For Snapcast, when the state was restored, it also calls
`readopt_worker`, as both Snapcast failure paths do today.

`colocate-service-runtimes` may move the runtimes. It then changes the match in `setup_gate`.

### D5. Workers answer with a result, not with lifecycle facts

A Save worker returns `Receiver<Result<Candidate, Error>>`, and a Test worker returns
`Receiver<Result<(), String>>` with its error already as text. The slot holds the generation and the
state to restore, so `SubsonicSetupRequest`, `OpdsSetupRequest`, and `SnapcastSetupRequest` lose those
two fields. One generic `SetupCompletion<C, E> { generation, previous_state, result }` replaces the
five setup completions, and the five Test completions go. Startup completions do not change.

Each `apply_*_setup_completion` stays as the concrete entry and becomes one call of `settle_setup`
with that Service's commit function. The no-network variants for Emby and Snapcast stay. The tests
that deliver a completion keep their entry points.

The Emby candidate becomes `EmbySetupCandidate { startup: Startup, levels: Vec<String> }`. The layout
goes with the attempt, as Subsonic's `levels` do, so a second press during a Save cannot change what
the first one saves. `replace_emby_setup` takes `levels` with no `Option`.

### D6. Submit and Test take the submitted fields

`submit_*_setup` and `test_*_setup` both take the Service's fields as `[String; N]` in the order of
its rules (`EMBY_SETUP_RULES` and the others): 4, 2, 4, 3, and 11. The rule table is already the one
declaration of that order, and `check_required` and `normalize_setup_values` take the same array.

Each Service has one concrete check function that both actions call. It normalizes the values, runs
the required check, and picks the typed or the saved credential, or returns a `FormRefusal`. This is
the code that Save and Test repeat today. Snapcast's check is its required check and
`parse_setup_form`. Its Save also runs `SnapclientValues::of_fields`, and its Test does not, as today.

*Rejected:* a named struct for each Service. Each needs a conversion to the rule array and back, with
the same order written a second time.

### D7. OPDS restores the state as the others do

`report_opds_setup_failure` goes. A first OPDS Save that fails leaves the Service Not configured. The
`opds-service` spec says OPDS is Not configured while no setup is stored, and `service-management`
says the same for every Remote Service. The current state also makes the page offer Remove for a
setup that does not exist, because `opds_setup_committed` reads `configured` from the state. The toast
still tells why the Save failed. `classify_opds_failure` stays for the startup worker.

### D8. One take for a one-shot channel

`Worker<T> { generation, rx }` replaces `StartupReceiver`, `AudiobookshelfStartupReceiver`,
`SubsonicStartupReceiver`, `OpdsStartupReceiver`, `AccountNameReceiver`,
`AudiobookshelfCatalogReceiver`, and `AudiobookshelfMarkReceiver`, which are the same struct. One
function polls a channel:

```rust
enum WorkerAnswer<T> { Answered(T), Stopped }

fn take_answer<T>(worker: &mut Option<Worker<T>>) -> Option<(SetupGeneration, WorkerAnswer<T>)>
```

It returns `None` with no worker or no answer yet, and otherwise empties the option. `drain_setup`
has the same rule for its slot. The field names of the startup, account-name, catalog, and mark
receivers do not change. The names, signatures, and call order of `drain_startup_workers` and
`drain_audiobookshelf_events` do not change, so `unify-tick-drains-gate-sections` can move them. The
mark and catalog drains keep their rule that a stale answer reports no work.

### D9. The old Audiobookshelf Test goes

`audiobookshelf_test_rx`, `test_audiobookshelf_connection`, and `AudiobookshelfCompletionKind` go.
Only `ServiceActionIntent::TestAudiobookshelf` reaches them, and the window sends only the three
Remove intents. `SetupEmby`, `RepairEmby`, `SetupAudiobookshelf`, and `ReplaceAudiobookshelf` only
opened a core form, so they go too, with their labels and their arms in the bridge's
`GuiServiceActionIntent`. `RetryEmby` stays and keeps its state changes, with no form to open.

### D10. The GUI reads one status

`gui_core` drops its own `GuiSetupService` and `GuiSetupAttempt` and uses the core's types.
`apply_gui_settings_setup_save` and `_test` each become one match that calls the core with the field
array, and the ten one-line wrappers go. The projections read `setup_status`. The five unread
Snapcast fields leave `GuiSettingsSnapcastSetupProjection` and the bridge's
`GuiSettingsSnapcastSetup`.

The bridge keeps its own `GuiSetupService`, and its two conversions name the core type. If
`remove-gui-bridge-mirrors` lands first, those bridge edits have nothing left to change.

## Risks / Trade-offs

- [A core Save or Test is ignored while the other runs, and today the core accepts it] → The window
  already holds both buttons and Enter while an attempt runs, and the spec says so. No user path
  changes.
- [After a disable during a Save, the form stays busy until the check answers] → Each check is
  bounded, and the answer always frees the form (D3).
- [An error that contains a secret could now cross as text] → The Test errors already become text for
  the toast at the drain. The conversion only moves to the worker.
- [`colocate-service-runtimes` edits the same Service modules] → Land this change first. It removes
  code that the other change would otherwise move.
- [Many test files name the removed types] → Each task moves the tests of its own Service.

## Migration Plan

No data changes. A rollback is a revert of the commits.

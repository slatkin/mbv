# Design

## Context

See `proposal.md` for the motivation and `specs/` for the behaviour.

Today the PipeWire output worker (`crates/mbv-audio-output`) runs in the GUI
process. `App::start_audio_output` starts it at the Client's first tick, and
`App::sync_audio_output` drains its snapshot and sends it the Snapclient match.
The worker is event-driven: a registry listener folds sink, stream, and
`default` metadata events into `RegistryState`, and a choice is a set of
`target.object` metadata writes on mbv's streams (`placement.rs`). It finds
mbv's streams by `application.name = "mbv"`, which every mpv core gets from
`--audio-client-name=mbv` in `spawn_args`. The window video route passes the
same arguments to the core it hosts, so a window-hosted run is matched too.

The Owner (`mbv-owner`) runs the `mbv-daemon` library on its Local entry.
`LocalOutputHooks` carries the parts only the Local process can supply (the Cast
connector, the Emby Session flag), so the packaged entry cannot name them. The
daemon event loop takes every input as a `DaemonEvent` on one merged channel.
The Owner rereads `config.toml` for Owner settings, and the Snapclient setup
uses a Client save followed by a ctrl reread (`ApplySnapclientSetup`). Every
whole-document `config.toml` writer holds the advisory lock in
`mbv-config/src/snapcast_setup.rs`.

`mbv-desktop` already owns `zbus` 5.19.0 (feature `tokio`) for MPRIS, which runs
on its own thread with a current-thread tokio runtime.

Checked on the user's machine (read-only): the Bluetooth sink is named
`bluez_output.F4_2B_7D_11_33_6D.1`. Its full node properties carry
`api.bluez5.address = F4:2B:7D:11:33:6D`, but the worker does not read them.
The worker reads only the registry `global` event, and PipeWire puts a fixed
list of keys in that event (`impl-node.c`, `global_keys[]`). `node.name` is in
the list. `api.bluez5.address` is not. The address is therefore read from
`node.name` (D3). BlueZ reports the same address for that device. A paired Sony
headset reports no `Class` and no `Icon`, but lists the A2DP Sink UUID.

## Goals / Non-Goals

**Goals:**

- One process, the local Owner, writes the routing of mbv's streams.
- The rule is a pure function over the ranking and the present sinks, so tests
  need no PipeWire.
- No polling. PipeWire and BlueZ both push changes.

**Non-Goals:**

- Output devices of a remote Player owner, or of packaged `mbvd`.
- Moving other applications' streams, or changing the system default sink.
- An Output priority in the TUI.
- Rebindable keys for the card.

## Decisions

### D1: The worker moves into the Owner, behind a Local hook

`mbv-owner` starts `AudioOutputWorker` and the BlueZ watcher (D4), wraps them in
one value that implements a new `mbv-daemon` trait, `OutputDeviceHost`, and puts
it in `LocalOutputHooks` as `output_devices: Option<Box<dyn OutputDeviceHost>>`.
`None` means the worker failed to start: the Owner then reports PipeWire as
unreachable. The trait has: `state() -> OutputDevicesState` (the ctrl type of
D6), `choose(Option<String>)`, `set_priority(Vec<PriorityDevice>)`, and
`set_snapclient_match(bool)`.

`mbv-daemon` does not depend on `mbv-audio-output` or `pipewire`, so `mbvd`
does not link `libpipewire`. The packaged entry cannot name the hook, which
gives the `mbvd` exclusion by construction, as for the Cast connector.

The Client core loses `start_audio_output`, `sync_audio_output`, the
`AudioOutputHandle` seam, and its `mbv-audio-output` dependency. It keeps
`audio_output_availability` and the Speaker dropdown intents, and reads the
newest `OutputDevicesState` that the local Owner sent. `mbv-gui` loses its
`mbv-audio-output` dependency as well.

*Alternative:* keep a worker in each Client and add one in the Owner. Rejected:
two processes would write `target.object` on the same streams.

### D2: The rule lives in the worker's registry state

`RegistryState` gains the ranking (`Vec<PriorityDevice>`), a
`ChoiceSource { Priority, User }` beside the current choice, and an `applied`
flag that is false until the first registry roundtrip completes. A pure
function `pick(ranking, sinks) -> Option<&str>` returns the `node.name` of the
highest-ranked present sink, or `None` for the system default.

The worker applies the rule at these points, and only after `applied` is true:

| Event | Worker site |
|---|---|
| A sink whose identity is ranked is added | `add_sink` |
| The chosen sink is removed. With no choice: the `default.audio.sink` sink is removed | `remove_global` (replaces today's plain release) |
| `SetPriority` arrives | `handle_control` |
| The first `core.sync` roundtrip completes (the Owner start) | the `done` listener; sets `applied` |

During the initial enumeration, sinks arrive one by one. Waiting for the
roundtrip means the start applies the rule once, on the full device list,
instead of moving streams through each ranked sink in turn.

A `core.sync` that fails is not an unreachable `PipeWire`: the connect already
answered, so the worker marks the state applied at start and applies the rule
as each ranked sink arrives. Waiting would leave the rule off for the whole run.

A rule result that equals the current device writes nothing. A rule result of
`None` clears mbv's `target.object` keys, as "System default" does today, and
sets no source. `Choose` from a Client sets `ChoiceSource::User`. The rule sets
`ChoiceSource::Priority`.

### D3: A Bluetooth sink matches by address

`OutputDevice` gains `bluetooth_address: Option<String>`, read from the sink's
`node.name`. The registry event does not carry `api.bluez5.address`, so the
worker cannot read that key. A BlueZ sink is named
`bluez_output.<address with _>.<n>` (or `bluez_input.` for a source). A pure
function checks the prefix, takes the next dot-separated segment, checks that it
is six hex pairs joined by `_`, and returns the address with `:`, for example
`F4:2B:7D:11:33:6D`. Any other name gives `None`. A profile change alters the
suffix and never the address segment. `PriorityDevice` is
`Bluetooth { address } | Sink { name }`, plus the saved `label`. A `Bluetooth`
entry matches the first registered sink that carries its address. A `Sink`
entry matches by `node.name`. Addresses compare case-insensitively, because
BlueZ and PipeWire both print uppercase today but no contract fixes the case.

### D4: A BlueZ watcher in mbv-desktop lists paired audio devices

New module `mbv_desktop::bluez`. One thread runs a current-thread tokio runtime
(as `spawn_publisher` does) and opens a system-bus `zbus::Connection`. It calls
`org.freedesktop.DBus.ObjectManager.GetManagedObjects` on `org.bluez` at `/`,
then follows `InterfacesAdded`, `InterfacesRemoved`, and `PropertiesChanged` on
`org.bluez.Device1` (`Paired`, `Alias`, `UUIDs`). It keeps each device where
`Paired` is true and `UUIDs` holds the A2DP Sink UUID
`0000110b-0000-1000-8000-00805f9b34fb` or the LE Audio ASCS UUID
`0000184e-0000-1000-8000-00805f9b34fb`. It does not use `Class` or `Icon`, which
the user's Sony headset does not report. Its output is
`Vec<PairedAudioDevice { address, name }>`, where `name` is `Alias`.

The filter is a pure function over the property map and is unit-tested. The
D-Bus part is compiled out of test builds, as the MPRIS publisher is, so no
test touches the real system bus. No system bus, or no `org.bluez`, gives an
empty list and one warn-level log. Wired devices and connected Bluetooth
devices still work, because their sinks carry their names and addresses.

### D5: The ranking is the `[output_priority]` table in config.toml

```toml
[output_priority]
devices = [
  { bluetooth = "38:18:4C:06:A8:BD", label = "WH-1000XM3" },
  { sink = "alsa_output.usb-FiiO_FiiO_BTA30_PRO-00.playback.0.0", label = "FiiO BTA30 PRO" },
]
```

The saved file holds the entries as `[[output_priority.devices]]`
array-of-tables, because the `toml` crate cannot write an inline table. The
parse accepts both forms.

The array order is the rank. An entry with both or neither of `bluetooth` and
`sink` is dropped on parse with a warn log. An absent table is an empty
ranking. `mbv-config` gains the type, the parse, and
`save_output_priority_at`, which holds the shared config lock for its
read-modify-write. Only the GUI Client writes the table. The Owner reads it at
start and on `ApplyOutputPriority`, and never writes it.

The `label` is written when a device is ranked: the sink's description, else
the BlueZ `Alias`. A row shows the live name first (D7), so a stale label shows
only while the device is absent and unpaired.

### D6: ctrl vocabulary

Following the "Add a ctrl protocol variant" recipe, everything is additive in
protocol version 10:

- `CTRL_CAP_OUTPUT_DEVICES = "output-devices"`. The local Owner sets it through
  `DaemonHelloCaps` when `LocalOutputHooks` is present. The GUI Client claims it
  only on its local Owner link, as `named_queues` is claimed in `hello_claims`
  (`endpoint.is_local()`). It never claims it toward a peer. Another machine's
  Owner would otherwise send its own sinks, and the Client would show them as
  this machine's.
- `CtrlEvent::OutputDevices(OutputDevicesState)`, tag `OutputDevices`.
  `OutputDevicesState { sinks: Vec<OutputSink { name, description,
  bluetooth_address }>, default_sink: Option<String>, chosen:
  Option<OutputChoice { sink_name, source: ChoiceSource }>, paired_bluetooth:
  Vec<PairedAudioDevice>, pipewire: PipewireReach { Reachable, Unreachable } }`.
- `CtrlCmd::ChooseOutputDevice { sink_name: Option<String> }`, tag
  `ChooseOutputDevice`.
- `CtrlCmd::ApplyOutputPriority`, tag `ApplyOutputPriority`, with no payload.

Both commands answer `requires_owner` true and `mutates_owner_queue` false.
Any Controller connection that advertised `output-devices` may send them. The
Owner ignores them from other peers. These types live in `mbv-ctrl`, so the
Client never names a `pipewire` type. The Client core receives the state as
`PlayerEvent::OutputDevices`.

### D7: Change delivery is a daemon event, not a timer

The worker gains an `on_change` callback, called after each snapshot publish.
The BlueZ watcher gets one too. `mbv-owner` makes both send a new
`DaemonEvent::OutputDevicesChanged` into the merged event channel. The handler
reads `OutputDevicesState` from the host and sends it to each peer that
advertised `output-devices`. On the handshake of such a peer, it sends the
current state once.

The Owner also sets the Snapclient match. It hosts the Snapclient supervisor,
so it calls `set_snapclient_match` whenever the supervisor starts or stops this
machine's Snapclient. The Client no longer computes that match.

### D8: The Settings card

`GuiSettingsSection::Playback` gains the card's projection. It merges the
ranking that the core reads from config with the newest `OutputDevicesState`:

- Ranked rows, in ranking order. Each row gets present or off by matching D3
  against `sinks`.
- Not-ranked rows: the present sinks that match no ranked entry, then the
  paired Bluetooth devices that match no ranked entry and are not present.

The Client holds the local Owner on two links: the active link, and the
suspended home link while it controls a peer. The newest `OutputDevicesState`
is one field in `App`. Both the active-link handler (`handle_player_event`) and
the home-link drain (`drain_home_event`, which ignores unknown events today)
write it. A state that arrives while a peer is active therefore shows when the
Client returns to local, although the Owner sends only on change.

A row's name is the sink's description while it is present, else the BlueZ
`Alias` while it is paired, else the saved `label`. With no state from the
local Owner, for example while the Client controls a remote Player owner
directly, the card lists the ranked rows with their saved labels and no
present or off status. An edit still saves, and the Client sends the reread
when the local Owner is attached.

Edits are `App` intents in the core (`output_priority_move(from, to)`, rank,
remove). Each one saves through `save_output_priority_at` and then sends
`ApplyOutputPriority`. The window paints the two groups and sends row acts that
name the device identity, never an index.

Pointer: a row drag uses the shared drag mechanics of `gui-drag-and-drop`
(preview, insertion position with hysteresis, Esc and new-press cancel), with
the card's two groups as the drop target. A drop between ranked rows ranks or
reorders. A drop in the not-ranked group removes.

Keys: these are window-local and not rebindable, as on the Snapcast screen.
Up and Down move the cursor. Alt+K and Alt+J move the cursor row up or down by
one place; these are the Queue's default move chords. A move past the group
boundary ranks the row last or removes it. Enter ranks a not-ranked row last,
or removes a ranked row.

### D9: The Speaker dropdown

The frame's device rows come from `OutputDevicesState`. The checked row carries
the automatic mark when `chosen.source == Priority`. "System default" never
does, because a `None` result sets no source (D2). A row press sends
`ChooseOutputDevice`. `AudioOutputAvailability::Unavailable` now also covers a
local Owner that did not advertise `output-devices`, and a state with
`pipewire == Unreachable`.

### D10: Dependencies

No new dependency, and no version change.

- `pipewire` 0.10.1: the latest stable release. It is unchanged and moves from
  the Client crates' graph into `mbv-owner`'s graph through `mbv-audio-output`.
- `zbus` 5.19.0 (`default-features = false`, `features = ["tokio"]`), already in
  `mbv-desktop`. The latest stable release is 6.7.0. We stay on 5.x because
  `ksni` 0.3.9 (the latest stable `ksni`) requires `zbus ^5`, and two `zbus`
  major versions in one graph would double the D-Bus stack. 5.19.0 is the
  latest 5.x release.
- `tokio`: the existing `mbv-desktop` dependency (`rt`, `macros`, `sync`,
  `time`). The BlueZ thread is inside `mbv-desktop`, where tokio is allowed.

## Risks / Trade-offs

- [An old GUI attaches to a new Owner and starts its own worker, so two
  processes write routing] → GUI and Owner ship in one package. The window is
  short-lived across an upgrade. Accepted.
- [A new GUI attaches to an old Stay-alive Owner] → the Owner lacks
  `output-devices`, so the device part is disabled until the Owner restarts
  (spec scenario). No wrong routing.
- [`mbv-owner` now links `libpipewire` and runs two more long-lived threads] →
  Both are long-lived workers. No track transition creates a thread, so
  `headless-playback-memory-footprint` holds.
- [A device has several sinks with one Bluetooth address] → the first
  registered sink wins (D3). It is deterministic, and no such device is known.
- [The card's keys do not follow a rebound `queue_move_up` / `queue_move_down`]
  → this matches the Snapcast screen's window-local keys. Recorded as a
  non-goal.
- [BlueZ is absent] → the paired list is empty. Ranked Bluetooth devices still
  match by address when they connect.

## Migration Plan

No data migration. An absent `[output_priority]` table is an empty ranking, so
behaviour stays as today until the user ranks a device. An older mbv's config
parse does not deny unknown tables, so it ignores the table. Rollback: revert.
The table stays in `config.toml` and has no effect.

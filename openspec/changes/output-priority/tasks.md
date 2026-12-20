# Tasks

Each group may leave the workspace unbuildable when its note says so; the next
group expects that state. The final group restores every gate.

## 1. Domain docs

- [x] 1.1 Add the `### Output priority` term to `CONTEXT.md`: the ranked, saved list of this machine's output devices, the four events, the system-default fallback, and that it overrides a manual pick. Give it an *Avoid* line. Update `### Output device` (Bluetooth identity is the address; the Owner holds the choice; a manual pick lasts until the next Output priority event and is never saved) and `### Speaker control` (state comes from the local Owner; the automatic mark). Verify with `make docs-links`.
- [x] 1.2 Read `docs/adr/README.md`, then write `docs/adr/0052-the-owner-holds-the-output-worker.md`: the PipeWire output worker and the Output priority rule run in the local Owner behind a Local hook, never in a Client and never in packaged `mbvd`, and why (one writer of mbv's stream routing; switching with no window). Link it from `CONTEXT.md#output-priority`. Verify with `make docs-links`.

## 2. Configuration (`mbv-config`)

- [x] 2.1 Add the `OutputPriority` type (`Vec<PriorityDevice>`, where `PriorityDevice` is `Bluetooth { address } | Sink { name }` plus `label`) and parse the `[output_priority]` table as design D5 states: array order is rank; an entry with both or neither key is dropped with a warn log; an absent table is empty. Add one `#[case]` table test in the crate's `tests/` binary for the parse contract: valid entries keep order, a malformed entry is dropped, an absent table is empty. Verify with `make test PKG=mbv-config`.
- [x] 2.2 Add `save_output_priority_at(path, &OutputPriority)`, which holds the shared config lock (`lock_config_at`) across its read-modify-write and keeps every other table. Test the contract that a save keeps a `[snapcast]` table that is already in the file. Verify with `make test PKG=mbv-config`.

## 3. Output worker rule (`mbv-audio-output`)

- [x] 3.1 Read the Bluetooth address from `node.name` into a new `OutputDevice::bluetooth_address: Option<String>` (design D3; the registry event does not carry `api.bluez5.address`). Add the pure address function and test it with one `#[case]` table: `bluez_output.F4_2B_7D_11_33_6D.1` gives `F4:2B:7D:11:33:6D`; the same address with a different suffix gives the same address; a non-Bluetooth name gives `None`. Add the pure `pick(ranking, sinks)` function of design D2 and D3 (Bluetooth entries match by address, case-insensitively, first registered sink wins; sink entries match by `node.name`; `None` when no ranked sink is present). Test `pick` with one `#[case]` table: first ranked present, second ranked when first absent, Bluetooth match by address with a different sink name, none present gives `None`. Verify with `make test PKG=mbv-audio-output`.
- [x] 3.2 Add `ChoiceSource { Priority, User }` to the registry state and the snapshot (`chosen` becomes the name plus its source), and add the `applied` flag that the first `core.sync` `done` sets (design D2). Verify with `make checks PKG=mbv-audio-output`.
- [x] 3.3 Apply the rule at the four sites of design D2: a ranked sink added, the chosen sink removed (or, with no choice, the default sink removed), `AudioOutputCommand::SetPriority(Vec<PriorityDevice>)`, and the initial roundtrip. Apply nothing before `applied`. Write nothing when the result equals the current device. `Choose` sets `User`; the rule sets `Priority`; a `None` result clears and sets no source. Test the fold contracts on `RegistryState` without a daemon: a ranked sink added after a manual pick takes over; an unranked sink added does not; removal of the chosen sink falls to the next ranked present sink, else to the default; nothing applies before the roundtrip. Verify with `make test PKG=mbv-audio-output`.
- [x] 3.4 Add the `on_change` callback to `AudioOutputWorker::start` and `start_with`, called after each snapshot publish (design D7). Verify with `make checks PKG=mbv-audio-output`. Callers in `mbv-client-core` break here; group 8 removes them.

## 4. BlueZ watcher (`mbv-desktop`)

- [x] 4.1 Add `mbv_desktop::bluez` with `PairedAudioDevice { address, name }` and the pure filter of design D4: keep a device when `Paired` is true and `UUIDs` holds the A2DP Sink or the LE Audio ASCS UUID; ignore `Class` and `Icon`. Test the filter with one `#[case]` table: A2DP Sink with no class (kept), LE Audio only (kept), Handsfree only (dropped), unpaired with A2DP Sink (dropped). Verify with `make test PKG=mbv-desktop`.
- [x] 4.2 Add the watcher thread, compiled out of test builds like the MPRIS publisher: a current-thread tokio runtime, a system-bus `zbus::Connection` (zbus 5.19.0, the existing dependency), `GetManagedObjects` on `org.bluez` `/`, then `InterfacesAdded`, `InterfacesRemoved`, and `PropertiesChanged` on `org.bluez.Device1`. Publish the filtered list through a shared cell and call an `on_change` callback. No bus or no `org.bluez` gives an empty list and one warn log. Verify with `make checks PKG=mbv-desktop`.

## 5. ctrl vocabulary (`mbv-ctrl`)

- [x] 5.1 Follow `docs/recipes.md` "Add a ctrl protocol variant" steps 1 to 4 for design D6: `CTRL_CAP_OUTPUT_DEVICES`, `OutputDevicesState` and its member types, `CtrlEvent::OutputDevices`, `CtrlCmd::ChooseOutputDevice`, and `CtrlCmd::ApplyOutputPriority`, with pinned wire tags and arms in `requires_owner` (true) and `mutates_owner_queue` (false). Extend the pinned-tag and round-trip tests in `tests/ctrl/wire.rs` and add the handshake case in `tests/ctrl/handshake.rs`. Verify with `make test PKG=mbv-ctrl`.
- [x] 5.2 Add the fixtures for the new shapes under `protocol/ctrl/v10/` and regenerate the schemas (recipe step 8). Verify with `cargo nextest run -p mbv-ctrl conformance`.

## 6. Owner runtime (`mbv-daemon`)

- [x] 6.1 Add the `OutputDeviceHost` trait of design D1 and the `output_devices: Option<Box<dyn OutputDeviceHost>>` field on `LocalOutputHooks`. Set `output-devices` in `DaemonHelloCaps` when the Local hooks are present. Record the peer capability in `HelloClassification` and on the client record (recipe step 5). Verify with `make checks PKG=mbv-daemon`.
- [x] 6.2 Add `DaemonEvent::OutputDevicesChanged` and its handler: send `CtrlEvent::OutputDevices` to each peer that advertised `output-devices`, and send the current state once on such a peer's handshake. With no host, send a state with `pipewire: Unreachable`. Test with a stub host: a capable peer gets the state on handshake and on change; a peer without the capability gets nothing. Verify with `make test PKG=mbv-daemon`.
- [x] 6.3 Handle `ChooseOutputDevice` (host `choose`) and `ApplyOutputPriority` (reread `[output_priority]` from `config.toml`, then host `set_priority`) in `control.rs`; ignore both from a peer without the capability. Load the ranking once at Owner start and hand it to the host. Call `set_snapclient_match` when the Snapclient supervisor starts or stops this machine's Snapclient. Test with a stub host: `ApplyOutputPriority` passes the saved ranking; a command from an incapable peer reaches no host call. Verify with `make test PKG=mbv-daemon`.

## 7. Owner program (`mbv-owner`)

- [x] 7.1 Add the `mbv-audio-output` dependency (path) to `mbv-owner`. Build the `OutputDeviceHost` from `AudioOutputWorker::start` and the BlueZ watcher, convert their output into `OutputDevicesState` (design D6), and wire both `on_change` callbacks to send `DaemonEvent::OutputDevicesChanged`. A failed worker start passes `None`. Verify with `make checks PKG=mbv-owner`.

## 8. Client core (`mbv-client-core`)

- [ ] 8.1 Remove `start_audio_output`, `sync_audio_output`, the `AudioOutputHandle` seam, its test stubs, the `sync_audio_output` call in `client_core.rs`, and the `mbv-audio-output` dependency. Delete the tests that covered only the removed worker wiring. Verify with `make checks PKG=mbv-client-core`.
- [ ] 8.2 Decode `CtrlEvent::OutputDevices` (in `mbv-remote-player` `connect.rs`, mapped to a `PlayerEvent`) and store the newest state from the local Owner in one `App` field, written from two places: an exhaustive arm in `handle_player_event` and a new arm in `drain_home_event` (design D8). Test the contract that a state that arrives on the home link while a peer is active shows after the Client returns to local. Make `audio_output_snapshot` return that state, and make `audio_output_availability` return `Unavailable` when the local Owner did not advertise `output-devices` or reports `pipewire: Unreachable` (design D9). Update the existing availability tests to the new source. Verify with `make test PKG=mbv-client-core`.
- [ ] 8.3 Make `choose_audio_output` send `ChooseOutputDevice` to the local Owner, keeping today's guards. Add the Output priority intents of design D8 (rank at a position, move, remove), each of which saves through `save_output_priority_at` and then sends `ApplyOutputPriority` when the local Owner advertised `output-devices`. Add the card projection read that merges the saved ranking with the newest state (design D8). Test the projection contract with one `#[case]` table: a ranked absent device shows off with its saved label; a present unranked sink and a paired absent Bluetooth device show as not ranked; no state shows ranked rows without status. Verify with `make test PKG=mbv-client-core`.

## 9. GUI Client (`mbv-gui`)

- [ ] 9.1 Claim `output-devices` in the GUI Client's hello on the local Owner link only: add it to `hello_claims` gated by `endpoint.is_local()`, as `named_queues` is, and push it in `handshake.rs` under that claim, never to a peer. Remove the `mbv-audio-output` dependency and read the ctrl types. Feed the Speaker dropdown's device rows from the new state and carry the automatic mark when the chosen source is `Priority` (design D9). Extend the existing speaker frame test for the mark contract: a Priority choice marks its row, a User choice and "System default" do not. Verify with `make test PKG=mbv-gui`.
- [ ] 9.2 Add the Output priority card to the Playback section after its other cards: the frame projection, the two groups, and row acts that name the device identity. Verify with `make checks PKG=mbv-gui`.
- [ ] 9.3 Add the card's drag through the shared drag mechanics (design D8): the two groups as the drop target; a drop ranks, reorders, or removes; Esc and a new press cancel with no save. Test the drop contract: a drop above the first ranked row ranks the device first. Verify with `make test PKG=mbv-gui`.
- [ ] 9.4 Add the card's window-local keys in `window/settings/keys.rs` (design D8): Up and Down move the cursor, Alt+K and Alt+J move the row across the group boundary, Enter ranks last or removes. Test the key contracts in the settings keys tests: Alt+J on the last ranked row removes it; Enter on a not-ranked row ranks it last. Verify with `make test PKG=mbv-gui`.

## 10. Integration

- [ ] 10.1 Run `make format`, `make checks`, and `make test` for the whole workspace and fix every failure.
- [ ] 10.2 Run `make docs-links` and fix every broken link or anchor.

## Workflow follow-up

- Sync the delta specs and archive the change only when the user approves the PR for merge.

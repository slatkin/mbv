# Tasks

## 1. Stream identity

- [ ] 1.1 Live check by the user before code (design Risks): with mpv started with `--audio-client-name=mbv`, `pw-dump` shows the stream node's `application.name = "mbv"`; `pw-metadata <stream-id> target.object <sink-serial> Spa:Id` moves the stream live; and the Owner's Snapclient node carries `application.process.binary = "snapclient"`. Record the result in this task. Do not run it; ask the user.
- [ ] 1.2 Add `--audio-client-name=mbv` to the mpv spawn arguments in `crates/mbv-player/src/mpv_session/spawn.rs`. Verify: extend the existing spawn-arguments test with the new argument; `make test PKG=mbv-player` passes.

## 2. `mbv-audio-output` crate: worker and snapshot

- [ ] 2.1 Create `crates/mbv-audio-output` (Cargo.toml with the workspace `pipewire = "0.10.1"` dependency as `mbv-visualizer` declares it; `src/lib.rs` + `src/error.rs` with an `AudioOutputError` type) with the model `AudioOutputSnapshot { sinks: Vec<OutputDevice>, default_sink: Option<String>, chosen: Option<String>, local_streams: usize }`, `OutputDevice { name, description }`, and the `AudioOutputWorker` skeleton cloned from `PipeWireWorker` (design D4): named thread, startup handshake with timeout, `pw::channel` stop and command control, snapshot behind `Arc<Mutex<Option<_>>>` drained by `try_lock`, failure mpsc, `Drop` joins, `start_with(connect)` seam. Verify: `make test PKG=mbv-audio-output` passes with one test that injects a connect failure and asserts `Failed`. No test connects to a real PipeWire.
- [ ] 2.2 Registry enumeration: bind `Audio/Sink` nodes as devices and `Stream/Output/Audio` nodes that match design D3 as mbv streams; bind the `default` Metadata global and read `default.audio.sink`; handle `global_remove`. Keep the matching and the snapshot fold as plain functions over property maps. Verify: unit tests on those functions — a sink appears and leaves; an `application.name = "mbv"` stream matches; a `snapclient` stream matches only with the Snapclient match on; another application's stream never matches.
- [ ] 2.3 Commands `Choose { sink_name: Option<String> }` and `SetSnapclientMatch(bool)`: write or clear `target.object` (the sink's current `object.serial`) on each mbv stream; re-apply the held choice to each new mbv stream; clear the choice and the written keys when the chosen sink is removed (design D2). Keep the decision of which metadata writes to make a plain function. Verify: unit tests — choose writes one key per mbv stream; a new stream gets the held choice; removal of the chosen sink yields clear writes and `chosen = None`; a reappearing sink yields no write.

## 3. Client core

- [ ] 3.1 Add the worker to `App` beside the visualizer fields (`audio_output`, `audio_output_snapshot`, `audio_output_failed`), `App::start_audio_output()` (once, at the first tick, latch on failure) and `App::sync_audio_output()` next to `sync_visualizer()` in `client_core.rs` (drain, latch on a runtime failure). Send `SetSnapclientMatch` from the committed Snapcast enabled and play-here facts at start and on each change. Verify: `make test PKG=mbv-client-core` with a stub worker seam (`app/test_seams.rs` pattern): start-once, failed-start latch, runtime-failure latch.
- [ ] 3.2 Add `App::set_player_volume(percent)` (design D5: clamp to `0..=volume_max`, `SetVolume` to `shown_queue_owner_player()`, update `ui_volume`, save prefs). Verify: one test that the shown Player owner receives the clamped `SetVolume`.
- [ ] 3.3 Compute `AudioOutputAvailability` (`Local { current_device }`, `Remote { where_label }`, `Unavailable`) from the playback-target state and `audio_output_failed` (design D7). Verify: a `#[case]` table — local with a choice, local without a choice (system default's description), Cast target, remote Player owner, latched failure.
- [ ] 3.4 The Speaker dropdown as a core-held popover (design D8): the open fact and cursor row in the core, a Keyboard Router layer (Up/Down, Left/Right ±5, `m`, Enter, Esc), and the act handlers — volume set, mute toggle, choose device by `node.name` (a name absent from the live snapshot is a no-op), system default. Device acts are no-ops unless the availability is `Local`. Verify: router tests for each key; one test that a device act while `Remote` sends no command.

## 4. Messages and frame

- [ ] 4.1 Add the window-to-core acts in `mbv-ui-msg` (open/close the Speaker dropdown, set volume, toggle mute, choose device `{ name: Option<String> }`) and map them in the GUI bridge to the App intents. Verify: `make test PKG=mbv-gui` act-mapping test passes.
- [ ] 4.2 Add a `GuiSpeaker` frame part (open, cursor, volume, volume_max, muted, availability, device rows with checked and system-default marks) built from the core state, and `subtitle` on the target chooser's local row (design D9). Verify: frame-build tests — the rows follow the snapshot; the local row's subtitle names the current device; no subtitle while not `Local`.

## 5. Window

- [ ] 5.1 Add the Lucide `speaker` icon to `window/icons.rs` (from `@lucide/svelte` 1.70.0, as the other icons). Paint the Speaker control on the Library Status bar's right end and on the Queue footer line while the Library panel is hidden, with its tooltip from the availability. Verify: painted-structure tests — the icon paints on each status row form; the tooltip names the device.
- [ ] 5.2 Paint the dropdown as a MENU card: the header (where the audio plays when not `Local`), the volume range row (reuse `popup/menu/range.rs`), the mute row, a separator, "System default" and the device rows with the checked and default marks; disabled device rows while not `Local`. Each row sends its own act. Verify: painted-structure tests for the `Local` and `Remote` forms.
- [ ] 5.3 Paint the chooser's local-row subtitle in `queue_target_control.rs`. Verify: extend the existing chooser paint test.

## 6. Docs and gates

- [ ] 6.1 `CONTEXT.md`: correct the *Status bar panel* entry (the GUI Client paints no volume or mute there before this change), and add *Speaker control* and *Output device* with their *Avoid* lines (avoid: mixer, sound menu, output target).
- [ ] 6.2 Run `make format`, `make checks` and `make test` for `mbv-player`, `mbv-audio-output`, `mbv-client-core`, `mbv-ui-msg`, `mbv-gui`. Verify: all gates clean.
- [ ] 6.3 Spec conformance pass: walk `specs/local-audio-output/spec.md` scenario by scenario against the code. Each scenario has a test or a named manual check for the user's live test (the Bluetooth move, the Snapclient move, a new mpv stream keeping the choice, the headset disconnect).

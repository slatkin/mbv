# Tasks

Every task is in `crates/mbv-gui` unless it names another path. Run `make format` after each Rust task. A unit can end with the crate not yet building, if its last task records this for the next unit.

## 1. Window attributes and size (design D6)

- [ ] 1.1 In `window/launch/attributes.rs`, add a pure `fit(wanted: LogicalSize<f64>, output: Option<LogicalSize<f64>>) -> LogicalSize<f64>` that takes the smaller value of each axis, and `settings_window_attributes(output)` with the title, the app id `io.github.slatkin.mbv-gui.settings`, `with_transparent(false)`, equal surface, min, and max sizes of `fit(760 x 560, output)`, and `with_resizable(false)`. Verify with one `#[case]` table in `launch/tests.rs` for the contract *the window fits the output* (an output larger than 760 x 560, one smaller on one axis, and no output) and one test for the contract *the Settings app id is not the main app id*.

## 2. The Settings window root (design D1, D5, D7, D8)

- [ ] 2.1 Add `window/settings_window.rs` with a `SettingsWindowRoot` component. It provides `Sections`, `CoreLink`, the theme, the `Rc<PinAvailability>` context, a `Signal<PinState>` mirror, and one `SettingsState` built with `PinnedSettings` over its own `Sections`, the mirror, and the pin host. It also provides its own `ViewportSize`, `DragGesture`, and `ListDragSession`, and carries the root drag handlers from the main root (`app/drag.rs`). It renders `SettingsScreen`, `overlay_layer(sections.overlay)`, and the toast stack, and no global header. Its root element carries `ROOT_ELEMENT_ID` and takes focus on mount. Verify that `make checks PKG=mbv-gui` builds the module.
- [ ] 2.2 In `SettingsWindowRoot`, measure the root container minus the 260 px sidebar with the function that the main root uses for `settings_screen_arrangement`, and pass the result as the `arrangement` prop. Move that function to a place both roots can reach if it is private to `app.rs`. Verify that `make checks PKG=mbv-gui` passes.
- [ ] 2.3 In `SettingsWindowRoot`, add the keydown forward from `window/input.rs` with a `KeyRoute` that runs `screen_gate.rs` over the window's `SettingsState`: the overlay and prefix step first, then the Settings steps. Keys that those steps leave go to the core through `CoreLink`. Verify that the existing `screen_gate` and `settings/keys.rs` tests pass with `make test PKG=mbv-gui`.
- [ ] 2.4 In `window/launch/document.rs`, factor the document build (stylesheets, fonts, renderer) so it can build a document for `SettingsWindowRoot` as well as for the main root. Verify that `make checks PKG=mbv-gui` passes and the main document build has no behaviour change (`make test PKG=mbv-gui`).

## 3. Open and close (design D2, D9)

- [ ] 3.1 Add `ShellCommand::OpenSettingsWindow`, `ShellCommand::CloseSettingsWindow`, `ShellCommand::SettingsBatch(Box<GuiSectionBatch>)`, and `ShellCommand::SettingsPinState(PinState)` to the embedder event set. Add an exhaustive match arm for each in the app handler. Leave the bodies as no-ops that log for now, and record this for unit 3.3. Verify that `make checks PKG=mbv-gui` passes.
- [ ] 3.2 Add a pure `settings_window_edge(before: bool, after: bool) -> Option<ShellCommand>` and call it in the main drain after each `apply_batch`, with the presence of `sections.settings` before and after the batch. Send the command it returns. Also run it once at the first batch. Verify with one `#[case]` table for the contract *the window opens on the absent-to-present edge and closes on the present-to-absent edge* (the two edges, and no edge).
- [ ] 3.3 In `window/launch.rs`, implement `OpenSettingsWindow`: build the Settings document (2.4), seed its `Sections` and pin mirror from a snapshot of the main document's values (design D3), create the `View` with `settings_window_attributes` and the main window's monitor size, provide the window contexts, run `initial_build`, and store `settings_window: Option<WindowId>`. A second open does nothing. Implement `CloseSettingsWindow`: remove and drop the `View`, and set `settings_window` to `None`. A close with no window does nothing. Verify that `make checks PKG=mbv-gui` passes.
- [ ] 3.4 In `window_event`, handle `CloseRequested` for the Settings window id: do not pass it to the shell, and send `GuiSettingsCommand::Close` through the core link. For the main window id, drop the Settings `View` before the shell takes the event. Keep the re-dock path (`launch.rs` around line 287) unchanged for the Settings window, so a pin or an unpin replaces only the main `View`. Verify that `make checks PKG=mbv-gui` passes.
- [ ] 3.5 In `window/app.rs`, remove the `SettingsScreen` branch from the panel row, and remove the main root's `SettingsState` and its context. Pass `None` for the Settings store to the main key route. Drop `settings_open` from the top-bar placement (`top_bar_in_library`, `top_bar_in_queue`), from `header_screen`, and from `mini_browse`, so the main window's header and the pinned Mini browse do not change when Settings opens. Keep the Reset UI State effect in a form that does not need a `SettingsState`. Update or delete the main-root tests that assert the Settings screen in the main window. Verify with `make test PKG=mbv-gui`.

## 4. Forwarding (design D3)

- [ ] 4.1 In the main drain, while the Settings window is open, forward each applied `GuiSectionBatch` as `ShellCommand::SettingsBatch`. In the app handler, apply it to the Settings document's `Sections` in its runtime with `apply_batch` and request a redraw of the Settings window. Verify that `make checks PKG=mbv-gui` passes.
- [ ] 4.2 In the main root, add an effect that reads the pin state and sends `ShellCommand::SettingsPinState` while the Settings window is open. In the app handler, write the value into the Settings pin mirror in the Settings runtime. Verify that `make checks PKG=mbv-gui` passes.

## 5. The input gate and activation (design D4, D10)

- [ ] 5.1 Add a pure `gated(event: &WindowEvent) -> bool` that is true for `PointerButton`, `PointerMoved`, `PointerEntered`, `PointerLeft`, `MouseWheel`, `KeyboardInput`, `ModifiersChanged`, and `Ime`, and false for all other events. In `window_event`, drop a gated event for the main window id while `settings_window` is `Some`, before the shell or the tooltip sees it. Verify with one `#[case]` table for the contract *input is dropped and window-state events pass* (one pointer event, one key event, one resize, one focus event).
- [ ] 5.2 In `window/activate.rs`, add a token request on a given surface through the existing `xdg_activation_v1` binding, and an activate step that gives that token to another surface. On a dropped `PointerButton` press on the main window, request a token on the main surface and activate the Settings surface. With no token, call `request_user_attention` on the Settings window. Extend the existing pure `step` tests only if the choice of outcome changes. Verify that `make checks PKG=mbv-gui` passes.
- [ ] 5.3 In the drain's `come_forward` path, activate the Settings window and not the main window while the Settings window is open. Verify with a test of the pure choice in `activate.rs` for the contract *a second launch brings Settings forward while Settings is open*.

## 6. The pinned window (design D10)

- [ ] 6.1 In the drain's `toggle_panel`, do nothing and log one `gui_pin` info line while `sections.settings` is present. Verify with a test in the drain's or the pin module's tests for the contract *a toggle while Settings is open changes no pin state* (`gui-pin-window`, *Toggle while Settings is open*).

## 7. Toasts, dialogs, and per-window hooks (design D8, D11)

- [ ] 7.1 In the main root, mount neither the toast stack nor the overlay layer while `sections.settings` is present. Verify with `make test PKG=mbv-gui`.
- [ ] 7.2 Make the app handler's tooltip state (`tooltip`, `tooltip_hold`) a map keyed by `WindowId`. Each document provides its own tooltip signals. Dismissals and timers act on the state of the window that sent the event. In `window_event`, run `apply_viewport` (main `ViewportSize` and `WindowEvent::Viewport`), `apply_pointer_target`, `focus_lost`, and the video stage only for the main window id. For the Settings window id, write a resize or scale change into the Settings document's own `ViewportSize`. Verify that the existing tooltip tests pass with `make test PKG=mbv-gui`.

## 8. Docs (design D13)

- [ ] 8.1 Read `docs/adr/README.md`, then write `docs/adr/0053-gui-screens-may-open-in-their-own-windows.md` with D1, D3, D4, and the accepted limit that the compositor gets no dialog hint. Verify with `make docs-links`.
- [ ] 8.2 Rewrite the CONTEXT.md *Settings screen* definition: it shows in its own modal window, and the main window stays as it was. Update `docs/architecture/gui-client.md` where it says the Settings screen replaces the panel row. Verify with `make docs-links`.

## 9. Integration

- [ ] 9.1 Run `make format`, `make checks`, and `make test`, and fix every failure.

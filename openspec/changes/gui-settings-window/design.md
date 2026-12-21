# Design

## Context

See proposal.md for the reason for this change.

- The GUI runs one Dioxus document in one blitz `View`. `window/launch.rs` is the crate's own copy of the blitz-shell app handler. It owns `inner.windows: HashMap<WindowId, View>`. It already makes a `View` by hand: the re-dock for a pin or an unpin (`launch.rs:316`).
- One `View` holds one document, and one document holds one `VirtualDom`. dioxus-native `=0.8.0-alpha.4` has no API that opens a second window for one `VirtualDom`.
- The core thread sends `WindowEvent`s on one window channel. The root's drain (`window/app/drain.rs`) applies each `GuiSectionBatch` to the `Sections` store. A batch carries only the sections that changed.
- The Settings content (`components/settings_screen.rs`, `settings_sidebar.rs`, `settings_rows.rs`, `settings_status_bar.rs`, `components/field/*`, `window/settings/*`) reads `Sections` and `SettingsState`. It sends `GuiSettingsCommand` through `CoreLink`. Its key steps run through `window/screen_gate.rs`, and then the core's one Keyboard Router takes the key. The setup fields use the hover tooltip.
- The Settings content also leans on pieces that the main root hosts. The Output priority card's drag-to-reorder finds a `ListDragSession` with `try_consume_context` (`settings_output_priority/drag.rs`), and the main root drives that drag (its pointer move, release, and capture handlers). With no session, the drag silently does nothing. Removing a feed or a Service raises a core confirm dialog (`ask_confirm`), and only the main root's `overlay_layer` paints it. The daemon-lost dialog paints there too.
- `window_event` in `launch.rs` runs several hooks after the shell takes an event, for every window id, and they write into the main document: `apply_viewport` writes the window's size into the one `ViewportSize` and sends `WindowEvent::Viewport`; `apply_pointer_target` writes the main root's pointer-target signal; `Focused(false)` sends `focus_lost`; `restore_root_focus` finds the root by `ROOT_ELEMENT_ID`.
- In the main root, `settings_open` drives more than the panel row: the top-bar placement (`top_bar_in_library`, `top_bar_in_queue`), the header's screen mark (`header_screen`), and the pinned Mini browse (`mini_browse`).
- In the main root, `settings_open` (the `sections.settings` section is present) replaces the panel row with `SettingsScreen`. `SettingsState::sync_settings_frame(None)` resets the interaction state when Settings closes.
- winit-wayland `0.31.0-beta.4` reads a parent window only for its scale factor. It never calls `xdg_toplevel.set_parent`. `Window::focus_window` does nothing on Wayland (`common.rs:209`).
- blitz-shell's `CloseRequested` handling removes the window and ends the loop only when no window is left.
- `window/activate.rs` already binds `xdg_activation_v1` over winit's `wl_display`.

## Goals / Non-Goals

**Goals:**

- A second top-level window that renders the current Settings content with no change to that content.
- One source of truth: the core's Settings section decides whether the Settings window exists.
- An input gate on the main window that drops pointer and key input while Settings is open.

**Non-Goals:**

- A redesign of the Settings layout.
- Other screens in their own windows (Playlists, Snapcast).
- A dialog parent hint to the compositor. winit does not send one.
- A change to `mbv-client-core`.

## Decisions

### D1. A second `View` with its own `VirtualDom`

The Settings window is a second blitz `View`. Its document is a new `DioxusDocument` with a new `VirtualDom` whose root is a new `SettingsWindowRoot` component. That root provides `Sections`, `SettingsState`, `CoreLink`, the theme, the toasts, its own `ViewportSize`, and its own `DragGesture` and `ListDragSession` with the root drag handlers from the main root (`app/drag.rs`), so the Output priority reorder keeps working. It renders `SettingsScreen`, the overlay layer (`overlay_layer(sections.overlay)`), and the toast stack, and nothing more. It shows no global header. Its root element carries `ROOT_ELEMENT_ID` and takes focus on mount, as the main root does, so `restore_root_focus` gives the keyboard back after a click. The document uses the same stylesheets and fonts as the main document (`launch/document.rs`).

*Alternative:* one `VirtualDom` that paints into two windows. blitz does not support this, because each `View` owns its document. *Alternative:* a winit `xdg_popup` (`WindowType::Popup`). A popup is fixed inside its parent's area, and the user cannot move it. A pinned parent is a layer surface, and winit's popup needs a winit parent toplevel.

### D2. The core's Settings section opens and closes the window

The main drain watches `sections.settings`. When it changes from absent to present, the drain sends `ShellCommand::OpenSettingsWindow` to the app handler as an embedder event. When it changes from present to absent, the drain sends `ShellCommand::CloseSettingsWindow`. The app handler keeps `settings_window: Option<WindowId>`. An open when a window already exists does nothing. A close when no window exists does nothing. The core keeps its open state, its section, and its commands. `Open`, `Close`, Back, Esc, `settings_open`, `playlists_open`, Reset UI State, and the first-start open all go through the core, as they do now.

The main root no longer mounts `SettingsScreen`, and it no longer builds or provides a `SettingsState`. Its panel row always shows the panels. `settings_open` no longer feeds the top-bar placement, `header_screen`, or `mini_browse`, so the main window's header, its screen mark, and the pinned Mini browse stay as they were when Settings opens. Its key route passes `None` for the Settings store to `screen_gate.rs`. The gate (D4) keeps every key from the main document while Settings is open, so the main route never meets a Settings key. The Settings window root owns the one `SettingsState`. It builds that state with `PinnedSettings` over its own `Sections`, its pin-state mirror (D3), and the `Rc<PinAvailability>` that the launch already provides to the main root. When the window closes, its document drops, and the interaction state goes with it. This is the same result as `sync_settings_frame(None)` now.

*Alternative:* the app handler opens the window when it sees an `Open` command. A first-start open and a `settings_open` chord do not go through that path, so the section is the one trigger that covers all opens.

### D3. Section forwarding: a snapshot at open, then each batch

At open, the app handler takes a snapshot of the main document's `Sections` values. It reads them in the main `VirtualDom`'s runtime, and it seeds the Settings document's `Sections` with them before `initial_build`. After that, the main drain forwards each `GuiSectionBatch` that it applies to the app handler (`ShellCommand::SettingsBatch(Box<GuiSectionBatch>)`), while the Settings window is open. The app handler applies the batch in the Settings document's runtime (`vdom.in_runtime`, as `tooltip.rs` does), with the same `apply_batch`. The Settings document then gets every section, and not a subset that a later Settings page could outgrow.

The pinned Panel steps read the main root's `Signal<PinState>`. A signal belongs to the `VirtualDom` that made it, so the Settings document does not read the main one. The Settings document has its own `Signal<PinState>` mirror. The snapshot at open seeds the mirror. An effect in the main root that reads the pin state forwards each change (`ShellCommand::SettingsPinState(PinState)`), whatever wrote it, and the app handler writes it into the mirror in the Settings runtime.

*Alternative:* a second core-thread channel. A batch carries only the changed sections, so a late subscriber still needs a snapshot. The drain forward keeps one order of events.

### D4. The input gate on the main window

While `settings_window` is `Some`, the app handler's `window_event` drops these events for the main window id before the shell sees them: `PointerButton`, `PointerMoved`, `PointerEntered`, `PointerLeft`, `MouseWheel`, `KeyboardInput`, `ModifiersChanged`, and `Ime`. Redraw, resize, scale, focus, occlusion, and close events go through as now. Thus the main window keeps its last paint and its hover state, and it shows no change.

A dropped `PointerButton` press asks for activation of the Settings window: the app handler asks `xdg_activation_v1` for a token on the main window's surface, and gives that token to the Settings surface. When no token comes, it calls `request_user_attention` on the Settings window. This extends `window/activate.rs` with a token request. The bind code is already there.

The gate is a pure function `gated(event) -> bool` over the event kind, so tests can check it without a display.

*Alternative:* a gate in the Dioxus tree, for example an invisible cover element. The cover would still give hover, wheel, and focus events to the document, and the keydown forward would need its own check.

### D5. Keys in the Settings window

`SettingsWindowRoot` has the same keydown forward as the main root (`window/input.rs`: `on_keydown` with a `KeyRoute`). Its route runs `screen_gate.rs` with the Settings window's `SettingsState`: the overlay and prefix step first, so Enter and Esc still answer a confirm dialog, then the Settings steps. A key that those steps leave goes to the core's one Keyboard Router through `CoreLink`, as it does now. No new routing site comes into use. The Settings content's key behaviour does not change.

### D6. Window attributes and size

`launch/attributes.rs` gets `settings_window_attributes(output: Option<LogicalSize<f64>>)`. It sets:

- the title `mbv — Settings`;
- `WindowAttributesWayland::with_name("io.github.slatkin.mbv-gui.settings", "mbv")`;
- `with_transparent(false)`;
- a surface size, a min surface size, and a max surface size, all equal to `fit(760 x 560, output)`;
- `with_resizable(false)`.

`fit` takes the smaller value of each axis. The output is the main window's `current_monitor()` size divided by its scale factor. With no monitor, the size is 760 x 560. `fit` is pure and has tests.

### D7. The Settings content's layout rules

`SettingsScreen` takes its `arrangement` prop, as it does now. The Settings window root measures its own root container minus the fixed 260 px sidebar, with the same function that the main root uses for `settings_screen_arrangement`. That container reads the Settings window's own `ViewportSize` (D11). No layout rule, token, or component changes.

### D8. Toasts and confirm dialogs

The Settings window root mounts the same toast stack component and the same overlay layer over its content. While `sections.settings` is present, the main root mounts neither the toast stack nor the overlay layer. A confirm dialog that a Settings action raises (removing a feed or a Service), and the daemon-lost dialog, then show in the Settings window, where the user can answer them. Both documents get the `toasts` section, so a toast that lives on after Settings closes shows in the main window.

### D9. Closing

- `CloseRequested` for the Settings window: the app handler does not pass the event to the shell. It sends `GuiSettingsCommand::Close` through `CoreLink`. The window closes when the section goes absent (D2).
- `CloseRequested` for the main window: the app handler removes and drops the Settings `View` first, then passes the event to the shell. No window is left, so the loop ends.
- Pin and unpin re-dock: a re-dock replaces only the main window's `View`. The Settings window stays. The gate and the activation use the new main window id.

### D10. The pinned window

- `toggle_panel` in the drain does nothing while `sections.settings` is present, and logs one info line. The Owner answers `--toggle` before the GUI acts, so `--toggle` exits with status 0.
- The main window gets `Focused(false)` when the Settings window takes the focus. The current `focused_out` path then moves a Full view to the Queue view (`pinned_focus_loss_view`). No new code is needed. The redock guard does not mark this focus change, so it counts as a focus loss.
- A `FocusWindow` from a second launch (`activate.rs`) while Settings is open activates the Settings window, and not the blocked main window. This follows from D4: the main window takes no input while Settings is open.

### D11. Per-window hooks in `window_event`

The app handler's tooltip state (`self.tooltip`, `self.tooltip_hold`) serves the main document only. It becomes a per-window state keyed by `WindowId`, and each document provides its own tooltip signals. The Settings fields then show their tooltips in the Settings window.

The other hooks that run after the shell takes an event serve the main document, and they run only for the main window id: `apply_viewport` into the main `ViewportSize` and `WindowEvent::Viewport`, `apply_pointer_target`, `focus_lost`, and the video stage. For the Settings window id, a resize or scale change writes the size into the Settings document's own `ViewportSize`, and nothing reaches the core. Otherwise the Settings window's first `SurfaceResized` would lay the main window out at 760 x 560 and report that capacity to the core. `restore_root_focus` runs for both windows.

### D12. No new dependency

The change uses only the crates already pinned: `dioxus-native =0.8.0-alpha.4`, the blitz `0.3.0-beta.6` fork rev, `winit 0.31.0-beta.4`, and the `wayland-client` and `wayland-protocols` versions that `window/activate.rs` already binds.

### D13. Docs

- A new ADR 0053, *GUI screens may open in their own windows*. It records D1, D3, and D4, and the accepted limit that the compositor gets no dialog hint.
- CONTEXT.md *Settings screen* gets a new definition: it shows in its own modal window, the Settings window, and the main window stays as it was. The term keeps its name.

## Risks / Trade-offs

- [The compositor can tile the Settings window] → The fixed size and the separate app id give the compositor what it needs to float the window. A user rule can match the app id. The proposal accepts this limit.
- [The compositor can refuse an activation token with no input serial] → The fallback `request_user_attention` asks for attention. The user can still bring the window to the front through the compositor.
- [A snapshot taken at open misses a batch that is in flight] → The snapshot and the forward both run on the event-loop thread, in drain order: the open command and the next forwarded batch come in the order the drain sent them.
- [Two documents double the cost of style and layout while Settings is open] → The Settings document is small, and it exists only while Settings is open.
- [The main window's last hover stays painted while it is gated] → This is accepted. It makes the main window "look the same", and the next pointer move after close updates it.

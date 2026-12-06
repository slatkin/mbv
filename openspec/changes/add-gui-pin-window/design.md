# Design

## Context

The TUI pins through the external `pinwin` program (ADR 0033). The core's `app/pin.rs` builds
`pinwin` argv, and a worker thread runs one `pinwin` child per request. The core decides
"pinned" from the `PINWIN_PANEL` claim and `--in-panel`. The GUI never claims these, so for the
core the GUI is always unpinned.

These facts shape the design:

- winit-wayland `0.31.0-beta.4` (pinned by blitz-shell `=0.3.0-beta.6`) has no layer-shell
  support. `EventLoop::new` connects through `Connection::connect_to_env()`, which reads
  `WAYLAND_SOCKET`, removes it, and sets `CLOEXEC` on the fd. It does one registry roundtrip
  during `EventLoop::new`.
- A `wl_surface` that has the `xdg_toplevel` role can never take the layer-surface role. A
  live re-dock therefore needs a new toplevel.
- pinwin `0.4.3` is binary-only and GPL-3.0-or-later. Its proxy (`src/proxy/`) turns an app's
  toplevel into a layer surface, and it docks the next toplevel when its panel holds no window.
  Its tween configures the app one time per change: a grow configures first and then shows a
  growing strip from the docked edge, and a shrink crops the old buffer from the docked edge and
  configures at the end.
- blitz-shell `View` has public `doc`, `renderer`, and `window` fields, `View::init` is public,
  `View` suspends the renderer in `Drop`, and `BlitzShellEvent::Embedder` carries any embedder
  event to the `ApplicationHandler`. `View::init` does not resume the renderer: blitz-shell's
  own `can_create_surfaces` calls `view.resume()` after each `View::init`. mbv's
  `window/launch.rs` is a copy of `launch_cfg_with_props` that already handles the `Embedder`
  route.
- The root holds the window that it mounted with: `App` reads it through `use_window()`, which
  is `use_hook(consume_context::<Arc<dyn Window>>)`, and the window drain's `use_future`
  captures its `WindowId` for the `Quit` close (`window/app.rs`). A winit window is destroyed
  only when its last `Arc` drops.
- The Mini arrangement picks its one column from `MiniView` and from `playlists_open`
  (`painted_view`, `queue_column_shows`, `library_column_shows` in `window/app.rs`).
- `clamp_queue_width(width, container_width)` caps the Queue column at
  `max(400, min(800, container_width - 480))`, so the Library column keeps its Mini room.
- The GUI launch location is saved on the core thread from `GuiCore::gui_launch_state`
  (`core_thread/launch_restore.rs`), not by the window.
- The GUI paints the Library column, the Queue divider, and the Queue column in that fixed
  order (`window/app.rs`). The arrangement comes from the Library column width
  (`window/arrangement.rs`): Mini below 480 px, Wide from 880 px. The Queue column is 400 px by
  default, 800 px at most, and 72 px as the rail.
- `main.rs` spawns the core thread before `launch` creates the event loop.

## Goals / Non-Goals

**Goals:**

- The live re-dock in the same process, with the VirtualDom kept.
- One Wayland connection path on Wayland, so that Pin is always one press away.
- A panel seam with a mock, so that every GUI unit except the last wiring lands before the
  pinwin `embed` release exists.

**Non-Goals:**

- No change to the TUI pin or `mbv-tui --toggle`. The Tray's Pin and Unpin drive the GUI window
  (D13), and the Tray's left click changes only its target (D12).
- No saved hidden state: a hidden window is not remembered across a re-dock or a launch.
- No coordination between a GUI panel and a TUI panel. Two panels at the same edge overlap.
- No top or bottom dock: `[panel] side` has only `left` and `right`.
- No relaunch fallback. If the live re-dock fails in practice, a relaunch Pin is a new change.

## Decisions

### D1. The GUI links pinwin and hosts its proxy in-process

The GUI links pinwin's `embed` library and runs pinwin's proxy on one thread in the `mbv`
process. This amends ADR 0033 for the GUI only. A new ADR records it. The TUI keeps the external
program.

Alternatives:

- **The `pinwin` CLI, as the TUI does (rejected).** It needs one child process per request, so
  a live edge drag is not possible. It also needs `pinwin run` to start the app, so a pin of
  the running window is not possible.
- **A client of the pinwin daemon socket (rejected).** It keeps the process boundary and avoids
  the GPL, but a daemon can only proxy an app that it starts. The running GUI window cannot move
  behind it.
- **A winit fork with layer-shell, or a layer surface made with smithay-client-toolkit beside
  winit (rejected).** Blitz renders only into a winit window, and a fork of winit pins the whole
  window stack to mbv.

Consequence: the shipped `mbv` binary is a GPL-3.0-or-later combined work. The user accepted
this. The mbv source stays MIT. The packages ship the GPL text (D11).

### D2. The pinwin `embed` API that mbv needs

The API is a prerequisite pinwin change in `~/Dev/pinwin`, which only the user authorizes. mbv
needs this contract and nothing more:

```rust
pub mod embed {
    /// Owns the proxy thread. Dropping it ends the thread and closes the client end.
    pub struct Host { /* ... */ }

    impl Host {
        /// Connect upstream to `display` (a WAYLAND_DISPLAY value the caller read), check
        /// layer-shell, spawn the proxy thread, and return the client end of a socketpair.
        /// The thread reads no environment variable.
        pub fn start(display: &str)
            -> Result<(Host, std::os::unix::net::UnixStream), StartError>;
        /// Arm one panel: the next toplevel the client opens docks with `options`.
        /// Takes the options by value.
        pub fn open_panel(&self, options: PanelOptions) -> Result<(), PanelError>;
        /// Disarm the panel: the next toplevel the client opens passes through, also while
        /// the panel's own window still exists. The panel ends when that window is destroyed.
        pub fn release_panel(&self) -> Result<(), PanelError>;
        pub fn set_size(&self, px: u32, reserve: Reserve, tween_ms: Option<u32>)
            -> Result<(), PanelError>;
        pub fn set_edge(&self, edge: Edge) -> Result<(), PanelError>;
        pub fn set_gutters(&self, gutters: Gutters) -> Result<(), PanelError>;
        pub fn set_reserve(&self, reserve: Reserve) -> Result<(), PanelError>;
        /// The logical size of the panel's output, once known.
        pub fn output_size(&self) -> Option<(u32, u32)>;
        /// v0.5.1 (D12): hide the docked panel (commit no buffer, release the reserved
        /// strip, give up the keyboard), show it again (map it at the same size, give the
        /// reserved strip back, take the keyboard under on-demand), or toggle between the
        /// two. A call in the state it asks for changes nothing. A new panel starts shown.
        pub fn hide(&self) -> Result<(), PanelError>;
        pub fn show(&self) -> Result<(), PanelError>;
        pub fn toggle(&self) -> Result<(), PanelError>;
    }

    pub struct PanelOptions {
        pub edge: Edge,              // Left | Right (Top | Bottom unused by mbv)
        pub size_px: u32,
        pub reserve: Reserve,        // Push | Cover | None
        pub focus_ring: FocusRing,   // On { color: Rgb, width: NonZeroU32 } | Off
        pub gutters: Gutters,        // Gutters::new(left, right, top, bottom): i32
        pub tween_ms: Option<u32>,   // mbv always passes Some
    }
    // Layer: overlay. Keyboard: on-demand. Fixed for the embed panel.
    // PanelError and StartError are enums; the adapter maps each through Display
    // to pinwin's reason text.
}
```

The GUI-side `PanelOptions` (D3) keeps `focus_ring: Option<(red, green, blue, width)>` and
`tween_ms: u32`; the adapter maps `None` and a zero width to `FocusRing::Off`, and passes
`Some(tween_ms)`.

The contract rules are these:

- Every control call returns after validation. It never waits for a compositor roundtrip, so the
  GUI can call it on the window thread.
- No call exits the process, and no panic crosses the API.
- A panic on the proxy thread ends the host and closes the client end.
- The embed build links no tray, no daemon socket, and no TOML or JSON code.

The dependency is this line:

```toml
pinwin = { git = "https://github.com/slatkin/pinwin", tag = "v0.5.0", default-features = false, features = ["embed"] }
```

pinwin is not on crates.io. The latest stable tag is `v0.4.3`, which has no library, so
`v0.5.0` is the first usable version. Through it, mbv also gets `wl-proxy 0.1.5` (the latest
release, MIT OR Apache-2.0) and `libc 0.2`. Both are already compatible with mbv's lockfile.
No other new dependency is added. The socketpair is `std::os::unix::net::UnixStream`.

### D3. The `PanelHost` seam

`crates/mbv-gui/src/window/pin/host.rs` declares `trait PanelHost` with the D2 control methods
(no `start`) and `enum PinAvailability { Available(Box<dyn PanelHost>), Unavailable }`. The
pin logic depends only on the trait. Tests use a recording mock that can answer a scripted
`Err`. The real `PinwinHost` adapter over `pinwin::embed::Host` lands in the last wiring unit
(task group 9). Until then `main.rs` passes `Unavailable`, which hides the Pin control.

### D4. Connection order in `main.rs`

The new start order is:

1. `claim_swap_token`.
2. `applog::init`.
3. Load `GuiLaunchState.pinned` and `GuiPanelWidths`.
   Also load the `[panel]` section of the configuration (`mbv_config::load_config`, defaults
   on an error), because a pinned start docks before the core thread's first frame (D10).
4. If `WAYLAND_DISPLAY` is set, `Host::start(display)`. On an error, log one warning and use
   `Unavailable`.
5. On success, set `WAYLAND_SOCKET` to the client fd (`unsafe std::env::set_var` with a SAFETY
   note: no thread other than the Rust-only proxy and log threads exists).
6. Create the event loop. winit removes `WAYLAND_SOCKET`, and the proxy thread answers the
   roundtrip.
7. Spawn the core thread.
8. Run `launch` with that event loop.

`window/launch.rs` gets a `create_event_loop()` that `main.rs` calls in step 6, and `launch`
takes the loop. The core thread therefore spawns after `WAYLAND_SOCKET` is gone, so the Owner
and mpv never see it. `owner_link/start.rs` also removes `WAYLAND_SOCKET` from the Owner spawn,
as it removes the claimed panel variables.

Alternative: set the variable only for pinned launches (rejected). A live pin then needs a
process restart, which the user did not choose.

### D5. The live re-dock

A Pin or Unpin press sends `BlitzShellEvent::Embedder(Arc<RedockEvent>)` through the
`BlitzShellProxy` context. `MbvApplication::proxy_wake_up` handles it:

1. For a Pin, call `PanelHost::open_panel`. On an `Err`, send a warning toast through the
   core and stop (spec "A refused pin leaves the window as it was"). For an Unpin, call
   `release_panel`, and remember nothing else.
2. Take the old `View` out of `windows`. Move its `doc` out (swap in an empty `DioxusDocument`)
   and clone its `renderer`. Drop the old `View`, which suspends the renderer.
3. Call `View::init` with `WindowConfig::with_attributes(doc, renderer, attributes)`, then
   `view.resume()`, as blitz-shell's `can_create_surfaces` does. `View::init` gives the doc a
   new shell provider over the new window. The attributes come from the pure
   `redock_attributes(pinned, restore_size)`: a pinned window has no minimum surface size, so
   the 72 px rail fits. An unpinned window has today's minimum and the logical size that it had
   before the pin.
4. Provide the shell provider, the renderer, and the new `Arc<dyn Window>` at the root scope
   again, insert the view under its new `WindowId`, record that id as `MbvApplication`'s
   current window, and request a redraw. The context swap drops the last `Arc` of the old
   window, so the old toplevel is destroyed here.

The VirtualDom, every signal, and every component's local state live in the doc, so they
survive. For step 4 to drop the last `Arc`, no component holds the window or its id past its
first render:

- `App` does not call `use_window()`. It seeds `use_container_size` from a
  `consume_context::<Arc<dyn Window>>()` read inside the seed closure, which keeps no clone.
  Later sizes come through `ViewportSize`.
- The drain's `Quit` sends the embedder event `ShellCommand::CloseCurrent` and carries no
  `WindowId`. `MbvApplication::proxy_wake_up` answers it with `CloseWindow` for its current
  window, so a quit after a re-dock still ends the event loop.

A `RedockGuard` in the pin state ignores focus events from the start of a re-dock until the new
window's first presented frame (spec "A focus change that the GUI's own re-dock causes").

The spike is task group 2. It lands the re-dock with no panel host: a press re-creates a normal
window. That proves the doc hand-over before any pinwin code exists.

### D6. The pin state and the width rules

`window/pin/state.rs` holds `PinState { Unpinned, Pinned { view: PinnedView } }` with
`PinnedView { Queue, Full }` in a window-scope `Signal`.

While the window is pinned, the pure `pinned_columns(view)` picks the columns, and the root
reads it in place of `queue_column_shows` and `library_column_shows`. The Queue view shows the
Queue column only, and the Full view shows both columns. `MiniView` does
not change the pick. A pin leaves `MiniView` as it was, so an Unpin shows the Mini pick that
the window had before the pin.

The pure width function is:

```text
queue view width = queue_column_width(toggles, dragged_queue_width)   // 72 when collapsed
full view width  = saved full_view, else queue view width (expanded) + LIBRARY_WIDE_MIN_WIDTH_PX
```

`dragged_queue_width` is the stored value (`DraggedWidths.queue`, else 400 px), not the painted
`panel_widths` value: `panel_widths` clamps it to the container, and in the Queue view the
container is the window itself, so the window could never grow past 400 px.

The Full view width is clamped between the expanded queue width plus
`LIBRARY_MINI_MAX_WIDTH_PX` and the host's `output_size` width minus the gutters, when it is
known. `GuiPanelWidths` gets `full_view: Option<u32>` (serde default), and Reset UI State drops
it with the other widths.

The reserve mode for each request comes from the pure `pinned_reserve(view, config.reserve)`:
the Queue view uses `Push` when `reserve` is on and `Cover` when it is off, and the Full view
always uses `Cover`. This is the TUI's covering rule (`collapsed_reserve`).

The tween comes from the pure `pinned_tween(edge)`: `Some(0)` on a left dock, and `None` (the
panel's 200 ms) on a right dock. On a right dock both directions look right without a mirror. A
grow configures the GUI to the target width first, so the Library appears from the left. A
shrink crops from the right edge, so the Queue column stays visible. On a left dock the crop
would show the Library and hide the Queue, so the change snaps.

An effect in the root watches the view, the collapse toggle, and the dragged Queue width. It
sends one `set_size` when the computed width changes. The Owner and the core know nothing about
the pin.

### D7. The mouse transitions

- **Header.** `destination_pressed` gets the pin state. While pinned it does not touch
  `MiniView`. In the Queue view it sets the Full view after it activates the destination. In
  the Full view, a press on the already active destination sets the Queue view. An unpinned
  window keeps today's rule.
- **Play.** The core increments `user_play_epoch: u64` inside
  `collapse_pinned_view_after_play`, which every user play tail already calls after the Owner
  accepts the replace, and which the websocket Play handler never calls. The GUI frame projects
  the counter in the `panel` section. A changed value in the pinned Full view sets the Queue
  view. The counter is neutral: it names no Client.
- **Drawer.** `MbvApplication::window_event` forwards `WinitWindowEvent::Focused(false)` as
  `WindowEvent::FocusLost` on the window channel. The root sets the Queue view when the window is
  pinned, the view is Full, and the `RedockGuard` is clear. The GUI's menus and dialogs paint in
  the document, so they never move the keyboard focus.
- **Rail.** `Panel` masks `collapsed` with `library_visible || pinned`, and `QueueFooter` shows
  the collapse control on the same condition (issue #1066). A collapse in the Full view first
  sets the Queue view. The root does not mount `LibraryTopBar` while the window is pinned and
  collapsed.
- **Pin control.** `LibraryTopBar` paints a `HeaderIconButton` with the Lucide `pin` and
  `pin-off` glyphs beside the Settings control, only while the window has `Available`. The
  Lucide set adds both glyphs by name.

### D8. The inner edge handle

`window/pin/edge_handle.rs` paints a thin handle at the window edge away from the docked edge,
in the Queue view and the Full view. It reuses `PanelDivider`'s pointer capture and its
cancel-on-unmount rule. A window-relative x is not stable while a right-docked window grows
leftward, so the drag measures the pointer's distance from the docked edge: `x` on a left dock
and `width - x` on a right dock. The target width is that distance plus the offset at the
press.

Each pointer move sends at most one `set_size(target, reserve, Some(0))` per presented frame.
At the release, the Queue view saves through a new
`PanelWidthsStore::drag_pinned_queue_width`, which clamps to `QUEUE_PANEL_WIDTH_PX..=
QUEUE_PANEL_MAX_WIDTH_PX` (400..800 px) with no container room. `drag_queue_width` is not
used here: its clamp leaves the Library column its Mini room, and in the Queue view that caps
every drag at 400 px. The Full view saves through a new
`PanelWidthsStore::drag_full_view_width`. An unpinned window paints a stored width through
`panel_widths`, which narrows it to the container as today.
A refused size keeps the last accepted width and shows no toast during the drag.

### D9. The Panel settings in the GUI

In `mbv-ui-model` `SettingKey::scope`, `PanelSide`, `PanelReserve`, the four gutters,
`PanelAccent`, `PanelAccentColor`, and `PanelAccentWidth` become `AllClients`. `PanelWidth`,
`PanelWidthExpanded`, and the navigation key `Panel` (the entry that opens the TUI's Panel
page) stay `TuiOnly`. The TUI ignores the scope.

The GUI sidebar lists Panel after Display. Its rows are `PANEL_SETTING_KEYS`, filtered to
`AllClients`. They do not come from the `SETTING_SECTIONS` entry named "Panel", which holds
only the navigation key. Side and Accent color are cycle controls, Reserve
space and Accent are toggles, and the gutters and Accent width are steppers with a minus and a
plus control. A Shift press steps by 10, as the TUI's Shift step does. While the window is not pinned,
every Panel control sends the new `GuiSettingsCommand::PanelStep { setting, delta }`, and the
core thread calls `App::apply_panel_setting(key, delta)`. For the core the GUI is unpinned, so
that call validates and saves.

While the window is pinned, the pin module handles a Side, Reserve space, or gutter step before
the core does:

1. Read the projected `PanelConfig` (a new field of the `panel` frame section).
2. Compute the candidate with `mbv_ui_model::settings::changed_panel_config(key, config, delta,
   None)`.
3. Call `set_edge`, `set_gutters`, or `set_reserve` on the host. A Reserve space step in the
   Full view calls nothing.
4. On `Ok`, or when step 3 called nothing, send the new
   `GuiSettingsCommand::PanelSet { setting, config }` with that candidate. The core thread calls
   the new `App::set_panel_config(key, config)`, which saves the given candidate as
   `apply_panel_setting`'s unpinned branch saves its own. On `Err`, send the new
   `GuiPinCommand::Refused { reason }`, and the core thread calls `App::flash(reason, Warning)`.
   Nothing is saved.

The pinned path sends the value that the host accepted, never a delta. A delta would be
recomputed from the core's config, so two presses before the next frame would apply one step
to the window and save two. With the value, two such presses compute the same candidate from
the same projection, and the window and the saved value stay equal.

An accent step while pinned sends `PanelSet` and `GuiPinCommand::AccentDeferred`, which shows a
neutral toast. The toast texts live in mbv-gui.

Alternative: make the core's pinned-request path a Client port (rejected). The core's pinned
logic also drives the TUI's `PanelMode`, `pinned_width`, and `x` binding, so a GUI port would
need a second meaning for each of them.

### D10. The pinned state at start and at exit

`GuiLaunchState` gets `pinned: bool` (serde default `false`). The launch location is saved on
the core thread from `GuiCore`, which cannot read the window's `PinState`. The window therefore
sends `GuiPinCommand::Pinned(bool)` to the core thread at each accepted Pin and Unpin, `GuiCore`
holds the value, and `GuiCore::gui_launch_state` carries it. The orderly exit that already saves
the launch location writes it, and the window writes no launch-state file. The Client core
(`mbv-client-core`) still knows nothing about the pin. At start, when the value is `true` and
the host is `Available`, `can_create_surfaces` calls `open_panel` with the Queue view width, the
edge, gutters, reserve, and accent from the `[panel]` section that `main.rs` loaded (D4 step
3), before it calls `View::init` with the pinned attributes. The first frame's projected
`PanelConfig` replaces that value. A refusal logs a warning and opens a normal window. The
saved value changes only at the next orderly exit.

### D11. Licence notices

`LICENSES/GPL-3.0.txt` holds the GPL text, copied from pinwin's `LICENSE`. It ships in the same
places as `LICENSES/MPL-2.0.txt`:

- the `.deb` assets in `crates/mbv-tui/Cargo.toml`, and the tarball step and its `dpkg-deb`
  check in `.github/workflows/build.yml`;
- `PKGBUILD` and `PKGBUILD-git`, with `license=('MIT' 'GPL-3.0-or-later')`;
- the `Makefile` install.

The `README.md` gets one sentence that says the `mbv` binary is distributed under
GPL-3.0-or-later because it links pinwin. The crate `license` fields stay MIT, because they
describe the source.

### D12. Hide and show

The pinned window hides and shows as the TUI pinned panel does, and one compositor key works
for both Clients.

**pinwin.** pinwin `v0.5.1` adds `Host::hide`, `Host::show`, and `Host::toggle` to the embed
API (D2). They run the proxy's existing hide path (`src/proxy/hide.rs`), which the daemon build
alone compiles today: a hide ends a running tween, commits no buffer, and releases the reserved
strip; a show re-sends the layer state, gives the strip back, and takes the keyboard under the
on-demand mode. The embed build publishes no bus event. The dependency tag moves to `v0.5.1`.

**The trigger.** The `mbv` GUI binary accepts `--toggle` before anything else runs: no applog,
no config load, no window. It runs the new Owner action `toggle-panel` through the local
Owner-action client path that `mbv-tui --swap-panel` and `--open` use, and exits 0 on
`OwnerActionAccepted`. A refusal, or no running Owner, exits 1 with the reason on stderr when
stdin is a terminal, otherwise as a desktop notification, as `mbv-tui --toggle` reports.
`OwnerAction::cli_flag` names `--toggle` for the GUI binary, and the action stays out of
`OwnerAction::ALL`, so `mbv-tui`'s help and flag lookup keep its direct pinwin `--toggle`.

**The Owner.** One resolver serves the `toggle-panel` Owner action and the Tray's
`TransportCommand::TogglePanel`. It picks the newest attached pinned surface of either kind:

- a Client that reported a pinned window (below): the Owner sends it
  `CtrlEvent::TogglePinnedWindow` and accepts;
- a Client with the `pinned-surface` capability (a TUI pinned panel): the Owner runs the
  existing `TogglePanelHook` and accepts;
- none: the Owner refuses with "no pinned mbv window is open", and the Tray path drops it.

**The pinned-window fact.** The GUI advertises the new additive capability `pinned-window` in
its Hello and sends `CtrlCmd::ReportPinnedWindow { pinned }` when it attaches and after each
committed re-dock (D5 step 4). The Owner keeps the fact per Client and drops it with the
Client. It is not `pinned-surface`, so the TUI Unpin swap of a pinned TUI panel never reads it. The
Tray's Pin and Unpin read it through D13. The core carries the
report and the event as neutral Client facts; the core names no panel host. The GUI's core
thread forwards a received toggle to the window as `WindowEvent::TogglePinnedWindow`, and the
window calls `PanelHost::toggle` while pinned and ignores it while unpinned. A host `Err` logs
one warning and shows no toast, because the window that would show it is hidden.

**The window while hidden.** A hide gives up the keyboard, so the D7 focus-loss rule moves a
Full view to the Queue view, and a show restores the Queue view at its width. The GUI keeps one
hidden fact, the shell's frame gate (amendment 2026-12-01): an accepted toggle flips it, a
pinned window with a hidden panel presents no frame, and a show requests no frame. The first frame after a show waits for the layer-shell configure. pinwin
keeps its hidden flag when the panel window ends, so the gate does too: an Unpin of a hidden
panel opens a shown floating window, and a later Pin toggles the host first, which only clears
the host's flag while no panel window is open. A Pin, an Unpin, and a pinned start therefore
open the window shown.

### D13. The Tray's Pin and Unpin drive the GUI window

The Tray's Pin swap item is the one pin the Tray manages, and the pinned GUI window supersedes
the TUI pin for it. The Owner's `OwnerAction::SwapPanel` (the Tray item and `mbv-tui --swap-panel`)
picks its action in this order, each step returning at the first match:

1. A local Client that reported `pinned` (`pinned-window`, D12): the Owner sends it
   `CtrlEvent::SetPinnedWindow { pinned: false }`. No process starts.
2. A local `pinned-surface` Client (a TUI pinned panel) is not a Tray target. The TUI Pin swap
   is removed (spec pin-swap, REMOVED requirements): the Owner sends it nothing and starts no
   terminal `mbv-tui`. The panel still reaches the pinned-panel toggle (D12).
3. A local `pinned-window` Client that reports unpinned: the Owner sends
   `CtrlEvent::SetPinnedWindow { pinned: true }`. No process starts.
4. None: the Owner starts `mbv --pin`, a GUI window that opens pinned (`SwapDirection::OpenPinned`).
   It uses the Open launch path, so the one-shot token and the 10 s deadline apply. The GUI reads
   `--pin` in `main.rs` as a saved pinned bit: `pin_at_start = launch_state.pinned || --pin`.

The Tray label follows the same states. `AttachedClients::Pinned` holds when a pinned GUI window is
attached, so the label is Unpin exactly when step 1 applies. A report
calls `refresh_attached_clients`, so the label follows the window's pin state.

`SetPinnedWindow` is an additive `CtrlEvent` (no version bump). The Owner sends it only to a
connection that advertised `pinned-window`. The core carries it as the neutral Client fact
`PlayerEvent::SetPinnedWindow` and `ClientLifecycle::SetPinnedWindow`. The GUI core thread forwards
it through `PinnedWindowSink` as `PinnedWindowRequest::Set`, and the window's drain turns it into
`WindowEvent::SetPinnedWindow`. The drain checks `set_pin_changes(state, pinned)`, so a request the
window already satisfies sends nothing. Otherwise it sends the same `RedockEvent` a header press
sends, built by the shared `redock_event` in `window/pin/request.rs`. The options math has one owner.
A GUI window attaches with `pinned-window` even when no panel host started (X11, or no layer-shell).
On such a window a `Set(true)` request shows the warning toast `NO_PIN_HOST_REASON` through
`GuiPinCommand::Refused` and changes nothing. Gating the capability on the host is a follow-up.

The TUI Pin-swap machinery is removed (tasks.md, group 16). Its Owner launch, its registry surface
tracking, and its client-side handling are gone. The wire vocabulary `SwapPrepare`, `SwapQuit`,
and `SwapPrepared`, and the `pin-swap` capability, stay defined until a protocol version bump is
approved (`docs/recipes.md`, step 1). No Client advertises `pin-swap`.

## Risks / Trade-offs

- [A hidden window has no buffer on screen, so the compositor sends no frame callbacks, and a
  frame presented while hidden can hang the GPU driver's FIFO present for good.] → The live
  run of 2026-12-01 hit it: the window stayed hidden after a show, and its main thread was
  blocked inside the driver. The shell's frame gate (D12 *The window while hidden*) presents no
  frame while the panel is hidden and requests no frame after a show. The first frame waits for the layer-shell configure.

- [A pinwin proxy defect ends every Wayland GUI window, also for a user who never pins.] → The
  embed contract has no exit and no cross-API panic. A host that ends closes the connection,
  and the GUI exits as it does on a lost compositor. The Owner keeps playing, and the user can
  start the GUI again.
- [The live re-dock depends on Blitz internals of a pinned beta (`View` fields, renderer
  suspend and resume).] → The exact pins already freeze them, and task group 2 lands the
  re-dock first with no pinwin code. If the re-dock fails, the relaunch Pin becomes a new
  change.
- [The prerequisite pinwin `v0.5.0` does not exist yet.] → The `PanelHost` seam lets task groups
  1 to 8 land and pass the gates against the mock. Only task group 9 needs the tag. Task group 12
  needs `v0.5.1` for its last wiring row only.
- [`WAYLAND_SOCKET` is set while two Rust threads run.] → Both threads are Rust-only, and std
  serializes its own environment access. The variable is gone before the core thread spawns,
  so no C library on another thread reads it.
- [A GUI panel and a TUI panel at the same edge overlap.] → This is a documented limit (Non-Goals).
- [The Full view at the natural Wide width can be wider than a small output.] → The width clamps
  to the host's output width, and pinwin's validation refuses what is left.

## Migration Plan

Additive. Old `gui-launch-state` and `gui-panel-widths` files load with `pinned = false` and
`full_view = None`. There is no config key migration: the GUI reads the existing `[panel]` keys.
To roll back, revert the change. A saved `pinned = true` is then ignored as an unknown field.

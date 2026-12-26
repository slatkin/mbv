# mbv-gui Agent Guide

`crates/mbv-gui/` is the GUI Client: the `mbv` program, a Dioxus Native
window rendered by Blitz in the same process as its core thread (ADR 0039).
It links `mbv-client-core` for the shared state and rules. Read the root
`AGENTS.md` first for the workspace, the shared core,
the coding standards, and the test rules. This guide holds what applies to the
GUI edge; `docs/architecture/gui-client.md` is the full behaviour guide.

## Crate map

- `src/main.rs` — installs the app log, starts the core thread, waits for its
  attach outcome, then launches the window and joins the core thread after the
  event loop ends.
- `src/core_thread.rs` — the one dedicated, synchronous thread. It loads the
  configuration, runs the Owner attach campaign (`src/attach.rs`) and sends
  that outcome to `main`, then runs `ClientCore::tick` in a loop over a
  `GuiCore { app, gui }`.
- `src/gui_core.rs` + `src/gui_core/` — `GuiCore` and every GUI-only module:
  the Library panel, the Settings screen, the Playlists screen,
  `GuiClientState`, and the GUI routing entry (`gui_core::input`).
- `src/bridge.rs` + `src/bridge/` — the DTOs and the DOM-input translation.
  A bridge value is the batch that crosses the in-process channel, never a
  serialized wire.
- `src/window.rs` + `src/window/` — the Dioxus component tree: the root, the
  panel components, the leaves, the layout registry, the clocks, and the
  net provider.
- `src/art.rs` — the `mbv-art` URL builder; the core answers each load from
  its image cache.
- `src/sections.rs` + `src/sections/` — the section ledger, the mark rows, and
  the mark sources.
- `src/leaves.rs` — the `GuiSurfaceLeaf` adapters that take the `RegionTarget` a
  `GuiPointerAct` carries and run the per-target handling that emits `Msg`s. They
  never resolve a point.
- `src/window/components/` — the level tree. Each level is a module whose parts are
  `pub(in <level path>)`; only the entry component and its data types are `pub`. The
  bases are CONTROL, FIELD, POPUP (with MENU and DIALOG), BAR, SETTINGS ROW, PANEL,
  LIST (with LIBRARY LIST flat/tree, QUEUE, WORKSPACE), and HERO; the LIBRARY
  composite composes BAR + LIST + HERO + BAR, and TOAST has one owner. A child level
  is a submodule of its parent, so it can use the parent's parts; nothing outside the
  parent can.

The GUI Client is a workspace member outside `default-members`: the default
`cargo build` and nextest runs skip it, while `--workspace` clippy and fmt
cover it. The package is `mbv-gui`; its program is `mbv`. `make run` builds
`mbv` and `mbv-owner` together before it starts the window,
because the GUI starts its Owner from the sibling `mbv-owner` program and the
handshake refuses an Owner with an incompatible ctrl protocol version.

## Process rules

- One process, two threads. The window's event loop runs on the main thread.
  The core thread is synchronous and owns the `App`; no mbv code in `mbv-gui`
  is `async`. The `dioxus-native` asset resolver is the only tokio edge.
- The window's event handlers never touch the `App`. They translate the input
  and push it into the core channel through `CoreLink`. A handler that needs a
  core answer sends the request and reads the next batch.
- List interaction state (D11): the window owns scroll, hover, open tree nodes,
  filter text, and the rename draft, generic over `GuiListId` in one `ListStates`
  map; the Queue's viewport stays window-side too, and the window's one List
  drag lives in the `ListDragSession` provided from `window/app.rs` — pointer
  capture at the window root, `DragSourceSpec` opt-in per list level,
  `DropTargetSpec` registration per Drop target — not in a per-list reorder
  gesture. The core owns
  the data selection, the Queue's active row, marks, prefix mode, folds, and the
  open menu. Never reimplement a core interaction rule here, and never hold a
  second copy of a value the core owns.
- The tree level owns the accordion write: an open in `write_toggle` closes
  the key's open siblings, `list/library/tree/pinned.rs` derives the pinned
  band from the cached rows, and the band paints as an overlay at the top of
  the viewport's box — never `position: sticky`, which Blitz parses but never
  offsets, and never a layout-space band, which would move the scroll range.
  A Music destination paints one `Collection` role row per collection at
  depth 0 and its artist tree one depth deeper under it.
- The same write records the rows a toggle moves in the list state's
  `motion: Option<TreeMotion>` (`list/library/tree/motion.rs`): the row build
  marks them `Enter` or `Leave` on `ListRow`, the shell puts
  `data-row-motion` on the row's `li`, and `assets/app.css`'s
  `tree-row-enter` / `tree-row-leave` keyframes run 150 ms. Blitz reports no
  `animationend`, so the marks are retired by a one-shot timer from the window
  `Clock`, armed when the moving rows first paint; a new write replaces the
  record and cancels the timer, a rail jump clears it. A `Leave` row is laid
  out at no height and is no published key, parent, or open fact. Retire the
  marks, never add per-frame Rust, and keep a non-user open (the frame's open
  seed, the Playlists Refresh) moving no row.
- A surface the GUI does not present stays absent: no stub, no placeholder.
  The design canvas is the reference.
- The top bar holds no destination tab strip. `LibraryTopBar` paints the Home
  and Playlists routes and its trailing controls, and Mini's title slot takes
  the retired strip's place. Library navigation is one choice at the Library
  column's right edge, resolved by `right_nav_mode`
  (`src/window/app/views.rs`): the 240 px Library sidebar
  (`window/components/library_sidebar.rs`) while Wide paints no Hero, and the
  52 px right Navigation rail (`window/components/navigation_rail.rs`)
  everywhere else that stands a right edge, its floor carrying the collapsed
  Wide Hero's expand control. The sidebar pins nothing, groups a
  multi-library Service under a non-selectable heading, and a rail pin never
  reorders it. `nav_column_width` subtracts that column from the width a slot
  screen paints its content at.
- Artwork loads in process. The `mbv-art` scheme answers from the core's image
  cache, and the bundled fonts load through the window's net provider. Artwork
  bytes never cross the channel.
- Startup order (`add-gui-pin-window` D4) in `main.rs`: an Owner-action flag
  (`--toggle`, `--swap-panel`, `--open`) runs before everything, because it
  must work with no window and no configuration loaded (it runs the Owner's
  action through `run_local_owner_action` and exits). A normal launch then
  claims the swap token, init `applog`, loads the launch state, widths, and
  `[panel]` into the `PinStart` startup pin context, then starts
  `pinwin::embed::Host` when `WAYLAND_DISPLAY` is set. A failed start
  logs one warning and passes `PinAvailability::Unavailable`. On success,
  `WAYLAND_SOCKET` is set to the host's client fd, with the `unsafe` SAFETY
  note in `main.rs`. Then create the event loop, spawn the core thread, wait
  for that thread's attach outcome, and call `launch`: a failed attach reports
  and exits 1, so no window opens. Winit's Wayland connection reads and removes `WAYLAND_SOCKET`
  before the core thread spawns, so the Owner never sees it (its spawn strips
  it too, `owner_link/start.rs`). Set `WAYLAND_SOCKET` only here, and never
  after the event loop exists.
- A launch logs eleven `gui.startup.*` marks through `src/startup_marks.rs`,
  one per phase (`begin`, `event_loop`, `attached`, `run_app`, `window`,
  `window_created`, `initial_build`, `renderer`, `first_paint`, `redraw`,
  `first_frame`), each with `elapsed_ms` since `main`'s first
  statement. They
  are the only measurement of the window half's launch: everything between
  `begin` and `first_frame` is otherwise silent. Keep them one-shot, and add a
  mark rather than a timer when the launch needs another phase. The same module
  logs the program file's age and, while a launch over 1 s has no frame, a
  `no frame yet` sample of the main thread (`state`, `wchan`, `cpu_ms`,
  `major_faults`) each 500 ms.
- A saved pinned launch opens the Pinned window pinned: `open_startup_pin`
  (`src/window/pin/start.rs`) arms the host in `can_create_surfaces`, before
  `View::init`, and the root's first build reads the accepted flag. A refusal
  logs one warning and the window opens unpinned. A pinned start takes the
  Queue view with the Queue pick (D10).
- The pinned state holds the view and the Queue view's pick (`Pinned { view,
  pick }`, `src/window/pin/state.rs`). A header press in the Queue view browses
  in place and opens no Full view; only a drag of the inner edge past the Queue
  view's maximum opens it (`SNAP_PULL_PX`, `src/window/pin/edge_handle.rs`). The
  pick effects and the Find in Library reveal live in
  `src/window/app/pinned_pick.rs`.
- The Owner's pinned-surface toggle (D12) can hide and show this window: the
  core thread forwards `CtrlEvent::TogglePinnedWindow` as
  `WindowEvent::TogglePinnedWindow`, and the window calls `PanelHost::toggle`
  while pinned and ignores it while unpinned. A host refusal logs one warning;
  no toast shows, because the hidden window would have to show it. A hide
  gives up keyboard focus, so the focus-loss rule returns a Full view to the
  Queue view. The only hidden fact is the shell's frame gate
  (`window/pin/visibility.rs`): an accepted toggle flips it, a hidden panel
  presents no frame (`View::is_visible` is false), and a show requests no
  frame; the first frame waits for the layer-shell configure. A frame presented while hidden hangs the GPU driver's FIFO present
  for good. Keep no other hidden fact in GUI state; the full path is in
  `docs/architecture/gui-client.md`.
- The Tray's Pin and Unpin send `CtrlEvent::SetPinnedWindow`. The window re-docks
  through the shared `redock_event` (`window/pin/request.rs`), as a header press does,
  and a request the window already satisfies does nothing (`add-gui-pin-window` D13).

## Keyboard and pointer

- The window's own key router runs first (`src/window/`): a key the window
  consumes never reaches the core, and a key it does not consume goes to the
  core's Keyboard Router (`mbv_client_core::input`, mounted through
  `resolve_router_outcome`). The GUI Library panel takes its own keys here,
  before the shared router (ADR 0036).
- Never add a keyboard routing site in the core for the GUI. A GUI-only chord
  gets its `KeyPolicyGate` routing gate and its router capability fact, and it
  still resolves in the core's three router files. `KeyGate` is the
  presentation bucket the keybind registry carries; the routing gate is the
  core's `KeyPolicyGate`.
- Every action a pointer can reach keeps a key chord (the `gui-client` spec).
  A control whose core target the GUI has not ported is a documented no-op,
  never a wildcard.
- Dioxus handlers that send `GuiPointerAct { target: RegionTarget, gesture }` are
  the only pointer input path. A component's handler sends the target it painted;
  the core resolves it and runs the per-target handling. No component resolves a
  point, and no core code reads a rectangle. Popups stack by DOM order: Blitz
  hit-tests the topmost node.

## Sections and layout

- The core sends at most one `WindowEvent::Batch` per tick that changed state,
  through `SectionLedger::collect`. A section is present only when its value
  differs from the one the window holds; an omitted section leaves the
  window's value alone. A gated section builds only while a mark names it, so a
  new drain that changes a gated source needs its mark row or mark source.
- Lists are destination-neutral. The core mints `GuiListId` and `GuiRowKey` and
  sends `GuiListFrame` and `GuiHeroFrame`; the window answers with
  `GuiListIntent`/`GuiHeroIntent` acts that the core's projection `resolve`
  functions map to behaviour. No window file names a destination, and there is
  no per-destination frame or command.
- The window has no `ResizeObserver` object and no `requestAnimationFrame`.
  Each box whose size it reads carries an `onresize` handler that writes the
  border-box size `get_border_box_size` reports, deduped at 0.5 px, and it
  runs its timers through the `Clock` seam. No test sleeps.

## Style

- The stylesheet is `assets/app.css`; the committed Tailwind CSS v4 output is
  `assets/app.generated.css`. A class added to the Rust sources needs
  `make gui-css` before its commit. Never hand-edit the generated file.
- Icons are Lucide only, drawn as inline SVG. The ellipsis is drawn by mbv:
  Blitz does not paint `text-overflow`, so a box that can overflow uses
  `Truncate`. Never use `:has()`: one invalid selector drops its whole
  selector list.
- The crate's log goes to `mbv-gui.log` in the mbv state directory.

## Tests

- The Rust tests in `tests/` mock the channel, the batch sink, and the Owner
  steps. A test asserts a mapping the code owns: `GuiPointerAct` to `Msg`,
  capacity applied, a batch built. It never opens a window.
- The window tests sit beside their modules in `src/window/**/tests.rs`. Each
  is stateless: it builds its input, calls once, and asserts on the return
  value or the painted output. A component test renders a fixture batch
  through `DioxusDocument` and asserts on the painted structure, not on
  appearance.
- No test opens a window, sleeps, or reaches an Owner or a network. Live
  behaviour in the real window is the user's manual check. Never add a browser
  test, a Playwright run, or a headless-Chromium probe.
- A mapping that is new gets one test at the layer that owns it; a painter
  that changed gets a headless painted-structure assertion, not a screenshot.

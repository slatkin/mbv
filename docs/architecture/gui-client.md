# GUI Client guide

Read before any change to `crates/mbv-gui/`: the core thread, a bridge DTO, a
window section, a leaf, a pointer target, the theme, or the window. Term
definitions live in [CONTEXT.md](../../CONTEXT.md) and win any disagreement with this file. The
[`gui-client` spec](../../openspec/specs/gui-client/spec.md) owns the requirements. The design of the first GUI change
(`add-tauri-gui-client`, Tauri) recorded the first decisions, and the ADRs
record the later ones. This file describes what the code does.

The GUI Client is the Dioxus Native program `mbv` (package `mbv-gui`,
`crates/mbv-gui/`),
rendered by Blitz in the same process as its core thread
([ADR 0039](../adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)). It is a
workspace member outside `default-members`: the default `cargo build` and
nextest runs skip it, while `--workspace` clippy and fmt cover it. It needs no
webview and no Node toolchain. Its GPU surface needs a Vulkan or GL driver.
`make dev` builds `mbv` and `mbv-owner` together, and starts the
window with `cargo run -p mbv-gui`. The programs must speak one ctrl protocol
version: the GUI starts its Owner from the sibling `mbv-owner` program, and the
handshake refuses an Owner with an incompatible ctrl protocol version.

## Process shape: one core thread

The window's event loop runs on the main thread. `src/main.rs` installs the
app log, starts the core thread with `core_thread::spawn`, waits for the
attach outcome (*The attach before the window*), and launches the
window (`src/window/launch.rs`, a copy of the `dioxus-native` launch body with
five changes: the net provider, the viewport and frame hooks, the window
attributes, the shell proxy for the quit edge, and no tokio runtime). It joins
the core thread after
the event loop ends so a quit's exit teardown completes before the process
exits.

`src/core_thread.rs` runs one dedicated, synchronous thread. It loads the
configuration, runs the Owner attach campaign (`src/attach.rs`) — before
`attach_owner` the GUI claims its `ClientCapabilities` (`ShownQueueEntries`
and `TransportChipKeys`) itself — and
then runs `ClientCore::tick` in a loop over a `GuiCore { app, gui }`
([ADR 0042](../adr/0042-the-client-core-names-no-client.md)). `GuiCore` wraps the attached `App` by composition and owns the
`GuiClientState` beside it: every GUI-only field, the library stores the
GUI's projections read and write, the open overlay, the Settings and
Playlists screens, and the panel toggles. The core never names a field of
`GuiClientState`; the state is its own `ClientLibraryStores` implementor, so
the core's library-event drain applies each event's collected
`ClientLibraryEffect`s through it, after that event and before the next.
The thread waits on a `std::sync::mpsc` channel of `CoreInput` values
(`Key`, `Pointer`, `Layout`, `Library`, `Settings`, `Sync`, `Art`, `Wake`,
`Close`) with a timeout of `CLIENT_IDLE_CADENCE`. `Art` carries one image load
that the `mbv-art` scheme raised: an `ArtRequest` with the request path and a
reply callback that answers it once. The installed `ClientWaker` sends
`Wake` into the same channel, so Owner events and timers wake the
core. `CoreThread` implements `ClientTickHost` over the slice's
Surface state; the drains for surfaces the first slice does not present are
documented no-ops. The GUI's Client-only fetch results (a group's albums, a
plain Emby library's root list, a Shows library's New episodes) do not ride
the shared library event enum ([ADR 0042](../adr/0042-the-client-core-names-no-client.md)): their workers send a
`LibraryFetchEvent` on a channel the `App` owns, and the shared tick drains it
through `ClientTickHost::drain_client_events` (`GuiCore::drain_client_event`,
looping) after the library drain; a landed fetch wakes the tick through the
same `ClientWaker` the other channels use. The card-image completion drain
(`App::drain_card_image_completions`, the shell drain without the
TV-workspace re-push) runs because the Queue playback visual slot paints: it
lands the slot's artwork fetches in the image cache the `mbv-art` scheme
answers from.

The window's event handlers never touch the `App`. They only translate the
input and push it into the channel through `CoreLink`. No mbv code in
`mbv-gui` is `async`. The `dioxus-native` asset resolver is the only tokio
edge in `mbv-gui`.

The core thread sends a section batch after every tick that changed state,
through `SectionLedger::collect` (`src/sections.rs`, design D2): the compared
sections build on every tick and compare with the last built value, the
gated sections build only while a mark names them, and the batch goes out
only when at least one section differs from the value the window holds. A
timeout tick with nothing changed sends nothing. The wait on
`CLIENT_IDLE_CADENCE` is a tick timer, not a repaint timer: the shared tick
has time-based phases (the delayed settings save, the session polls, the
websocket keepalive, toast expiry), so the wait stays, and a tick it ends
sends only what changed. The window asks for a full snapshot with `CoreLink::sync` when its root
mounts, so a restarted window does not wait for a state change. When the
event loop ends, `main` delivers `CoreInput::Close`; the run ends as a quit, and the exit
boundary runs `client_exit_teardown` before the `App` drops.

When the Owner process itself exits while the window is open, the Client
closes with it. The daemon's deliberate
shutdown is announced before its socket closes (`daemon-disconnect-`
`handling`: "A deliberate shutdown is announced before the socket closes"),
and the announce reaches the App through the core's drain half:
`PlayerEvent::DaemonShutdownAnnounced` sets the run-loop quit signal
(`infra/signals.rs` in the core), the GUI core's `step` polls it beside the
tick outcome, and the run ends through the quit edge — the window closes,
and the run's exit boundary saves the GUI's launch location first
(design D9), then runs `client_exit_teardown`. (`gui_core.run_quit` logs
the reason with the App's exit message.) An unannounced ctrl-link loss is
not an exit: the App raises the DaemonLost recovery modal
([`daemon-disconnect-handling`](../../openspec/specs/daemon-disconnect-handling/spec.md): "An unannounced connection loss raises a
recovery dialog"), and the GUI presents it as the blocking
`GuiOverlay::DaemonLost` overlay (`src/window/components/daemon_lost_overlay.rs`, the
`daemonLost` overlay section). The window stays open and dead until one of
the dialog's three choices answers it, and each answer runs the shared
`App::apply_daemon_lost_intent`, so the GUI holds no recovery path of its own.

## Startup marks

Every launch logs eleven `gui.startup.*` lines under the `gui_startup` target,
each stamped with `elapsed_ms` since `main`'s first statement
(`src/startup_marks.rs`): `begin` (the app log is installed), `event_loop` (the
launch state, the panel host, and the event loop are ready), `attached` (the
core thread holds the `App` and the window opens), `run_app` (the window
application is built and winit's loop starts), `window` (the first window
opens), `window_created` (the window is created), `initial_build` (the first
build is styled and laid out), `renderer` (the GPU renderer is started),
`first_paint` (the first paint is submitted), `redraw` (the first redraw
request arrived), and `first_frame` (the first frame reached the compositor).
They split a slow launch by phase: `event_loop` to `attached` is the core
thread's attach, `attached` to `run_app` is the document and
its contexts, `run_app` to `window` is winit's Wayland startup and the
compositor's first configure, `window` to `window_created` is the window's
creation, `window_created` to `initial_build` is the first style and layout,
`initial_build` to `renderer` is the surface resume that starts the renderer,
`renderer` to `first_paint` is the renderer initialization and the first
paint, `first_paint` to `redraw` is the first redraw request, and `redraw` to
`first_frame` is the redraw's present. Each mark is one-shot per process, so a
re-dock and every later frame log nothing.

## The live re-dock

A Pin or Unpin press re-creates the window in the same process, with the
`VirtualDom` kept (`gui-pin-window` design D5). The press sends
`BlitzShellEvent::Embedder(Arc<RedockEvent>)` through the `BlitzShellProxy`
context, and `MbvApplication::proxy_wake_up` (`src/window/launch.rs`) answers
it with `redock`. The window holds the host through `PinAvailability`
(`src/window/pin/host.rs`): `Available` when the panel host started, and
`Unavailable` otherwise, which hides the Pin control. The pin rules in
`src/window/pin/` cover the press, the state, and the host seam; see The
pinned window below.

The re-dock is a hand-over of the doc, not a rebuild of the tree. `redock`
takes the old `View` out of `windows`, moves its `DioxusDocument` out (a
placeholder goes in its place), clones its renderer, and drops the old view,
which suspends the renderer. It then calls `View::init` with
`WindowConfig::with_attributes(doc, renderer, attributes)` and `resume()`, as
blitz-shell's `can_create_surfaces` does, and the attributes come from the pure
`redock_attributes(pinned, restore_size)`: a pinned window has no minimum
surface size, so the 72 px rail fits, and an unpinned window has the normal
minimum and the logical size it had before the pin. Because every signal and
every component's local state live in the doc, they all survive.

`View::init` gives the doc a new shell provider over the new window, and
`redock` re-provides the window-bound contexts at the root scope again: the
shell provider, the renderer, and the new `Arc<dyn Window>`. It inserts the
view under its new `WindowId`, records that id as the application's current
window, and requests a redraw. The context swap drops the last `Arc` of the
old window, so the old toplevel is destroyed there.

For that last `Arc` to drop, no component holds the window or its id past its
first render. The root does not call `use_window()`: it seeds
`use_container_size` from a `consume_context::<Arc<dyn Window>>()` read inside
the seed closure, which keeps no clone, and later sizes arrive through
`ViewportSize`. The drain carries no `WindowId` either: its `Quit` sends the
embedder event `ShellCommand::CloseCurrent`, and `proxy_wake_up` answers it
with `CloseWindow` for the application's current window, so a quit after a
re-dock still ends the event loop.

The window's own focus change needs no handler: a `RedockGuard` in the launch
copy arms when a re-dock starts and clears at the current window's first
`RedrawRequested` (the first presented frame). A `Focused(false)` while it is
armed is a focus change the GUI's own re-dock caused, and the launch copy
forwards it as `WindowEvent::FocusLost { guarded }` with the guard's state at
the loss. The drain returns a pinned Full view to the Queue view on an
unguarded loss (The pinned window).

## The pinned window

`PinState` (`src/window/pin/state.rs`) is the window-scope signal. It holds
`Unpinned`, or `Pinned { view, pick }`. The view is the Queue view or the Full
view. The pick is the Queue view's choice: the Queue column, or the Mini
browse, which shows the active destination's list in the Queue panel's place.
It is window-side only; the core keeps no copy. The launch loads the saved
pinned bit beside the saved widths and the `[panel]` section into the startup
pin context `PinStart` (`src/window/pin/start.rs`), and a saved pin opens the
panel in `can_create_surfaces`, before `View::init`: `open_startup_pin` arms
the host, a refusal logs one warning and the window opens unpinned, and the
root's first build reads the accepted flag directly. A pinned start takes
the Queue view with the Queue pick (design D10). After a commit the drain
sends `GuiPinCommand::Pinned` to the core, which holds the fact for the
launch-state save and reports it to the local Owner
(`App::report_pinned_window`).

The writers are the drain, the press handlers, and the pick effects. The drain
writes the state when a re-create commits (`WindowEvent::PinCommitted`: a pin
sets the Queue view with the Queue pick, an unpin sets `Unpinned`), when a
section batch carries an accepted user play (Queue view, Queue pick) or a
collapse turned on (Queue view, pick kept), and on an unguarded focus loss
(Queue view, pick kept). The header or rail press writes it through the
pure rule `pinned_header_press` in `pin/state.rs`, and the edge handle writes
it through `pinned_drag_snap` in `pin/edge_handle.rs`. The pick effects
(`src/window/app/pinned_pick.rs`) write the Library pick when the Playlists or
Snapcast screen opens, and the Find in Library reveal writes it in place. None
of them touches the Mini pick (`MiniView`) while the window is pinned, so an
unpin returns to the pre-pin Mini pick.

The columns follow the view and the pick, through `pinned_columns`:

| View | Pick | Columns |
| --- | --- | --- |
| Queue view | Queue | the Queue column alone |
| Queue view | Library | the Library column in the Queue column's place |
| Full view | either | the Library column beside the Queue column |

The Library column paints only while the panel has content to show. While
pinned, the global header is hidden when the panel is collapsed, so the rail
paints the Queue panel's rail alone, whatever the pick.

The Mini browse is the Queue view on the Library pick with no covering screen
over the panel row (`mini_browse`, `pin/state.rs`). Its Library panel mounts no
summary panel and no Hero, and the Library key map matches no list, so a pointer
marker left on the absent summary panel uses up no key. A screen that opens over
the Queue pick sets the Library pick, and a screen that a Queue pick would leave
unpainted closes, so no hidden screen waits behind the Queue.

The transitions, as the drain, the header, and the edge handle apply them:

| Event | From | To |
| --- | --- | --- |
| Re-create commit, pin | `Unpinned` | Queue view, Queue pick |
| Re-create commit, unpin | Any | `Unpinned` |
| A destination press in the left rail, or on the Home icon | Queue view | Queue view, Library pick |
| A destination press on the browsed destination | Queue view | Queue view, Queue pick |
| Rail's Queue section press | Queue view | Queue view, Queue pick |
| Playlists or Snapcast screen opens | Queue view, Queue pick | Queue view, Library pick |
| A destination press on the active destination in the sidebar or right rail | Full view | Queue view, pick kept |
| A destination press on another destination | Full view | Full view |
| Accepted user play in the batch | Full view or Library pick | Queue view, Queue pick |
| Collapse turned on in the batch | Full view | Queue view, pick kept |
| Unguarded focus loss | Full view | Queue view, pick kept |
| Inner-edge drag past the Queue maximum, plus 48 px | Queue view | Full view, pick kept |
| Inner-edge drag below the Full minimum, less 48 px | Full view | Queue view, pick kept |
| Find in Library reveal | Queue view | Queue view, Library pick |
| Guarded focus loss, expand, or a plain batch | Any | No change |

An accepted user play raises the core's neutral `user_play_epoch`
(`advance_user_play_epoch`, which every user play tail calls). The
`panel` section carries the epoch, so a change in one batch is the play. The
websocket Play handler and enqueue never move it, so a remote-control action
does not change the pinned view or the pick. Every row menu entry that plays
reaches a play tail from every screen, so a row menu's Shuffle shows the Queue
as its Play All does
([invariant 46](../invariants/46-a-row-menu-play-reaches-a-play-tail.md)). The
collapse is applied in the queue-only window too; the Full view takes the Queue
view first, keeping its pick, so the left rail never sits beside an open Library
column.

The pin size effect (`src/window/pin/size_effect.rs`, `use_pinned_size`) sends
one `set_size` per changed request. The Queue view's width is the Queue
column's painted width, from the stored dragged width, and it is the rail
width while collapsed; the Mini browse takes the same width, so a pick moves no
window edge. The Full view's width is the saved Full width, or the
expanded Queue width plus the Library's wide threshold by default. It stays at
least the expanded Queue width plus the Library's Mini threshold, and at most
the host output width less the gutters; the output bound wins on a narrow
output. With `[panel]` reserve on, the Queue view pushes its width and the Full
view covers so the strip the Queue view reserved stays put; with reserve off,
both views use `Reserve::None` so the panel draws over tiled windows and
releases any strip an earlier push held. A left dock snaps
(0 ms tween); a right dock keeps the default tween.

The inner edge (`src/window/pin/edge_handle.rs`) resizes the pinned window and
switches its view. A Queue view drag holds to 400..800 px, and a pointer past
800 px plus `SNAP_PULL_PX` (48 px) switches to the Full view. A Full view drag
holds to the Full view's width range, and a pointer below the Full view's
minimum less 48 px switches to the Queue view. A snap keeps the pick, saves the
drag's last accepted width for the view it started in, and only then switches
the view, so the view that shows next reads the width the drag reached instead
of the one the store held before it. A snap also spends the drag, so the rest of
that press changes no width, and the release saves only a drag no snap spent.
The size effect then sends the new view's width.

## The Tray's Pin and Unpin

The Tray's one Pin or Unpin item drives the pinned GUI window (`add-gui-pin-window` design D13).
The Owner's `SwapPanel` action checks, in order: a local Client that reported `pinned` gets
`CtrlEvent::SetPinnedWindow { pinned: false }`; an unpinned `pinned-window` Client gets
`SetPinnedWindow { pinned: true }`; with none, the Owner starts `mbv --pin`, a GUI window that
opens pinned. No Client is replaced. The core thread forwards the request as
`WindowEvent::SetPinnedWindow`. The window re-docks through the same `redock_event` as a header
press, and a request the window already satisfies does nothing.

## The hide and show toggle

The Owner's pinned-surface toggle (`add-gui-pin-window` design D12) acts on
the newest attached Pinned surface, so it can target the GUI's Pinned
window. The Owner resolves the target: a pinned GUI window receives
`CtrlEvent::TogglePinnedWindow`, and with no pinned surface attached the action refuses. The core
thread forwards `CtrlEvent::TogglePinnedWindow` to the window as
`WindowEvent::TogglePinnedWindow` through the `PinToggleSink` edge that
`main.rs` wires. While pinned, the window calls `PanelHost::toggle`, which
changes only the panel's surface; the pin stays set. While unpinned, the
window ignores the event. A host refusal logs one warning and shows no
toast, because the window that would show it is the one that is hidden.
A hide gives up keyboard focus, so the unguarded focus-loss rule returns a
Full view to the Queue view, and a show restores the Queue view at its
width.

The window presents no frame while its panel is hidden. The compositor
sends no frame callback to a surface with no buffer, and pinwin drops each
buffer the window attaches while hidden and never signals its explicit-sync
release point. The GPU driver's FIFO present then waits for good, the event
loop stops, and the next toggle never runs (live run, 2026-12-01: the
window stayed hidden, and its main thread was blocked in `ppoll` inside the
driver, not in the event loop's `epoll`). So the drain sends
`ShellCommand::PanelToggled` after each toggle the host accepts, and the
shell keeps one fact, `PanelVisibility` (`window/pin/visibility.rs`). A
pinned window with a hidden panel has Blitz's `View::is_visible` false:
Blitz still resolves the document but skips the present. A show sets it
true and requests no frame. The first frame after a show follows the layer-shell configure, which winit reports as a redraw request. A frame attached before that configure makes the compositor close the connection. pinwin keeps its hidden flag when the
panel window ends, so the fact outlives a re-dock too: an unpinned window
always presents, and a Pin of a hidden panel calls `PanelHost::toggle`
first (`PanelVisibility::show_before_pin`). With no panel window open, that
toggle only clears pinwin's flag, so the new panel opens shown. A Pin, an
Unpin, and a pinned start open the window shown.

`mbv --toggle` asks the Owner for the same toggle before any startup work
runs: no applog, no configuration load, no window. A failure reports on
stderr when stdin is a terminal and as a desktop notification otherwise.
The Tray's left click resolves through the same Owner path, so it toggles
a pinned GUI window too. The Tray's Show or Hide item sends the same request. Its label reads Show while the pinned window is hidden and Hide while it is shown. It shows
while a pinned surface is attached
([`local-daemon-tray`](../../openspec/specs/local-daemon-tray/spec.md)). The `PanelHost::toggle` contract is the seam; the
`PinwinHost` implementation over pinwin's embed host is the change's last
wiring step, and a toggle through the real host may refuse until it lands.

## One GUI window

One `mbv` window attaches at a time (`add-gui-inline-video` design D16 to
D19). The GUI Client advertises the `single-gui-window` capability in its
hello, and the Owner — the one process every launch reaches — holds the rule.

Before the window opens, `main` runs the single-window check, right after the
Owner-action flag branch: it takes `XDG_ACTIVATION_TOKEN` out of the
environment (so no child inherits it) and connects as an `OwnerAction`-role
request that sends `CtrlCmd::FocusGuiWindow` (`focus_local_gui_window` in
`crates/mbv-remote-player`, with a 1 s read timeout so a hung Owner holds no
launch). `CtrlEvent::GuiWindowFocused` ends the launch with exit 0;
`CtrlEvent::NoGuiWindow`, a failed connect, an Owner without the capability,
and a timeout put the token back and continue the normal startup, so winit
applies it to the new window.

Two launches that race past the check meet the Owner's rule instead: a second
GUI hello while one is attached is refused with
`DisconnectReason::GuiWindowAlreadyOpen`, the refused window quits with no
toast and no notification (it shows nothing), and the attached one receives
`CtrlEvent::FocusWindow` with the refused hello's activation token. The Tray's
Open action runs the same rule: with a GUI Client attached it sends
`FocusWindow` and starts no program; with none attached it starts `mbv` as
before.

The window comes forward in place (`src/window/activate.rs`). The core thread
forwards the request as `WindowEvent::FocusWindow`, and the choice is the pure
`activate::step` over the three facts the window holds — pinned, panel hidden,
token. Whether the compositor has `xdg_activation_v1` is not one of them: only
the bind answers that, and its failure takes the attention request.

- **Pinned:** a hidden panel shows through the existing toggle path, and a
  shown panel does nothing. A layer-shell surface takes no activation.
- **Unpinned with a token:** the window binds `xdg_activation_v1` over the
  `wl_display` winit holds (`Backend::from_foreign_display` on the raw display
  handle), activates its own `wl_surface` with the token on a binding that
  lives only for that call, and roundtrips. pinwin's proxy forwards the bind
  and the `activate` request unchanged, so the window is never re-created and
  the video route and every window fact continue.
- **Unpinned with no token:** the window asks the compositor for attention. A
  failed bind — no `xdg_activation_v1` global, or a refused request — logs one
  warning and takes the same request.

## The bridge contract

The core sends the window its updates on the window channel as `WindowEvent`
values (`src/window/channel.rs`): the batch, the quit edge, the art answers,
the timers, the focus and re-dock facts, and the Owner's pinned-window
toggle. The one update a tick sends is `WindowEvent::Batch`; it carries a
`GuiSectionBatch` (`src/bridge/sections.rs`). The batch is a Rust value that crosses the
channel as it is: no serialization runs. The batch has one optional field
for each window section; a present field is a `GuiSection { revision, value }`,
and an absent field means the window already holds that section's revision.
A section whose content can be absent has an `Option` value, so a `null`
clears it. The sections are: the theme (`theme`, `GuiTheme`), the
Queue viewport rows with their stable `QueueSlotId` raw numbers, the active
row, marks, active slot, row hover, and row drag (`queue`, `GuiQueue`), the Queue
chooser facts the header's controls read, the filter text with its caret
fact, and the totals the footer shows, beside the folded strip's remaining
count, next item title, and finish tail (`summary`, `GuiQueueSummary`), the collapse and queue-fold
toggles the
GUI Client holds in its `GuiClientState`, with the UI-reset counter
`ui_reset_epoch` beside them
(`panel`, `GuiPanelToggles`), the open menu or popover (`overlay`,
`Option<GuiOverlayFrame>`: the row menu with its entries, key hints, and
destructive flags, the track popover, the playback-target chooser, the
Queue chooser with its cursor, entries each with its slot count, and rename
draft, the shared
confirmation modal with its message and button row, and the
daemon-lost recovery dialog with its diagnostics and recovery choices), the
Queue playback projection (`playback`, `GuiQueuePlayback`), the scrubber's
hover preview (`hover`, `Option<GuiScrubberHover>`), the footer pills
(`footer`, `GuiQueueFooter`), the Status bar projection (`status`,
`GuiStatusBar`), the Library section (`library`, the active destination's list
and Hero frames, and the presented destination entries the Library sidebar and
the right Navigation rail list; *The
Library section* names it), the open item menu (`rowMenu`), the Search field's
section (`search`, `Option<GuiListFrame>`), the Playlists screen's list
(`playlists`, `Option<GuiListFrame>`), the Snapcast rows' frame
(`snapcast`, `GuiSnapcastFrame`; *The Snapcast section* names it), and
the Settings screen's content (`settings`, `Option<GuiSettingsFrame>`; *The
Settings screen* names it). The window picks the panel state from the `panel` section's toggles and
its own measurement of the panel container; no section carries a breakpoint
class (design D10).

A section's revision starts at 1 and grows by one for each built value that
differs from the last built value. The compared sections build on every tick
and compare with the last built value, so a build that matches sends
nothing. The gated sections (`theme`, `library`, `search`, `settings`,
`playlists`) build
only while a mark names them (design D3): an input that resolved, a drain
hook that reported work, a passed deadline, or a moved playhead.

`GuiQueuePlayback` carries the player panel's facts. The status-indicator
cluster (`statusIndicators`) is the resolution, audio, and subtitle labels
the shared projection builds: the `playback` section carries each uppercased label with its
foreground role, and the field is `None` while the local player is inactive.
The canvas player panel paints no cluster, so the field travels unused in
the slice. The visual slot's artwork (`artwork`) is a `GuiArtRef`: an `image` reference
to `mbv-art://localhost/card/<key>` for a cached card, a `placeholder`
reference to the bundled placeholder, a `loading` reference with no URL while
the fetch is in flight or awaits its retry, or no reference when the slot has
none. `src/art.rs` builds every URL, and the core answers each load from its
image cache through an `ArtRequest` (`src/art.rs`). The `playback` section's compare
carries the reference again only when the slot's art changed (design D10); a
window restart's `sync` re-sends the section. The window paints the
reference through `src/window/components/art_image.rs`. The payload is a URL, never the cached
bytes, so the section does not grow with the artwork. The net provider
(`src/window/net.rs`) answers a cached key with the source's bytes. A key with
no entry sends `ArtEvent::Failed` for the URL, and the window asks again on its
capped retry (*Clocks and frames*). The GUI attaches with `ImageDecode::SourceOnly`, so its image cache keeps
only the server bytes and the size from the image header, and never decodes
pixels. The visual slot is
the stage's one pointer target (`QueuePlaybackTargetId::VisualSlot`): its
press sends the act every other control's press sends. No surface reports
regions and no core hit map resolves a point, so a control painted over the
artwork is its own node and its press stops there — a press on a control over
the artwork lands on the control, not on the artwork. The section also carries the core's
`auto_hide` preference, the fact the stage's `data-auto-hide` attribute
reads (below); the window derives the stage's `data-playing` fact from the
playhead anchor.

The scrubber's hover preview is the scrubber's own state: its row carries the
pointer's fraction along the painted bar and paints the time it names; the
covered chapter and the trickplay tile the old preview carried are gone
(`gui-queue-panel-redesign` design D4, D5). A move away from the bar clears
it, and no section carries the hover.

The window reaches the core through the commands on `CoreLink`
(`src/window/channel.rs`, which also holds the one `press_act` pointer-callback constructor). Each only pushes into the core channel:

- `key(key, target)`: a neutral key with the key target the pointer zone
  resolved ([ADR 0040](../adr/0040-gui-key-target-follows-the-pointer.md)) — `Queue` while the Queue is under the pointer, `None`
  otherwise. `src/window/input.rs` builds a `DomKey` from
  the Dioxus keyboard event, and `src/bridge/keys.rs` translates it to a
  neutral `KeyEvent`: SHIFT folds an uppercase letter to lowercase, Shift+Tab is `BackTab`,
  Meta produces `Key::Null` (the neutral modifiers have no Meta bit), and a
  key the vocabulary cannot name is `Key::Null` too.
- `pointer_activity()`: a pointer event that names no target — a move, a
  release, a cancel, a leave, or a wheel. Its one effect is the prefix-mode
  disarm every pointer event applies.
- `outside_press()`: a press or right press the window root received and no
  control claimed. It disarms prefix mode and closes an open overlay, if any,
  without reaching what is painted beneath.
- `layout(LayoutReport)`: the whole visible rows per list and the panel
  container's painted size in logical pixels (`src/bridge/layout.rs`). It
  carries no regions and no target ids.
- `library(GuiLibraryCommand)`: the Library panel's one semantic request,
  pushed into the core channel as `CoreInput::Library` (*The Library panel*
  names the variants).
- `settings(GuiSettingsCommand)`: the Settings screen's one semantic request,
  pushed into the core channel as `CoreInput::Settings` (*The Settings screen*
  names the variants).
- `playlists(GuiPlaylistsCommand)`: the Playlists screen's semantic request,
  pushed into the core channel as `CoreInput::Playlists`.
- `snapcast(GuiSnapcastCommand)`: the Snapcast rows' semantic request,
  pushed into the core channel as `CoreInput::Snapcast`. The rows, the
  Connect-to-Snapserver shortcut, and the pick menu send it, and *The Snapcast
  section* names the variants.
- `list(GuiListIntent)` and `hero(GuiHeroIntent)`: one neutral list or Hero
  act (design D7). The window sends the act and the row or control identity,
  never a destination, and each projection module's `resolve` maps it to the
  command the destination runs.
- `pointer_act(GuiPointerAct)`: the component sends the semantic target it
  painted (`RegionTarget`) and the gesture that landed on it, never a point.
- `sync()`: the window asks for a full snapshot when its root mounts. The core pushes `CoreInput::Sync`, and
  the ledger releases every section the window holds, so the next batch
  carries every present section at its current revision. No batch can be lost
  between the mount and the snapshot, because the channel holds it until the
  root drains it. A `sync` marks no section.

The window interprets no input apart from the Library panel's own keys and
gestures (*The Library panel*). `src/window/input.rs` builds the `DomKey`
value from the Dioxus keyboard event and prevents the default action of
every keydown that the window does not leave to a focused text field, so no
browser-style default runs. A keydown meets the window's key router first
(the Settings screen's steps, then the Library panel's), and only a key the
router leaves to the core reaches the `key` method. The wheel scrolls
natively, so a wheel reports only the pointer activity the core's prefix
disarm reads. Every press is a Dioxus handler on its own node: a control's
handler sends its `pointer_act`, a control in or owning an overlay acts on
pointerdown and stops propagation, and a press no control claimed reaches the
root, whose handler sends `outside_press`. The core runs no gesture
recogniser and keeps no hit map: `CoreThread::route_pointer_act`
(`src/core_thread/pointer.rs`) builds the named target's leaf
(`src/leaves.rs`: `QueueLeaf`, `PlaybackLeaf`), and the leaf emits the
semantic `Msg`. The confirm and
daemon-lost buttons are the core's own targets. The window's one drag
gesture (`src/window/components/gesture.rs`) is the state machine the Queue's
row reorder and the scrubber's seek share; a `pointercancel`, a lost
capture, or Esc cancels it.

Every key rests on one DOM fact: the document's focus sits on the root
`main`, which carries the window's only `keydown` handler (`ROOT_ELEMENT_ID`
in `src/window/app.rs`). Blitz clears the DOM focus after a click that
matches no text input, checkbox, radio, summary, label or link — every queue
row is a `button` and every panel is a `div` — and it drops the focus when
the focused node is removed, so the launch copy gives the root the focus
back after each window event (`restore_root_focus` in
`src/window/launch.rs`,
[invariant 33](../invariants/33-window-keyboard-survives-a-click.md)). Without that repair the shell delivers
every keydown to the document's `<html>` element, which carries no Dioxus
id, and no key of the window works at all.

## Component architecture

The window is a tree of levels under `src/window/components/`. Each level owns its
interaction state, paints from the data it receives, and sends typed intents to the
core. The core owns the data and resolves every intent. This section names the levels
and the flow; "The Library section" below shows the flow on one surface.

### The level tree

Each level is a module under `src/window/components/`. A level's parts are private to
its path. Only the level's entry component and its data types are `pub`. A child level
is a submodule of its parent, so it can use the parent's parts, and nothing outside the
parent can.

The bases are: CONTROL (`control.rs`: button, icon button, text button, tab, pill,
switch, checkbox, pick button, hover action), FIELD (`field.rs`: text input, draft,
clear, commit and cancel keys, focus-while-open), POPUP (`popup.rs`: anchored card,
open and close, outside press, with MENU `popup/menu/` and DIALOG `popup/dialog/`), BAR
(`bar.rs`: lead, title, and trail slots as data), SETTINGS ROW (`settings_row.rs`),
PANEL (`panel.rs`: frame, divider, fold, collapse), LIST (`list.rs`), HERO (`hero.rs`),
and TOAST (`toast.rs`). LIST holds LIBRARY LIST (`list/library/`, with `flat/` and
`tree/` children) and QUEUE (`list/queue/`) and WORKSPACE (`list/workspace/`). The
LIBRARY composite (`library.rs`) composes BAR + LIST + HERO + BAR.

Every base takes data, never an `Element`. A level passes the frame's values down; it
does not pass painted output through.

### Neutral frames and intents

The core mints neutral frames and the window paints them. `GuiListId` is an opaque id
the core mints per list instance; the window keys its list state by it and never reads
its parts. `GuiListFrame` (`src/bridge/frame/list.rs`) carries the list's shape, header
frame, row frames, letters, and notice. `GuiHeroFrame` (`src/bridge/frame/hero.rs`)
carries the Hero. Rows stay behind `Arc`, so a repaint copies no section content.

The window sends intents and the core resolves them. `GuiListIntent` and
`GuiHeroIntent` (`src/bridge/intent.rs`) carry a `GuiListId` and an act: press,
activate, toggle, menu, row action, rename, header act, choice, or the rows in view.
Each projection module under `src/gui_core/` has a `resolve` function that maps an act
for its lists to the command it runs. No list behaviour lives in the window.

### The single input path

Every press is a Dioxus handler on the node that painted the control. The handler sends
`GuiPointerAct { target, gesture }` (`src/bridge/intent.rs`), whose target names what
the node painted and whose gesture is a press, double click, context menu, wheel, or
seek. The core runs the same per-target handling the old hit map reached. The GUI has
no region registry and no hit map.

A control that owns an overlay acts on a primary pointerdown and stops that event, so
the press does not also close the overlay it opens. A press that lands on no target
reaches the root, and the root sends `OutsidePress`, which closes the open overlay.

The layout reporter still carries each list's whole-row capacity
(`LayoutContribution.lists` in `src/window/layout.rs`), and the core uses it for page
keys. "Layout reports" below owns that mechanism.

### List state

The window owns one `ListStates` map (`src/window/list_states.rs`), keyed by
`GuiListId`. Each entry holds the list's scroll, its open tree nodes, its open header
choice, its filter text, and the open album section of a Tracklist Hero body
([Album header](../../CONTEXT.md#album-header)). The core keeps the selection, the marks, and the Queue's
active row, as today. The window reports the Queue's rows in view, and the core uses
that report for page keys and the wheel-follow rule.

Every list but the Queue keeps its multi-selection in the core's mark store
(`GuiClientState::list_marks`, `src/gui_core/gui_client_state/marks.rs`), keyed by
`GuiListId`. One type owns the mark range rules: `MarkRange` (`mbv_surfaces::list`,
`crates/mbv-surfaces/src/list/mark_range.rs`). A plain press clears the set and
anchors its row. A Ctrl press toggles one row. A Shift press extends the anchored
span and keeps the frozen set the presses before it left. A drag box replaces the
set with the rows it crossed. `MediaList` holds one `MarkRange` for the Queue's
marks. `ListMarks` holds one `MarkRange` per list and adds only the per-list keying
and the prune of a list the window no longer paints. The drag box is LIST BASE's
(`src/window/components/list/viewport/box_drag.rs`): a press anywhere in the list
arms the window's one drag on the scroller, the rows the box crosses are
hit-tested against the level's row table, and the release sends
`GuiListAct::SetMarks`. One press is not the box's: a press on a row the list
already holds in its selection — the row it paints as its pick, or one of the
core's marks — starts that row's move instead, so a click picks a row and the drag
after it carries the row to the Queue, while a drag over any other row selects the
rows it crosses (`movable_rows` names that set, and `RowPress::arm` arms only it).
The press itself captures nothing: Blitz sends the click that follows a captured
press to the capture element, so a press on a row would lose the row's own click —
which is where its pick, its toggle, and its range come from — and the box captures
the pointer at the motion that crosses the threshold instead. Its two stores are
the list scope's hooks (`use_box_state`): a store a render made would be a fresh
signal at the next paint, and the press's write would be gone before the motion
that reads it. A release that never moved is a click, and only a click on the empty
space clears the marks — the row's own click sends the rest. The marks
section (`Section::Marks`) carries those
sets, LIST BASE paints a row the set names with the marked fill, and a row the list
stops painting leaves the set. The Queue keeps its own marks in its `MediaList` state,
beside the bulk acts and the footer total that read them.

## Layout reports

`src/window/layout.rs` is the single layout registry. The root creates the
one `LayoutReporter` and provides it as context. A surface that reports
holds one `LayoutKey` for its instance's life, and its contribution carries
the whole visible rows of each list it paints (`LayoutContribution`). The
reporter merges every present contribution in key-insertion order into one
`LayoutReport` — the lists' whole rows and the panel container's painted
size in logical pixels — and sends it through `CoreLink::layout`. Reports
coalesce to one send per turn of the event loop, and a report identical to
the last one sends nothing. An unmounted surface retracts its contribution
(`LayoutReporter::retract_layout`), so a dead key carries nothing.

A report marks no section and forces no batch (design D4): a layout change
that moves a section's content moves it through the section's own compare,
and a report that moves nothing sends nothing.

The core's `apply_layout` (`src/core_thread.rs`) does two things: a list's
`whole_rows` becomes the Queue viewport's height (the paging stride and the
resting scroll's clamp — `QueueSurface::set_viewport_height`), and the
reported container size is stored as painted (design D10). The core does not
classify the size. The window picks the panel state from the same
measurement, and the reported capacity already measures the layout that size
painted (design D10).

The lists scroll natively, and each list paints its own always-visible
scrollbar over the scroller's right edge (`viewport/scrollbar.rs`): the thumb
follows the list's scroll store, a press on it drags the list, a press on the
track jumps, and a wheel over the track scrolls. Blitz's overlay scrollbar is
hidden (`scrollbar-width: none`), because it fades out after its last scroll
and refuses the pointer while it is hidden.
No surface reports regions, and no core hit map resolves a point: a press
names its own target. The Queue is the QUEUE level over LIST BASE
(`src/window/components/list/queue/`): the core sends every row, the window
virtualizes over fixed-height rows, and the panel measures its list box with
the box's own `onresize` handler and reports its whole visible rows as
capacity — a box fits `floor(height / row height)` rows, and the rows sit
flush (`src/window/components/queue_panel.rs`). `container_resize`
(`src/window/layout.rs`) attaches to the box whose border box is the panel
container's size; its `onresize` handler reads the border box the event names
and reports that size through the same reporter, so the state it paints and
the capacity the core applies come from one measurement.

## Clocks, the stylesheet, and the ellipsis

The window has no `setTimeout` and no `requestAnimationFrame`. `src/window/clock.rs`
provides both as a `Clock`.

- **Timers.** `TimerClock` runs one thread with a deadline queue. A passed
  deadline sends `WindowEvent::Timer`, and the root routes it to the surface
  that asked. The search debounce (200 ms, `library/search.rs`), the artwork
  retry, the minute clock, and the playhead tick use it. Tests inject a clock,
  and no test sleeps.
- **Playhead tick.** While it plays, the playhead arms a timer at the predicted
  position's next whole second, so the playhead repaints the window about once a second.
  Nothing paces at vsync: a frame loop repainted the whole Blitz scene every
  frame and held the main thread near half a core.
- **Playing mark.** While the playhead anchor is active and not paused, and at
  least one `PlayingBars` mark is mounted, `MarkPhase`
  (`src/window/playhead/mark.rs`) arms the timer clock at 33 ms. Each firing
  moves the mark's step and arms the next, so the bars move on a sine about
  thirty times a second, and the window repaints at that rate while a mark
  shows. The drain hands the step timer to `MarkPhase::on_timer` and never puts
  it in `FiredTimers`, because each write there wakes every surface that reads
  it. A pause, a stop, or the last unmount cancels the timer and rests the
  mark. Tests inject a clock, and no test sleeps.
- **Frames.** Nothing paces frames: the window presents when the tree, a
  resize, or a net answer gives it work. A net answer arrives outside any
  frame, so the launch copy asks for one `RedrawRequested` per pending answer
  (`present_load_frame`), and the frame that takes it applies the answer and
  lays out again before the shell resolves (`src/window/launch.rs`).
- **Artwork retry.** A missed image keeps its loading fill and asks again for
  the same URL. The wait starts at 1 s, doubles, and stops at 30 s
  (`components/art_image.rs`). A new URL drops the failure and its timer.

The stylesheet is `assets/app.css`. It imports Tailwind CSS v4 and the vendored
shadcn and `tw-animate-css` files (MIT, in `assets/vendor/`). It scans
`src/window` for classes, and it declares the five `@font-face` rules: the four
Lexend Deca weights that paint text, and the password-dots face, which is a
glyph face alone. `make
gui-css` builds `assets/app.generated.css` from it with the Tailwind standalone
CLI, release v4.3.5. The developer installs the release asset
`tailwindcss-linux-x64` (SHA-256
`e47695cee3f0d90623a91f3939b08bdee610eb5ad99340adff9d4145b284d6cc`) on `PATH`
as `tailwindcss`, or passes `TAILWINDCSS=/path`. The generated file is
committed, and `src/window/app.rs` includes it with `include_str!`. A normal
build runs no CSS tool, and CI does not check the committed file against the
sources. A class added to the Rust sources needs `make gui-css` before its
commit. A fresh worktree needs only the CLI on `PATH`; no Node package is
installed.

The renderer paints no CSS ellipsis and no line clamp, so the GUI measures the
text it cuts. The rule is one for every cut box: every text the GUI cuts ends
in `…`. `Truncate` cuts one line; `TruncateLines` cuts a wrapped text.

`Truncate` (`src/window/truncate.rs`) replaces the `truncate` text box. It keeps
the box's `MountedData`. When the full text does not fit the content width, an
effect writes a cut text that ends in `…`. The measure uses one process-wide
`parley` font context with the four bundled faces — the four Lexend Deca
weights, listed in `FACE_FILES` — and a `TextStyle` that each
call site passes with the family, size, weight, and letter spacing of its class
string. A binary search over grapheme boundaries finds the longest prefix that
fits with the ellipsis. The `truncate` class stays, so the box still clips. A
measure that runs one frame late shows a clipped text, not an overflow. A box
with no measured width — a client rect of zero, from a document whose layout
has not resolved — keeps its whole text and clips it; it never paints the
ellipsis alone. A box mounts unmeasured: it holds a zero width until the
first resolve that lays it out queues its `onresize` event, so it keeps its
whole text and clips it; the handler then writes the border-box width and the
cut re-runs on the measured value.

`TruncateLines` (`src/window/truncate.rs`) cuts a wrapped text by a line count.
It wraps the text at the box's measured width, and a text that needs more lines
than the box shows keeps the longest prefix whose text plus `…` still wraps
within them. A wrapped box cannot cut with a `max-height` alone: the clip falls
mid-line and paints no ellipsis. The call site keeps its `max-height` and hidden
overflow as the clip for the frames before the box reports its width. The Hero
overview (`hero/overview.rs`) cuts through the same measure (`cut_lines`), and
the season block's overview (`workspace/section_header.rs`) and an episode row's
description (`workspace/episode_row.rs`) paint through the component.

A cut box measures its own width, so that width must come from the
layout, never from the text it paints. Give the box `min-w-0 flex-1` in a row,
or `w-full` in a column, and give every flex ancestor up to a fixed-width one
`min-w-0 flex-1` or `w-full` too. A box sized by its text keeps the cut of its
first narrow measure: the cut text is the width it re-measures, so it never
grows back when the room does. An ancestor that is content-sized is the usual
cause (the now-playing title block, the Library workspace name cell, and the
target chooser rows had it).

## Theme mapping

The `theme` section's `GuiTheme` (`src/bridge/frame/theme.rs`) carries two
things. The
`roles` map holds one colour per role: `GuiRole` mirrors `mbv_theme::Role`
variant for variant — `Role` stays foreground-only — and the two `From`
conversions are exhaustive, so a new role fails the build until both sides
carry it (`GuiRole::ALL` is the one unchecked list; add the role there too).
The `chrome` section carries the eight fill values the shadcn
chrome variables point at (`background`, `card`, `popover`, `muted`,
`secondary`, `sidebar`, `border`, `input`) plus the queue column's own
surfaces: `queueColumn` (`Surface::QueueColumn`, the gutter the column
paints), `queuePanel` (`Surface::QueuePanel`, the recessed box),
`queuePlaybackBand` (`Surface::QueueOnlyPlaybackPanel`, the fill of the
compact strip and the collapsed rail), and `queueFooterBand`
(`Surface::QueuePanelBand`, behind the footer pills). Each chrome fill
resolves its `Surface` through `surface_colors`, at its resting fill — the
queue column paints one fill at every focus state — so the
`mbv-theme` surface table stays the one fill authority and a palette edit
recolours the chrome together with the roles.

The queue column's paint names no `mbv-theme` slot, and
`gui-queue-panel-redesign` gave it its own token set: `assets/app.css`
declares the design's Everforest Dark Hard values as `--ef-*` custom
properties — the player backdrop, the recessed list, the header bar, the
row and hover fills, the row states, the seek bar's greys, and the text
colours — and the column's components read those tokens, never a literal
hex. The `--canvas-*` tokens remain where components still read them: the
drag chrome the rows paint — the drop position mark — the row
menu, popover, and modal chrome, the Library
column's panels, and the typed-text colour tokens. A
`--canvas-*` token no component reads any more is deleted. No `theme.rs`
remap rides along (`align-gui-with-design-canvas` decision DR9).

The theme is a gated section (design D4): the ledger marks it once at core
start, so the first batch carries it; a palette change marks it again; and
a `sync` re-sends it, so a window restart gets the theme without a
state change. `src/window/theme.rs`
writes each role and chrome fill into a `--mbv-<name>` custom property on
`:root`, and `assets/app.css` points every shadcn variable at the mbv
properties. There is one palette and no light or dark variant.

### Colour by data type

Weight and size carry hierarchy; colour carries the data type (design D14).
A title or a body line stays `--canvas-heading`, `--canvas-text`, or
`--canvas-muted`, and each data type names one `--canvas-type-*` token in
`assets/app.css`. Each token aliases the hue the palette already carried, except
the secondary title's purple, which the GUI adds.

| Type | Token |
|---|---|
| time and duration | `--canvas-type-time` (`--canvas-accent`) |
| year and date | `--canvas-type-date` (`--canvas-source`, the link hue) |
| count and meta | `--canvas-type-count` (`--canvas-partial`) |
| section label | `--canvas-type-label` (`--canvas-insertion`) |
| secondary title (series, show, parent) | `--canvas-type-secondary` |
| role and character | `--canvas-type-role` (`--canvas-owner`) |

A line that joins values of several types is built as typed segments where it
is built, never split in the window. The Hero's meta line and fact rows
carry segments built in the core (`src/gui_core/gui_library/hero_facts.rs`,
the frames in `src/bridge/frame/hero.rs`), and
`src/window/components/typed_text.rs` paints them: each segment maps its
kind to its token, and a plain segment inherits the line's own colour. A
time or a date repeated down a list — a duration column, a Music tree row's
year — paints at `--canvas-type-repeat-opacity`; a
selected or current row keeps its own ink at full strength by painting
without `repeat`. The transport row's remaining clock paints at 0.85
opacity, as the design draws it. A single-type field needs no segments: its painter names its
token (`--canvas-type-count` for an episode badge, `--canvas-type-secondary`
for a parent line).

## Text and icons

The window bundles one family: Lexend Deca at weights 300, 400, 500, and 600.
The four latin woff2 subsets of `@fontsource/lexend-deca` sit in
`assets/fonts/`, and `src/window/net.rs` compiles them into the binary with
`include_bytes!` and answers `mbv-asset://localhost/font/<file>`. The window
reads no font from disk at runtime, and it loads an image only through the
`mbv-art` scheme, which the net provider answers. `assets/app.css` sets both
`--font-sans` and `--font-mono` to `'Lexend Deca'`, with `system-ui, sans-serif`
and `monospace` as their fallbacks. The two names stay, because about twenty
level tokens read `var(--font-mono)`, and one family paints both.

The sizes live in two places, and in no third one: the stylesheet's level
tokens and the Rust part constants. The measure reads the Rust values through
`TextStyle`. Each role paints at one size:

- 11 px: a count, a queue row's duration and its ordinal, a rail letter, a
  shelf tab and its count, a drag preview's subtitle.
- 12 px: an episode row's title line, a synopsis, a season header's episode
  count, the detail pane's meta line, a workspace column header.
- 13 px: a control's label, the filter input, a menu entry, a tree row, a
  season's name, a card's show title, the detail pane's description.
- 14 px: a heading, a letter-group label, a Library sidebar entry, the library
  name, a list's notice line.
- 18 px: the detail pane's title.

The weight follows the role: 300 for a synopsis and the detail pane's
description, 400 for body text, 500 for a title and a section's name, and 600
for an episode's title and a card's show title. An uppercase label carries
0.14 em of tracking, and the detail pane's title and meta line and the
now-playing title carry 0.04 em.

Lexend Deca is proportional, so the durations, times, and counts paint tabular
figures (`font-variant-numeric: tabular-nums`): a digit column keeps its width,
and a ticking time does not move what sits beside it. The ellipsis measure
registers the same four faces, so a cut text is measured in the face it paints
in (see *Clocks, the stylesheet, and the ellipsis*).

The GUI paints no emoji and no Nerd Font glyph. Icons come from
`src/window/icons.rs` only (the Lucide set, drawn as inline SVG), with two
exceptions, both because Lucide carries no brand glyph: a playback-target
chooser row paints the brand mark of its target kind (`src/window/brand_icons.rs`)
for Emby, Google Cast, and the mpv Player owner, and a Library list header
paints its destination's Service mark (`src/window/service_mark.rs`), the RSS
mark excepted because it stays the Lucide `Rss` icon. Both painters draw
simple-icons paths (CC0); `brand_icons.rs` keeps the chooser marks and reads
the Emby path from `service_mark.rs`, so the Emby path exists once. The transport controls and the playback-target indicator are Lucide
icons. The shown queue's start slot shows the canvas's play glyph
beside its title, in the accent colour: filled while its queue plays, and
outlined while it is stopped or resting (the `queue` section still names
`active`). The row keeps its own fill, because a highlight marks focus only. The transport glyphs paint
as solid shapes — `fill` and `stroke` both the role colour — with the availability the colour already
carried gating them. The footer's playback-target control maps both of
`target_icon`'s states to the one Lucide `Cast`, so the role colour and the
host label carry the distinction. `GuiFooterPill.text` carries glyph-free
text. The autosave and dirty pills map to their Lucide icons in the
component (`SaveCheck` and `SaveOff`); the queue's source text paints plain
label text with no leading icon, as the canvas draws it.

The Library icons have one owner. `GuiLibraryIcon`
(`src/gui_core/gui_library/library_icon.rs`) is one enum over the Library types,
the app's sections, and the Service marks. The GUI's core mints it from the
collection type or from the destination, so no window file names a destination
or a collection type, and the Library section's tab frame carries it
(`GuiLibraryTabFrame.icon`). CONTROL paints it as one `ControlGlyph::Library`,
over the same Lucide and simple-icons paths as the rest. The Library sidebar's
row paints it before the destination's name, at 16 px with an 8 px gap, and the
navigation rail's section buttons paint the same icon. The top bar paints no
destination and no library icon: it holds its routes and its global controls.

The user may choose another icon for one library. Every icon carries a stable
text key, and a choice is saved by library identity in the `[library_icons]`
table of `config.toml` as `"<service>:<library id>" = "<icon key>"`. The value
is text, so an icon key this build does not know stays saved and paints the
automatic icon. The choice is a Settings value: it survives a restart, and
Reset UI State does not clear it. An aggregate destination is one entry, keyed
by its lead library's identity. `App::set_library_icon` is the one intent that
sets or clears an entry, and it saves that one entry merged into the table the
file holds, so two windows that each choose a library's icon keep both choices.
The tab projection
(`src/gui_core/gui_library/tabs.rs`) reads it through `destination_icon`, so one
choice paints the rail's section button and the Library sidebar's row alike. The
Settings card
and the tab projection mint the key with one function, `library_icon_key`, so
the choice one writes is the key the other reads.

## Hover tooltips

Blitz paints no browser tooltip for the HTML `title` attribute, so the window
paints its own, for the pointer only: `src/window/tooltip.rs` and
`src/window/tooltip/`. One mechanism serves every screen, and the attribute is
the whole registration step.

- **The attribute.** An element opts in with `data-tooltip="<text>"`
  (`TOOLTIP_ATTRIBUTE`). An empty value is an opt-out, so a descendant can
  silence a container it sits in. A tooltipped control paints no `title`: the
  attribute and the bubble are its only tooltip.
  The menu entry's three trail marks keep a `title` — they are decoration that
  takes no press, and Blitz paints no tooltip for it anyway.
- **The icon contract.** A control that paints a glyph alone names its tooltip
  in its props: `IconButtonProps::tooltip`, `BarIcon::tooltip`, and
  `HoverActionProps::tooltip` are required `String` fields, painted as
  `data-tooltip`, so a call site cannot leave the field out. The compiler cannot
  tell a label from an empty string, which the tooltip reads as an opt-out, so
  the words are the call site's part. `BarIcon` is the BAR BASE data, so every
  band icon passes one. A `Tab` whose label is replaced by a glyph emits its
  label as its tooltip itself, and a tab that paints its label emits none. The
  field clear and reveal controls are `IconButton` call sites, so they pass a
  `tooltip:` like every other icon. The controls that paint no `IconButton` at
  all — the Hero heart, the Hero `more_actions` button, and the Snapcast mute
  and stream controls — set `data-tooltip` in their own markup.
- **The words.** A tooltip is the short action label (`Play`, `Filter queue`,
  `Collapse panel`), never a keybind hint and never a row's name:
  `HoverActionProps` carries `label` for the accessible name separately, so a
  row action's `aria-label` may name the row and its tooltip stays `Play`. A
  stateful toggle names the action its press takes in the state it paints, so
  the collapsed rail's Mute control reads `Unmute` while the shown owner is
  muted, from the same mute fact the Speaker dropdown's mute row toggles.

`hovered_tooltip` (`src/window/tooltip/hover.rs`) resolves the target: it climbs
from Blitz's own hovered node (`BaseDocument::get_hover_node_id`) through the
parent chain and the first `data-tooltip` ancestor decides, so resting on a
button's glyph reads the button's tooltip. The node's id is the target's
identity, so two icons that paint the same words are two tooltips, while a move
inside one control is the same target. The anchor is the node's
`get_client_bounding_rect`, in window coordinates and already inside any
ancestor scroll offset. The document is the source of the hover fact rather
than an `onpointerenter` handler, because Blitz re-resolves the hovered node
after every layout and scroll, under a still pointer included.

`TooltipMachine` (`src/window/tooltip/machine.rs`) times the reveal over the
window `Clock`:

| State | Hover on a new target | Timer |
| --- | --- | --- |
| `Idle { suppressed }` | arms `Pending` | `SHOW_DELAY` (500 ms) |
| `Pending` | another node restarts the delay | `SHOW_DELAY` |
| `Visible` | switches immediately — the warm session | none |
| `Warm` | shows immediately | `WARM_GRACE` (300 ms) |

A tooltip that just went away keeps the session warm for `WARM_GRACE`, so
sliding across a toolbar shows each label without the delay; when the cool-down
expires the next hover is cold again.

A visible tooltip stays until the pointer leaves its item. A press of any
button, a key press, a wheel event, and a focus loss leave it standing, and the
hover read that follows them is what keeps it honest: the words a press changes
— Play becoming Pause — update in place, and the bubble hides the moment the
pointer, the scroll, or an unmount takes the item out from under it. The pointer
leaving the window and a re-dock are the only events that take a painted
tooltip away. That is the rule the live window asked for (PR 1142: "the tooltips
should not go away once they appear until I move off the item"), so only these
three `DismissKind`s exist, and the machine answers each one:

| Kind | Sent by | Pending reveal | Visible tooltip |
| --- | --- | --- | --- |
| `Interaction` | a press of any button, a key press, a focus loss | cancelled, and the hovered carrier stays suppressed | stays |
| `Scroll` | the wheel | cancelled, nothing suppressed | stays |
| `Clear` | `PointerLeft`, a re-dock | cancelled | hides |

`DismissKind::Interaction` records the tooltip carrier under the pointer in
`Idle { suppressed }`: the `data-tooltip` element Blitz's hovered node sits in,
so a press on a button's glyph suppresses the button and not the glyph. No hover
re-arms the suppressed carrier until the pointer moves off it, so a control
pressed before its tooltip appeared shows no tooltip while the pointer rests
anywhere on it. `hovered_carrier` reads the same ancestor walk `hovered_tooltip`
does, so the node the machine times and the node an interaction suppresses are
one element.

`TooltipStore` (`src/window/tooltip.rs`) owns the machine and the root's
signal. It is a root context the launch copy creates
(`src/window/launch.rs`), and the root hands it the signal and the window clock
in a `use_hook` from `src/window/app.rs`. Only the visible tooltip is written,
and only when it changed, so hovering something with no tooltip — or moving
within one anchor — costs one comparison and re-renders nothing. The window
feeds it from `src/window/launch/shell_events.rs` after every window event:
`apply_tooltip_hover` reads the hovered target, and `tooltip_step(kind, hold,
showing)` says what the event asks of the tooltip. `showing` is whether the
layer paints one (`TooltipStore::showing`), and it decides the read: a visible
tooltip follows the pointer, so every event but `PointerLeft` reads the hover for
it, a press and the wheel included. With no tooltip painted, an event that
dismisses reads nothing, so its dismissal stands until the next pointer move or
frame. The raw winit events are the site rather than the `mbv-root` handlers, so
a press a button stops propagating and a key a text field consumes still reach
the tooltip. The same step tracks the primary button (`PointerHold`): a press
holds it, so with no tooltip painted the hover is not read while it is held — a
drag that captures no pointer, a scrollbar thumb or a text selection, would
otherwise arm a tooltip mid-drag — and the release reads the hover again. A
visible tooltip reads through the hold, so pressing and dragging off the item
hides it with the button down. A lost release drops the hold too: a focus loss,
the pointer leaving the window, and the re-dock that hands the pointer to a new
window all release it, so the hold never sticks and the window keeps reading its
hover. A re-dock (`redock`) clears the hover and dismisses outright, so the
closed window's tooltip does not re-arm on the new window's first frame.

The machine's timer arrives as `WindowEvent::Timer`. `Drain::dispatch`
(`src/window/app/drain.rs`) offers each id to the tooltip store before
`FiredTimers`, so an id the machine armed never waits in the queue it would
never be taken from.

`TooltipLayer` (`src/window/tooltip/layer.rs`) is the one bubble. The root
mounts it last and outside the screen switch in `src/window/app.rs`, so it
floats over every panel, scroll container, popup, and toast. It is the
signal's only reader. It paints nothing
while no tooltip is visible or while the window size is unknown, and otherwise
one `div` with `role="tooltip"`, `data-tooltip-bubble`, and a fixed `style`:
`position: fixed`, `pointer-events: none`, so a press or a hover on the bubble
reaches the surface beneath. The stylesheet's `[data-tooltip-bubble]` rule
(`assets/app.css`) paints the chrome: menu fill, menu border, menu shadow,
heading ink, 12 px at weight 500, `box-sizing: border-box`.

`place_tooltip` (`src/window/tooltip/place.rs`) computes the fixed
coordinates on the bubble's first frame. It measures the text rather than
reading a paint back, through the same process Parley measure the ellipsis
uses (`measure_text_box` in `src/window/truncate.rs`), so the first frame shows
the bubble in place instead of moving it after a report. The bubble prefers
the space below its anchor, flips above it when the space below cannot hold it
and the space above is the better of the two, then centres on the anchor and
clamps inside the window's 6 px margin. A window at or below 80 px wide — the
72 px pinned collapsed rail — keeps a 4 px margin and wraps a two-word label
inside the rail, which is what the bubble's `max-width` carries.

The contracts are unit tests: `src/window/tooltip/tests.rs` drives the machine
over `RecordingClock` (cold delay, cancel before the delay, the instant sibling
switch, the warm grace and its cool-down, a press and a wheel leaving a visible
tooltip standing, the Play/Pause label changing in place, cancellation and
suppression of a reveal that had not shown, and `Clear` taking a visible one
away) and over a `DioxusDocument` for the hover resolution and the layer's
painted structure; `src/window/launch/tests.rs` drives `tooltip_step` for the
hover read and the hold. No test sleeps, and live behaviour in the real window
is the user's manual check.

## The panel's four states

`src/window/panel.rs` picks one of four states (design D10):
expanded, compact strip, expanded without queue, and rail. The state comes
from the measured size of the panel container plus the `panel` section's
two toggles.
It never comes from the window size, and the window holds no interaction
state: the size is a measurement and the toggles are the Client core's.
`container_resize` (the panel container's `onresize` handler,
`src/window/layout.rs`) reads the box's border box and reports the size
through `LayoutReporter::report_container_size` — the same measurement
`LayoutReport.container_size` carries to the core — so the painted state and
the list capacity follow one size.

The `z` toggle (`GuiPanelToggles.collapsed`) applies while the Library
panel shows beside the panel or while the window is pinned (`Panel` masks it
with `library_visible` or `pinned`, and `QueueFooter` paints its collapse
control on the same condition): an unpinned queue-only window has nothing to
give the freed width to, so the toggle stays in the core and paints nothing
there. A pinned window's width is the rail's own. Beside the Library panel it wins over every size and paints
the 72 px rail at the window's left edge: a progress ring around the
artwork, play/pause, next, the
remaining time, and a control that expands the panel again. A pinned
window's rail also paints the quick toggle bar (user request 2026-12-14): a
vertical row of Mute, Connect-to-Snapserver, Unpin, and Close, centred in the
rail's free space, where the Mute control names `Unmute` while the shown owner
is muted. Those are the global header's controls, which a pinned
window hides at the rail width; the mute press is the Speaker dropdown's mute
row, the Snapcast press is the header's Connect-to-Snapserver toggle, and the
Unpin and Close presses are the header's own once the row is used. A measured
height below 520 px paints the compact strip: the 96×54 still, the title,
the parent line, play/pause, next, and a thin progress line. Its next-item
line reads `GuiQueueSummary.nextTitle`, which the core resolves from the
queue rather than from the painted rows, because the strip paints no queue
list. The strip is the player panel's block, so it paints only while the
player holds an item (`painted_state`, `src/window/components/panel.rs`).
With nothing playing — idle, stopped, finished, or no current item — the panel
paints the expanded artboard instead and the queue takes the rows the strip
would hold, as the idle collapse of `queue-playback-panel` requires in a
queue-visible layout. The
`q` toggle (`GuiPanelToggles.queueFolded`) paints the expanded artboard with
the queue replaced by its one-line summary. A height of zero reads as "not
measured yet" and paints the expanded artboard, so a restart does not flash
a strip. `src/window/components/panel.rs` holds the artwork above the state
branches, because a frame re-carries it only when it changed: a state that
mounts on a later frame paints the value the expanded artboard already
adopted.

The window sets a 400×200 logical-pixel floor, the Tauri build's
`minWidth`/`minHeight` (`tauri.conf.json`): `window/launch.rs` builds the
window attributes with `with_min_surface_size`, so a floating window cannot be
dragged below the size at which the compact strip lays out. A tiling manager
may impose a larger floor; that floor is the compositor's, not the window's.

The playback block has a second mount, which is how the miniview keeps its
now-playing panel across a section press. While the Library column is the window's only
column — the Mini arrangement's Library view and the pinned Queue view's Mini
browse — the window root paints `LibraryPlaybackPanel` first in its column
(`library_playback_panel`, `src/window/app/render.rs`), above the toolbar and
the rail, which is where the Queue column's `Panel` paints its playback block.
A section press so replaces only the queue and never moves the panel. The root
column's own measured height is its container, as the whole row is the Queue
column's, so the panel picks the same size in both views. It paints what the
Queue column's panel would paint in the same panel container: `QueuePlaybackPanel`, stage and all, while the container is tall
enough for the artboard, and the same `CompactStrip` while it is not
(`panel::too_short_for_artboard`). Both come from the same playback section, so
the two mounts cannot drift, and its controls send the Queue playback targets, so a
press runs the same core arms wherever it paints. It paints nothing while the
player holds no item, and no layout that paints the Queue column paints it
([`queue-playback-panel`](../../openspec/specs/queue-playback-panel/spec.md)
*The Library playback panel renders exactly when the queue column is hidden*:
the [*Library playback panel*](../../CONTEXT.md#library-playback-panel)).

## The navigation rail

The navigation rail
(`src/window/components/navigation_rail.rs`) is the one column of icon buttons
that reaches every section: the
[*Navigation rail*](../../CONTEXT.md#navigation-rail). It keeps the pinned
sections in view and holds the sections that do not fit in rotating sets. It
stands at the window's left edge in the miniview and the pinned Queue view, and
at the right edge of the two-column window in every other arrangement.

A mount names where the rail sits and how tall it is. The paint reads no layout
of its own. `RailPlacement` carries the edge, and the rail mounts in four
places:

| State | Mount |
| --- | --- |
| Queue, or the folded queue | left, beside the queue box, under the toolbar and above the footer (`src/window/components/panel.rs`) |
| Compact strip | left, beside the strip and the toolbar, at full height (the same file) |
| Mini Library view and *Mini browse* | left, beside the Library column, under the toolbar (`src/window/app/render.rs`) |
| Narrow list, Wide Hero pane, Playlists and Reader screens, non-Mini Settings screen | right, at the Library column's or the panel row's right edge (`LibraryNavigation`, the same file) |

The window root resolves the mount. `library_rail_shows` and `queue_rail_shows`
(`src/window/app/views.rs`) gate the two left mounts: the rail shows in the Mini
arrangement and in the pinned Queue view, and it shows in no other place — not
in the Narrow or Wide arrangements, not in the Full view, not on the Settings
screen, and not while the panel is collapsed to its own rail. The right mount
is `right_nav_mode`, and *The Library sidebar* below resolves it. A height that
moves by half a pixel or less writes nothing, as on every measured box in the
window. The rail takes 52 px of the column at all times, so no rail press
changes the Queue's size.

The left rail's sections are the Queue, then each presented destination in
catalog order, then Playlists. The right rail lists the presented destinations
alone (`rail_sections`), and its floor carries the collapsed Wide Hero's expand
control (`HeroFooter { collapsed: true }`) while `hero_collapsed` holds, the
band's 40 px counted outside the slots so the control never covers a library.
Both gather the sections from the Library section's own active destination and
pins (`RailFacts`, `rail_facts`), so no rail and no other surface can name
different destinations, and a
section press runs the shared path in
`src/window/components/library_section.rs`, which the top bar's Home and
Playlists routes and the Library sidebar's rows run too. The 52 px column holds
no text, so each button carries
the section's full name as its accessible name and as its tooltip. A press shows
the section, so a destination press closes the Settings screen and closes the
Ebook Reader after it reports its reading position. A
right press pins the section, or unpins it, and sends the core's
`GuiLibraryCommand::ToggleRailPin`; the press stops at the button, so the root
receives none. A press opens no menu, panel, or list outside the rail. The
button of the shown section carries the current mark, and while the shown
section is in a set that is out of view, the overflow button carries it
instead.

Pinned sections lead the rail in pin order, each with a pin mark, and a divider
separates them from the rest. No divider shows while no pinned section shows. A
pin change returns the rail to its first set and changes no shown section. A
saved Queue or Playlists pin adds no section to the right rail and takes none of
its slots (`rail_sections` names no Queue on that edge). A
pin survives a restart: the core saves it by stable library identity in the
launch file's `rail_pins` (`GuiRailPin`,
`crates/mbv-config/src/gui_launch_state.rs`), which keeps the file's version,
and a Reset UI State clears the pins. A pin that names no presented destination
paints nothing and stays saved, as a saved sort does.

`overflow.rs` holds the rail's arithmetic as pure functions with no layout read.
The slot height is the Queue header bar's height, so a rail button and the bar
it leads share one size — the same value the rail's first button sits beside in
the Queue view. `chrome.rs` is its one owner: `QUEUE_HEADER_HEIGHT_PX` is
written as `--canvas-queue-header-height` by the root's `chrome_rule`, the queue
header bar's `--bar-height` reads that property, and the rail paints its own
`--nav-rail-slot-height` from the same constant, narrower only while fewer than
three full slots fit. A rail always holds at least two slots. The count reads
three numbers: the sections T, the slots N, and the pins K. While T is at most
N, every section
shows and no overflow button shows. Otherwise the last slot is the overflow
button, the first min(K, N - 2) pinned sections show, and the other sections
rotate through sets. A pinned section that does not fit leads the rotating
group, and the pinned sections that show keep their place. A press on the
overflow button shows the next set and wraps to the first. The shown set index
is the window's (`LibraryUiState.rail_set_index`,
`src/window/library/state.rs`), because the rail unmounts when the Queue and a
library swap, and each paint holds the index within the set count the paint
resolved.

The colours are theme tokens: `--canvas-library-column` for the fill,
`--canvas-text` for the symbol, `--canvas-accent` with `--canvas-dim` for the
current section, and `--ef-bg4` for the divider. The pointer fill is solid,
because a transparent veil over the rail's own fill leaves an icon on an empty
column unread. The rail carries the Library pointer zone, as the top bar does.

## The Library sidebar

The Library sidebar (`src/window/components/library_sidebar.rs`) is the 240 px
column of library destinations at the right edge of the Library column: the
[*Library sidebar*](../../CONTEXT.md#library-sidebar). `right_nav_mode`
(`src/window/app/views.rs`) resolves it, and it shows exactly while the mode is
`RightNavMode::Sidebar`: the Wide arrangement, no Settings screen, no reader in
focus mode, and no Hero pane. The states that paint it are a Wide destination
with no picked item, Home with none, and the Wide Snapcast screen, because none
of them mounts a Hero.

It lists every presented destination in catalog order with its own mark and full
name, marks the active destination current, and keeps no mark while no listed
destination is active (Home, and the Snapcast screen). `sidebar_groups` is the
grouping as a pure function over the presented destinations: a Service that
presents more than one destination takes a non-selectable Service heading over
its rows, and a Service that presents one paints the row alone, separated from
a headed group above it so the unheaded row cannot read as that group's child.
The paint names no destination and matches no `ServiceKind`.

A press takes the Library's one destination path
(`src/window/components/library_section.rs`), the same path a rail section press
runs, so a right press pins nothing and the entry order never moves. A saved
rail pin does not reorder the sidebar. The column scrolls its own list when the
destinations exceed its height, and it takes `LIBRARY_SIDEBAR_WIDTH_PX`
(`240.0`, `src/window/arrangement.rs`), which `nav_column_width` subtracts from
the width a slot screen paints at.

The rail replaces the sidebar wherever a Hero pane takes that edge, in Narrow,
and on the Playlists, Reader, and Settings screens, so the two-column window
carries one right-edge navigation and never both. *The arrangement* below holds
the `right_nav_mode` table.

## The player panel and the queue

The slice's one window paints the design canvas's player panel on the queue
column's backdrop (`src/window/app.rs`, `src/window/components/panel.rs`).
`src/window/cells.rs` fixes one layout row at 28 logical pixels and
one layout column at 14, and
every panel offset — the paddings, the gaps, the queue box's inset — is a
`calc()` over the `--mbv-cell-row` and `--mbv-cell-col` properties.

The `align-gui-with-design-canvas` change aligned the queue's paint with the
canvas and nothing else: a paint-only restyle of the queue's four bands
with no new command, derivation, key, or contract. The requirement *The first GUI slice presents the player panel of the design
canvas* in the [`gui-client` spec](../../openspec/specs/gui-client/spec.md) is the
reference for the paint; this file records what the paint changed, not every
canvas value.

The queue column's backdrop (`queueColumn`) owns the window. The column paints
no player header row: the stage is its topmost content
(`move-playback-header-into-queue-footer` D6), directly under the global
header (below). The window paints no now-playing status word on any surface
(D5) — a paused panel reads from the transport's play glyph. The playback
target and the collapse controls moved to the Queue footer's left group
(below), and the footer's press on the target opens the `targetChooser`
overlay upward; the chooser's rows carry the choices with the attached output
marked, and Esc or a press elsewhere closes it in the core. The title and
parent line sit below the stage: the GUI measures and cuts it with
`Truncate`. The stage is full-bleed at the column's top edge: a loaded image
fills the panel's width and takes its height from the artwork's aspect, with
no fixed pixel box.

The stage (`queue_playback_panel/art_stage.rs`, design D1) is a `relative`
wrapper with no clip, and it names the `VisualSlot` target for the whole
box. It holds three siblings: the media box, the clipped one — so only the
image is cut, and a track popover that hangs past the artwork's bottom
paints in full — the absolute top layer, which holds the track chips at its
left and the season-and-episode badge at its right and always shows, and the
absolute bottom layer, which holds the solid `rgb(0 0 0 / 0.6)` scrim (the
`gui-queue-panel-redesign` design's gradient became the solid band at the
live test) and the two control rows.
While the image loads, the media box stays empty at the panel's width with a
16:9 aspect, and both overlays paint on it as if the image were there; the
box takes the image's own aspect when the image loads.

The bottom layer's visibility is the stylesheet's, and the window holds no
hover state (design D2). The stage carries `data-auto-hide` while the core's
auto-hide preference is on and `data-playing` while the playhead anchor is
active and not paused. Each attribute is present only while its fact holds —
never `"false"` — and one rule set in `assets/app.css` acts on them:

```
.stage[data-auto-hide][data-playing] > .bottom         { opacity: 0 }
.stage[data-auto-hide][data-playing]:hover > .bottom   { opacity: 1 }
```

The controls show at all times by default. With auto-hide on, they hide
while an item plays and the pointer is away from the artwork, and show while
the pointer is over the artwork and while the playback is paused. The hidden
bottom layer stays laid out, and a press can reach a hidden control only
with the pointer over the stage, where the rules show it. The pointer-driven `:hover` is Blitz's, and a pointer that leaves
the window unhovers the chain, so the controls hide. Auto-hide never hides
the top layer: the chips and the badge show at all times.

The control rows scale with the artwork's height (design D3). Container
queries are unimplemented in Blitz 0.3.0-beta.6 — `query_container_size`
returns a default size — so `cq*` units do not resolve, and the window
measures instead. The stage's `onresize` handler reads the stage's border-box
height, computes
`scale = min(1.0, (stage_height / 3.0) / BOTTOM_FULL_HEIGHT_PX)`,
and holds it in a window `Signal<f32>`; this is layout, not interaction
state. `BOTTOM_FULL_HEIGHT_PX` is the bottom layer's full height at scale
1.0 — the 104 px the design names (`gui-queue-panel-redesign` design D3):
the top pad, the 14 px seek row, the gap, the 44 px transport row, and the
bottom pad. The bottom layer sets `--player-scale` from the scale, and its
sizes — the button boxes, the glyph and font sizes, the gaps, the pads, and
the seek row's height — are `calc(<px> * var(--player-scale))`, so the
controls take no more than one third of the artwork's height at every
height, with no floor.
The stage height depends only on the panel width and the image aspect, never
on the overlay, so there is no feedback loop; the scrubber's pointer math
reads its own measured rect, so it stays correct at any scale.

The auto-hide preference is core-owned (design D5). `App` holds
`gui_player_auto_hide`, read from the prefs key `gui_player_auto_hide` with
`false` as the default and saved back through `save_prefs`, so the choice
persists across launches. The control that flips it is the player panel's
right-click menu (gui-player-overlay-menu). A right-click on the panel's
artwork or controls sends
`PlaybackRequest::OpenPlayerMenu` with the pointer's whole-pixel anchor, the
core opens its `PlayerMenu` overlay — the cursor over the one auto-hide entry
plus the anchor — and the frame projects it. The panel paints the card in
the shared menu-card face at the anchor, above the panel, and the entry's
press sends the entry's own target. A press on the entry sends
`PlaybackRequest::PlayerMenuSelect`,
which runs the same execution the menu's Enter applies — the shared toggle
that flips the field and saves the prefs — and closes the menu with the
choice. The overlay's list key rules own the keyboard while it is open: Esc
closes it with no toggle, and the core's outside-press rule closes it on a
press elsewhere. The GUI-only fact rides `GuiQueuePlayback.auto_hide` — the
menu entry's checked mark reads it — and stays out of the shared
`QueuePlaybackProjection`; no key chord rides with it.

The seekbar paints the played fraction and the thumb,
all derived from the playhead anchor (below); it carries no chapter ticks
and no mark segments, and its clocks are the transport row's. The data the
old bar read is deleted, not idle (design D5): the chapter, media-segment,
and trickplay fetches are gone — the `EmbyClient` methods
`get_item_chapters`, `get_media_segments`, `get_trickplay`, and
`get_trickplay_tile`, the `App::playback_metadata` cache and the
`playback_trickplay` sheet store that served them, the frame fields they
filled, the `mbv-art` scheme answer for the sheet bytes, and the
`EmbyChapter`, `EmbyMediaSegment`, and `EmbyTrickplayGrid` model types.
The hover state and its time tip come from the core's `hover` section, not
from `:hover`, so the track grows with the tip and the state survives a
drag. A press on the bar seeks through the core.

The window predicts the playhead between the `playhead` section's anchors
(design D5 of `gui-change-driven-sections`). The core sends the anchor —
`GuiPlayhead`: the active fact, the active slot, the position, runtime
in ticks, and the paused fact — only on a changed fact or a new sample that
drifted past the one-second position tolerance, and it carries no timestamp, because the
core and the window share no clock. The window stamps each anchor
with its own monotonic clock at receipt: `apply_batch` (`src/window/app.rs`)
calls `Playhead::stamp_if_new` (`src/window/playhead.rs`), which reads the clock
through the `Times` seam. The window derives from that stamp until the next
anchor: the predicted position (the anchor's position advanced by the elapsed monotonic time while playing, held while paused, clamped into
the runtime), the played fraction, the elapsed and remaining clocks
(`format_duration_short`),
and the active item's finish epoch. The frame clock advances the prediction
only while the anchor is active and not paused (see *Clocks* above). The
`minute` counter (`Playhead::minute`) moves the finish times while playback is
paused, with no update from the core: one timer re-arms at each wall-clock
minute. The panels read the derived signals: the seekbar's fill, the transport's elapsed and remaining clocks, the rail's
ring and remaining time, the compact
strip's progress line, the folded line's finish
clock — the wall clock at the summary's `tail_secs` past the active item's
end, with the ` +1d` suffix when the finish lands past the local day — the active
queue row's progress, and the Audiobooks Workspace's current chapter: the
chapter row whose `startTicks <= position < endTicks` span holds the
predicted position while the Hero's book is the frame's `playing_book_id`;
the span's end is exclusive, and an empty span — an audio-part row's `0`/`0`
— never holds one.

What stays in Rust are the facts that change only on a discontinuity: the
end offsets themselves (`App::queue_end_offsets`), the Music
playing track id and the playing book id (a mark source, design D3), and
the scrubber hover's `time_label` (the pointer drives it, not the clock).
`GuiQueuePlayback` carries no playhead facts: its `playback`,
`elapsed_clock`, `remaining_clock`, and `finish_clock` fields are gone, and
the queue row DTO carries no NowPlaying progress — the window reads the
playhead's played fraction for the row whose slot is the anchor's active
slot. mbv has no playback-rate fact, so the anchor has no rate and a rate
change re-anchors only through the drift rule. The bottom layer's two rows
split the controls (`gui-queue-panel-redesign` design D3): the seek row is
the scrubber alone, and the whole row is the `Seekbar` target; the
transport row holds play/pause, previous, back 10 s, forward 30 s, and
next at its left and the elapsed and `−remaining` clocks at its right, all
as solid Lucide shapes with the availability that the colour carries. The top layer's
chips line holds the video stream's resolved label, and the audio and
subtitle chips, each opening its `trackPopover` overlay with the choices and
the chosen one marked. The control rows paint while the player holds an item,
with the title above them or without one (below).

The stage and the no-image column are the panel's two arrangements (design
D6). When the active item's art is `Placeholder` or absent, the panel paints
no artwork box at all: under the header it shows the chips line, then the
control rows at scale 1.0 — always visible, whatever the auto-hide setting —
then the title. The panel's right-click menu still carries the auto-hide
entry and its setting. A loaded item the shown queue cannot name paints the
control rows without a title: the block then shows, under the header, only the
control rows at scale 1.0 — no stage, no chips line, no title.

The block paints nothing at all while the player holds no item, in every view
and every layout: the panel mounts it only while the frame's `shown` fact holds
(`Panel`, `src/window/components/panel.rs`), so a stopped, finished, or empty
player paints no seek bar, no transport, no clocks, no still, and no title, and
the queue takes those rows (user report 2026-12-22; `queue-playback-panel` *Idle
collapse in queue-visible layouts*). A paused item keeps the block.

The Queue panel's recessed box sits below the player block on the
`queuePanel` fill, with its header row, its rows, and its bottom spacer. The
header is a 48 px bar on `--ef-bg1` with a 1 px `--ef-bg3` bottom border
(`--canvas-queue-header-height`), padding `0 12px`, and gap 4 px
(`gui-queue-panel-redesign` design D7). Its controls paint in the design's
order and nothing else: the playback target control, the switcher, the
new-queue control, a flex spacer, and, at the trailing edge, the filter
control (the Speaker control and video-in-window toggle live at the leading
edge of the Queue footer); no remaining
count and no queue finish clock ride the bar (the folded line keeps both). The
switcher is always a button, with no plain-title branch and no two-entry
gate: it carries the list glyph, the shown entry's name (never a label of its
own; the name is empty only while no entry is shown) — the shown queue's slot count in a mono count chip, and a
chevron that points up while the chooser's dropdown is open. While pinned, both
the playback-target control and the switcher paint icons and chevrons only,
hiding their text and count, with short tooltips. The count is
`GuiQueueHeaderFacts.shown_len`, the shown queue's whole slot count; the
filter narrows the painted rows, never the count. The icon buttons are
26×26 with the muted glyph; the playback-target control, the switcher, and the
Queue footer's Speaker control share one dropdown style and height, and the
target control keeps an 8 px trailing gap to the switcher so the two dropdowns
do not crowd. A hover raises the fill and brightens the glyph. The header's
controls and each row name their own target: the switcher, the filter, and the
new control send their `QueueChooser`, `Filter`, and `NewQueue` acts, and each
of the chooser's local rows sends its own rename and close acts.

### The Queue chooser

The switcher opens the Queue chooser
(`src/window/components/queue_chooser_menu.rs`), a dropdown card the header
paints from the switcher's own anchor box: it hangs 4 px under the
switcher, left-aligned on the switcher's leading edge, and paints over the
queue rows below. The card is the design's own chrome
(`gui-queue-panel-redesign` design D8): min-width 260 px on `--ef-bg2` with
a 1 px `--ef-bg4` border, radius 8, 4 px padding, and items at the queue
rows' height and gap (40 px, 0 px apart) that take the raised fill on the
chooser's cursor and under the pointer. Its entries
are the local Owner's Named queues in queue order, then one entry for the
connected peer Player owner, named by the peer's own name (its device name,
or the route or endpoint it connects by). Each entry paints, in order: the
check (`--ef-green`) on the shown entry, the name, then at the trailing end
the playing mark (`AudioLines` in `--ef-aqua`) or the current queue — the
one that holds the playhead — as an accent dot, or the direct-peer brand
mark, so a peer is never read as a local queue; last, the queue's slot
count in mono `--ef-grey2`, so a count never reads as a mark. The count
rides the projection (`QueueChooserEntryProjection.len` and
`GuiQueueChooserEntry.len`): the shown entry's is its own live view's slot
count, the current queue's is its view's, any other resting queue's is the
`NamedQueueEntry.len` the Owner keeps fresh, and the peer's is its remote
view's slot count.

Choosing an entry — a press on its row, or Enter on the chooser's cursor —
shows it and starts, stops, and moves no playback; a press sends
`PlaybackRequest::QueueChooserEntry` with the entry's own identity (the
local queue's `NamedQueueId`, or none for the peer), never a painted row. A
press on a row closes the chooser.

Each local row paints its own rename and close controls at its trailing end,
in the glyphs and the tooltips the Queue header's bar held before the row
took them; the peer row paints neither. The two controls are the row
button's siblings inside the row's host, because a button nests in no
button, and each sends its own target — `QueueChooserEntryRename` or
`QueueChooserEntryClose`, carrying the queue's `NamedQueueId::raw` — so a
press acts on the queue the row named and never on the row its position holds
now. Both stop their own press, so the row's show does not run beside them,
and the chooser stays open. The rename sends `PlaybackRequest::RenameQueue`,
which leaves the draft for the chooser to present, so the name opens for edit
on that queue and not only on the shown one. The close sends
`PlaybackRequest::CloseQueue` with the same queue, and the core closes it
through the path the `Ctrl+W` chord reaches. The Queue header's bar carries
neither control.

While the chooser is open it owns the keyboard: the arrow keys move its
wrapping cursor, Enter shows the entry under the cursor, `r` opens the name
of the local queue under the cursor for edit, and `t` or Esc closes it. A
rename edits inline, in place of the entry's label and with the filter's
block caret; Enter confirms it as `NamedQueueRename` and Esc cancels the
edit and keeps the old name, with the chooser still open. A peer entry
cannot be renamed.

The chooser rides the `overlay` section as the `GuiOverlayFrame::QueueChooser`
variant: the core's cursor, the entries, and the rename draft while one is
open. Its entry rows paint above the queue rows: each entry's press sends the
entry's own target, and a press no chooser control claimed reaches the root
and closes it.

The shown entry decides which queue the panel shows and which owner the
player panel follows ([ADR 0041](../adr/0041-gui-shows-one-entry-per-queue.md)). While a local Named queue is shown, the
player panel shows and controls the local Owner's playback — including
while that queue rests — and while the peer entry is shown, it shows and
controls the peer's. The transport controls the current queue of the owner
it shows, whichever of that owner's queues is shown. Every queue edit,
enqueue, play-next, and whole-queue replacement from the window reaches the
shown entry's queue, and a Play with nothing playing starts the shown
queue. Showing an entry clears the Queue filter and the marks and puts the
shown queue's start slot on the Queue's active row, or its first row when
it has no start slot.

The `t` chord opens and closes the chooser, `Ctrl+T` runs the new-queue
control, and `Ctrl+W` closes the shown entry. The three chords are GUI-only
key-context bindings (`mbv_client_core::input::key_policy`) gated on the Queue
list box pointer target: they run only while the pointer target is the
Queue list box. The new-queue
control asks the local Owner for a new Named queue; the Owner answers with
the new queue's own snapshot, the panel shows it, and its given name opens
for edit in the chooser. A close acts on the entry it names: a row's own
close control closes that row's queue, and `Ctrl+W` closes the shown entry. A
peer entry disconnects and the peer keeps playing; a local queue closes, with
a confirmation only on the playing current queue, because closing it stops
playback; and after a close the panel shows the current local queue.

The item rows carry no zebra stripe and no leading accent edge
(`gui-queue-panel-redesign` design D9): the row's look comes from its
state, and the hover veil stays the shared `button` look. Each row paints
the design's delineated row (`gui-delineated-rows` design D3): its
right-aligned two-digit mono ordinal in a 28 px column, one title line, and
the item's duration in a 96 px right column in every row state, at the
fixed 40 logical pixel height with no gap between rows, 10 px padding, and
a 1 px `--canvas-border` divider under each row. The rows are square, the
now-playing row included (user request 2026-11-20). The now-playing row paints
the animated playing bars mark (`PlayingBars` in `--canvas-accent`) in its
ordinal cell in place of its track number — matching numbered Workspace rows
and numbered tree leaves, so the mark stays fixed on hover — and paints no
progress ring. A non-playing partial row keeps its watched
progress ring in its right column before the played mark and duration, so the
ring and the duration read as one
cluster (user request 2026-11-23): a 14 px svg in the collapsed rail's
two-circle form, the track in `--ef-bg2` and the played arc in `--ef-orange`,
each circle naming `currentColor` with its token in its own computed `color`,
because usvg drops a `var()` in a `stroke` attribute. The ring is a partial
row's only progress mark and adds no height, no row paints a start mark, and no
row paints a time left. Every Library, Search, Playlists, Summary, and
Workspace list that displays the currently playing item also paints the same
animated `PlayingBars` mark — replacing the item number on numbered rows
(Queue rows, Workspace rows, and numbered tree leaves), and at the leading edge
of the title on rows without an item number. The rows paint three fills, and the three are distinct:
the now-playing row fills
`--ef-bg-green` with its green 600-weight title, a look no hover
displaces; every marked row fills `--ef-bg3`, kept under the
pointer too; a hovered row that is neither fills `--ef-bg0`; and an
ordinary row paints no fill of its own. The frame's `cursor` slot paints
nothing: only a multi-selection shows as selected, and the hover names the
row a right-click acts on. A watched row takes the shared played look every row painter takes
(`RowPlay` and `PlayMark` in `play_mark.rs`): the `--ef-grey1` title at
weight 400 and the played check mark in its right column, and a hovered
watched row keeps the primary title. The looks need no focus fact, because the window holds none
([ADR 0040](../adr/0040-gui-key-target-follows-the-pointer.md)). The list scrolls natively, and the list's own always-visible scrollbar
paints over the scroller's right edge (`viewport/scrollbar.rs`).

The row hover is the stylesheet's work on the row host's `:hover`, and the
window holds no hover state: a hovered row paints the hover fill, and its
shared Play control paints at its trailing end, in place of the item's
duration (user request 2026-11-23 retired the hover chrome — the six-dot
grip and the actions button). The control is a sibling of the row button, a
press on it plays that slot as the row's double-click does, and a right-click
over the row opens the row menu. The `rowMenu` overlay
opens on a right-click over the row and
on the context-menu chord, and its
entries — Play now, Mark played, Find in Library, Shuffle, Remove
from queue, and Clear queue — carry their key hints; the menu paints the
canvas's return glyph `⏎` where the core's hint chord is `Enter`, at paint
time only, so `direct_select` and the key routes keep matching the raw
chord. `Clear queue` lists while the queue holds any slot, and it raises the
same prompt the `c` chord raises (`App::request_clear_queue`). The `Remove`
and `Clear queue` entries are destructive: they paint in the canvas's
destructive tone under a divider on a GUI-only `destructive` flag that
`RowMenuEntryProjection` and `GuiRowMenuEntry` carry, derived from the
entry's `ContextAction::RemoveFromQueue`, `ContextAction::RemoveSelection`,
or `ContextAction::ClearQueue` action; the shared `ContextMenuEntry` stays
untouched. The menu anchors on the row it opened
on (`anchorSlot`).

The menu a multi-row selection opens is not the per-row menu: the gesture
names the marked slots, and `App::build_queue_selection_menu` returns the
entries the `build_selection_menu` builder makes, over capabilities
intersected across the marked items, with no raise of `pending_overlay`. The marked slots resolve in the queue the
panel shows, as the per-row menu's row does, so a selection shown on a resting
Named queue marks and removes that queue's rows
([invariant 47](../invariants/47-a-queue-slot-resolves-in-the-shown-queue.md)). Its `Remove` names every marked slot
and the core applies it as one Owner `UnifiedQueueRemoveSlots` edit; a
selection that holds the now-playing slot defers to the confirmation modal,
whose answer carries the removal. The menu anchors on the first marked
slot. The *List drag* is one session (`ListDragSession` in
`src/window/components/list_drag.rs`), created once in `window/app.rs` and
provided as context: it owns the payload, the last pointer, the hover, the
preview, and the drop-target registry, and it arms the window's one gesture
store (`src/window/components/gesture.rs`), so the threshold, the release
hold-back, and the cancel causes keep one implementation. A press on a row the
list already holds in its selection arms it through the level's opt-in
`DragSourceSpec`: the Queue rows arm a `Reorder` drag (carrying the marks when
the pressed row is marked), and the Library and Workspace rows that offer
Enqueue arm an `Enqueue` drag — anywhere in the row, with no grip (user request
2026-11-23). A press on any other row is the drag box's, so one gesture selects
and the next moves (user request 2026-12-04). The first
pointer motion past the threshold starts the drag and captures the pointer
at the window root (`main#mbv-root`, `window/app/drag.rs`), which drives the
session's moves, releases, and lost captures, so a drag continues outside
the window and ends on the release there; a press with no motion arms none,
so a plain click paints no drag chrome. The scrubber captures on the bar
press, and each divider captures on its own press; each drives its own
gesture the same way. A list that accepts drops registers a `DropTargetSpec`
with the session: the Queue list registers `Between`/`EnqueueAndSelf`, so a
drop lands at an *Insertion position* between its rows or at either end,
painted as one line that scrolls with the rows and shown nowhere a release
would change nothing, and the Snapcast list registers `Onto`/`SelfOnly`, so a
drop lands on a group. The session resolves each motion against the target's
row boxes with hysteresis. The `DragPreviewLayer`
(`list_drag/preview.rs`) mounts after `ToastStack` in the root render, so a
preview card — the pressed row's art, title, subtitle, and a `+N` badge for
the further carried rows — follows the pointer above every panel, modal, and
toast. While the pointer rests in the edge band of a target's box, autoscroll
steps that list through the Clock seam (`list_drag/autoscroll.rs`, 16 ms
ticks), re-resolving the position on each tick. The release over a *Drop
target* sends the drop through the source level's own sender: the Queue
reorder as `GuiListAct::Reorder` with the carried rows and the anchor, and a
Library or Workspace drop resolved through the row's own Enqueue.
`Alt+J` and `Alt+K` ask the core for the same move on the selected row. A
cancel — Esc, a new press, a lost capture, or a release outside every
target — leaves the drag with no effect.

The shared confirmation modal (`src/window/components/confirm_overlay.rs`) paints window-modal
over every panel on the `--canvas-modal-scrim` backdrop. `ask_confirm` holds
the `ConfirmModal` as `GuiOverlay::Confirm` and still raises
`OverlayRequest::Confirm`, which the GUI leaves undrained: the frame carries its message and its
button row, each button with its label, its key hint, and its tone. The
action stays in the core's held state, and both a key and a button press
answer it through the shared `apply_confirm_action`. The modal owns the
keyboard while it is up: Enter accepts, Esc cancels, the three-way
dirty-playlist prompt also takes `d`, and every other chord is consumed with
the modal still up. A press outside the modal answers Esc, so a staged
transfer the prompt guarded unwinds. Each button's press sends the button's
own target (`ConfirmTargetId`), and the core executes the button's own key
hint, so a press answers what the window painted; a press whose target
outlived the modal executes nothing.

The daemon-lost recovery dialog (`src/window/components/daemon_lost_overlay.rs`) paints in that
same window-modal language, on the same scrim, whenever the App raises the
DaemonLost modal: `raise_daemon_lost_modal` holds the shared
`DaemonLostModal` as `GuiOverlay::DaemonLost`, and
`dismiss_daemon_lost` clears it with the shell request. The frame carries
the diagnostics — the last playing title, the daemon
log path, and a failed restart's `Restart failed:` line — and the three
recovery choices from the one table the dialog's chords read,
`Restart and resume` (`r`), `Restart, don't resume` (`s`), and `Quit`
(`q`). The dialog blocks every other input: Enter, Esc, and a press outside
it all answer nothing, because
the dialog must not be dismissed back to a dead Owner. Each button's press
sends the button's own target (`DaemonLostTargetId`), and a press and a
chord run the same
`App::apply_daemon_lost_intent`, so a failed restart leaves the dialog up
with the restart's own diagnostic and the quit choice returns the run's
quit decision to the core.

The footer line paints below the box between gap rows on the design's
footer fill (`--ef-bg0` with a 1 px `--ef-bg3` top border,
`gui-queue-panel-redesign` design D2). Its left group leads with the
collapse control the player panel's header used to paint
(`move-playback-header-into-queue-footer` D1, D2), at the band's 28 px control
height with a muted `ChevronsRight` glyph — the inverse of the collapsed rail's
`ChevronsLeft` expand control. After it follow the autosave indicator (while
save-on-consume is on for a saved playlist), the queue's source text with no
leading icon, and the dirty mark beside the source it describes; its centre
carries no badge and its right group carries the shown queue's
totals — the marked rows' total, named `Sel`, while rows are marked, beside the
queue total, each with a `+` while its sum carries an unknown runtime. The
filter narrows no total. The footer names no Player owner and paints no
liveness dot: the shown queue's owner reads from the playback target in the
Queue header. The playback target control leads the Queue header, to the left
of the Queue switcher (`queue_target_control.rs`, user request 2026-11-20): its
glyph follows the kind of the Owner's attached output (`attached_target`, read
from the same output state as the host label, never the discovered target list):
the local monitor, or the Cast, Emby, or direct-peer mark, never a fixed Cast
glyph and never the local monitor for a remote output. Its
press opens the target chooser as a popover hung under the control: a press
on a popover row sends the row's own target, and a press no popover control
claimed closes it (D4); the collapse control's press runs the same toggle as
the `z` chord.
No surface paints the now-playing status word (D5): the footer carries no
status fact, and the `playback` section no longer carries one.

## The window's video route

The route is chosen from the Queue footer's video-in-window toggle
(`src/window/components/queue_footer.rs`), the click-only control immediately
after the Speaker control at the footer's leading edge: it paints while the
frame carries the fact
(`GuiQueueSummary.video_in_window`, which is `None` while the window has no
Wayland route support or the Owner advertises no `window-video-route`), it
takes the accent ink while video plays in the window and the look's own ink
while it plays in mpv's own window, and it keeps no keyboard chord. A press
sends `QueueTargetId::ToggleVideoInWindow`; the Client core flips and saves
`video_in_window` in the `[mpv]` section, then states the route on the local
Owner link as one `CtrlCmd::WindowVideoRouteSwitch` on an Owner that
advertises `window-video-handoff`, or as the passive offer on one that does
not.

With `video_in_window` on, a video run of the local playback hosts its mpv core
in the GUI process instead of an Owner child, and the stage shows the run's
video ([ADR 0050](../adr/0050-the-gui-window-can-host-a-video-playback-run.md)).
The route is a run host, not a `PlaybackOutput` variant: `PlaybackOutput::Local`
stays the active output, and everything after the IPC connect is the existing
run. The Owner holds the route only while the GUI Client advertises the
`window-video-route` capability and the setting is on; the offer and its
withdrawal ride the ctrl connection (`App::set_window_video_route_offer`), and
a disconnect clears it. That offer is passive: a launch, a reconnect, or a
window close states the route for the next local video run and moves no
running one.

A switch from the toggle is not passive. While the local output plays a
non-audio slot on the opposite host, the Owner captures the slot, its
position, its paused state, its audio and subtitle tracks (subtitles
explicitly off included), its volume, and its mute, stops the old run, and
resumes the same slot on the new host through the run's one-shot handoff
overrides — at the captured position, including below the 1% resume gate the
ordinary resume applies, and without leaking the overrides to a later queue
item. The two hosts are separate mpv instances in separate processes
([ADR 0050](../adr/0050-the-gui-window-can-host-a-video-playback-run.md)), so
the move reopens the item and seeks: a brief cut, never a splice. A switch
touches no other playback: a stopped local output, an audio-only run
(`show_audio_window` included), and a Cast receiver or Emby Session run go on
untouched, and the route changes for the next local video run only.

Two switches inside one second reach a run that has not loaded its file yet, so
the capture tells that state apart from a run's own report: before the run
initializes its tracks, the switch carries the overrides and the pause the
hand-off that started the run asked for, and takes the position from the slot's
own recorded progress ([invariant 44](../invariants/44-a-submitted-run-reports-nothing-yet.md)).
Mute is the one value a switch brings into the GUI from outside it: a mute set
in mpv's own window, or by an Emby remote that reached the Owner directly, is
adopted as the Client's mute at the switch, so the Client's next reconcile does
not undo the mute the replacement run starts with
([invariant 42](../invariants/42-the-gui-mute-is-applied-to-the-owner-that-plays.md)).
A live stream starts from the beginning: it has no position to return to, so the
switch passes no start position for one.

The Owner asks the route holder for one core per video run and waits for its
answer. A route withdrawn before that answer — a toggle off, a window close
racing the start, another window's offer — sends
`CtrlEvent::WindowVideoCoreStop` for that run, and the Client stops the window's
video route, so no core and no render thread are left with no run to serve
([invariant 22](../invariants/22-mpv-child-never-outlives-the-owner.md)).

The window offers the route once per launch, at the first redraw that finds
the renderer's device (`offer_video_route_when_ready` in
`src/window/launch/window_video.rs`), because the alpha fact needs that
device. The support check (`video_route/support.rs`) reads the facts: the
window is on Wayland, the compositor binds `wl_subcompositor` and
`wp_viewporter` (both probed with bindings on winit's own connection, dropped
when the probe returns), and a surface on the window offers the renderer's own
adapter pre-multiplied alpha (asked of a temporary surface the check never
configures, so the window's surface is not configured twice). Where a fact
fails, the setting has no effect and every video plays in mpv's own window.

The route (`src/window/video_route.rs`) is a root-scope context (`VideoRoute`)
beside the other root contexts, so a Pin or Unpin re-dock keeps it with the
`VirtualDom`. It holds the run it hosts (the core and its render thread), the
video's display size, the stage's mounted flag, the video surface, and the
stage box the last redraw read. A route worker thread runs the core's event
loop — the shutdown watch, `dwidth` and `dheight`, and the pointer commands
the stage forwards (`mouse`, `keydown MBTN_LEFT`, `keyup MBTN_LEFT`) — and it
is the only thread that calls the core's normal API. The stage's video fact
(the aspect ratio, `None` after the run ends) reaches the window's signal
through `VideoRoute::poll` and `VideoStage::set`: a changed fact is one signal
write, and nothing else re-renders the window for the video.

mpv presents the video on a Wayland surface of its own, and the compositor
puts that surface and the window together, as it does for mpv's own window.
The window draws nothing for a video frame and never redraws because of one.

The video surface (`video_route/surface.rs`) is a `wl_surface` on winit's own
connection (`Backend::from_foreign_display` over the window's `wl_display`,
the `activate.rs` pattern), with the `wl_subsurface` role on the window's
surface, placed below it, in desync mode. The window is transparent over the
stage box — the launch makes it with pre-multiplied alpha and
`with_transparent`, so winit sets no opaque region — so the video shows
through it, and the stage overlay the window paints over the box shows over
the video. A `wp_viewport` sizes the surface to the stage box's logical size,
and an empty input region keeps the pointer the window's. The surface is made
at the run's start, unmapped; the redraw's step maps it once a stage widget is
mounted. Every step the redraw takes — map, re-parent, unmap, sync, desync —
is the pure `surface::step` over the facts the window holds.

The render thread (`video_route/present.rs`, named `mbv-video-present`) is one
per run. It holds the EGL display made from the window's own `wl_display`
(`EGL_PLATFORM_WAYLAND_KHR`, loaded from `libEGL.so.1` at run time, so a
machine without EGL fails one run instead of the window), a desktop GL context
of its own, the `wl_egl_window` on the video surface, and mpv's render
context, made there with the OpenGL API, EGL's `get_proc_address`, and the
`WL_DISPLAY`. It shares no GL context and no GL state with the window's
renderer. Hardware decode interoperates with that context with no copy
(CUDA-GL interop for `nvdec`, dmabuf for VA-API), under the run's normal hwdec
policy. mpv's update callback only wakes the thread; a wake renders into
framebuffer 0 at the buffer size, swaps, and reports the swap. Every swap is
at interval 0 and mpv paces the frames by their display time itself: a swap at
interval 1 waits for the compositor's frame callback, and a compositor calls
back no surface it does not draw — an unmapped one, one under an opaque
region, one on a hidden workspace — so such a swap can block for good and stop
mpv's video output (live test). The render context is freed on this thread,
with its GL context current, before the core ends; the EGL objects go after
it.

A stage that unmounts hides the video once: the window destroys the
`wl_subsurface`, which unmaps the video surface, and the render thread sets
the `wl_egl_window` to 2×2 (two pixels so a 4:2:0 chroma plane is still a
whole pixel). The thread keeps rendering on its wakes, so mpv's video output
keeps its pace and the sound and the position continue. A stage that mounts
again maps a new subsurface, and the video shows at the live position.

The geometry step (`src/window/launch/video_geometry.rs`) runs before each
redraw of the current window. It polls the worker's reports and writes the
stage's aspect fact on a change, resolves the layout — the same
`resolve_and_settle` the shell's own redraw makes, so that resolve finds
nothing to do — and reads the stage box's rectangle
(`BaseDocument::get_client_bounding_rect` on the `object` node id
`mbv-video-box`). The route's `follow_stage` then drains the video surface's
events and takes the surface's step over the facts the window holds: a moved
box moves the subsurface (`set_position` — window-surface state, which lands
with the window's present in the same frame), and a box that changed size, or
a fresh map, takes its size in two parts. The window sets the viewport's
destination in logical pixels, commits the video surface, and the render
thread takes the buffer in physical pixels, draws the frame it has at that
size, and swaps. A drag sends one size per redraw, so the thread folds every
command already waiting into one act and draws only the size the batch ends at
(commit 1e183de70, live test 2026-12-13). The route puts the subsurface in
sync mode for the resize, so the compositor holds the video surface's commit
until the window's next commit: the new destination reaches the compositor in
the same frame as the box, and the buffer the surface holds then scales to it.
The window waits for no frame. A redraw that finds the size unchanged returns
the subsurface to desync mode.

A Pin or Unpin re-dock makes a new window surface. The video surface, the EGL
objects, and the render context stay; only the subsurface is made again on the
new window surface, and the run does not notice. The window the subsurface was
mapped on is named by the `Dock` counter — the count of accepted re-docks this
launch has made — never by the surface address, because a re-dock drops the
old window before it makes the new one, and the new `wl_surface` can be given
the address the old one had.

pinwin slides the panel by cropping the panel surface with its own
`wp_viewport`, and a crop does not cut a child surface, so the video surface
is unmapped while the panel is not fully shown and mapped again when it is.
`pinwin::embed::Host::cropped` is the source of that fact: it reads an atomic
the panel thread publishes, so it sends nothing and waits for nothing. The
window reads it in the geometry step of each redraw, and
`Host::on_crop_change` wakes the event loop at each change, because the window
does not redraw while pinwin crops the panel.

The stage widget (`src/window/components/queue_playback_panel/video_stage.rs`)
is a `blitz_dom::Widget` on the media box's `object` element. `ArtStage` paints
it in place of `ArtImage` while the route's core has video (`dwidth` > 0); the
compact strip and the rail keep the still. Its `paint` paints no picture: the
picture is the surface under the window. While the route shows the video — the
surface's subsurface is mapped on the current window, read with
`VideoRoute::video_shown` — the box is the hole the picture shows through: the
paint clears it with a layer composed with `Compose::DestOut` and an opaque fill
of the box, which keeps the destination times one minus the fill's alpha, so
only the box is cleared. (`Compose::Copy` would replace the destination wherever
the layer reaches, and vello_gpu's layer reaches past the box: it cleared what
the window painted before the stage; live test.) While the route shows no video,
nothing is under the box — the surface is unmapped while the stage is not
mounted and while pinwin crops the panel — so the paint fills the box opaque
black, with no layer and nothing taken out: a cleared box there shows the
desktop behind the window (live test 2026-12-13). Blitz runs `paint` on every
widget of every redraw (`blitz_paint::paint_scene` builds each widget's `Scene`
for that paint and keeps none), and the geometry step runs before the shell's
paint of the same redraw, so the box paints the fact of the step that redraw
took, and the paint marks the stage mounted. The box takes its height from the
video's aspect ratio through CSS `aspect-ratio` (16:9 before the first report);
Blitz lays an `object` out as an ordinary block, never as a replaced element, so
it never asks a widget's `intrinsic_sizes`. The widget's `handle_event` forwards
pointer moves and left presses to the route worker in the video's pixel space,
so mpv's own OSD hit tests line up, and the widget never asks for a redraw.
This Blitz revision calls neither `Widget::connected` nor
`Widget::disconnected` (`blitz-dom` 0.3.0-beta.6 has no caller), so the
mounted flag is the widget's paint and its drop.

While the stage paints video, `ArtStage` sets `data-video` on the stage, and
`assets/app.css` hides the top layer (the chips and the badge) and the bottom
layer (the scrim and the controls) unless the stage is hovered or the playback
is paused — the same mechanism `data-auto-hide` uses, with the top layer
included. The core's auto-hide choice is untouched.

## The Status bar in the footer line

`GuiStatusBar` carries the prefix-armed state from the shared
`StatusBarProjection`. The Queue column's canvas has no separate status bar:
`src/window/components/queue_footer.rs` paints it in the footer line. No
status line shows toasts: they show as floating cards from the `Toasts`
section ([`gui-toasts`](../../openspec/specs/gui-toasts/spec.md)), painted by `src/window/components/toast_stack.rs` at
the bottom-right of the window, over every panel, the Settings screen, and
the modal overlays, with no layout change and no pointer input. The line is
no press target: the source text paints and no control on it acts (the GUI
presents no playlists surface, and the GUI paints no volume or mute pill). The
Library column paints no status bar: the footer line is the window's only one.
The armed state names no location. The location that names the destination,
`All` or the checked collections' names, and the picked item is the header's
collection dropdown.

## The Library panel

The GUI paints a Library panel in the column at the right window edge,
beside the Queue panel in the column at the left window edge
(`src/window/components/library.rs`). It follows the design canvas's Library artboard
([ADR 0036](../adr/0036-gui-library-panel-owns-its-interaction-state.md)). The panel's interaction state lives in the window content, and the
Client holds the data selection and the actions (design D1): the shared core
state on `App`, the GUI's own stores on `GuiClientState`.

| Window content (`src/window/library/`) | Client (`App` / `GuiCore`) |
| --- | --- |
| Hover (the pointer target), scroll, open tree nodes | The active destination (`App::tab`) |
| Filter text, the collection dropdown's open state and filter text, and Search query text | The selected collections of each destination |
| The open Hero overlay, item menu, and row menu | The album each collection last showed in the Hero (a `Pick<K>` in that destination's own state) |
| The Library's keys, sent to their pointer target | Service data, its loading, and the artwork |
| No cursor and no focus inside the panel | Panel focus (`FocusStack`) and the actions |

Each destination stores its pick in one `Pick<K>`
(`src/gui_core/gui_library/pick.rs`) and reads it only through
`Pick::resolve`, which returns the stored pick only while the list still
shows its row. A filter that hides the row does not clear the pick: the
pick counts again when the list shows the row again. `Pick::saved()` is
for launch-state persistence only.

The data selection is core state because the core decides what to load and
what to save at exit. The window content changes it only by a command, and the
frame carries it back, so the collection dropdown paints the core's set. The
panel holds no cursor and no focus inside it: its keys go to the
[*Pointer target*](../../CONTEXT.md#pointer-target), not by Panel focus
([ADR 0040](../adr/0040-gui-key-target-follows-the-pointer.md)). The panel uses
no `mbv-surfaces` Surface state, no `GuiSurfaceLeaf`, and no
`[keys]` action, and its pointer input reaches the core only as the commands
its controls send: the core runs no gesture recogniser and keeps no hit map. The window's global header (`move-playback-header-`
`into-queue-footer` D7) is `LibraryTopBar` (`src/window/components/`
`library_top_bar.rs`): the root mounts it in `src/window/app.rs`, above the
panel row and across both columns or the collapsed rail, in every
arrangement — the Settings screen included (user request 2026-12-03), which
paints in the panel row below it, so no screen of the window hides the bar. It
paints the Home icon and the Playlists route, and no destination tab
(`gui-library-navigation-sidebar` design D5): the strip is retired, so the
[*Library sidebar*](../../CONTEXT.md#library-sidebar) and the right
[*Navigation rail*](../../CONTEXT.md#navigation-rail) list the presented
destinations, and the
[`gui-client` spec](../../openspec/specs/gui-client/spec.md) *The top bar shows
the sections and Search* holds the bar's shape. The Home icon opens Home, and the
Settings control sits at the bar's right end; the bar carries the Library
pointer zone, so a key pressed over it routes as over the Library column. In the
Mini arrangement the bar's title slot carries the name of the shown section in
the retired strip's place, the bar paints no Playlists icon, and the
[*Navigation rail*](../../CONTEXT.md#navigation-rail)
lists the sections (*The arrangement* below).
A destination press closes the Settings screen if it shows
(`GuiCore::open_gui_library_position`), so the screen the destination names shows
instead of a window the user cannot see.
A Subsonic music folder is one Music destination (change
`add-subsonic-service` design D13): its entry sits after every Audiobookshelf
library and before Feeds, in the server's folder order, and its label is the
folder's name — or the `[subsonic.music]` `aggregate_name` when two or more
folders aggregate.
The Search control sits at its right end, before the Connect-to-Snapserver
shortcut and the Settings control
(`src/window/components/library_search_control.rs`, user request
2026-11-19): the bar's measure decides the form — wide enough it paints the
field inline; too narrow it paints the Search icon
whose press opens a dropdown panel that carries the same field and
results, which open downward. `src/window/components/library.rs`
(`LibraryPanel`, the LIBRARY composite) paints the column: one list and one
Hero mount from the neutral section the core mints (design D6). The list is
the LIBRARY LIST level's FLAT view or its TREE view, by the frame's own
`GuiListShape` (`src/window/components/list/library/`), through LIST BASE
(`src/window/components/list.rs`), and
the Hero is `HeroView` through HERO BASE (`src/window/components/hero.rs`)
from the section's `GuiHeroFrame`; `LibraryStatusBar` closes the column
under both. The panel paints no selector row and no pills region between
`LibraryTopBar` and the list. No per-destination list or Hero component
exists: the core mints one neutral `GuiListFrame` and one `GuiHeroFrame`,
the destination lives in the core's projection, and the window keys its list
state by `GuiListId` alone. The letter rail, the headings, the header bar,
the `/` filter, the sort control, and the notices are the LIBRARY LIST
level's shared mechanics (`src/window/components/list/library/`); no
favourites list replaces the destination's own, and a destination's
favourites paint in the summary panel above the list (see *The Library
section* below). A list's scroll store is the window's
(`src/window/components/list/viewport/scroll.rs`), and
`measure_scroll_top` scrolls the
destination's selected row fully back into view when that row showed before
the move, so a resize never hides the selection and never pulls the list
back to a row the user had scrolled away. An eligible destination mounts one
summary panel between the list header and the list or tree
(`src/window/components/list/summary_panel.rs`): the destination-neutral
`LibrarySummaryPanel`, which paints the frame's own tabs and toolbar as a fixed
32 px header over a fixed 220 px body, so switching its Carousel and List modes
moves nothing under it (the
[*Library summary panel*](../../CONTEXT.md#library-summary-panel)). A Carousel
card (`src/window/components/list/summary_panel/carousel/card.rs`) is the item's
still, at the pre-refresh art box's 148 px height, so one height serves every
art shape, plus one date line under it: the item's date added, or a podcast
episode's publish date, the only text a card paints outside the art box.
`CARD_HEIGHT_PX` is the one number both sides
derive from — the 148 px art, the 4 px gap, and the 16 px line — so a card is
168 px with or without a date, and the strip's body never clips it. The line is
`row_date`'s `day month` text (Emby's `DateCreated`, and a podcast episode's
publish instant, which its row already trails) in `--ef-grey2` at the episode
line's 12 px/400 type with tabular
figures, cut by `Truncate` like every line in the window; a card whose item
carries neither date paints no line and invents no date. The show title and
the episode line paint on the still's lower part, in `--ef-fg`, one `Truncate`
line each, over a scrim: `CARD_SCRIM` names
the variant, and `Scrim::Gradient` is the default — `linear-gradient(to top,
#1e2326 0%, rgba(30,35,38,.88) 45%, rgba(30,35,38,0) 100%)` at a 32, 10, 8
padding, so the band's own fill sits on the art's bottom edge, clears upward
over the 32 px above the lines, and the still shows above them. The gradient is
the scrim box's `background`, one tile across its padding box: `to top` puts
offset 0 on that box's bottom edge, and Blitz keeps each stop's `rgba` alpha
(blitz-paint 0.3.0-beta.6's `linear_gradient` carries every stop through
`AbsoluteColor::as_dynamic_color`, the path the hover veil's `linear-gradient`
takes). `Scrim::Solid` is the other variant — an opaque `--ef-bg-dim` (#1e2326)
band at a 7, 10, 8 padding, so a still never shows through the text — and a
reader changes one word to compare the two. A card paints four
states: an unplayed card a 9 px `--ef-green` dot inside a 2 px
`--ef-bg-dim` border at the still's top-right corner, a card in progress a 3 px
`--ef-bg2` track with a #DBBC7F run along the scrim's top edge, a watched card
both lines in `--ef-grey2` at weight 500 under a 20 px `--ef-bg-dim` circle that
holds a 12 px grey `Check`, and every card the same 2 px ring. The face's own
height is the art box's alone, so the ring frames the still and the hover
scrim's `--summary-card-art-height` covers only the art, never the date line.
The ring is a
border on an `inset: 0` span, transparent at rest, so hover, the keyboard's
focus, and the destination's pick change a colour and shift nothing; a
`box-shadow` would paint nothing, because Blitz has no outer shadow spread. The
focus rule selects `:focus`, not `:focus-visible`, because Blitz never matches
`:focus-visible` (see *Blitz gaps*). The card carries no `row-hover-row`, so the
shared veil never covers the still and the ring is the whole hover look. The
band paints no mark of its own: the corner's mark and the progress run carry the
state.
The composite mounts the three in that order and only there — the list level's
`LibraryListHeader` band (`src/window/components/list/library/header.rs`), then
the summary panel, then the FLAT or TREE view, which paints its rows alone — so
neither list view carries the panel and no later mount can order them
differently. The core
mints the section's `GuiSummaryFrame` beside the list frame and keeps the
panel's tab, mode, Hide played state, and rolling window per destination. Its
rows send the same `GuiListIntent` acts from the frame's own list id, which the
core admits beside the main list's. The destination holds one pick, and the
core's section build places it on the list frame's `selected` — the panel's
while the panel paints it, the list's own otherwise — so a key the list paints
no row of (a card's) fills nothing there, the clicked surface is the one that
highlights, and the Hero's item reads that one field. The list header paints its heading
line — the destination's Service mark, or Home's text title alone, the `/`
filter in the middle, and one
trailing control group — on that line (gui-list-header-buttons design D1). A
list that offers a filter carries it as BAR BASE's field slot
(`BarSlot::Field`), so the field and the heading share one line and the list
paints no row of its own for it (user request 2026-12-11). The heading line is as
tall as the field it carries. The list draws no rule over its first row, and its
scroller keeps no padding at the list's left and bottom edges, so a row's fill
runs to the panel's edge while its text keeps the row's own inset. Neither the
Library top bar nor the list heading line draws a rule, so the bar, the heading
line with the filter, and the rows meet without a line between them.
The group holds, in order, the refresh icon button, then the dropdown or
selection label where one applies, then the sort control where one applies;
the refresh and the sort control share one 28 px
icon-button part with a per-instance label, and the Playlists screen's
refresh paints the same part (design D2). Feeds and a non-Music aggregate
destination paint their collection dropdown on the header line, over the
shared `LibraryDropdown` presentation — an aggregate's collections are its
member libraries (change `aggregate-libraries` design D4), and an aggregated
Subsonic Music destination's collections are its member folders (change
`add-subsonic-service` design D13); an aggregate Shows destination paints its
member selector there. A single-library Emby, Audiobooks, Home, or Podcasts
destination paints no collection dropdown. Every flat list that carries a sort frame paints the sort control
last on that line (gui-flat-list-sort design D7): one single-choice
segmented control over the frame's choices and its active sort, pointer-only
and binding no key. The panel also
paints the right-click item menu (anchored at the pointer, `MenuAnchor`),
which a
right-press on a list row or a
Hero tracklist row opens through the `rowMenu` command: the command names
the row's destination identity (`GuiLibraryMenuRow` — a destination row's
stable Service id, or a Home row's `GuiHomeRowId`), the frame's `rowMenu`
section carries the shared builder's full entries for that row, and the menu
paints at the pointer position. Every destination row carries the same
standard action set, because the App builds it
from the same shared builders (`build_context_menu_for` for an Emby
library's items, `build_explicit_item_context_menu` and
`build_continue_watching_context_menu` for the Home rows,
`build_audiobookshelf_menu_entries`, and `build_feeds_menu_entries`):
Music, Shows, the plain Emby libraries, Audiobooks, Podcasts, Feeds, and
both Home sections. A right-press inside the list's multi-selection carries
every marked row instead of the pressed one — the press mode keeps a mark set
that already holds the row, and the core resolves each marked row through its
destination's own row-to-menu mapping — so one menu covers the whole set and
every entry acts on all of it (spec `media-list-multi-select`, "Context menu
acts on the whole multi-selection"). A press outside the selection clears it
and carries the pressed row alone. A press outside the menu, a scroll, or Esc
closes it, and a chosen entry sends the same `menuEntry` command the Hero's
More actions sends, with the row the frame carried, so the entry runs against
the row the user saw. The Hero's More actions paints the shared builder's entries minus
the ones its own buttons already send (`Play`, `Play All`, `Add to
Queue`), under each entry's carried builder index, and paints no control at
all when the remainder is empty — the live finding that a Music album's
menu repeated the buttons and offered nothing new.

The collection dropdown is one component for every destination that has
collections (gui-collection-dropdown design D6; change `aggregate-libraries`
design D4): Feeds and a non-Music aggregate destination paint it — the aggregate's member libraries
are its collections, as an aggregated Subsonic Music destination's member
folders are (change `add-subsonic-service` design D13) — and no other
destination does.
No destination paints a single-choice view dropdown any more: a plain Emby
library's favourites paint in its summary panel's `Favourites` tab, and a
Grouped Music destination is excluded from favourites everywhere (design D11),
so the collection dropdown, where a destination has one, is the header's only
dropdown. Shows and Podcasts paint no dropdown at all: their groups are rows of
their trees. The
closed state is one trigger that
names the selection — `All`, the one checked collection's name, or the count
with the destination's noun (`2 folders`) — with a `Clear` control while the
selection is not All. A press on `Clear` selects All without opening
anything; a press elsewhere on the trigger opens or closes the popover,
which paints over the list with the row menu's card chrome: a filter field,
the All row, and one
checkbox row per collection in catalog order. A check leaves the popover open.
A press outside it, a destination change, or Esc closes it and clears the
filter text. The window owns the open state and the filter text (design D7);
the core owns the checked set it paints back.

Every dropdown in the window paints one trigger box (user request
2026-12-11, 2026-12-23): `--dropdown-*` in `assets/app.css` holds the height,
padding, radius, fill, border, ink, glyph ink, and type, and the Library
trigger (`trigger`), the Queue footer's Speaker control (`trigger`, icon-only),
the Queue header's playback target (`nav`), the Queue switcher (`switcher`),
and the Snapcast screen's stream pick each read those tokens, so no surface can
invent a second shape. A trigger leads with its consumer's mark only where the
consumer names one — the playback target's output mark, the switcher's list
mark, the Speaker control's speaker mark, the stream pick's playing dot — and a
Library trigger paints no mark, because the list narrows by a word the reader
already knows. The chevron trails every one of them, and the pointer and open
pairs are the same three values in all of them.

### The Library section

The core mints one neutral Library section per paint (design D6). The section
carries the active destination's one `GuiListFrame`
(`src/bridge/frame/list.rs`) and one `GuiHeroFrame`
(`src/bridge/frame/hero.rs`), and the presented destination entries the Library
sidebar and the right Navigation rail list. The list frame
names its list with a `GuiListId`, keys every
row with a `GuiRowKey`, paints its rows by row role, and carries its header
with its choices and its notices. The Hero frame carries the shown item's
Hero. The window mounts one LIBRARY LIST (the FLAT or the TREE level) and one
HERO from the section, whichever destination is active, and no window code
names a destination. The section is gated (design D3): it rides a batch only
when its value changed, as *The bridge contract* states.

Destinations differ only in what the core puts into the frames and how it
resolves acts. Each destination's projection module
(`src/gui_core/gui_library/<destination>/neutral.rs`) builds the frames from
that destination's stores, and its `resolve.rs` maps each `GuiListIntent` and
`GuiHeroIntent` to the command the destination runs today. The window sends
intents only; it names no command and no destination.

There is no favourites list. A destination's favourites paint in the
`Favourites` tab of the summary panel above it, through the same rows, Hero
pick, and intents the panel's other tabs use, so no `favourites:{lib}` list id
exists and no destination's main list ever holds the favourites store.

A Grouped Music destination carries a Service-qualified address
(add-subsonic-service design D3): `MusicDestination { service, lib_idx }`,
where `service` names the Service that owns the Music library and `lib_idx`
indexes that Service's own libraries, as the Audiobooks destination's index
does. Its list id is `music:{service}:{lib_idx}`, so two Services whose
libraries share an index never share a `ListStates` entry or a collection
store. Every Music command names the `MusicLibraryRef` and resolves its ids
only inside that Service's library; a stale `MusicLibraryRef` logs and
changes nothing. A Subsonic Music destination is one music folder of the
server, or the one aggregate of two or more of them (change
`add-subsonic-service` design D13). Its shape comes from `[subsonic.music]`'s
`levels`: `["album"]` makes the folder's children the albums of one implicit
group, and `["group", "album"]`, the default, makes the folder's children the
groups and each group's children the albums. An Emby Music library reads the
same two shapes from `[emby.music]` `levels`, and the Emby page's Library layout
pick writes it. Its artist roots are keyed by their display
name, because folder view supplies no artist id, and an album's artwork is
its folder's cover art.

The Playlists screen is a separate top-level screen. Its own section carries
a `GuiListFrame` of the TREE shape, and its projection lives in
`src/gui_core/gui_playlists/` beside the Library projections. The open
playlist is window list state (design D11), not a core field.

List interaction state lives in the window's `ListStates` map
(`src/window/list_states.rs`, design D11), one entry per `GuiListId`: the
cursor-free scroll store, the open tree nodes, the open header choice, the
filter text, and the open album section of a Tracklist Hero body. The core
owns the rest: the frame carries the selected
row's key and the marks, the window sends an intent, and the next section
carries the core's answer back. The marks ride their own section
(`Section::Marks`) rather than a list frame, so a Ctrl press, a Shift press, or
a drag box reaches the window without a destination rebuilding its frame; the
Queue's marks stay inside its own frame, where its Surface state holds them.

### The Hero heart

Every non-music Emby Hero — the plain library's, the Shows one, and a Home
row's — paints a heart control in its actions row exactly when
its item `supports_favourite()` (emby-favourites design D10). The facts ride
each Hero projection as `GuiHeroHeart` (`item_id`, `favourite`) and the frames
carry it through unchanged; the shared Hero frame paints it as the actions
row's one toggle (`HeroHeart`, `src/window/components/hero/heart.rs`), the one
control every destination passes. A press sends
`GuiLibraryCommand::SetFavourite`, which runs the menu entry's own write
through the shared context-action executor, so the heart, the menu entry, and
every held copy of the item flip together. The Music destination's Hero never
paints one (design D11), and neither does an item whose type never favourites
— there is no disabled heart.

### The `library` command

`library(GuiLibraryCommand)` is the fourth `CoreLink` method (`src/window/channel.rs`). It
only pushes `CoreInput::Library` into the core channel, as the other commands
do. `src/bridge/library.rs` translates the wire variants and
`GuiCore::apply_gui_library_command` (`src/gui_core/gui_library.rs`) applies each
one
through the existing `App` action. The
variants are `openDestination` (`position`), `collectionToggle` (`target`,
`key`), `collectionAll` (`target`), `listSort` (`target`, `sort`),
`librarySetView` (`libIdx`, `view`), `showDetail` (`itemId`), `openAlbum`
(`albumId`),
`play` (`itemId`), `playNext` (`itemId`), `addToQueue` (`itemId`),
`shuffleArtist` (`albumIds`), the artist page commands — `showArtist`
(`libIdx`, `artistKey`), `playArtist` (`albumIds`), `addArtistToQueue`
(`albumIds`), and `playArtistTrack` (`albumIds`, `trackId`) — `menuEntry`
(`row`, `index`), `heroMenuEntry` (`row`, `index`), `rowMenu`
(`pressed`, `rows`), `rowsInView` (`scope`, `ids`), and the Home commands — `homeSelect`, `homePlay`,
`homePlayNext`, and `homeQueue` (each carrying `row`, the
`GuiHomeRowId` the frame painted). Item
identities are stable Service ids, never row positions, so a command built
from a stale frame addresses the item that frame painted or nothing. A
`rowMenu` and its `menuEntry` carry the same `GuiLibraryMenuRow`: a
destination row's Service id, or a Home row's `GuiHomeRowId`, because a Home
row's menu resolves through the Home sources (the Continue Watching resume
path) rather than a destination store. The core resolves that row against
the active destination first and then every store, so an id two
destinations happen to share resolves to the list on screen. The
Home row id, not a Music item id, is
what `App::home_stable_target` resolves: `homePlay` runs the Home flat
list's play path (`App::home_play_target`, whose resume behaviour the row's
Continue Watching membership decides), and `homePlayNext` and `homeQueue`
both run its enqueue path (`App::home_enqueue_target`) — the Owner owns the
queue, so a Home command never mutates it directly, and Home's rows carry
no library the Music play-next admission resolves against. A stale frame's
row, one whose item the App's Home data no longer holds, logs and changes
nothing, as every item-named variant's stale arm does.

The `rowsInView` variant carries no action for an item: the window reports the
ids of the rows it paints, and the core stores the set for that scope, stamps
its navigation clock, and queues the in-view rows' row art once navigation is
idle (the Library row art flow above). It is the one Library command the window
sends with no press behind it.

The collection commands serve every destination that has a dropdown, and
their `target` is a `GuiCollectionTarget`: the Grouped Music library or a
non-Music aggregate
destination at its lead library index, or the Feeds tab. A Grouped Music
destination is of either Service: an Emby library, or a Subsonic folder with
an aggregate at its lead folder's index (change `add-subsonic-service` design
D13). An aggregate's `key` names a member library's stable id — a Subsonic
member's folder id (change `add-subsonic-service` design D13) — as a Grouped
Music target's names a group
id. `collectionToggle` checks or unchecks the collection whose stable
Service id `key` names, and a selection that ends with none checked falls
back to All, and `collectionAll` selects All. Each command stores the
selection and then starts the loads the new selection needs through the
destination's own loaders, so one dictionary of two commands serves all of
them. A `key` the destination's catalog no longer holds, or a target
that names no presented destination, logs and changes nothing.

The sort command `listSort` names the flat list by its `GuiSortTarget` — the
plain Emby library, Audiobooks, or the Feeds tab — and the chosen `GuiListSort`, one of Title, Author, Newest,
or Oldest (gui-flat-list-sort design D5). The core stores it per destination
identity, re-projects the list, and ignores a target that names no presented
flat list and a sort outside that target's choices. A press also returns the list's scroll to
its top and keeps the Hero's pick and the filter text (design D7).

The Shows destination is one tree (`GuiShowsProjection`,
`gui_library/shows_projection`): one section for each non-empty three-letter
series group (`A-C` through `Y-Z`) with `#` last, and no letter rail. The
Recent, Upcoming, and Favourites sections the tree once carried are now the
[*Library summary panel*](../../CONTEXT.md#library-summary-panel)'s tabs above
it (`shows_projection/neutral/summary.rs`), so the tree holds groups alone.
Every row key carries its section (`shows_projection/keys.rs`). The window
reports the open section through
`GuiListAct::OpenCollection`, and the core keeps one per library, seeds the tree
with it (defaulting to every section closed when none is saved), and saves it in
the launch file. The panel's Recent tab holds only episodes added inside the
rolling seven-day window that ends now (`RECENT_LIST_WINDOW_SECS`) and shows its
episode count, and its Upcoming premieres take no select, play, or enqueue, so
the Hero keeps its item.

The Podcasts destination is one tree (`GuiPodcastsProjection`,
`gui_library/podcasts_projection`): one band for each subscribed show, with no
letter rail, no library-wide `Incoming` band, and no spacer above the bands. The
`Incoming` stream that band once held is now that library's one `Recent` tab in
the [*Library summary panel*](../../CONTEXT.md#library-summary-panel) above the
tree (`podcasts_projection/neutral/summary.rs`): every downloaded episode the
destination's rolling `7d`, `14d`, or `30d` window covers, newest first by its
publish date, with no undated episode, a Hide played toggle, and the parent
show's Square cover. Opening the library commits the all-shows detail scope, so
the tab fills eagerly, and a catalog reload keeps the published episodes until
each fresh show's episodes land. The library offers no `Favourites` and no
`Upcoming` tab. The window reports the open band through the same
`GuiListAct::OpenCollection` row act, and the core keeps one open band per
library and saves it in the launch file; a saved `incoming` key names the
library-wide band the tab replaced, so it opens no band and the tree restores
all-closed.

The Shows commands name a Shows library by its `libIdx` and its content by
the stable Service id the frame painted: `showsSelect`
(`libIdx`, `row`) names a row key and gives the Hero its series, season, or
episode; a series also starts its detail load, and `showsPlay`,
`showsPlayNext`, and `showsQueue`
(`libIdx`, `itemId`) run the shared library play, play-next, and enqueue
paths on an episode. The GUI Shows tree loads the series list alone (design D8),
so no view-mode command rides. The
Owner owns the queue, so no Shows command mutates
it directly, and a row, season, or episode id the active list no longer holds
logs and changes nothing.

The plain Emby-library commands name their library by its `libIdx` and its
content by the stable Service id the frame painted (row 8.1):
`embySelect` (`libIdx`, `row`) selects the row the Hero shows. The
homevideos feed view's groups open and close through the tree's own
`OpenCollection` row act, not through the dropdown's commands: the group row
a press names is the stable group key the frame carries. `embyPlay` (`libIdx`, `itemId`) — the command Enter and a
double-click both send — runs the shared library play path, whose
folder-play rule expands a folder or a boxset into its playable content, so
the queue is replaced with the folder's items and no nested list opens;
`embyPlayNext` and `embyQueue` (`libIdx`, `itemId`) run the shared play-next
and add paths. The Owner owns the queue, so no Emby command mutates it
directly, and a row or folder id the active list no longer holds logs and
changes nothing.

The Audiobooks commands name their library by its `libIdx` and the book by
its stable `library_item_id` (row 9.1): `absSelect` (`libIdx`, `row`)
selects the book the Hero shows, whose select runs the core's detail
loader; `absPlay` (`libIdx`, `itemId`) — the command Enter and a double-click
both send — replaces the queue with the book at its saved position, through
the core's book play path; `absPlayChapter` (`libIdx`, `bookId`, `chapter`)
runs the core's `ActivateChapter` rule on a Workspace chapter row — one
absolute seek on the active book's merged timeline, or a replace-and-start at
the chapter's offset on another book; and `absQueue` (`libIdx`, `itemId`)
appends the book at the tail. There is no play-next command: `n` is consumed
by the window and does nothing for books. Every play and enqueue honours
`player.can_admit_audiobookshelf()`, and a refusal flashes the
owner-unavailable toast; the Owner owns the queue, so no Audiobooks command
mutates it directly, and a book or chapter id the Service data no longer
holds logs and changes nothing.

The Podcasts commands name their library by its `libIdx` and an episode by the
opaque row id the frame carried (row 10.1): `podcastsSelect` (`libIdx`, `row`)
selects the episode the Hero shows, whether the press landed on a `Recent` card
or on a row under a show band; the show band opens and closes through the tree's
own `GuiListAct::OpenCollection` row act, and the `Recent` window through the
panel's `GuiSummaryAct::SetWindow` act; `podcastsPlay`
(`libIdx`, `itemId`) — the command Enter and a double-click both send —
replaces the queue with the episode
through the core's episode play path; and `podcastsQueue` (`libIdx`, `itemId`)
appends it at the tail. There is no play-next command: `n` is consumed by the
window and does nothing for podcast episodes. Every play and enqueue
honours `player.can_admit_audiobookshelf()`, and a refusal flashes the
owner-unavailable toast; the Owner owns the queue, so no Podcasts command
mutates it directly. A row id of no valid shape, or an episode the per-show
cache no longer holds, logs and changes nothing.

The Feeds commands name an entry by the opaque row id the frame carried and
carry no library index (row 11.1): the subscription selection is the
dropdown's own `collectionToggle` and `collectionAll` commands over the
`feeds` target, the entry order is `listSort` over the same target, and a
subscription the tab no longer holds logs and changes nothing. `feedsSelect`
(`row`) selects the entry the Hero shows.
`feedsPlay` (`itemId`) — the command Enter and a double-click both send —
replaces the queue through `play_feed_entry`, and `feedsQueue`
(`itemId`) appends through `enqueue_feed_entry`; both flash the
"Feed entry has no playable source" toast for an entry with no enclosure and
no link. There is no play-next command: `n` is consumed by the window and
does nothing for feed entries, because the core has no feed play-next producer.
The Owner owns the queue, so no Feeds command mutates it directly. A row id of
no valid shape, or an entry the App's data no longer holds, logs and changes
nothing.

The Search commands carry no library index, because Search is
cross-destination (row 12.1), and their arms are the `gui_search_query`,
`gui_search_activate`, and `gui_search_close` methods over the one
`GuiSearchStore` (`src/gui_core/gui_library/search.rs`). The field sends
`searchQuery` (`query`) debounced while the user types: it stores the live
query and starts the core's search worker through
`App::spawn_search_sidebar_query`, and an empty or blank query clears the
results at once.
`searchActivate` (`id`, `itemType`) — the command Enter and a press both send
— navigates to the row's item through the core's navigation and closes the
results. `searchClose` clears them. No overlay request rides these commands,
because the GUI fronts its own results. The GUI mounts no search component,
so the core thread's tick host runs `App::drain_gui_search_results` in place
of its no-op, and the frame carries the store that drain fills. A row the store no longer holds logs
and changes nothing.

The `play` and
`addToQueue` variants apply the library playback policy's autoload rule to
the Library's routes: with autoload on, a track whose album the track cache
holds replaces the queue with that album's cached tracks starting at the
selected track, or queues them from the selected track onward; with autoload
off, the play and the add act on the track alone. The `play` and
`shuffleArtist` variants replace the queue directly (the shared folder and
album-expansion paths run with the confirm off), so the Library's Play and
its explicit Shuffle artist never raise the populated-queue
replace prompt. The
saved-playlist save/discard prompt still presents, through the confirmation
modal. The `rowMenu` variant arms the frame's `rowMenu` section (the
right-click item menu the next paragraph describes), and each carried menu
entry names its index in the shared builder's order, so a chosen entry
executes the entry the frame painted, resolved by the item's id and not by
the core's library cursor.

### The key routing order

`src/window/input.rs` forwards a keydown only after the window's key router, and it
never interprets the key itself. The router answers one of three outcomes
(`KeyOutcome`): `core` sends the key to the `key` method with the panel
target the pointer resolved and its default
action prevented, `handled` means the window content took the key so the core
receives none, and `text` means an open text field takes it, so the browser's
own default types it. `src/window/app.rs` installs `routeLibraryKey`
(`src/window/library/keys.rs`) as that router, so the Library's handler runs
before the forwarder (design D3).

While the frame carries `settings`, `routeLibraryKey` hands the key to
`routeSettingsKey` (`src/window/settings/keys.rs`) after the overlay, prefix,
and Queue-filter steps, and the Library steps do not run
(add-gui-settings-screen design D11). The Settings order is:

1. An active capture takes every key: Esc cancels it, and any other key
   sends `keysCapture` with the capture's target and the raw `DomKey`. A
   sent capture keeps swallowing keys until the next frame answers it.
2. A text field that holds the keyboard takes the key: Esc leaves the field
   and gives the keyboard back, Enter submits
   it, and every other key is the field's typing — the `text` answer lets
   the browser's own default run, so Tab walks the form's fields. A field
   holds the keyboard only once the user puts it there: a click into a
   form's well, or Enter on that field's content entry, which arms the hold
   and asks the one field for the DOM focus. The Services setup wells paint
   at all times, so they arm nothing on mount and entering the section
   leaves every key below to the screen.
3. The screen keys run: Up, Down, Page Up, Page Down, Home, and End move
   the cursor in the focused pane; Tab and Shift+Tab switch between the
   sidebar and the content; Enter opens the sidebar entry or activates
   the content row; Space activates a focused toggle or choice mark; Esc
   walks the spec's ladder — an open edit, capture, or Feed form cancels
   first, and a focused setup field keeps its typed values while it gives
   up the keyboard, then the content hands the keyboard back to the
   sidebar, then the sidebar's Esc sends `close`.
4. Every other key goes to the core's keyboard router, so playback and
   global chords keep working behind the screen: Space on the sidebar
   plays or pauses.

With no Settings frame, the Library chain runs. The order is:

1. While a core overlay is open (the row menu, the track popover, the
   playback-target chooser, the Queue chooser, the confirmation modal, the
   daemon-lost recovery dialog) or prefix mode is armed, the key goes to the
   core with the target the pointer resolved. Both facts are in the frame. The Queue filter's text
   entry is the core's too, so every key is the core's while it holds the
   keyboard, with the `Queue` target wherever the pointer is — the keys the
   filter does not consume still reach the Queue leaf.
2. The `Ctrl+K` chord arms the Search field: the top bar's Search
   control paints in every screen but Settings — above the Queue, the
   Library panel, the Playlists screen, and the Settings screen's Snapcast
   section — so the
   chord arms the field
   wherever a mounted element paints it; a collapsed-and-closed control
   holds no field, so the chord opens its panel there instead, and on the
   Settings screen, where no control mounts, it keeps its core effect
   (design D9 of `move-playback-header-into-queue-footer`).
3. While a text field holds the keyboard, the field takes the
   key: the Search field first — its hold is DOM focus, which it keeps
   while it paints on any screen but Settings; Esc closes its
   results, the arrow keys move the highlight, and Enter activates the
   marked one — then the `/` filter, whose Esc closes it and Enter
   accepts it. The collection dropdown's own filter takes the typed keys,
   Backspace, and Esc while the dropdown is open, wherever the pointer is;
   a check change leaves it open.
4. Esc closes what the window opened, wherever the pointer is: the
   right-click row menu, the picked item's menu, the Narrow arrangement's
   Hero overlay, the collection dropdown, then the Search results
   dropdown. With nothing open, Esc stays the core's key.
5. A digit `1` to `7` opens the presented destination at its place after Home.
6. While the pointer rests over the Library column, the Library keys run on
   the pointer target ([ADR 0040](../adr/0040-gui-key-target-follows-the-pointer.md)): `/` opens the list filter, Right and Left
   open or close the hovered tree node, Enter plays the hovered row's item,
   `n` plays it next, `a` adds it to the queue, and the arrow, Page Up, Page
   Down, Home, and End keys scroll the list the pointer rests on. With no
   hovered row, the keys that act on one are consumed and do nothing. Space
   keeps its core effect: no collection dropdown control holds a keyboard
   focus, so the dropdown answers a press only. Over the summary panel the
   same one map reads the panel's list: Enter and `a` act on the card or row
   the pointer marks, and the list keys that list turns no capability on for —
   the movement keys, `/`, and Right and Left — are the panel's and act on
   nothing, so none of them reaches the list behind it.
7. Every other key goes to the core's keyboard router with the target the
   pointer resolved: a key over the Queue list box names the `Queue`
   target, and every other key names none. So `[` and `]` seek, and the
   GUI-only chords `z`, `q`, and `c` and every `[keys]` binding keep their
   effect.

With the pointer over the Queue list box, no Library key runs, so `/` opens
the Queue filter and `a` opens the audio popover as before.

### The arrangement

`libraryArrangement` (`src/window/arrangement.rs`) picks the
arrangement from the measured Library column width — the window width minus
the Queue panel's current painted width, 400 px expanded, 72 px in the rail,
or the width a drag gave it — with the canvas sizes as thresholds. Below
480 px is Mini, from 880 px with at least 600 px of height is Wide, and
between them is Narrow. The thresholds are window constants beside the
Queue panel's state constants, and the core does not classify the size. Mini
shows one column at a time (`move-playback-header-into-queue-footer` D8):
the Queue panel first, and a destination press switches
the view. While the Queue shows, a press on a destination in the
[*Navigation rail*](../../CONTEXT.md#navigation-rail) makes that
destination active and shows the Library in place of the Queue; while the
Library shows, a press on the already active destination's own rail button — or
on the Home icon while the Home content is present — puts the Queue
back, and a press on a different destination keeps the Library showing.
In Mini the header paints no tab strip and no dropdown: the bar's title slot
carries the name of the section the panel shows (`LibraryTopBar`'s `mini`
prop). The title names the Queue while the Queue column shows, the Playlists
screen while it shows, and the active destination's label, or `Libraries` while
none of them does. The Home icon stays beside it, and the bar paints no
Playlists icon. Every section is one press
away on the [*Navigation rail*](../../CONTEXT.md#navigation-rail), whose
section press runs the same `HeaderPress`, so the view switch above applies
unchanged.
Outside Mini the view is unaffected: every other arrangement paints both
columns. Narrow mounts both panels, the list beside the right Navigation rail,
and
the row menu's View Detail entry opens the Hero as an overlay over the list;
a press or a pick never does. Wide mounts both
panels with the Hero beside the list — the list at the left edge of the
Library panel, the Hero pane to its right, and the 52 px right Navigation rail
at the column's right edge. With no Hero the pane and its divider are absent
and the 240 px [*Library sidebar*](../../CONTEXT.md#library-sidebar) takes that
edge. The
Queue panel keeps its four states
inside every arrangement, and a resize across a threshold moves no active
row, collection selection, or picked item, because those live in the window
content and the core.

The Library column's right edge carries exactly one navigation, whichever
arrangement and screen hold it, and `right_nav_mode` (`src/window/app/views.rs`)
resolves which from the screens, the arrangement, the pinned view, the slot the
Library column holds, and the Wide Hero's own fact:

| Facts | Right edge |
| --- | --- |
| The Settings screen, Mini | none |
| The Settings screen, Narrow or Wide | the rail |
| The Mini arrangement, or the pinned Queue view | none |
| The Ebook Reader in focus mode | none |
| The Playlists or Ebook Reader screen | the rail |
| The Snapcast screen, Narrow | the rail |
| The Snapcast screen, Wide | the Library sidebar |
| The list, Narrow | the rail |
| The list, Wide with no Hero | the Library sidebar |
| The list, Wide with an expanded Hero | the rail, after the Hero pane |
| The list, Wide with a collapsed Hero | the rail, its floor carrying the Hero's expand control |

`nav_column_width` subtracts that column (240 px, 52 px, or nothing) from the
width the Snapcast screen paints its rows at, so its volume track and its
header threshold measure the room beside the navigation. The Library panel and
the Playlists screen keep the column they are handed, because `clamp_hero_width`
already reserves the 52 px rail.

Both dividers are draggable (`src/window/resize.rs`). A drag on either one
(`src/window/components/panel/divider.rs`) captures the pointer on the
divider's own press and reports the sized column's new width in
pixels — the Queue panel's column, or the Wide arrangement's Hero pane —
and the window content keeps it for the session. A width survives tab and
breakpoint changes because the store sits at the window root, and every drag is
saved to `gui-panel-widths.toml` in the state directory, so the next launch
reads the widths back; a corrupt value falls back to the defaults, and a `list`
width an earlier window saved loads as no width, because it measured the other
column. The Hero pane defaults to 368 px and is never narrower, so the list
takes every pixel the pane leaves. The Queue column holds between its 400 px
artboard and the bigger of 720 px and 40% of the window's width, and never past
the width that leaves the Library column its 480 px Mini threshold (the pinned
Queue view, with no Library column, keeps an 800 px cap), and the Hero pane
holds between 368 px and 568 px, never wider than the room the list keeps at its
320 px minimum beside the 52 px right Navigation rail
(`clamp_hero_width`, `src/window/resize.rs`, which subtracts `NAV_RAIL_WIDTH_PX`
alongside `LIBRARY_LIST_MIN_WIDTH_PX`), so a Library column too narrow for all
three gives the pane its minimum, and a wide drag at the 880 px Wide minimum
stops the pane at 508 px. The Playlists screen's tree column shares the Hero
divider and its
saved width, and holds its own 260 px default between 220 px and 368 px.
`panelWidths` resolves the three painted widths and the Library column they
leave, and the arrangement classifies that same value, so a drag paints the
geometry the thresholds measure and the two never disagree. A divider takes
no width in the row: its 6 px grab band overlays the seam through negative
margins, so the columns meet directly. A double-click returns a divider to
its default. The
dividers are the window content's: they send no core command, because a
drag paints the geometry the thresholds measure, and the moved columns'
`onresize` handlers re-measure them.

While the Settings screen is open it replaces the two columns
(add-gui-settings-screen design D11): the window's global header stays above
it, as above every other screen, and the screen takes the panel row. The
sidebar sits at the left edge of that row and paints no divider; the shown
section's content takes the rest of the row, and the status line closes the
screen with the frame's `status` facts (the prefix-armed state); toasts show as
floating cards over the
screen (`gui-toasts`). Below the Mini threshold
— `libraryArrangement` measured on the panel row's width minus the sidebar's
column — only the pane that holds the keyboard shows: the sidebar until a
section opens, then its content. A resize across the threshold keeps the
open section, which the core owns.

Panel focus stays in the core's `FocusStack`. The window carries no copy of
it: `CoreThread::route_key` sets it per key from the key's target — a
`Queue` target sets `Queue`, no target sets `Library` — and each
`GuiLibraryCommand` the core applies sets Library Panel focus first
([ADR 0040](../adr/0040-gui-key-target-follows-the-pointer.md)).

### The launch location

The GUI keeps its own launch location (design D9). It is the only launch
location: the core carries no launch restoration of its own. The GUI file
(`mbv_config::load_gui_launch_state` and `save_gui_launch_state`) holds the
destination, one entry per collection destination whose selection the
session changed: the checked Music groups or Feeds subscriptions, the one open
show band of a Podcasts library, and the album each Music group last showed; the
open folder group and the
`Recent` rolling window of each Emby homevideos feed view, in the one
`incoming_windows` table a Podcasts library's window shares; one
`shows` entry per Shows destination whose open group the session changed;
one entry per flat list whose sort or layout the session changed, keyed by
destination identity (gui-flat-list-sort design D10); one `summary_prefs` entry
per eligible destination holding its summary panel's mode and Hide played
choice; one `picks` entry per destination holding the selected item's
stable key, and an older file's `Favourites`-scoped pick loads and is dropped
unfilled; and `playlists_pick` for the Playlists screen. Each collection entry
names its `target`, so saved ids restore only to their own dropdown; an entry
written before the target field loads as Music. The core reads the file once
before the first step, saves it whenever a user input changes a persisted field
(retaining entries for destinations whose Service catalog is not yet presented),
and also flushes it at orderly exit before `client_exit_teardown`.

The restore runs in two phases (`GuiLaunchRestore`,
`CoreThread::restore_launch_location`). Every start opens on Home: the first
phase opens no destination and ignores the saved one, and only waits until a
presented destination exists, so the saved selections have lists to land in.
A start with no saved location — or one that fails to load — restores the
same way (`mbv_config::first_launch`), with no saved collection choice. The
second phase applies the saved collection choice once the destination's
collection catalog lands: it matches the saved destination and target,
retains only the saved ids the catalog still holds, installs the checked set
through the shared collection path, and installs each saved sort the session
has not set itself. A saved collection entry that carries an old date
order and names a destination with no saved sort opens that destination on
Newest or Oldest. An emptied set, a saved All, or no saved entry leaves All
selected. The
restore applies to a destination that holds no choice and never clobbers one
the session already made. A mid-restore tab switch abandons the saved sets rather than landing
them under another destination. The restore is idempotent, so the catalog and
library drains call it whenever their content can complete a phase. The saved
picks restore with the group list, and a group with no pick heroes its first
album (design D13).

## The Snapcast section

The Snapcast rows paint in the Settings screen's Snapcast section (the user
decision 2026-12-02 moved them out of the Library panel's slot): a sidebar row
that reads "Snapcast", greyed out while Snapcast has no saved setup, and a
bounded card the content page scrolls around — the rows scroll inside it. The
section paints the Snapcast Service's state and — while the Service is Ready —
the Snapclient rows, the streams with their metadata and play controls, and a
group head only over a group of more than one client (a lone Snapclient is just
its own row). A disconnected Snapclient paints no row and no section: the rows
list what plays. Its rows address Snapserver ids — a group id, a Snapclient id,
a stream id — never a row position, so a press, rename, or move built from a
stale frame names the row that frame painted or nothing. The section narrows
with its pane: the volume track takes the room the row leaves, the header drops
its address and the toggle's label, and each row drops its latency.

The top bar's Snapcast control is no longer a route: it is the
Connect-to-Snapserver shortcut, a toggle/status indicator for the play-here
preference. Its press flips the toggle, its tone marks the toggle's state, and
Snapcast without a saved setup leaves it disabled.

The Client core owns the rows' frame (`GuiCore::gui_snapcast_frame`,
`src/gui_core/gui_snapcast.rs`) and sends the `snapcast` section
(`GuiSnapcastFrame`): the state and its label, the host the Connecting and
Unavailable states show, the groups with their connected Snapclients, the
streams, and this machine's Snapclient. Each group row carries its key, its id,
its name, its stream, its mute state, and its volume; each Snapclient row its
key, its id, its group, its name, its volume, its mute, its latency, and its
this-machine flag; each stream row its key, its id, its status, the metadata's
title, artist, album, and art URL, and the play controls it allows. The window
owns the pick, the row menus, and the rename draft.

Its `snapcast` command carries `playHere` (`on`),
`setClientVolume` (`id`, `percent`), `toggleClientMute` (`id`),
`setGroupVolume` (`group_id`, `percent`), `toggleGroupMute` (`group_id`),
`setGroupStream` (`group_id`, `stream_id`), `renameClient` (`id`, `name`),
`renameGroup` (`group_id`, `name`), `setLatency` (`id`, `ms`), `moveClients`
(`ids`, and the target group or each client's own group), `streamControl`
(`stream_id` and the control), `openSetup`, and `toggle`. `playHere` saves the local
Snapclient's setting through the one App intent, so the rows' Connect to
Snapserver toggle, the Services card, and the top bar's shortcut agree;
`openSetup` opens the Settings screen at the Snapcast page under the Services
heading; `toggle` opens the Snapcast screen in the Library panel's slot, with
the Queue visible, and closes it while it shows. The top bar's Snapcast icon
sends it on a right-click, and a left-click on the icon keeps `playHere`. Both
presses are the control's own: the right-click stops at the icon, so the
surface behind it resolves no context gesture. Its tooltip is the short
`Snapcast`. The frame's `screen_open` fact tells the
window to mount the screen; opening Playlists or a destination closes it.

The rows' keys are window-local and not rebindable
(`src/window/components/snapcast/keys.rs`, routed by
`src/window/screen_gate.rs` while the Snapcast screen shows). One pick covers a group head
only where it paints, its Snapclients, and the streams: Up and Down move the
pick, `m` toggles the picked group's or Snapclient's mute, `s` opens the
stream pick of the picked group — or of a lone Snapclient's group, which
paints no head of its own — the same card the row's stream control opens,
`p` flips the play-here preference, the command the header's
Connect-to-Snapserver toggle and the top bar's shortcut send, `F2` starts an
inline rename, Space marks or unmarks a Snapclient, and Enter opens the picked
row's menu or runs the setup action while Snapcast is Not configured. Esc
closes the open row menu or cancels the rename, and Tab stays the DOM's, so
the volume and latency sliders are reachable as native range controls. Every
one of those presses goes through the path the painted controls use, so a key
and a pointer send one command.

## The Settings screen

`settings(GuiSettingsCommand)` is the fifth `CoreLink` method (`src/window/channel.rs`). It
only pushes `CoreInput::Settings` into the core channel, as the other commands
do. `src/bridge/settings.rs` translates the wire variants and
`GuiCore::apply_gui_settings_command` (`src/gui_core/gui_settings/command.rs`) applies
each one through the existing `App` method. The variants are `open`, `close`, `selectSection` (`section`), `activate`
(`setting`, the `SettingKey` name), `setValue` (`setting`, `value`), `applyChoices` (`kind`, `selected`),
`assignRoute` (`library`, `endpoint` or none), `setLibraryIcon` (`library`,
`icon` or none), `setupSave` (`service`,
`fields`), `setupTest` (`service`, `fields`), `serviceAction` (`action`),
`feedAdd` (`name`, `url`, `kind`), `feedEdit` (`url`, `name`, `kind`),
`feedRemove` (`url`),
`keysCapture` (`target`, `key` as a `DomKey`), `keysReset` (`action`),
`keysClear` (`target`), `selectTarget` (`target`), and `resetUiState`. Identities are stable — a `SettingKey` name, a playlist id, a
feed URL, a chord — never row positions, so a command built from a stale frame
addresses what that frame painted or nothing, and a `setting` name this build
declares no key for logs and changes nothing. `src/bridge/keys.rs` translates a
`keysCapture` press to the neutral `KeyEvent` the router normalizes, so the
window never forms a chord string and the two Clients cannot disagree on one
chord's spelling.

The Playlists screen is not a Settings section. It is its own main-UI screen:
it takes the Library panel's slot under the top bar, with the Queue to its left.
The saved playlists paint as a tree (one open playlist at a time, as the core holds
one), and the hero beside the tree is the picked row's control set — Play, Shuffle,
Add, Rename, Refresh, and Delete for a playlist; Play, Shuffle, and Add for an
item. A right-click on a row opens the same actions as a menu. The core owns
whether it is open (`GuiCore::gui_playlists`, `src/gui_core/gui_playlists.rs`) and sends
the `playlists` section (`GuiPlaylistsFrame`); the window owns the pick, the
menu, and the rename draft. Its `playlists` command carries `toggle`, `close`,
`open` (`id`), `collapse`, `refresh` (`id` or none), `action` (`id` and `play`,
`shuffle`, or `enqueue`), `itemAction` (`id`, the item `id`, and the action),
`rename` (`id`, `name`), and `delete` (`id`). Opening one of the two screens
closes the other, and a press on a destination in the Library sidebar or the
right Navigation rail closes the Playlists screen.

The Client core owns whether the screen is open and which section it shows
(`GuiCore::gui_settings`, `src/gui_core/gui_settings.rs`); the window content owns its
interaction state — the sidebar cursor, the keyboard pane, each list's cursor
and scroll, the form drafts, the capture, and the Mini pane
([ADR 0037](../adr/0037-gui-settings-screen-owns-its-interaction-state.md)). The
frame's section is `GuiSettingsFrame`: the shown `section`, the `sections` the
sidebar lists (the five Service pages, each naming the Services heading it
nests under, then the other sections; the heading itself is not a slot), and
`content`, a tagged union with `rows` (an F2 page's rows), `playback` (the
Playback section's rows, then its Output priority card), `library`, a page
per Service (`emby`, `audiobookshelf`, `subsonic`, `feeds`, `snapcast`), and `keys`. Each F2 row carries
its stable setting name, its label, its kind (toggle, cycle, pick with its value list, choice list,
action, or info), its value text, its toggle flag, and its choices once the section's
load lands. The `info` kind is the read-only row: the Session section's
"This client" and "Owner" version rows use it. An `info` row paints a label
and a value with no control. Its value does not come from configuration;
`App::version_row_value` formats it.
An Enter or a click on an `info` row sends no `settings` command. Each
Service page's content carries that Service's state and enabled flag — its
Enable row — and its settings' facts (whether a Save or a Test runs, which the
form reads to know an attempt is in flight; the attempt's progress text is a
toast); the Keys
content the prefix chord, one row per `AllClients` action, and the last
refusal; and the Playlists content the saved list, the open playlist, and
the loading flags. No variant carries a password, an API key, or any other
Service credential. The `settings` section is absent while the screen is
closed,
so the window mounts the screen only for a batch that carries it.

The Playback section's Output priority card paints the ranked devices in rank
order with their rank numbers, then the devices it can rank but has not, and a
row reads present or off from the newest output-device state the local Owner
sent, which the Client core receives as `PlayerEvent::OutputDevices`
([ADR 0052](../adr/0052-the-owner-holds-the-output-worker.md)). A row press arms
the window's one *List drag*, so a drop among the ranked rows ranks or reorders
and a drop past the "Not ranked" heading removes. Its keys are window-local and
not rebindable: Up and Down move the content cursor, Alt+K and Alt+J move the
cursor's row one place, and Enter ranks an unranked device last or unranks a
ranked one.

The Library section's Library icons card lists each presented library with the
icon it shows before its name. A press on a library lists its choices in place:
Automatic first, then every icon in `GuiLibraryIcon::ALL` — the type and
section icons, the general icons, and the Service marks — with the library's
current choice marked, and a second press closes the list.
One list is open at a time. A choice sends `setLibraryIcon`, applies at once to
the rail and the Library sidebar, and Automatic clears the saved entry. An aggregate
destination is one row, and Queue, Playlists, and Feeds paint no row. The card
paints nothing while no library is presented.

Every Service page's setup is one form, and one field-value list per setup
card is all the window holds (`EMBY_SETUP_RULES`, `AUDIOBOOKSHELF_SETUP_RULES`,
`SUBSONIC_SETUP_RULES`, and `SNAPCAST_SETUP_RULES` give each page its field
count, its order, and which field is the secret). A Save or a Test sends the
whole list — one command pair, `SetupSave` and `SetupTest`, carrying the
service and every field; the secret rides wrapped, so the debug log sees no
plain credential
([`gui-settings-screen`](../../openspec/specs/gui-settings-screen/spec.md)). The
fields fill from the saved values when the page first shows, when the Settings
screen opens, and when the frame's saved count changes — nothing else fills
them. A secret field over a saved credential paints the password mask — one
fixed run of discs, because no frame carries the credential's length — and its
value stays empty, so a Save sends the kept credential. The field paints no
text of its own over a saved credential. A show/hide control switches the input
between password and text, resetting to hidden at every fill. The form's
footer puts Remove at the leading edge, apart from Test and Save at the
trailing edge, and Enter in a field runs Save. A running Save or a Test paints
nothing in the form: its progress and its result both arrive as toasts, and no
status line or result line shows. The Emby and Subsonic Library layout picks
and the Snapclient player and mixer picks are fields of their forms: a pick
changes only the form and sends nothing. The layout pick writes its Service's
`[<service>.music]` `levels` with the Save, and the Music libraries list into
the new shape with no restart. The forms keep no dirty checks and no
cancel.

The sidebar requests reach the GUI through one per-tick drain
(`CoreThread::drain_pending_overlay`, `src/core_thread/settings.rs`).
`ClientTickHost` gets no new hook: after input routing the core takes
`App::pending_overlay` once and matches it exhaustively — one documented arm
per variant, no wildcard. `ToggleSidebar(Settings)` toggles the F2 group,
`ToggleSidebar(Sessions)` is logged as undelivered, `ToggleSidebar(Playlists)`
toggles its own
sections, and the toggle rule is the spec's: closed opens at the action's
section, the action's own group closes, and any other section switches.
`OpenSidebar(Settings)` opens the screen at the section `settings_destination`
names — the Services destination resolves to the group's first page (Emby), so
the first-start open reaches the GUI with no new code in `construct`,
and `DismissSidebar(Playlists)` closes the screen while it shows Playlists,
which is what the playlist play's `ReplacementExecutor` request does. Every
other variant is an overlay the GUI does not present: it logs
`gui.overlay_request.undelivered` at debug level and drops. The drain also
clears a stale request, which `run_replacement` reads through
`pending_overlay.is_none()`.

Opening the screen pushes `ComponentId::Overlay(OverlayId::Settings)` onto the
core `FocusStack`, and closing pops it. The GUI keeps no `GuiSurfaceLeaf` for
that id, so a key routes with no leaf: global and transport actions fire, while
a queue-scoped gate such as `ClearQueuePrompt` reads a focus that is not the
Queue and stays closed. Settings is not added to `is_blocking_overlay`, so the
overlay rules do not change.

The `panel` section carries the UI-reset counter `ui_reset_epoch` (design
D10): the window
resets its Library interaction stores and its panel widths when the value
changes.

The window-content half lives in `src/window/settings/` (design D11):
`settings/state.rs` holds the screen store — the keyboard pane, the sidebar and
content cursors, the Mini pane (which is the keyboard pane), the form
drafts, the choice marks, and the capture — and `settings/entries.rs` builds each
section's flat list of activatable controls, which `settings/keys.rs` routes the
screen keys over. `src/window/components/settings_*.rs` holds the screen,
the sidebar, one component per section kind, and the status line, and
`src/window/app.rs` mounts `SettingsScreen` in the panel row, below the global
header, while `frame.settings` is present. Commands go through
`CoreLink::settings`.

The screen paints the design canvas `canvas/Settings.dc.html` of the
`add-gui-settings-screen` change (design D13). The pointer is the primary
path and keys give parity (design D11, *Mouse-centric*). The global header's
Lucide `Settings` button, at the bar's right end, sends `open` and opens
the screen at the Services group's first page (Emby), and sends `close` while
the screen shows, so the
control that enters the screen is the control that leaves it; the icon marks
itself current in between, as the Home and Playlists icons do on their
screens. The sidebar's
`ArrowLeft` Back button sends `close`. The sidebar is a fixed 260 px
(`SETTINGS_SIDEBAR_WIDTH_PX`), independent of the Queue column, and Mini
measures the window width minus it. The sidebar's rows are text only — no
icons, and no `Settings` title — and the Services group paints as a
non-selectable heading over the five Service pages, which indent beneath it
(the code and the domain keep Service). The content column is
the Sources mockup's (`mockups/original/Sources.dc.html`): a 900 px maximum
width over a 18 px gap, a mono caps section title shared by every section, and
one column of cards per Service page, each page carrying its Service's state
badge and Enable row above its settings. The Snapcast page's fields are the
other pages' shape: the Snapserver host and port, the Snapclient host, port,
soundcard, and latency fields, and the player and mixer picks, all saved by
the one Save; the Connect to Snapserver toggle paints on the Snapcast section's header,
not in Settings, and the page sends `GuiSnapcastCommand::PlayHere`. Every section paints only through the
shared parts in `src/window/components/`: `SettingsCard`,
`SettingsRow`, `SettingsSwitch` (every toggle), `SettingsButton` (secondary,
primary, destructive, ghost), `SettingsCheckboxGrid` (the choice lists, with
their Apply), `SettingsStatePill` (a Service's state), and
`SettingsPickButton`. The pick button serves Subtitle mode, Subtitle
language, and Audio language: it opens a value menu in the row menu's chrome,
which the Settings key router owns while it is open, and an entry sends
`setValue`. `App::set_settings_value` sets the value with the cycle handler's
player update and deferred save. The value lists come from
`mbv-ui-model` (`SUBTITLE_MODES`, `lang_cycle`), and the empty language
paints as Any.

The Tauri command grant rule no longer applies. Under Tauri, every command had
to be declared in the app manifest and granted in the capability file, or the
core never saw it. The window now calls `CoreLink` methods in the same process,
so no command registry and no grant exist.

## The attach before the window

The core thread attaches to the Owner before any window exists. `main` calls
`core_thread::spawn`, waits for the attach outcome, and then calls `launch`.
So the window opens only once the thread holds an attached `App`, and no
window ever waits on an Owner that never comes
([the `gui-client` spec](../../openspec/specs/gui-client/spec.md)).

`core_thread::spawn` returns a handle carrying a one-shot outcome receiver.
`main` blocks on it in `wait_for_attach`, between `core_thread::spawn` and
`launch`. The core thread loads the configuration and runs the attach
campaign, `AttachCampaign::run` (`src/attach.rs`), which returns
`Result<App, AttachFailure>`. On `Ok` the thread keeps the `App`, starts the
Services, and runs the tick loop. On `Err` it sends the failure text and ends.

The Owner's application version, build identity, and wire identity arrive in
the hello and are display only; the Settings rows show them.

A failed attach ends the launch. `refuse_launch` logs
`gui_startup.launch_refused` and reports the failure text unchanged — on
stderr when stdin is a terminal, else as a desktop notification. It then
exits 1, and no window opens. A closed channel means the core thread panicked
before the attach. `main` then reports "the core thread ended before the
attach" and exits 1. It does not call `join_core` first, because that path
exits 1 on a panicked thread before any report runs, and the thread has
already ended.

The handshake stays on the core thread, and the `App` it makes stays on the
thread that made it. A throwaway attach on the main thread, followed by the
real attach on the core thread, is unsafe: with stay-alive off the Owner can
exit when its last Client leaves, so the first detach could stop the Owner
that the second attach needs. The `App` holds no audio output worker, because
the PipeWire worker runs in the local Owner
([ADR 0052](../adr/0052-the-owner-holds-the-output-worker.md)).

The spawn order in `main` does not change: `start_panel_host` →
`create_event_loop` → `core_thread::spawn` → the wait → `launch`. Every
`set_var` still runs before the core thread exists, so the `WAYLAND_SOCKET`
write in `start_panel_host` stays sound. The event loop exists during the wait
but holds no surface, so nothing shows while the Owner starts or shuts down.
A failure exits the process, which drops the event loop and the pinwin proxy.

The configuration load stays in `main` ahead of the core thread, because the
panel host needs `config.panel`. A corrupt configuration refuses the launch
there, so it never starts the core thread.

After the attach the GUI runs the Service startup (design D11).
`App::start_client_services` is the shared step: the Emby startup worker, the
Audiobookshelf startup worker, `start_feed_fetch`, and capability
registration. `CoreThread::new` calls it.
`App::load_home_at_startup` is the `App` half of the launch Home load: it
fetches Home, arms the `Recently added` fetch, and clears a stale status row,
or flashes the "Couldn't load home" toast. The GUI calls it right after
`start_client_services` and drops the returned content until Home
is presented.

The GUI keeps its playback-target discovery, which the full Emby startup does
not start. `App::start_playback_target_discovery` starts the `/Sessions` fetch
and the cast receiver browse, and the core thread runs it when the attach
brought a cached Emby client and in its startup drain host when the drain
reports a successful Emby startup.

## Adding a surface to the GUI

A surface joins the GUI slice in this order. A surface the GUI does not yet
present stays absent — no stub, no placeholder
([the `gui-client` spec](../../openspec/specs/gui-client/spec.md)).

The design canvas is the reference. These steps are for a surface whose
interaction state lives in the Client core, such as the Queue panel. A GUI-only surface owns its interaction state in the
window, and the Client core supplies only its data and actions: the GUI
Library panel is the first one
([ADR 0036](../adr/0036-gui-library-panel-owns-its-interaction-state.md)). Such a surface skips step 1, names no `RegionTarget`
in step 3, mounts no leaf in step 4, and mounts only its `ComponentId` in
step 5: its state is the window content's own, and the core supplies its
data and its actions.

1. **Hold the interaction state once.** The surface's cursor, selection,
   viewport, and drafts live in `mbv-surfaces` as Surface state. Never reimplement an interaction rule in `mbv-gui`.
2. **Carry it in a section.** Add a DTO under `src/bridge/frame/`,
   built from the shared projection or the adopted Surface state, a field on
   `GuiSectionBatch`, a `Section` variant, and — for a gated section — its
   mark row (`src/sections/marks.rs`) or its mark source. Keep text
glyph-free.
3. **Name its targets.** Add the target ids to `RegionTarget`
   (`src/bridge/layout.rs`) when a pointer acts on the surface, and a
   `ListId` variant when it reports whole-row capacity. There is no
   region reporting and no core hit map: a press names its own target.
4. **Adapt the leaf.** Add a `GuiSurfaceLeaf` in `src/leaves.rs` when the
   core routes the surface's keys or pointer targets. The leaf emits the
   semantic `Msg`s. A control with no effect is a documented no-op, never a
   wildcard.
5. **Wire the core.** Mount the `ComponentId` in the core's `FocusStack`,
   hold the Surface state, adopt its projection once per emitted frame (as
   `sync_queue_surface` does), and route keys and pointer acts with the
   leaf.
6. **Paint it.** Add a component under `src/window/components/` that
   paints the section, reports its list capacities through
   `LayoutReporter` and retracts on unmount, and mounts in
   `src/window/app.rs`. Every press is the control's own Dioxus handler,
   which sends a `GuiPointerAct` naming the target it painted. Icons are
   Lucide only. Every control a pointer can reach must keep a key chord
   (the `gui-client` spec: every action is reachable from the keyboard).
7. **Prove the contract.** Rust side, a nextest in `crates/mbv-gui/tests/`
   for a mapping that is new (target-to-`Msg`, capacity applied). Window,
   a headless test asserting the painted structure, not appearance.

## Tests and checks

The window tests sit beside their modules in `src/window/**/tests.rs`. Each
test is stateless: it builds its input, calls once, and asserts on the return
value or the painted output. A component test renders a fixture batch through
`DioxusDocument` and asserts on what it paints. No test opens a window, sleeps,
or reaches an Owner or a network. The Rust tests in `crates/mbv-gui/tests/`
mock the channel, the batch sink, and the Owner steps. Live behaviour in the
real window is the user's manual check.

The crate's logs go to `mbv-gui.log` in the mbv state directory.

## Blitz gaps

Blitz is pre-release, and its gaps shape the window
([ADR 0039](../adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)). Each gap has
one handling:

| Gap | Where | Handling |
| --- | --- | --- |
| No `text-overflow: ellipsis` | boxes that need an ellipsis | `Truncate` (`src/window/truncate.rs`) measures the text and cuts it with `…` |
| `:focus-visible` never matches: `blitz-dom`'s `match_non_ts_pseudo_class` answers false for it | focus looks | Select `:focus`, the state the engine reports. The summary panel card's ring is one site. |
| `:has()` is not a valid selector; one invalid selector drops its whole selector list | the shared hover rule in `assets/app.css` | Never use `:has()`. Mark the element (`data-hover-frame`) and select the marker. `a_filled_button_paints_the_hover_veil_under_the_pointer` guards the hover rule. |
| An inset `box-shadow` with a spread past half the box paints nothing (the renderer takes `rect.abs()` of the inverted hole) | the hover veil | The veil is a one-colour `linear-gradient` in `background-image` with `!important`, not a `box-shadow`. |
| An inset `box-shadow` averages the four corner radii, and a soft edge needs an alpha colour (blitz-paint 0.3.0-beta.4, `draw_inset_box_shadow`) | `1px` inset rings, and no longer the leaf well of the GUI trees | The well's depth is its solid `--ef-bg-dim` fill on the level's surface, with no shadow, no alpha, and no edge line (design D3, D7 of `tree-list-visual-hierarchy`). |
| No container queries (`cq*` units) | the player stage's control-row scale | The window measures the stage and sets `--player-scale` (design D3 of `gui-art-player-overlay`). |
| An animation repaints the whole window | `animate-spin`, `transition` classes | Accepted. They run only while shown. |
| No `NetHandler` error callback | artwork misses | The net provider sends `ArtEvent::Failed` (`src/window/net.rs`) |
| Transform painting | the scrubber thumb's `translate` | Accepted. |
| Slow Wayland resize, and surface timeouts | every resize | Accepted. |
| No GPU: surface creation panics | hosts with no Vulkan or GL | Accepted. The packages depend on the Vulkan loader. |
| Some DOM event kinds panic | none | No handler uses them (`src/window/input.rs`). |
| No reload of the window content | dev reload | Reload scenarios no longer exist. |

## Dependency notes

- `calloop` 0.14.5 depends on `tracing` with `tracing`'s `log` feature, so its
  tracing events also reach `log` for the whole workspace.
- `unicode-segmentation` 1.13 is a dependency of `mbv-gui` for the grapheme cut
  of the ellipsis (`src/window/truncate.rs`).
- `time` and `num-traits` are direct `mbv-gui` dependencies. They were behind the
  `blitz` feature while the port ran, and they are not in the
  dependency list of the port's design.

### Library Hero and list shared pieces

[Invariant 30](../invariants/30-shared-ui-is-never-bent-to-fit-a-consumer.md)
governs these. The Hero's shared layout (`src/window/components/hero/frame.rs`)
is the only Hero layout, for Home, Music, Shows, Podcasts,
Audiobooks, Feeds, and Movies. It paints one stacked column, with no part
beside another, top to bottom: the artwork (`hero/art.rs`), the title, the
[`Hero meta line`](../../CONTEXT.md#hero-meta-line) (`hero/meta.rs`), the
actions row with the favourite heart (`hero/actions.rs`, `hero/heart.rs`), the
overview (`hero/overview.rs`), the labelled fact rows (`hero/fact_rows.rs`, a
label word and its value), the cast (`hero/cast.rs`, one carded list of names),
and the destination's list band. An absent part leaves no space, and the Wide
Hero pane and the Narrow overlay paint the same column. The Hero paints no
header band and no backdrop.

The artwork and the title are pinned (`hero-pinned`): they never scroll. The
meta line down through the list band scrolls under them as one body
(`hero-scroll`), so the Hero has one scroll site whichever surface mounts it.
The scroller's content is one non-shrinking column (`flex: none`) inside
`hero-scroll`: its height follows its parts, so every part keeps its own height
and a long Hero's parts overflow the scroller and scroll. The parts are never
the scroller's own flex items, because an item of a box with a definite height
shrinks to fit it, which squeezed a long Hero's cast card to nothing and left
the scroller no overflow to scroll. Landscape and portrait art boxes take the
pane's inner width and stop at 320 px tall, while square art caps both axes at
320 px and centres in a wider pane so square covers stay square; either way the
body keeps its room under a title that wraps.

The Wide Hero pane's footer band (`HeroFooter`) is the pane's floor: it carries
the collapse control at the trailing edge, and a press hides the pane and its
divider to the right Navigation rail, whose floor then paints the same band with
the expand control (`HeroFooter { collapsed: true }`, mounted by the rail) and
counts its slots over the band's 40 px so no button covers it.

The title is the picked item's own name. When the item belongs to a larger unit
(an episode's series or podcast, an entry's feed, an album's artist), the meta
line starts with that unit's name, then the item's short facts. A Home Hero's
link to the item's library place is the larger unit's name when the item has
one, else the title. The IMDb link is an entry of the meta line, so no separate
IMDb action paints.

A meta entry is one short fact of the Hero meta line, in the line's one fine
mono row, and keeps today's formats (for example `01:37:32`). The album Hero's
meta line starts with the artist, then the album's year, track count, and total
time. The artist page's carries the artist's album count, the span of its
release years, and its track count and total time once every album's tracks
have loaded. Neither shows the selected collections: those facts stay in the
header's collection dropdown.

The cast is the Emby people that are not directors, in Emby's order
(`hero_cast_emby`), by name only. A director shows in the director fact row
instead, and the core fetches no cast image, so no member carries a photo, an
initials, or a role.

The list band sits under a section header with a rule (`LibraryHeroSection`)
while the body's heading carries a title: a Shows series passes Episodes,
Audiobooks passes Chapters, and Feeds passes Entries. Music passes no list title,
so its track list paints bare under the frame with no label rule (user direction
2026-11-26). Podcasts, Home, the plain Emby libraries, and a flat Shows episode
pass no list band.

Two lists stripe, with two rules that stay apart. The cast card
(`LibraryHeroCast`) is a bordered, rounded card with no gap between its rows: it
stripes by row (`#2e383c`, then `#232a2e`) and paints one column. A free list
(`LibraryWorkspaceTable`: episodes and chapters) has no
container, `gap: 2px` between rows, and stripes by index from 0 within the
list: even rows are the pane's `#272e33`, odd rows `--canvas-list-stripe`
`#2b3338`. The playing row overrides the stripe with `#333f4a`. A Music
tracklist paints the plain Tracklist look instead
(*The artist page's album sections*).
`LibraryWorkspaceTable` paints the list band's rows,
`hero/actions.rs` the action buttons and the More actions control,
`workspace/section_header.rs` the series Hero's one header per season, and
`workspace/episode_row.rs` that season's detailed episode rows (the series
Hero's season band, below),
`RowHost` (`crates/mbv-gui/src/window/components/list/host.rs`) the one row painter of
every list, `LibraryLetterHeading` the letter and section headings, and
`LibraryVirtualList` the scroller of every list.
The episode row state is one module
(`src/window/library/episode.rs`): `is_played_episode` and
`episode_progress` read the played state and the resume percent an episode
row and a Hero paint, whatever destination carries the row, so no other
destination's Hero imports Shows logic.

A Shows series Hero's body is the Workspace level's `Seasons` look: one
expandable section per season over the level's accordion, and one block per
season. The detail pane's ground is the canvas's dim fill, `--canvas-dim`
(#1e2326), and a season's block paints `--ef-bg0` (#272e33), so the block and
the gaps around it read at rest. Eighteen pixels separate one season's block
from the next, and a section header is a 34 px bar
(`workspace/section_header.rs`): it paints the season's name in its swatch
colour, its episode count while the Service or a landed list names one,
and the state mark, over a 2 px rule in that same swatch colour, which runs
along the bar's bottom edge on an open season and on a closed one alike. While
its section is open, a block under the title line holds the season's overview,
when the Service names one, wrapped to the block's width and cut there to five
lines by the shared wrapped cut, which ends the hidden text in `…` and leaves
the box a `max-height` and hidden overflow as the clip for the frames before it
reports its width. The header's hover Play, Enqueue, and Shuffle take the
episode count's place, left of the state mark, and run on that season, while
the Hero's action buttons stay series-wide. Each episode is its own block
(`workspace/episode_row.rs`): 6 px under the one before it and under the
header, with no divider line between two blocks, 9 px over and under its text
and 12 px at the sides, and `--ef-bg1` under the pointer. The block's first
line carries the episode's name, its mark, and its duration; its second line
carries the synopsis, cut to two lines at a fixed line height. The hover
controls and the double-click play the base rows take stay. The split paints
no label above the blocks and no runtime total: `workspace/header.rs` paints
the `Table` look's column header row alone, and no row carries the season's
runtime total. A season press in the Shows All tree seeds the Hero: the core carries
the pressed series, season, and press number, and the window applies the
seed before the default section and records the number, so one press opens
the pressed season's section once.

### The top-level Library row and its art

`RowHost`
(`crates/mbv-gui/src/window/components/list/host.rs`) is the one row host of
every list: it paints the row's cell box, its markers, and its handlers, and a
level's sealed `paint_row` hook takes a row's own look. The three GUI trees —
the Music artist→album→track tree, the
Shows section→series→season→episode tree, and the Playlists playlist→item tree —
are one TREE level over LIST BASE. Their rows are neutral `GuiListRowFrame`s
whose role is `Collection`, `Root`, `Branch`, or `Leaf`, beside the level's
`Heading`, `Spacer`, and `Field` rows. The host paints the structural rows, and
the level paints its own four roles through that hook:
`band()` (`list/library/tree/band.rs`) for a top-level row, `root()`
(`tree/root.rs`) for a row one level under it, `branch()` (`tree/branch.rs`)
for a row in the well that opens, and `leaf()` (`tree/leaf.rs`) for a row in the
well that does not. A tree paints no rail and no row divider on any of its rows:
the depth reads from the surface a row sits on and the indent it starts at. A
destination supplies its hook prefix (`data-library-<attr>-*`), its text,
its thumb, and its handlers, and never restates the look.

The tree facts a painted row carries come from `painted()`
(`crates/mbv-gui/src/window/components/list/library/tree/paint.rs`), which
walks the frame under the open set, the filter, and the rename draft, and they
ride in the row's `TreeExtra::Item`: a branch row carries its position among the
painted branch rows under one root (`sibling`), every well row carries its place
in the painted run of rows in one well (`well`, a `WellEdge` of `Only`, `First`,
`Middle`, or `Last`), and a well row also carries the inset its root starts at
and whether its nearest row above is a branch (`inset`, `under_branch`). A run
ends at the next row that is not in the well, never at a depth change, so one
well holds a season and the season's episodes. The viewport reads the
row height through `RowHeights::of`, so the facts reach the scroll, the
reveal, and the reorder boxes with the paint.

`flat()` paints the top-level row of every flat destination
(`gui-delineated-rows` design D1, D2): Home, the Emby lists, Audiobooks,
and Feeds, and a flat list's rows at depth 0. It paints the tree root
row's style (user request 2026-12-14): square corners, a 14 px inline padding
(`host.rs`'s `ROW_PADDING_PX`, which the tree's `TREE_INSET_PX` reads), a
12 px gap, no divider, and the trailing text in the mono 11 px `--ef-grey0`
meta that a tree root and a tree leaf paint too (`plain_trail`, `trail_tone`).
The flat list, the tree, and the summary panel whose rows are the same rows set
the one `LIST_TOKENS` from the list base (`list/row.rs`) at their root, so a row
of any of them rests on `--ef-bg0` and a selected row fills with `--ef-bg2`. The row's
List layout keeps what is its own: the 56 px Compact row or the 112 px Large
row, the art box, the Large description line, the Fact columns, and the
Thumbnails grid. The viewport's shell (`list/viewport/shell.rs`) paints a rule
over the list's first row where a level asks for one; the Library list asks for
none. A tree paints its own rows instead
(`tree/band.rs`, `tree/root.rs`, `tree/branch.rs`, `tree/leaf.rs`), at its own
heights: a 32 px band, a 44 px root, a 30 px branch and a 30 px leaf, plus the
well's 4 px above its first row and 8 px below its last, and a 12 px spacer
between two groups of rows. The band's height, the root's height, and the 10 px
gap between a row's parts are the list level's (`list/geometry.rs`), because the
summary panel paints its own header and rows at them. A tree paints no divider
under any of them.

A flat row's thumb is the 72 × 40 box of the Compact layout, on
`--canvas-well` (`host/thumb.rs`'s `row_thumb`), or the item's own shape in the
Large layout: 64 × 96 for video and 96 × 96 for audio. A landscape image
cover-fills the Compact box, a square or portrait image shows whole at the box's
height, centred, on no fill, with rounded corners, and a Large box always
cover-fills. A row with no image paints the media kind's `EighthNotes` or
`MonitorPlay` icon on `--canvas-muted`. A tree root's thumb is the Compact
72 × 40 box (`tree_row_thumb`), which always cover-fills the image whatever
shape it was fetched in. The row's resume percent paints in 3 px along the box's
bottom edge, on `--canvas-thumb-track` under `--canvas-partial`, and no row
paints a progress run under itself. A top-level tree node — a Music collection
row or a Shows series row — also names its open state (`gui-tree-double-click`
design D1 to D3). A press on a tree parent row picks it and opens or closes
nothing; its double-click opens the row when it is closed and closes it when
it is open, and plays nothing. A double-click on a leaf row still plays the
row's item, as its Enter play does. The rule is one for every GUI tree,
whatever painter paints a row: a Music album, a Shows season, and a Playlists
playlist take the same press, the same double-click, and the same
`aria-expanded`, while a leaf row — a track, an episode, or a playlist item —
takes none of them: a press on it picks it, and no open state belongs to it.

The rows under one open top-level row paint as one well, and the well is per-row
paint, because the viewport paints only the rows in view: each row paints its
own strip and its own segment, and the segments of adjacent rows meet. The strip
is the level's own fill (`--ef-bg0`) around the well, and it holds the row's
inset; the segment inside it is the well's fill (`--ef-bg-dim`). The well's
first row keeps the strip's 4 px of `--ef-bg0` padding above it, and its last row
keeps 4 px of well fill and then 4 px of `--ef-bg0` below it, so the well closes
on its lower surface rather than on the row's own line. No rail, no divider, and
no edge line paints on a tree row at any depth (`tree-list-visual-hierarchy`
design D1, D3, D7).

`branch()` paints the nested parent row — a Music album, a Shows season — as one
30 px line of the well: the flat colour
[Branch swatch](../../CONTEXT.md#branch-swatch-gui), the title, and one facts
line, in the well's fill. The open state reads from the title alone:
`--canvas-heading` at weight 500 while the row is open and `--canvas-text` at
400 while it is closed, and the row paints no state mark. The colour comes
from the swatch module (`src/window/swatch.rs`) through `swatch_var`: the five
tokens `--canvas-tree-swatch-1` to `--canvas-tree-swatch-5` cover the first
five siblings, and the cycle restarts at swatch 2, so orange is never followed
by red. The input of `swatch_var` is the row's position among all the branch
rows under its parent in the frame, counted once per frame revision in the
cached row build (`tree/rows.rs`'s `sibling_positions`), before any filter —
so a scroll never changes a row's colour, and a filter never repaints a
swatch. The facts line carries the row's secondary facts: a Music album
its year, and an open album also its track count and total time once its
tracklist has loaded; an open Shows season its episode count once its
episodes have landed. It sits at the row's right end, it shrinks, and it takes
at most half the row, so a long line is cut with an ellipsis and the title keeps
the other half.

`leaf()` paints the nested leaf row — a Music track, a Shows episode, a
Playlists item — as one segment of the [Leaf well](../../CONTEXT.md#leaf-well-gui),
the recessed block under an open top-level row. The well is per-row segments,
as above: an outer strip in the level's fill, and the well's segment inside it
with no radius, no shade, no lip, and no inner rule, so the well's fill and the
row's inset are the whole depth cue. A leaf row's height is the 30 px row plus
4 px above a `First` or `Only` row and 8 px below a `Last` or `Only` row,
read through `RowHeights::of`, so the gaps reach the scroll and the reveal. A
leaf whose parent is a branch starts its content 24 px in — the branch's swatch
and the gap after it — so a branch and its leaves start their text on one line.
The Playlists tree has no branch level, and the same `leaf()` paints its well
directly under the open root. A parent row keeps no spacer where a child row
stood.

Under the pointer, a Library row reveals the shared `RowHoverActions` part
(`crates/mbv-gui/src/window/components/row_hover_actions.rs`,
`gui-row-hover-actions` design D1, D2): the fixed control order is Play,
Enqueue, Shuffle, and Expand/collapse, and a row paints only the
controls its kind asks for — D3's matrix governs the hover controls, so a
Playlists item row shows Play and Add only, while the screen's hero and menu
control set for an item still carries Shuffle. The reveal is CSS, with no
window hover state: the row painter wraps the row in a `div.row-hover-host`
that carries the row's fill as a `--row-fill` custom property, the part is a
sibling of the row button at the row's trailing end, and
`.row-hover-host:hover .row-hover-actions` shows it while
`.row-hover-host:hover .row-hover-trail` covers the trailing text. A row whose
only control is its Expand/collapse toggle keeps that text instead: its count
stays in view and the host's `--row-hover-end` inset places the control clear
of the text (`host.rs`'s `toggle_hover_end`, measured with
`truncate::text_width`), so a Shows section row's count never disappears under
the pointer. The part
paints the row's own fill behind it, so it covers the trailing end of a long
title cleanly, and `Truncate` measures in Rust, so the title does not reflow.
The hovered row keeps one look across its two boxes: a host that paints a fill
(`row-hover-row`) carries the pointer veil on its button (`row-hover-face`) and
on the part's cover while the host is hovered, so the veil does not drop when
the pointer moves onto a control, and the cover stops above the row's divider
(the host's `--row-divider`) so its fill does not blank the line.
Each control calls `stop_propagation` in its `onclick` and `ondoubleclick`,
so a press never picks or double-clicks the row. Every control runs a path a
gesture already runs; Shuffle sends `GuiLibraryCommand::Shuffle { row }`,
which runs the row's right-click Shuffle entry.

Every row frame carries `GuiRowArtFrame` — the cached image and the fit its own
pixels ask for, a fetch in flight, a source that answered with no image, or a
kind with no art source — and `GuiRowMediaKindFrame` for the icon. The core
fills both from the item's Hero artwork source (`gui-delineated-rows` design
D5), so a row shows the image its Hero shows, and resolves them from the cache
on each projection without a fetch.

The list reports the rows it paints through
`GuiLibraryCommand::RowsInView { scope, ids }`
(`crates/mbv-gui/src/window/components/list/viewport/window.rs`, `rows_in_view_keys`): the
painted
window plus four rows of overscan either side, sent only when the set changes.
`GuiRowArtScope` names the list the ids belong to — Home, Emby, Music,
Shows, Podcasts, Audiobooks, or Feeds. A Shows tree reports its row keys. The
other ids are the rows' stable ids, and no id is a coordinate; a nested row names none, and the Music artist
rows report the core's own `artist:` and `artist-name:` encoding. The core
stores the set per scope, stamps its navigation-idle clock, and queues the
in-view rows' `Row` fetches once navigation is idle
(`src/gui_core/gui_library/rows_in_view.rs`). Row cache keys carry the Service's
change value (`row:{item_id}:{type}:{tag}`, and
`row:abs:{server_hash}:{library_item_id}:{updated_at}`), the cache keeps its own
512-entry row LRU, and row fetches take at most 4 of the 6 fetch slots, so a
Hero fetch always has one.

### The tree's accordion, pinned band, and collection rows

One accordion write owns every way a tree node opens: a double-click, the
hover Expand/collapse control, and the keys all call `write_toggle` in the
tree level. An open write removes the key's open siblings — outside a filter
from the open set, under a filter into `filter_closed` — and the tree holds a
one-shot scroll anchor, `pending_anchor`, that keeps the opened row at the
place in the view where the user saw it. The sibling index the write reads is
the parent index the frame build computes once per revision: for each
expandable row key, its nearest earlier row with a smaller depth.

An open or close animates the rows it moves, so an expansion registers as a
change and not as a jump: 150 ms, ease-out, the child rows growing from no
height and fading in and the closed node's rows shrinking and fading out while
the rows below slide. The write records the keys in the list state's
`motion: Option<TreeMotion>`: an open grows the row it reveals and shrinks its
open siblings; a close shrinks its own node. Rows that shrink above the opened
row would carry it down by their height, so the anchor settle records that
height as the record's `shift`, and the shell starts the scroll content that far
up and slides it back (`list-collapse-shift`, the same span and curve), which
keeps the opened row still. Only the shrinking rows nearest the opened row, as
far as its offset in view, stay painted. Headings and spacers move with the row
they come before. The row build marks every row under a grow key `Enter`
and every row under a shrink key `Leave` — a closed node's rows still paint
while they shrink, which the plain open chain would drop at once — and the
shell puts `data-row-motion="enter|leave"` on the row's `li`, which the
stylesheet's `tree-row-enter` and `tree-row-leave` keyframes animate. A
`Leave` row takes no layout height and is no published key, parent, or open
fact, so the window, the spacers, the scroll range, the anchor, the rail, the
drag, and the pinned band all read the state the animation ends in.

Blitz runs a keyframe when the node mounts and reports no `animationend`, so
the mark is retired by a one-shot timer from the window's `Clock`, the route
`ArtImage` takes for its retry: no per-frame Rust runs. The timer starts when
the rows the record moves first paint, so a child load the core answers late
still animates for its full span, and on its fire the tree clears the record
and rebuilds the rows without marks. A new write replaces the record and
cancels the old timer, which is what makes a new open or close stop the
running one: rows it shrank go at once. A rail jump stops the record before it
scrolls. Only the user's own writes animate: the frame's open seed and the
Playlists screen's Refresh open move no row, a filter's typing animates
nothing, and a pinned row paints the final state. While a row moves, the shell
paints the rows below the window too, as many as the height the moving row has
not reached, so the strip they slide over shows rows and not background.

The pinned band is an overlay, not a scroll position. The tree level's shell
is `position: relative`, and the band paints absolutely at the top of the
viewport's box over the rows. It takes no layout space, so the scroll range
does not change. `position: sticky` is no alternative: Blitz parses `sticky`
and applies no sticky offset, so a sticky box lays out as `relative`, and in
a virtual list the row of an open node leaves the DOM once it scrolls out of
the window — the list has nothing to pin. `pinned_chain`
(`list/library/tree/pinned.rs`) walks the cached painted rows instead. A
header is a letter heading or an open node's row, and the walk fills the band
one header at a time: it takes the next header over the first row below the
band while that header's own top is above the band's bottom edge. Each pinned
row paints as its list row does, wrapped in a press target only (a letter
heading takes no press): a press sends `Toggle(key, false)` — the same act a hover-control close
sends — and picks nothing. The band arms no hover controls, no drag, and no
context menu, so a right-click over it resolves to no target, and it handles
the wheel itself: Blitz sends a wheel event only up the DOM ancestors, and
the band is outside the scroll container, so it moves the scroll store by the
same distance the scrollbar track does.

The band adds its height to the target offset of a `reveal` and of a rail
jump, so a target lands below the band and never under it.

The collection rows carry the `Collection` role at depth 0. The tree painter
treats one as an item row for the filter and the open chain, resets the
swatch, well, and sibling counts on it. A collection row paints through its own
band painter (`list/library/tree/band.rs`), not the flat row painter: a 32 px
row above a 2 px gap, with the open-state chevron, the label upper-cased in the
mono face, and the row's own count directly after the label, and with no art.
The band paints no rail and no divider. The artist roots inside an open
collection indent under the band, one step in from the band's text. A `Collection` row drops a pending letter `Heading` before
it paints, so the last letter of a closed collection never paints above the
next collection row.

The Music and Shows projections report the open category to the core through the
`GuiListAct::OpenCollection` act, which the tree sends when a write changes
which `Collection` row is open (including `None` when the open category is
collapsed by double-click, the hover control, Left, or pressing its pinned
header). A toggle under the filter changes no open state, so it reports nothing.
The list frame carries the saved open category back as its `open_seed`, and
`apply_open_seed` opens the seeded row once it arrives without forcing another
category open or overriding a user toggle.

### The artist page's album sections

A Music Hero body is a `GuiHeroBodyFrame::Tracklist`
(`src/bridge/frame/hero.rs`, change `artist-page-album-sections` design D2),
which `WorkspaceView` paints with the `WorkspaceLook::Tracklist` look
(`src/window/components/list/workspace/`). Every other Hero body stays a
`GuiHeroBodyFrame::Workspace` with the `Table` look. The Tracklist look paints
no column header row (`workspace/header.rs` skips it) and plain rows:
`[data-workspace-tracklist]` in `assets/app.css` sets the row's rest, active,
and striped fills to transparent and the row card's radius and gap to zero, so
a row paints no card and no fill of any kind. The hover controls still show
over the row's trailing end; the veil they paint over the row and under
themselves is off, so the row under them stays as plain as its neighbours. The
playing row paints only the animated mark in its number cell: its title keeps
the rest tone and weight.

Each album of the artist page is one accordion section. `workspace/sections.rs`
first drops every `Leaf` row that follows a closed album heading, up to the
next heading (`fold_sections`), and the level lays out the rows that remain
after the fold, so the row heights, the virtual window, the scroll extent, and
the drag source see only the painted rows. `workspace/album_header.rs` paints
an expandable heading row as the
[Album header](../../CONTEXT.md#album-header): the album's name in the shared
Hero heading face at the
[Branch swatch](../../CONTEXT.md#branch-swatch-gui) colour of the header's
position among the body's expandable headings, then the year, then the open
state, with the rule under it in the swatch colour while the section is open
and `--canvas-border` while it is closed. The shared row host gives an
expandable `Heading` row to the level's own painter; a non-expandable heading
keeps the base heading painter. A press on the header toggles its section and
sends no list act; the header is no drag source and shows no hover controls.

The open section is window state: `ListState.sections`
(`src/window/list_states.rs`) holds it per body list id for the session, and
the map never prunes an id, so a return to an artist shows its sections as the
user left them. The accordion keeps at most one section open. The default is
the playing track's album, else the body's only album, else no section. The
store writes the default once it is decidable — a playing row is present, or
the body holds only one album, or the core reports every track list landed
(`GuiHeroBodyFrame::Tracklist`'s `sections_landed`) — because the tracks arrive after the
headings. The core sets that fact from its track cache, so an album whose list
landed with no track counts as landed; a failed first load does not, and it
counts once a later load succeeds. The window never reads it from the row
layout. Until then the body folds with the same default. A press on a header stores that section as the
open one, or no section when the header already shows open. The press stays in
the window: the core and the Owner never see it.

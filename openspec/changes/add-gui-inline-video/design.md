# Design

## Context

See proposal.md (Why) for the motive and the
[`gui-inline-video`](specs/gui-inline-video/spec.md) delta for the behaviour.
These facts of the current code shape the approach. Each was read when this
design was written (2026-12-12):

- **The Owner drives mpv over JSON IPC, and the start is a seam.**
  `crates/mbv-player/src/runtime.rs` `start_session` builds a `StartRequest`
  (program, `spawn_args`, socket path, connect attempts) and hands it to a
  `Spawner` whose start function is a boxed `StartFn`
  (`mpv_session/spawn.rs`, `Spawner::with_start`). `Mpv` already holds its
  child as `Option<Child>`: the tests build a session over a bare socket with
  no child. A run's IPC session does not care what process serves the socket.
- **A socket close has two meanings today.** `mpv_session/ipc.rs` turns a
  close after a requested `quit` into `MpvEvent::Shutdown` (normal stop) and
  any other close into `MpvEvent::Failed(MpvFailure::ProcessExited)` (fault).
- **The mbv script set is one chunk.** `scripts/mbv.lua` loads the OSC and
  the two prompts (`mbv_intro.lua`, `mbv_visibility.lua`) together. The OSC
  reads `script-opts` with the prefix `osc`. The prompts are their own
  overlays and do not depend on the OSC being on.
- **The GUI renderer picks its own backend.** `anyrender_vello_gpu` 0.12.1
  builds `wgpu_context` 0.11.0, which calls `wgpu::Backends::from_env()`; with
  no `WGPU_BACKEND`, wgpu 30.0.2 takes Vulkan on Linux. `RendererOptions` has
  `alpha_mode`, and the renderer falls back to another alpha mode when the
  surface does not support the one asked for.
- **Blitz has a custom widget.** `blitz-dom` 0.3.0-beta.6 (feature
  `custom-widget`, on through `dioxus-native` 0.8.0-alpha.4) defines `Widget`:
  `paint` returns a `Scene` for the box, and `handle_event` gets pointer
  events. Dioxus attaches a widget as
  `object { data: CustomWidgetAttr::new(widget) }`. `paint` gets the box's
  size and scale, not its place; `BaseDocument::get_client_bounding_rect`
  gives a node's rectangle after layout. vello_gpu 0.4.0 has every Porter-Duff
  compose, `Compose::DestOut` among them.
- **A Wayland subsurface can hold the video.** `activate.rs` already builds a
  `wayland-client` `Backend` over winit's `wl_display` and wraps the window's
  `wl_surface`. The app opens every window through pinwin's proxy socket
  (`WAYLAND_SOCKET`), so a pinned and an unpinned window share one connection.
  pinwin forwards every bind it does not intercept, `wl_subcompositor`
  among them, and makes desynchronized subsurfaces of the panel surface itself
  (its focus ring). It slides the panel by cropping the panel surface with its
  own `wp_viewport`.
- **libmpv's render API is OpenGL, software, or D3D11** (mpv 0.42.0 headers).
  It needs the Wayland display (`MPV_RENDER_PARAM_WL_DISPLAY`) for hardware
  decode interop, and it has `MPV_RENDER_PARAM_SKIP_RENDERING` to advance a
  frame with no GPU work. Freeing the render context while a video output uses
  it disables video. The render thread must not call the normal libmpv API.
- **The window can be woken with an embedder event.** `window/launch.rs`
  `proxy_wake_up` dispatches `BlitzShellEvent::Embedder` payloads by
  downcast (`RedockEvent`, `ShellCommand`).
- **The stage unmounts often.** `window/app/render.rs` `queue_column`
  returns an empty element when the Queue column is not visible, so the
  stage's subtree is dropped, not hidden.

- **More than one GUI window can attach today.** `crates/mbv-gui/src/main.rs`
  starts the window in parallel with the Owner attach, and `OwnerAction::Open`
  starts "a fresh GUI Client window" even with one attached. The Tray's Open
  item shows only when no Client is attached.
- **The pre-startup Owner request exists.** `mbv --toggle` and the other
  Owner-action flags run `run_local_owner_action`
  (`crates/mbv-remote-player/src/connect/owner_actions.rs`) before any startup
  work: an `OwnerAction`-role connection that sends one command and reads one
  reply. It is not a Client.
- **winit cannot raise a window on Wayland.** In `winit-wayland`
  0.31.0-beta.4, `focus_window` is an empty function (`window/common.rs:209`).
  winit applies an activation token only when it creates a window.
  `request_user_attention` asks for its own token and marks the window urgent.
- **pinwin's proxy forwards unknown globals.** pinwin 0.5.2
  (`src/proxy/registry.rs`) intercepts only its own binds and "forwards every
  other bind", so `xdg_activation_v1` reaches the compositor.

## Goals / Non-Goals

**Goals:**

- Reuse the Owner's whole Playback run (commands, events, reports, resume,
  prompts) with no second run implementation.
- Keep each frame on the GPU from decode to the composite.
- Show real playback: mpv presents the video to the compositor, and the window
  draws nothing for a video frame.
- Keep the Owner process free of libmpv (ADR 0032 stands for the Owner).

**Non-Goals:**

- A second Owner-side output kind. The route is a host of the local run, not a
  `PlaybackOutput` variant.
- Video on any surface other than the expanded stage.
- Any change to the TUI Client (it lives in its own repository, ADR 0046).

## Decisions

### D1. The route is a run host, not an output

`PlaybackOutput::Local` stays the active output (`crates/mbv-daemon/src/output.rs`).
The route changes only *what serves the run's IPC socket*. A new
`StartFn` for the route replaces the child start for a video run; everything
after the connect is the existing run.

*Alternative rejected:* a fourth `PlaybackOutput` variant with hand-off, as
Cast has. It needs a second transport, its own position and end inference,
and its own progress reports, and the user chose a special route, not an
output.

### D2. One new mpv core per run, made in the GUI process

Each run on the route asks the window for a new core, and the core ends with
the run, as a child does. No state leaks from one run to the next, and the
run's existing quit and shutdown path stays correct: the Owner sends `quit`,
the window's core shuts down, the socket closes after the quit, and the
session reports `Shutdown`.

The window keeps the render context only for the life of the core. It frees
the render context before it destroys the core, as libmpv requires.

### D3. The start handshake

```
 Owner (mbv-player run)            Owner ctrl         GUI core thread    GUI window
 ----------------------            ----------         ---------------    ----------
 route StartFn
   -- CoreRequest{run, socket,  --> CtrlEvent  ------> PlayerEvent -----> route:
      options} ------------------>  to route client     (App intent)       mpv_create, options,
                                                                            mpv_initialize,
                                                                            render ctx (main thr.)
   <-- ready{run} / failed{run} <-- CtrlCmd   <------- App intent  <----- ready / failed
   connect socket (existing retry)
   Mpv { host: Window } -> run as today
```

- `options` is the `spawn_args` list of the run, the same function the child
  uses, so the two hosts cannot drift. The window turns each `--name=value`
  into `mpv_set_option_string(name, value)` and each `--no-name` into
  `(name, "no")`. `--input-ipc-server` gives the socket path.
- The window adds, after the Owner's options: `vo=libmpv`,
  `script-opts=osc-visibility=never` (libmpv refuses `script-opts-append` as
  a core option), and `terminal=no`. After
  `mpv_initialize` it sets `vo=libmpv` again as a property, because a user
  `mpv.conf` in the config directory loads at init and can name another `vo`.
  `script-opts` replaces the whole key/value list rather than appending to it,
  so a user `mpv.conf` that sets `script-opts` for another script keeps those
  keys on a child and loses them on the route. The OSC it turns off is the one
  the route must not show, so the trade-off is accepted and not worked around.
- The window sends `ready` only after the render context exists, so the
  Owner's first `loadfile` never finds a core with no render context (which
  would make mpv open its own window).
- The Owner spends one budget on the whole start, the same total as the child
  connect (`CONNECT_ATTEMPTS` × `CONNECT_INTERVAL`): the reply wait uses it,
  and the core socket connect after the reply gets what the wait left. A
  `failed` reply, a timeout, or a withdrawal of the route fails the run with
  `MpvError::Spawn("window video route: …")`. The Owner does not fall back to a
  child (no mpv window opens by surprise).
- `run` is a per-route counter that the Owner sets, so a late reply for an
  older run is dropped.

### D4. The run host decides what a socket close means

`Started` becomes `(RunHost, UnixStream)` with
`RunHost::Child(Child) | RunHost::Window`, and `Mpv` keeps the host in place
of `Option<Child>`. In `IpcSession`, a peer close with no requested quit
yields `MpvEvent::Failed(ProcessExited)` for a child (unchanged) and
`MpvEvent::Shutdown` for the window. The run then ends as a stop with the last
position, with no error and no advance (the `mpv-process-isolation` delta). The
test constructor uses `RunHost::Window` or `RunHost::Child` as each test needs.

### D5. Which runs take the route

The Player reads the route at the start of each run. It takes the route
when all hold: the Owner holds a route, the output is local playback (the
Player only starts local runs), and the active item is not audio (the same
`is_audio` fact that `headless_for` uses in `controller.rs`). The route sits in
a `WindowRoute` value that the daemon sets and clears on the Player through a
`Mutex<Option<WindowRoute>>` shared with the daemon's control path. It holds
the holder's ctrl client id and the sender the route `StartFn` uses for the
core request. The value also carries the registry route's liveness, so a
registry path that drops the holder without a following sync still leaves the
Player no host to choose: an ended route counts as no route. A run that
already started keeps its host until it ends.

The cold start has one more host source: a pre-warmed session
(`pre_warmed_mpv`, taken at every cold start in `submit.rs` and used by
`run_player_thread` without reaching `start_session`). A run that would take
the route never consumes it — the pre-warmed child is dropped instead — so
the first video run after Owner start still plays on the route when the audio
pipe pre-warmed a headless child.

### D6. The ctrl vocabulary

Additive within protocol version 10, behind `CTRL_CAP_WINDOW_VIDEO_ROUTE =
"window-video-route"` (`crates/mbv-ctrl/src/protocol.rs`), following
`docs/recipes.md` "Add a ctrl protocol variant":

| Message | Direction | Wire tag | Payload |
|---|---|---|---|
| `CtrlCmd::WindowVideoRouteOffer` | Client → Owner | `window_video_route_offer` | none |
| `CtrlCmd::WindowVideoRouteWithdraw` | Client → Owner | `window_video_route_withdraw` | none |
| `CtrlEvent::WindowVideoCoreRequest` | Owner → route Client | `window_video_core_request` | `run: u64`, `socket_path: String`, `options: Vec<String>` |
| `CtrlCmd::WindowVideoCoreReady` | Client → Owner | `window_video_core_ready` | `run: u64` |
| `CtrlCmd::WindowVideoCoreFailed` | Client → Owner | `window_video_core_failed` | `run: u64`, `reason: String` |

- The local Owner advertises the capability through `DaemonHelloCaps`
  (`core_ctrl_spawn.rs`) only for `DaemonRole::Local`. Packaged `mbvd` does
  not.
- The GUI advertises it in its hello. The TUI does not.
- None of the commands mutates the queue. `requires_owner` is true for all
  four commands. `mutates_owner_queue` is false.
- A client disconnect that holds the route clears it (`ctrl.rs` client
  record). Only one GUI window can attach (D16), so only one offer exists.
- The fixtures in `protocol/ctrl/v10/` are regenerated.

### D7. The Client core's part

The core names no Client (ADR 0042), and "window video route" is a domain
term, not a Client name.

- `App::set_window_video_route_offer(&mut self, available: bool)`: an intent
  method. The core sends `Offer` when `available` and the `video_in_window`
  setting are both true and the peer advertises the capability, and sends
  `Withdraw` when that stops being true. The core holds the last sent state, so
  a repeat sends nothing. A setting toggle and a reconnect re-evaluate it.
- `PlayerEvent::WindowVideoCoreRequest { run, socket_path, options }` gets an
  exhaustive dispatch arm that stores the request. `App::take_window_video_core_request()`
  hands it out once.
- `App::reply_window_video_core(run, Result<(), String>)` sends `Ready` or
  `Failed`.
- The GUI core thread drains the request after each tick and pushes it to the
  window as a window event. The window's replies cross back on `CoreLink`.

### D8. The window's route lives at the root scope

`crates/mbv-gui/src/window/video_route.rs` (with children under
`video_route/`) holds the `VideoRoute`. `launch` provides it with
`provide_root_context`, next to `VideoStage`. The window reads it from
`ScopeId::ROOT` to start a run, and a value the `App` component provides is in
`App`'s scope, out of that lookup's reach. The Pin/Unpin re-dock keeps the
`VirtualDom` and so keeps the route. The route holds:

- the current core (`libmpv2::Mpv`) and a route worker thread that runs the
  core's event loop (shutdown, `dwidth` and `dheight`) and sends pointer
  commands (`mouse`, `keydown MBTN_LEFT`, `keyup MBTN_LEFT`). Only this thread
  calls the normal libmpv API.
- the video surface (D9): a `wl_surface` of its own, its `wl_subsurface` on
  the window's surface, and its `wp_viewport`.
- the render thread (D9), which holds the EGL context, the `wl_egl_window`, and
  mpv's render context. Only this thread calls mpv's render API.
- the stage geometry the window last read (D11): the box's rectangle in the
  window, the scale, and whether a stage widget is mounted.

The window tells the core it is available (`set_window_video_route_offer(true)`)
when it runs on Wayland and the compositor has `wl_subcompositor` and
`wp_viewporter`, and the window surface takes per-pixel alpha (D10); `false`
when the window closes. The renderer is still pending when the window is made,
so the offer is made at the first redraw that finds the renderer active, once
per launch.

### D9. mpv presents the video on its own Wayland surface

The video is real playback, not a copy into the window's picture. mpv renders
each frame into a Wayland surface of its own, and the compositor puts that
surface and the window together, as it does for mpv's own window. The window
draws nothing for a video frame and never redraws because of one.

*The surface.*

- The route makes a `wl_surface` on winit's own Wayland connection (a
  `wayland-client` `Backend` over the window's `wl_display`, as `activate.rs`
  does) and gives it the `wl_subsurface` role on the window's `wl_surface`.
  The app opens every window through pinwin's proxy socket, so a pinned and an
  unpinned window are on that one connection, and pinwin passes the
  `wl_subcompositor` and `wp_viewporter` binds through.
- The video surface goes below the window surface (`place_below`). The window
  is transparent over the stage box (D10), so the video shows through it, and
  the stage overlay that the window paints over the box (D12) shows over the
  video.
- The video surface has an empty input region, so the pointer stays the
  window's. The stage widget forwards it to mpv as before (D11).
- A `wp_viewport` on the video surface sets its size in surface coordinates to
  the box's logical size. The buffer has the box's physical pixels.

*The render thread.*

- A route thread of its own holds an EGL display made from the same
  `wl_display` (`EGL_PLATFORM_WAYLAND_KHR`), its own GL context, and a
  `wl_egl_window` on the video surface. It shares no GL context and no GL
  state with the window's renderer.
- mpv's render context is made on that thread with
  `MPV_RENDER_API_TYPE_OPENGL`, EGL's `get_proc_address`, and `WL_DISPLAY`.
  mpv's update callback only wakes the thread. The thread calls
  `mpv_render_context_update`; for a new frame it renders into framebuffer 0
  at the buffer size, calls `eglSwapBuffers`, and reports the swap.
- Every swap is at interval 0. mpv paces the frames by their display time
  itself (its timing options keep their defaults, no `video-timing-offset`,
  because a wait stops only this thread). A swap at interval 1 waits for the
  compositor's frame callback, and a compositor calls back no surface it does
  not draw — an unmapped one, one under an opaque region, one on a hidden
  workspace — so such a swap can block for good and stop mpv's video output
  (live test).
- Decode uses the run's normal hwdec policy. With a GL context of its own, mpv
  imports hardware frames with no copy (CUDA-GL interop for `nvdec`, dmabuf
  for VA-API), as in its own window.
- The render context is freed on this thread before the core ends (D2). The
  EGL surface, the `wl_egl_window`, and the video surface go after it.

*The stage is not shown.*

- When no stage widget is mounted, the window removes the `wl_subsurface`
  (the video surface is unmapped), and the render thread sets the
  `wl_egl_window` to 2×2. The thread keeps rendering, and mpv's video output
  keeps its pace with almost no GPU work, so the sound and the position
  continue.
- When a stage mounts again, the window makes a new `wl_subsurface` on its
  current surface, and the thread goes back to the box size.

*Pin and Unpin.* The re-dock makes a new window surface on the same
connection. The video surface, the EGL objects, and mpv's render context stay;
only the `wl_subsurface` is made again on the new window surface. The run does
not notice. pinwin slides the panel by cropping the panel surface with its own
`wp_viewport`, and a crop does not cut a child surface, so the video surface is
unmapped while the panel is not fully shown, and mapped again when it is.
`pinwin::embed::Host::cropped` is the source of that fact: it reads an atomic
the panel thread publishes, so it sends nothing and waits for nothing. The
window reads it in the geometry step of each redraw, and
`Host::on_crop_change` wakes the event loop at each change, because the window
does not redraw while pinwin crops the panel.

### D10. The window takes per-pixel alpha; the backend is the renderer's own

The window's renderer keeps its stock backend choice (Vulkan on Linux). The
route asks no backend of it, because mpv no longer draws into the window's
device.

- The renderer is made with `RendererOptions::alpha_mode` set to
  pre-multiplied alpha. The rest of the window paints opaque, as now; only the
  stage box is transparent (D11).
- The window is made transparent (`WindowAttributes::with_transparent`), so
  winit sets no opaque region on its surface. With a full opaque region, the
  compositor does not blend the box (it shows black) and treats the video
  surface under it as covered, so it does not draw it and sends it no frame
  callbacks (live test).
- The route is offered only when the window surface's capabilities include
  pre-multiplied alpha. Where they do not, the setting has no effect and the
  video plays in mpv's own window.
- The GL-first adapter pick, and the patches that made wgpu's GL backend work
  on NVIDIA's EGL on Wayland, served only the texture path that this design
  replaces. They go with it: the vendored `wgpu_context`,
  `anyrender_vello_gpu`, and `wgpu-hal`, and their `[patch.crates-io]` lines.

*Alternatives rejected:*

- mpv renders into a texture that the window's renderer samples (the first
  form of this design). The window redraws its whole picture for every video
  frame, mpv shares one GL context with wgpu and has to be guarded from wgpu's
  GL state, and hardware frames have to be copied back. The user rejects this:
  the window must show real playback, not a projection of it.
- The video surface above the window. The stage overlay would then be under
  the video, and the overlay would have to move off the stage.
- GL into a dmabuf imported into Vulkan, and software rendering with an upload
  per frame: both are still projections into the window's picture.

### D11. The stage widget

`crates/mbv-gui/src/window/components/queue_playback_panel/video_stage.rs`
holds `VideoWidget: blitz_dom::Widget`:

- `paint` paints the box for the frame it paints, and what it paints depends on
  whether the route shows the video (`VideoRoute::video_shown`: the video
  surface is mapped on the current window). While the video shows, the box is
  transparent: a layer with `Compose::DestOut` and an opaque fill of the box
  keeps the destination times one minus the fill's alpha, so only the box is
  cleared. (`Compose::Copy` with a transparent fill replaces the destination
  wherever the layer reaches, and vello_gpu's layer reaches past the box: it
  cleared what the window painted before the stage; live test.) What the window
  paints after it, the stage overlay, composes over the transparent box and so
  over the video. While the video does not show, nothing is under the box, so
  the paint fills it opaque black, with no layer and nothing taken out: a
  cleared box there is a hole with the desktop behind it (live test 2026-12-13).
  The surface is unmapped while the stage is not mounted and while the panel is
  cropped, which is what pinwin does during a width tween. The paint also marks
  the stage mounted.
- The redraw's step runs before the shell's paint, so the box paints the fact of
  the step that redraw took. Blitz runs `paint` on every widget of every redraw
  (`blitz_paint::paint_scene` builds each widget's `Scene` for that paint and
  keeps none), so a change of the fact needs no redraw request of its own.
- The box takes its height from the video's aspect ratio through CSS
  (`aspect-ratio` on the `object`, from `VideoStage`, 16:9 before the first
  report). Blitz lays an `object` out as an ordinary block, never as a replaced
  element, so it never asks a widget's `intrinsic_sizes`.
- `handle_event` forwards pointer moves and left presses to the route worker,
  in the video buffer's pixel space, so mpv's OSD hit tests line up.
- The widget's drop marks the stage unmounted.

*The geometry follows the box in the same frame.* Before each redraw, the
window resolves the layout (the shell's own resolve in the redraw then finds
nothing to do) and reads the stage box's rectangle
(`BaseDocument::get_client_bounding_rect` on the `object`'s node). Then:

- A moved box moves the subsurface (`set_position`). The position is state of
  the window surface, so it takes effect with the window's present in that same
  redraw.
- A resized box puts the subsurface in sync mode, and the window sets the
  viewport's destination in surface coordinates and commits the video surface.
  The render thread takes the buffer in physical pixels, resizes the
  `wl_egl_window`, draws the current frame (also when paused), and swaps. In
  sync mode the compositor holds the video surface's commit until the window's
  next commit, so the destination reaches the compositor in the same frame as
  the box, and the buffer the surface holds then scales to it. The window waits
  for no frame. When a redraw finds the size unchanged, the subsurface goes back
  to desync mode. A drag sends one size per redraw. So the thread folds every
  command already waiting in its queue into one act, and draws only the size
  the batch ends at (commit 1e183de70, live test 2026-12-13). A draw per queued
  size would draw stale sizes and delay the frame at the final one.

`ArtStage` paints the widget in the media box in place of `ArtImage` while the
route's core has video (`dwidth` > 0). The compact strip and the rail keep
`ArtImage`.

### D12. The on-hover overlay

While the stage paints video, `ArtStage` sets a `data-video` attribute on the
stage, and `assets/app.css` hides the top layer (chips and badge) and the
bottom layer (scrim and controls) unless the stage is hovered or the
playback is paused. It is the same mechanism `data-auto-hide` uses today, with
the top layer included. The auto-hide choice in the core is not touched.

### D13. The setting

`video_in_window: bool` in `mbv-config` (`types_paths.rs`, `parse/mpv.rs`,
`save.rs`), default `false`. `SettingKey::VideoInWindow`, wire name
`videoInWindow`, label "Video in window", appended to the Mpv section in
`mbv-ui-model` (`settings.rs`, `settings/presentation.rs`). The core's toggle
in `dispatch/settings.rs` flips it and re-evaluates the offer (D7). The Owner
does not read it: the Owner routes only on an offer.

### D16. One GUI window: the Owner decides

The Owner is the one process every launch reaches, with Stay-alive on or off,
so it keeps the rule. A GUI Client marks itself with the
`single-gui-window` capability in its hello. When a GUI Client is attached and
a second one greets, the Owner refuses the second with
`DisconnectReason::GuiWindowAlreadyOpen` (`events.rs`), sends the attached window a
focus request with the second hello's activation token, and the second window
quits with no toast and no error (it shows nothing). This covers two launches
that race past the launch check (D17).

*Alternative rejected:* a lock file in the GUI. It does not see a window that
another build or a stale process holds, and it needs its own cleanup. The
Owner already knows every attached Client.

### D17. The launch check before the window

`main` runs the check right after the Owner-action flag branch and before
`reject_bitmap_emoji_font`, the applog, and the event loop:

1. Read `XDG_ACTIVATION_TOKEN` and remove it from the environment (with the
   same safety comment as the other early `set_var` calls), so no child
   inherits it.
2. Connect as an `OwnerAction`-role request (the existing handshake) and send
   `CtrlCmd::FocusGuiWindow { activation_token, pin }`, where `pin` is true for
   `mbv --pin`.
3. On `CtrlEvent::GuiWindowFocused`, exit 0. On `CtrlEvent::NoGuiWindow`, a
   connect failure (no Owner), or an Owner without `single-gui-window`, put
   the token back in the environment and continue the normal startup, so
   winit applies it to the new window.

The request uses a short read timeout (1 s), so a hung Owner does not hold
the launch; a timeout continues the startup.

### D18. The Owner's focus request

`CtrlEvent::FocusWindow { activation_token: Option<String> }` goes only to
the attached GUI Client. `FocusGuiWindow { pin: true }` sends
`SetPinnedWindow { pinned: true }` first when the window is not pinned (the
existing pin path), then `FocusWindow`. `OwnerAction::Open` with a GUI Client
attached sends `FocusWindow { activation_token: None }` and starts no program
(the `pin-swap` delta); with none attached it starts `mbv` as before.

### D19. The window comes forward in place

The core thread forwards `FocusWindow` as `WindowEvent::FocusWindow`. The
window:

- **Pinned:** shows the panel through the existing toggle path when
  `PanelVisibility` is hidden; a shown panel does nothing. A layer-shell
  surface takes no activation.
- **Unpinned with a token:** `crates/mbv-gui/src/window/activate.rs` makes a
  `wayland_client::backend::Backend::from_foreign_display` over the window's
  raw display handle (`winit::raw_window_handle`), binds `xdg_activation_v1`
  on its own event queue, and calls `activate(token, surface)` with the
  window's `wl_surface` from its raw window handle, then a roundtrip. The
  binding lives only for that call. The window is not re-created, so the
  video route and every window state continue.
- **Unpinned with no token:** `Window::request_user_attention(Some(Informational))`.
- A failed bind (no `xdg_activation_v1` global) logs one warning and falls
  back to the attention request.

The choice is `activate::step`, a pure function over the three facts the window
holds: pinned, panel hidden, and the token. The global is deliberately not a
fourth: nothing but the bind can answer whether the compositor has
`xdg_activation_v1`, and the bind is the activation itself, so its failure is
what takes the attention request. A caller that passed an assumed global would
be naming a fact it does not have.

*Alternative rejected:* re-create the window with the token through the
Pin/Unpin re-dock. It works through winit alone, but it flickers and can move
the window to another workspace. The user chose activation in place.

*Verified in pinwin 0.5.2* (the locked tag `v0.5.2`, checkout `0259b95`,
2026-12-12): the bind and its `activate` request pass through unchanged.
`ClientRegistry::handle_bind` (`src/proxy/registry.rs:154`) sets handlers only
on the interfaces it intercepts — the synthetic decoration manager, `xdg_wm_base`,
and the decoration, viewporter, fractional-scale, `wl_shm`, dmabuf, syncobj,
seat, and output binds — and forwards every other bind unchanged with
`registry.send_bind(name, id)` at its tail (`src/proxy/registry.rs:236`);
`xdg_activation_v1` is none of them, so its bind goes through with no handler
set and requests on the bound object reach the compositor. The `activate`
request carries the app's own `wl_surface` id, valid upstream because the
window's surfaces forward (the pass-through path in
`src/proxy/routing/xdg_surface.rs` `forward`, reached from `src/proxy/routing.rs`).
pinwin is not changed.

### D14. Dependencies

| Crate | Version | Features | Where | Why this version |
|---|---|---|---|---|
| `libmpv2` | `=7.0.1` | default (`render`) | `mbv-gui` | Latest stable (crates.io, checked 2026-12-12). Its `RenderParam` has `WaylandDisplay`. It brings `libmpv2-sys` 4.0.1 and links the system libmpv (mpv 0.42.0 here). |
| `khronos-egl` | `=6.0.0` | `dynamic` | `mbv-gui` | Latest stable (crates.io, checked 2026-12-13), the version the lock holds now. The render thread's EGL display, context, and window surface (D9). |
| `wayland-egl` | `=0.32.11` | default | `mbv-gui` | Latest stable (crates.io, checked 2026-12-13); it builds on the `wayland-backend` 0.3 and `wayland-sys` 0.31 the lock holds. The `wl_egl_window` on the video surface (D9). |
| `wayland-client` | `=0.31.15` | default | `mbv-gui` | Latest stable (checked 2026-12-12), the version winit locks. `wayland-backend` 0.3.17 already has `client_system` on, which `from_foreign_display` needs. |
| `wayland-protocols` | `=0.32.13` | `client`, `staging` | `mbv-gui` | Latest stable (checked 2026-12-12), the version winit locks. `staging` holds `xdg_activation_v1`; the stable set holds `wp_viewporter`. |
| `wgpu` | `=30.0.2` | default | `mbv-gui` | The version `wgpu_context` 0.11.0 builds with, so the renderer's `Instance`, `Adapter` and `Surface` are one copy: the route reads the window surface's alpha modes with them (D10). |

No other dependency is added. `winit::raw_window_handle` gives the display
and the window surface. The direct `glow` dependency, and the vendored
`wgpu_context`, `anyrender_vello_gpu`, and `wgpu-hal` with their
`[patch.crates-io]` lines, go (D10); `wgpu` stays for the alpha capability
read of D10.

### D15. Packaging and docs

- The `mbv-gui` Debian `depends` adds `libmpv2`.
- A new ADR (next number in `docs/adr/`) records that the GUI process may
  load libmpv to host a run on the route, and that the Owner process still
  never does. ADR 0032 gets an amendment line for the route exception.
- `CONTEXT.md` adds `### Window video route` under the playback terms, with
  *Avoid*: inline player, embedded output, GUI output, video output.
- `docs/architecture/gui-client.md` gets a section for the route, the render
  path, and the widget.
- `docs/invariants/22-mpv-child-never-outlives-the-owner.md` gets a note that
  a route core lives in the GUI process and ends with its run.

## Risks / Trade-offs

- [The window surface gets no pre-multiplied alpha] → The renderer falls
  back to another alpha mode with no error. The route reads the same fact the
  renderer decides on (whether the adapter's capabilities for a surface on the
  window include pre-multiplied alpha), and offers itself only then; otherwise
  the video plays in mpv's own window.
- [The video and the box move a frame apart] → A move is window-surface
  state and goes with the window's present. A resize uses sync mode, so the
  destination and the box reach the compositor together (D11); the buffer may
  be one frame behind, and it scales to the box meanwhile.
- [pinwin's slide crops the panel but not the video] → The video surface is
  unmapped while the panel is not fully shown (D9).
- [An unmapped video surface stops mpv's swaps] → The swap interval is 0
  for the thread's whole life (D9), so a swap never waits for a frame
  callback.
- [A libmpv fault ends the GUI window] → Accepted (the new ADR). The Owner
  ends the run as a stop with the position kept, and the queue and the other
  Clients stay up.
- [A re-dock gives the window a new surface] → Only the `wl_subsurface` is
  made again; the video surface, the EGL objects, and the render context stay
  (D9). The run does not end.
- [mpv's render thread falls behind] → It is its own thread, and the window's
  main thread never waits for a frame.
- [The user's `mpv.conf` sets options that conflict with the route] → D3
  sets `vo=libmpv` again after init. Other user options apply as they do to a
  child.
- [A compositor refuses the activation token] → The window stays where it
  is and no second window opens; the rule (one window) still holds. The
  compositor decides focus on Wayland.
- [A launch check times out while the Owner is busy] → The launch continues
  and opens its window; the Owner's hello refusal (D16) still closes it if a
  window is attached.
- [`requires_owner` on the new commands] → The commands are rejected by a
  peer with no Owner role, as other Owner commands are.

## Migration Plan

- No data migration. A configuration with no `video_in_window` key reads as
  off, and nothing changes until the user turns it on.
- The renderer keeps its stock backend. Rollback for the route is the
  setting.
- An older GUI does not advertise the capability, and an older Owner does not
  either. Each side sends nothing to a peer without it. An older Owner lets a
  second window attach, as before.

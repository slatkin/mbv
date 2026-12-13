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
- **The GUI renderer picks no backend.** `anyrender_vello_gpu` 0.12.1 builds
  `wgpu_context` 0.11.0, which calls `wgpu::Backends::from_env()`. With no
  `WGPU_BACKEND`, the vendored `wgpu_context` (D10) picks the GL adapter first
  and falls back to another backend when no GL adapter can present to the
  window, so wgpu 30.0.2's Vulkan on Linux is the fallback there. The lock builds
  wgpu 30.0.2 with its `gles` feature on. vello_gpu is the GL-class renderer
  (it has no compute shaders and ships a WebGL backend).
- **Blitz has a custom widget.** `blitz-dom` 0.3.0-beta.6 (feature
  `custom-widget`, on through `dioxus-native` 0.8.0-alpha.4) defines `Widget`:
  `can_create_surfaces` gets a render context that downcasts to
  `wgpu_context::DeviceHandle`, `paint` returns a `Scene` that can paint a
  registered texture, `requires_redraw` asks for repaint, `handle_event` gets
  pointer events, and `intrinsic_sizes` gives an aspect ratio. Dioxus attaches
  a widget as `object { data: CustomWidgetAttr::new(widget) }`.
  `VelloGpuWindowRenderer::try_register_custom_resource` takes a
  `wgpu::Texture` or `wgpu::TextureView`.
- **wgpu exposes the GL context.** wgpu 30.0.2 re-exports `wgpu::hal`.
  `wgpu_hal::gles::Adapter::adapter_context()` gives the EGL
  `AdapterContext`: `lock()` makes the context current and derefs to
  `glow::Context` (glow 0.17.0), and `egl_instance()` gives
  `get_proc_address`. `wgpu_hal::gles::Device::texture_from_raw` wraps a GL
  texture name, and `wgpu::Device::create_texture_from_hal` turns it into a
  `wgpu::Texture`.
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
  `script-opts-append=osc-visibility=never`, and `terminal=no`. After
  `mpv_initialize` it sets `vo=libmpv` again as a property, because a user
  `mpv.conf` in the config directory loads at init and can name another `vo`.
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
`video_route/`) holds the `VideoRoute`. The root provides it as a context
next to the other root contexts. The Pin/Unpin re-dock keeps the
`VirtualDom` and so keeps the route. The route holds:

- the current core (`libmpv2::Mpv`) and a route worker thread that runs the
  core's event loop (shutdown, `dwidth` and `dheight`) and sends pointer
  commands (`mouse`, `keydown MBTN_LEFT`, `keyup MBTN_LEFT`). Only this thread
  calls the normal libmpv API.
- the render context, its GL framebuffer and texture, the `wgpu::Texture` that
  wraps it, and the target size. Only the main thread touches these (D9).
- the video aspect ratio, from `dwidth` and `dheight`.
- whether a stage widget is mounted.

The window tells the core it is available (`set_window_video_route_offer(true)`)
once the renderer is active on the GL backend (D10), and `false` when the
window closes.

### D9. Frames render on the main thread, into a texture vello samples

- libmpv's update callback sends a `VideoFrameEvent` embedder event through
  the shell proxy. `proxy_wake_up` handles it on the main thread.
- The handler locks the `AdapterContext` (the context is current), calls
  `mpv_render_context_update`, and when a new frame is due calls
  `mpv_render_context_render` into the route's framebuffer with
  `BLOCK_FOR_TARGET_TIME = 0`, so the main thread never waits for a frame's
  display time. It then binds framebuffer 0 again.
- When a stage widget is mounted, it requests a redraw. When none is mounted,
  it renders with `SKIP_RENDERING = 1`: mpv's video output keeps its pace and
  the GPU does no work, so the audio and the position continue (the "plays on
  without the stage" requirement).
- The texture is sized to the stage's physical pixels (the widget's `paint`
  gets the width, the height, and the scale). mpv scales with its own scalers,
  and vello samples the texture 1:1. A size change re-creates the texture on
  the next frame.
- The render context is made with `MPV_RENDER_API_TYPE_OPENGL`, the EGL
  `get_proc_address`, `FLIP_Y` set as the texture's orientation needs, and
  `WL_DISPLAY` from the window's raw display handle
  (`winit::raw_window_handle`), so VA-API hardware decode works.

### D10. The GUI renders on wgpu's GL backend

The renderer prefers wgpu's GL backend, and never demands it. The vendored
`wgpu_context` picks the adapter GL-first when neither `WGPU_BACKEND` nor
`WGPU_ADAPTER_NAME` is set, and falls back to any other backend when no GL
adapter can present to the window surface — on a display whose EGL driver
reports no natively renderable window config (NVIDIA's proprietary EGL on
Wayland is one), wgpu-hal marks the GL adapter unpresentable, and a GL-only
request fails with `RequestAdapterError(NotFound {
incompatible_surface_backends: GL })`, which panicked the process before the
window showed. The fallback never sets `force_fallback_adapter`, so a CPU
(software) adapter is never picked, and every candidate is filtered by surface
compatibility. A user-set `WGPU_BACKEND` or `WGPU_ADAPTER_NAME` is honored
exactly. The route is offered only when the active adapter's backend is
`wgpu::Backend::Gl`, so on a machine where GL cannot present (the app then
runs on e.g. Vulkan, still hardware) the mpv window stays in use instead of
the stage.

The pinned stack cannot do this on its own, so two of its crates ship vendored
under `[patch.crates-io]`, at exactly the versions the stack pins:

- **The bug.** `wgpu_context` 0.11.0 builds its wgpu `Instance` with
  `display: None`. `wgpu-hal`'s gles backend takes its EGL platform from that
  display handle alone (`InstanceDescriptor::display`), so a GL instance built
  without one falls to the surfaceless platform, and configuring a Wayland
  surface on it fails: adapter selection reports
  `RequestAdapterError(NotFound { incompatible_surface_backends: GL })` and the
  process panics before the window shows.
- **The hook.** wgpu 30 carries `InstanceDescriptor::display`, and
  `anyrender`'s `WindowHandle` is `HasWindowHandle + HasDisplayHandle`, so the
  display handle is available before `create_surface`.
- **The patch.** `vendor/wgpu_context` builds the `Instance` lazily, on the
  first `create_surface`, with that window's display handle, and with none when
  an offscreen renderer reaches the instance first. It keeps one instance per
  context and adds the `instance()` accessor. It also replaces the adapter pick
  in `DeviceHandle::new_from_compatible_surface` with the GL-first,
  hardware-only fallback described above. `vendor/anyrender_vello_gpu`
  reads the instance through that accessor instead of the field the patch makes
  private, and is otherwise unchanged. Both keep their published versions, so
  the swap is a drop-in, and each crate carries a header naming the upstream
  bug and the upstream fix. The patches belong upstream in
  `dioxuslabs/anyrender`, which publishes both crates.
- **The wgpu-hal bug.** Even with a presentable GL adapter, wgpu-hal's gles
  backend fails on NVIDIA's EGL: it requests a desktop GL 3.3 core context and
  NVIDIA grants exactly 3.3, which has no compute shaders (4.3+), so vello_gpu's
  compute pipelines fail device creation (`Device(Lost)`); and on Wayland it
  only treats configs with `NATIVE_RENDERABLE=TRUE` as presentable, which
  NVIDIA never reports even though it renders to window surfaces fine (verified
  with a direct EGL probe: window surface + `eglMakeCurrent` + `eglSwapBuffers`
  all succeed).
- **The wgpu-hal patch.** `vendor/wgpu-hal` keeps version 30.0.2 and makes two
  changes in `src/gles/egl.rs`: accept the `WINDOW_BIT` "presentation" tier as
  presentable on desktop Linux too, and request a 4.6 core context before 3.3
  (falling back as before). The patch belongs upstream in `gfx-rs/wgpu`.
  `vendor/` and the `[patch.crates-io]` lines go once published releases carry
  the fixes.

*Alternatives rejected:* GL into a dmabuf imported into Vulkan (a large amount
of unsafe EGL and Vulkan interop code for the same result); software rendering
with an upload per frame (about 500 MB/s of copies at 1080p60, and CPU
scaling).

### D11. The stage widget

`crates/mbv-gui/src/window/components/queue_playback_panel/video_stage.rs`
holds `VideoWidget: blitz_dom::Widget`:

- `can_create_surfaces` gets the route's `wgpu::Texture` and registers its
  view. `destroy_surfaces` drops the registration only; it never stops the
  run.
- `paint` reports the target size to the route and paints the registered
  resource over the box.
- `requires_redraw` is false. Redraws come from D9.
- `intrinsic_sizes` returns the video's aspect ratio, so the stage takes its
  height from the video as it does from artwork.
- `handle_event` forwards pointer moves and left presses to the route worker,
  in the texture's pixel space, so mpv's OSD hit tests line up.
- `connected` and `disconnected` mark the route's mounted flag.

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
| `libmpv2` | `=7.0.1` | default (`render`) | `mbv-gui` | Latest stable (crates.io, checked 2026-12-12). Its `RenderParam` has `WaylandDisplay`, `BlockForTargetTime`, and `SkipRendering`. It brings `libmpv2-sys` 4.0.1 and links the system libmpv (mpv 0.42.0 here). |
| `wgpu` | `=30.0.2` | `gles` | `mbv-gui` | Not the latest (31.0.1): it must be the wgpu that `anyrender_vello_gpu` 0.12.1 and `wgpu_context` 0.11.0 build, so `DeviceHandle`'s types are this crate's types. |
| `glow` | `=0.17.0` | default | `mbv-gui` | Not the latest (0.18.0): it must be the glow that `wgpu-hal` 30.0.2 derefs `AdapterContextLock` to. |
| `wayland-client` | `=0.31.15` | default | `mbv-gui` | Latest stable (checked 2026-12-12), the version winit locks. `wayland-backend` 0.3.17 already has `client_system` on, which `from_foreign_display` needs. |
| `wayland-protocols` | `=0.32.13` | `client`, `staging` | `mbv-gui` | Latest stable (checked 2026-12-12), the version winit locks. `staging` holds `xdg_activation_v1`. |
| `wgpu_context` | `=0.11.0`, vendored | default | `vendor/wgpu_context`, swapped in by `[patch.crates-io]` | Exactly the version `anyrender_vello_gpu` 0.12.1 requires, kept so the patch is a drop-in (D10). Replaces the registry copy; no `mbv-*` crate names it. |
| `anyrender_vello_gpu` | `=0.12.1`, vendored | default | `vendor/anyrender_vello_gpu`, swapped in by `[patch.crates-io]` | Exactly the version `dioxus-native` 0.8.0-alpha.4 requires, kept for the same reason. Its one change is the instance accessor (D10). |
| `wgpu-hal` | `=30.0.2`, vendored | default | `vendor/wgpu-hal`, swapped in by `[patch.crates-io]` | Exactly the version `wgpu`/`wgpu-core` 30.0.2 require, kept so the patch is a drop-in (D10). Its two changes are the presentable `WINDOW_BIT` tier and the 4.6-first GL context request. Replaces the registry copy; no `mbv-*` crate names it. |

No other dependency is added. `winit::raw_window_handle` gives the display
handle. The pins move only with the Blitz stack (ADR 0039); the vendored
crates move with it, and `vendor/` goes once published releases carry the
patches.

### D15. Packaging and docs

- The `mbv-gui` Debian `depends` adds `libmpv2`.
- A new ADR (next number in `docs/adr/`) records that the GUI process may
  load libmpv to host a run on the route, and that the Owner process still
  never does. ADR 0032 and ADR 0039 get an amendment line each (the route
  exception, and the GL backend).
- `CONTEXT.md` adds `### Window video route` under the playback terms, with
  *Avoid*: inline player, embedded output, GUI output, video output.
- `docs/architecture/gui-client.md` gets a section for the route, the render
  path, and the widget.
- `docs/invariants/22-mpv-child-never-outlives-the-owner.md` gets a note that
  a route core lives in the GUI process and ends with its run.

## Risks / Trade-offs

- [vello_gpu on wgpu's GL backend draws something wrong that Vulkan drew
  right] → The user checks the window with the change before merge. If GL
  fails, `WGPU_BACKEND=vulkan` restores the old renderer, and the route then
  stays off by D10.
- [mpv's GL calls leave state that wgpu's GL backend does not expect] → The
  render step binds framebuffer 0 after mpv renders, and wgpu-hal's GL backend
  sets the state it needs per pass. The render step runs only between wgpu
  submissions, on the same thread.
- [A libmpv fault ends the GUI window] → Accepted (the new ADR). The Owner
  ends the run as a stop with the position kept, and the queue and the other
  Clients stay up.
- [A re-dock gives the window a new wgpu device] → The renderer reuses a
  compatible device for the new surface (`find_compatible_device_handle`). If
  the device differs, the route frees and re-creates the render context and
  its texture on the next frame, and sets the `vid` property to its current
  value so mpv starts its video output again. The run does not end.
- [The main thread spends time on each video frame] → The render does not
  block on the display time (D9), and with no stage mounted it skips the GPU
  work.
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
- The renderer runs on GL wherever GL can present to the window, and on
  another hardware backend (Vulkan on Linux) where it cannot; a CPU adapter
  is never requested. Rollback for the backend is `WGPU_BACKEND=vulkan` in
  the environment. Rollback for the route is the setting.
- An older GUI does not advertise the capability, and an older Owner does not
  either. Each side sends nothing to a peer without it. An older Owner lets a
  second window attach, as before.

# Tasks

A unit does not need to leave the workspace building when its task says so;
the next unit expects that state. `make checks` and `make test` stay the
gates of the whole change.

## 1. Decision records and terms

- [x] 1.1 Write ADR 0050 "The GUI Window Can Host a Video Playback Run" in `docs/adr/` (read `docs/adr/README.md` first): the decision of design D1, D2, D10, the rejected options from the design, and the consequences (libmpv in the GUI process, the Owner never loads it, a libmpv fault ends the window and the run ends as a stop). Add the amendment lines to ADR 0032 (the route exception) and ADR 0039 (wgpu on the GL backend). Verify: `make docs-links` passes.
- [x] 1.2 Add `### Window video route` to `CONTEXT.md` beside the *Playback output* term, with its *Avoid* line (design D15), and add a note to `docs/invariants/22-mpv-child-never-outlives-the-owner.md` that a route core lives in the GUI process and ends with its run. Verify: `make docs-links` passes.

## 2. The setting

- [x] 2.1 Add `video_in_window: bool` (default `false`) to `mbv-config`: `types_paths.rs`, `parse/mpv.rs`, `parse.rs`, and `save.rs`, as `show_audio_window` does (design D13). Extend the existing mpv parse and save round-trip test with the key. Verify: `make test PKG=mbv-config`.
- [x] 2.2 Add `SettingKey::VideoInWindow` (wire name `videoInWindow`, label "Video in window", toggle kind) at the end of the Mpv section in `crates/mbv-ui-model/src/settings.rs` and `settings/presentation.rs`, and the toggle arm in `crates/mbv-client-core/src/app/dispatch/settings.rs`. Extend the existing wire-name round-trip table with the key. Verify: `make test PKG=mbv-ui-model` and `make checks PKG=mbv-client-core`.

## 3. The ctrl vocabulary

- [x] 3.1 Add `CTRL_CAP_WINDOW_VIDEO_ROUTE` and the four `CtrlCmd` variants and the one `CtrlEvent` variant of design D6 in `crates/mbv-ctrl` (`protocol.rs`, `lib.rs`, `commands.rs`, `events.rs`), with pinned wire tags and the `requires_owner` and `mutates_owner_queue` arms (recipe steps 1 and 2). Verify: `make checks PKG=mbv-ctrl`.
- [x] 3.2 Add the handshake case (local Owner advertises, packaged does not) to `crates/mbv-ctrl/tests/ctrl/handshake.rs` and the pinned-tag and round-trip cases to `tests/ctrl/wire.rs`, then add the fixtures in `protocol/ctrl/v10/` and bless the schemas (recipe steps 3, 4, 8). Verify: `make test PKG=mbv-ctrl`.

## 4. The Owner's run host

- [x] 4.1 Replace `Option<Child>` with `RunHost::Child(Child) | RunHost::Window` in `crates/mbv-player/src/mpv_session.rs` and `mpv_session/spawn.rs` (`Started` becomes `(RunHost, UnixStream)`), and make `IpcSession` report `MpvEvent::Shutdown` for an unrequested peer close of a `Window` host (design D4). Add one test in `mpv_session/ipc` tests: a `Window` session whose peer closes with no quit yields `Shutdown`; the existing child test keeps `Failed(ProcessExited)`. Verify: `make test PKG=mbv-player`.
- [x] 4.2 Add the `WindowRoute` value and the route `StartFn` to `crates/mbv-player` (design D3, D5): it sends the core request with the run counter, the socket path, and the `spawn_args` list, waits for the reply within `CONNECT_ATTEMPTS` × `CONNECT_INTERVAL`, drops a reply for another run, fails with `MpvError::Spawn("window video route: …")` on a failed reply, a timeout, or a withdrawal, and connects with the existing retry. Inject the reply and a zero budget in tests (no sleeps). Tests: a ready reply connects over a socket pair; a failed reply fails the start with the route named. Verify: `make test PKG=mbv-player`.
- [x] 4.3 In `start_session` (`runtime.rs`) pick the route `StartFn` when a route is held and the item is not audio, and the child spawner otherwise (design D5). Also gate the pre-warm path in `submit.rs`: a run that would take the route must not consume `pre_warmed_mpv` (`run_player_thread` uses it without reaching `start_session`) — drop the pre-warmed child instead. Test with stub start functions: a video item with a route starts no child; an audio item with a route starts a child; a video item with a route and a pre-warmed session waiting still takes the route and drops the pre-warmed child. Verify: `make test PKG=mbv-player`.

## 5. The Owner's ctrl handling

- [x] 5.1 Handle `WindowVideoRouteOffer` and `WindowVideoRouteWithdraw` in `crates/mbv-daemon/src/control.rs`: set and clear the Player's route with the client id, the latest offer replacing the holder; clear the route when the holder's ctrl connection closes (`ctrl.rs`); advertise the capability in `DaemonHelloCaps` for `DaemonRole::Local` only (`core_ctrl_spawn.rs`). Tests: an offer then a disconnect leaves no route; a second offer replaces the first. Verify: `make test PKG=mbv-daemon`.
- [x] 5.2 Send `WindowVideoCoreRequest` only to the holder's client, and route `WindowVideoCoreReady` and `WindowVideoCoreFailed` from that client to the waiting route `StartFn` (design D6). Test: a request reaches only the holder and the ready reply reaches the waiting start. Verify: `make test PKG=mbv-daemon` and `make test PKG=mbvd`.

## 6. The Client core

- [x] 6.1 Add the Client side in `crates/mbv-remote-player` (send the four commands; decode the event to `PlayerEvent::WindowVideoCoreRequest`) and advertise the capability in the GUI's hello only (recipe step 6). Verify: `make checks PKG=mbv-remote-player`.
- [x] 6.2 Add `App::set_window_video_route_offer`, the dispatch arm that stores the request, `App::take_window_video_core_request`, and `App::reply_window_video_core` in `crates/mbv-client-core` (design D7); re-evaluate the offer on the setting toggle and on reconnect. Tests in the crate's `tests/` binary: available and setting on sends one offer; the setting turned off sends one withdraw; a peer without the capability gets nothing. Verify: `make test PKG=mbv-client-core`.

## 7. The GUI backend and dependencies

- [x] 7.1 Add `libmpv2 = "=7.0.1"`, `wgpu = { version = "=30.0.2", features = ["gles"] }`, and `glow = "=0.17.0"` to `crates/mbv-gui/Cargo.toml` (design D14), and `libmpv2` to the Debian `depends` line. Verify: `make checks PKG=mbv-gui` and `Cargo.lock` holds one `wgpu` 30.0.2 and one `glow` 0.17.0 for the GUI.
- [x] 7.2 Make the vendored `wgpu_context` pick the adapter GL-first and fall back to another backend when no GL adapter can present to the surface, never requesting a CPU fallback adapter, and drop the `WGPU_BACKEND=gl` forcing from `crates/mbv-gui/src/main.rs`; vendor `wgpu-hal` 30.0.2 so gles treats a `WINDOW_BIT` config as presentable on Linux and requests a GL 4.6 context before 3.3, so GL actually works on NVIDIA EGL/Wayland (design D10). Verify: `make checks PKG=mbv-gui`, and `make dev-release` starts the window on the GL backend with no `WGPU_BACKEND` set.

## 8. The window's route

- [x] 8.1 Add `crates/mbv-gui/src/window/video_route.rs` with the `VideoRoute` root context and its worker thread (design D8): create a core from a request (option conversion of design D3, the added options, `vo=libmpv` again after init), observe `dwidth` and `dheight`, end the core on its shutdown, and forward pointer commands. Put the option conversion in a pure function and test it: `--name=value`, `--no-name`, and the added options. Verify: `make test PKG=mbv-gui`.
- [x] 8.2 Add the GL render path (design D9): the render context with the OpenGL API, the EGL `get_proc_address`, and the Wayland display; the framebuffer and texture sized to the target; the wrap through `texture_from_raw` and `create_texture_from_hal`; the free of the render context before the core ends; the re-create on a changed device. The render context reply sends `ready` or `failed` through `CoreLink`. Verify: `make checks PKG=mbv-gui`.
- [x] 8.3 Add `VideoFrameEvent` to the embedder events in `crates/mbv-gui/src/window/launch.rs` `proxy_wake_up`: lock the adapter context, update and render with `BLOCK_FOR_TARGET_TIME = 0`, bind framebuffer 0, and request a redraw when a widget is mounted, else render with `SKIP_RENDERING` (design D9). Verify: `make checks PKG=mbv-gui`.
- [x] 8.4 Push the core's window video core request to the window as a window event from the GUI core thread (`core_thread.rs`), and report route availability (`set_window_video_route_offer`) when the renderer is active on `wgpu::Backend::Gl`, and `false` at window close (design D7, D8, D10). Test with the GUI core fixtures: a stored request reaches the window channel once. Verify: `make test PKG=mbv-gui`.

## 9. The stage

- [x] 9.1 Add `VideoWidget` in `crates/mbv-gui/src/window/components/queue_playback_panel/video_stage.rs` (design D11) and paint it in `ArtStage`'s media box while the route has video, keeping `ArtImage` in the compact strip and the rail. Extend the existing stage paint test: with a video fixture the media box holds the widget's `object`, and the compact strip still holds the still. Verify: `make test PKG=mbv-gui`.
- [x] 9.2 Add the `data-video` attribute and its CSS in `assets/app.css` so the top and bottom layers show only on hover or pause (design D12), and regenerate `assets/app.generated.css`. Extend the existing auto-hide paint test with one case: video with auto-hide off sets `data-video`. Verify: `make test PKG=mbv-gui`.
- [x] 9.3 Add the route section to `docs/architecture/gui-client.md`: the root-scope route, the render path, the widget, the overlay, and the GL backend. Verify: `make docs-links`.

## 10. One GUI window: ctrl and Owner

- [x] 10.1 Add `CTRL_CAP_SINGLE_GUI_WINDOW = "single-gui-window"`, `CtrlCmd::FocusGuiWindow { activation_token: Option<String>, pin: bool }` (admitted on an `OwnerAction`-role connection), `CtrlEvent::GuiWindowFocused`, `CtrlEvent::NoGuiWindow`, `CtrlEvent::FocusWindow { activation_token: Option<String> }`, `DisconnectReason::GuiWindowAlreadyOpen`, and an `activation_token` hello field with `#[serde(default)]` in `crates/mbv-ctrl` (design D16 to D18, recipe steps 1 to 4 and 8), with handshake, wire, and fixture cases. Verify: `make test PKG=mbv-ctrl`.
- [x] 10.2 In `crates/mbv-daemon`, refuse a second Client that advertises `single-gui-window` while one is attached, with `GuiWindowAlreadyOpen`, and send the attached one `FocusWindow` with the refused hello's token (design D16); answer `FocusGuiWindow` with `GuiWindowFocused` after `SetPinnedWindow` (when `pin` and unpinned) and `FocusWindow`, or `NoGuiWindow` (design D18); make `OwnerAction::Open` send `FocusWindow` and start nothing while a GUI Client is attached (`event_loop/owner_action.rs`); advertise the capability for `DaemonRole::Local` only. Tests: a second GUI hello is refused and the first gets `FocusWindow`; `FocusGuiWindow` with none attached replies `NoGuiWindow`; Open with a GUI attached starts no launch. Verify: `make test PKG=mbv-daemon` and `make test PKG=mbvd`.

## 11. One GUI window: the launch and the window

- [x] 11.1 Add the launch check in `crates/mbv-remote-player` (a `focus_local_gui_window(token, pin)` beside `run_local_owner_action`, 1 s read timeout, returning focused, no window, or continue) and call it in `crates/mbv-gui/src/main.rs` after the Owner-action branch: take `XDG_ACTIVATION_TOKEN` out of the environment, exit 0 when focused, else put it back and continue (design D17). Test the reply mapping over a socket pair in the crate's `tests/` binary: focused, no window, and an Owner without the capability. Verify: `make test PKG=mbv-remote-player` and `make checks PKG=mbv-gui`.
- [x] 11.2 Advertise `single-gui-window` and send the launch's activation token in the GUI's hello; on `DisconnectReason::GuiWindowAlreadyOpen`, quit the window with no toast and no notification; forward `CtrlEvent::FocusWindow` from the core thread as `WindowEvent::FocusWindow` (design D16, D19). Test with the GUI core fixtures: the refusal reason ends the run through the quit edge with no toast. Verify: `make test PKG=mbv-gui`.
- [x] 11.3 Read pinwin 0.5.2's `src/proxy/registry.rs` and `src/proxy/routing.rs` (the git checkout of the locked tag) and confirm that an `xdg_activation_v1` bind and its `activate` request on an unpinned window's `wl_surface` pass through unchanged. Record the finding, with the file and line, in design D19. pinwin is not changed in either case; when the request does not pass, the attention request of design D19 is the behaviour and D19 says so.
- [x] 11.4 Add `wayland-client = "=0.31.15"` and `wayland-protocols = { version = "=0.32.13", features = ["client", "staging"] }` to `crates/mbv-gui/Cargo.toml`, and `crates/mbv-gui/src/window/activate.rs` (design D19): pinned shows a hidden panel through the existing toggle path; unpinned with a token activates the current surface; unpinned with no token, or a missing global, requests attention. Put the choice in a pure function over the three facts the window holds (pinned, panel shown, token present) and test its outcomes; the missing global is the bind's answer and takes the attention request. Verify: `make test PKG=mbv-gui`.
- [x] 11.5 Add a section on the single window to `docs/architecture/gui-client.md` (the launch check, the refusal, and the activation), and update the *Owner action* term in `CONTEXT.md` for Open's new rule. Verify: `make docs-links`.

## 12. Integration

- [x] 12.1 Run `make format`, `make checks`, `make test`, `make format-check`, and `make docs-links` on the whole workspace and fix each failure. Verify: all pass and the local test run stays within the nextest `global-timeout`.

## 13. Live-test fixes (PR 1134)

- [x] 13.1 Make the route a root context in `launch`, and offer it at the first redraw that finds the renderer active (design D8).
- [x] 13.2 Set `script-opts` in place of `script-opts-append` (design D3).
- [x] 13.3 Give the video box its height through CSS `aspect-ratio`, and drop the widget's `intrinsic_sizes`, which Blitz never asks for an `object` (design D11).
- [x] 13.4 Suspend the old view in the re-dock, so the stage widget registers again on the new window (the stage showed black after Pin or Unpin until a resize).

## 14. Real playback on a subsurface (replaces the texture path of 8.2, 8.3, 9.1)

- [x] 14.1 Remove the texture path: `video_route/render.rs` and `render/shared_state.rs`, the `VideoFrameEvent` redraw, `renders_on_gl`, the window-host `hwdec=auto-copy` in `mbv-player` `configure_caches`, `video-timing-offset` in the window options, the direct `wgpu` and `glow` dependencies, and the vendored `wgpu_context`, `anyrender_vello_gpu`, and `wgpu-hal` with their `[patch.crates-io]` lines (design D10, D14). Verify: `make checks`, and the window starts on its stock backend.
- [x] 14.2 Make the renderer with pre-multiplied alpha (`RendererOptions::alpha_mode`), find how the window reads the alpha mode its surface was configured with, and offer the route only with pre-multiplied alpha, `wl_subcompositor`, and `wp_viewporter` (design D8, D10). Verify: `make checks PKG=mbv-gui`.
- [x] 14.3 Add the video surface in `video_route/surface.rs`: a `wl_surface` on winit's connection (the `activate.rs` pattern), its `wl_subsurface` below the window surface, an empty input region, a `wp_viewport`; map, unmap, move, sync and desync, and re-parent on a new window surface (design D9). Put the decisions (map or unmap, sync or desync, a new parent) in a pure function over the facts the window holds, and test its outcomes. Verify: `make test PKG=mbv-gui`.
- [x] 14.4 Add the render thread in `video_route/present.rs`: the EGL display from the `wl_display`, the GL context, the `wl_egl_window`, mpv's render context, the wake from mpv's update callback, render and swap at interval 0 for the thread's whole life, a hidden stage unmapping at 2×2, the resize request with the box's buffer, and the free order of design D2 and D9. Add `khronos-egl` and `wayland-egl` (design D14). Verify: `make checks PKG=mbv-gui`.
- [x] 14.5 Change `VideoWidget` to paint the transparent box with `Compose::DestOut`, and add the window's geometry step before each redraw: resolve the layout, read the stage box's rectangle, move the subsurface, and size the video with sync mode — the window sets the viewport's destination and commits the video surface, the render thread resizes the buffer, and no frame is waited for (design D11). Verify: `make checks PKG=mbv-gui`.
- [x] 14.6 Unmap the video while pinwin's slide shows the panel only in part, and re-parent it in the re-dock (design D9). Verify: `make checks PKG=mbv-gui`.
- [x] 14.7 Update `docs/architecture/gui-client.md` (the route section) and ADR 0050 (the decision and the rejected texture path), and remove the texture-path text this change added. Verify: `make docs-links`.
- [x] 14.8 Run `make format`, `make checks`, `make test`, `make format-check`, `make docs-links`, and `make check-code-file-lines`. The user then checks a video in the stage: playback, pause, resize, Pin and Unpin, the Library taking the narrow window, and the overlay on hover.

## 15. Review fixes (PR 1134)

- [x] 15.1 End a window host's core with its run: `PlaybackRun::run` calls
  `Mpv::end_host` before `drop(mpv)`, and `RunHost::outlives_the_run` decides.
  A child already dies with the session; a window's core does not exit on a
  socket close, so a natural end, a queue end, an error end, and a panic each
  left the core, its GL context and its render thread alive with the last frame
  in the stage (design D2). Test: `the_run_end_tells_a_window_host_to_quit`.
- [x] 15.2 Deliver the Owner's window requests on the suspended home link:
  `drain_home_event` stores `WindowVideoCoreRequest` and `FocusWindow`, so a
  local-Owner video run hosts its core while a peer holds the active link, and
  a second launch still brings the window forward. Test:
  `the_suspended_home_link_delivers_both_window_requests`.
- [x] 15.3 Give the route's run counter to the Owner
  (`CtrlClients::next_window_video_run`) instead of to the route value, so a
  route installed after a withdraw never reuses a run number and a late reply
  cannot answer the new route's start. Test:
  `a_late_reply_for_an_abandoned_run_never_answers_the_new_route`.
- [x] 15.4 Release the EGL display's init count and the GL context on a failed
  start (`present/egl.rs`), answer for an undelivered `FocusWindow`
  (`send_to_client`), and send `SetPinnedWindow` only to a window that
  advertised `pinned-window`.
- [x] 15.5 Correct the record: task 14.5 names `DestOut`, the `VideoWidget`
  module doc matches its paint, design D3 states the `script-opts` replacement
  as a trade-off, and the refusal test leaves `QUIT_REQUESTED` as it found it.
- [x] 15.6 Run `make format`, `make checks`, `make test`, `make format-check`,
  `make docs-links`, and `make check-code-file-lines`.

## Workflow follow-up

- The user checks the GUI on the GL backend, a video on the route, and a
  second launch of `mbv` (with and without a pinned window) before the merge (acceptance testing is after implementation).
- Sync the deltas and archive the change only when the user approves the PR
  for merge.

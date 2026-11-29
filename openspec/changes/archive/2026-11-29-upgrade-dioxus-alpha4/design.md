# Design

## Context

See proposal.md for the motivation. This change starts from the tree that
`gui-component-architecture` leaves after it archives. That change gives the GUI one drag state
machine in `components/gesture.rs`, fed by `onpointermove`, `onpointerup`, and `onpointerleave`
at the app root (its D9). The dividers stay in PANEL BASE and keep the `DividerDrag` root store
that the root's pointer handlers drive. Region sets and the GUI `HitMap` are gone (its D8).

The facts below were read from the crate sources on crates.io on 2026-11-28:

- `dioxus-native` 0.8.0-alpha.4 pins `blitz-dom`, `blitz-shell`, `blitz-traits`, and
  `blitz-paint` at `=0.3.0-beta.6`, and `winit` at `=0.31.0-beta.4`. It needs `anyrender ^0.15.0`.
  Blitz beta.6 needs `parley ^0.13`, `kurbo ^0.13.1`, `usvg ^0.50.0` (behind `svg`), and
  `anyrender ^0.15.0`.
- Alpha.4 has no `vello-hybrid` feature. `vello-gpu` replaces it and builds `anyrender_vello_gpu`,
  whose crate description reads "vello_gpu (formerly vello_hybrid)". It is the same renderer.
- `MountedData::set_pointer_capture(pointer_id: i32)` and `release_pointer_capture` are
  implemented in Dioxus Native. Capture releases on its own at the pointer's up or cancel. Blitz
  routes every event of a captured pointer to the capturing node, and it fires
  `gotpointercapture` and `lostpointercapture`.
- `onresize` gives `ResizeData` with `get_border_box_size` and `get_content_box_size`. Blitz runs
  `check_resize_observers` at the end of every layout resolve, against the final layout. It queues
  a resize event for each observed node whose size changed, and also for a node that has not yet
  reported.
- Blitz beta.6's `Node::hit_inner` skips a `paint_children` id that is no longer in the tree
  (`let Some(child) = self.tree().get(*child_id) else { continue }`). Beta.4 unwrapped it and
  panicked. That panic is the only reason for the launch copy's `G-Hit` pre-hit resolve.
- Alpha.4's `launch_cfg_with_props` sets `style_threading: StyleThreading::Parallel` in its
  `DocumentConfig`. Its `DioxusNativeApplication` adds devtools shortcuts only under the
  `devtools` feature. mbv does not enable that feature, so F12 and Ctrl+Shift+I stay mbv's.
- Blitz-shell beta.6: `View::handle_winit_event` takes `event_loop: &dyn ActiveEventLoop` first.
  `View::new` and `View::init`, which the launch copy calls, do not change. `BlitzPointerId` is a
  struct that carries a `PointerKind`.
- Blitz queues `click` on the pointer-up target (`events/pointer.rs`, the `do_click` branch). A
  captured pointer's up target is the capturing node, so a capture taken on the press turns a
  click on a child control into a click on the capturing node.
- While a pointer is captured, `refresh_hover` returns early, so the hover chain stays on the
  capturing node. A mouse never gets a `PointerCancel` from blitz-shell, so a capture whose
  release is lost stays in place until the next up of that pointer.
- The capture op runs during the `set_pointer_capture` call (`dioxus-native-dom` `events.rs`,
  `pointer_capture_op`). The returned future only carries the result.
- For the mouse, blitz-shell turns winit's `PointerLeft` into a `PointerLeave` and never into a
  `PointerCancel`. On Wayland, while a button is held, the compositor keeps the pointer's implicit
  grab on the window, so moves and the release outside the surface reach it.
- Container queries are still unimplemented in beta.6 (`query_container_size` returns the
  default size), so the player panel's measured `--player-scale` stays.

## Goals / Non-Goals

**Goals:**

- One exact, coherent pin set, with the latest stable release of every crate in it.
- Every drag owns its pointer through capture. No drag code at the app root.
- Every size the window measures comes from `onresize`.
- Remove each workaround that the new stack makes dead (`G-Hit`, the root drag routing, the
  per-frame re-measure).

**Non-Goals:**

- Container queries, `dioxus-timers` (it uses tokio timers off wasm, and tokio is edge-only here),
  the `dioxus-core` facade crate, devtools, and `dx`.
- A change to the look.
- Positions. A read that needs a box's position, not its size, keeps its `get_client_rect`.

## Decisions

### D1. The pin set

| Crate | From | To | Where |
| --- | --- | --- | --- |
| `dioxus-native` | `=0.8.0-alpha.3` | `=0.8.0-alpha.4` | dependency |
| `blitz-shell`, `blitz-traits`, `blitz-dom` | `=0.3.0-beta.4` | `=0.3.0-beta.6` | dependency |
| `parley` | `=0.12.0` | `=0.13.0` | dependency |
| `blitz-paint` | `=0.3.0-beta.4` | `=0.3.0-beta.6` | dev-dependency |
| `anyrender` | `=0.14.0` | `=0.15.1` | dev-dependency |
| `usvg` | `=0.48.1` | `=0.50.0` | dev-dependency |
| `kurbo` | `=0.13.1` | `=0.13.1` | dev-dependency, unchanged |

The `dioxus-native` features become `prelude`, `svg`, `system-fonts`, `woff`, `vello-gpu`, still
with `default-features = false`. The `blitz-dom` features (`woff`) and the `parley` features
(`std`, `complex-scripts`) do not change. Each is the newest release on crates.io on 2026-11-28,
and each range above is satisfied: `anyrender` 0.15.1 meets `^0.15.0`, `usvg` 0.50.0 meets
`^0.50.0`, and `parley` 0.13.0 meets `^0.13`. `winit` is not pinned here: `dioxus-native`
re-exports it and pins `=0.31.0-beta.4`, the newest release. In the root `Cargo.toml`, the
`[profile.dev.package.anyrender_vello_hybrid]` entry becomes `anyrender_vello_gpu`, with the same
settings. Cargo's `Cargo.lock` resolves the rest. The upgrade task checks with `cargo tree -d`
that one copy each of `blitz-dom`, `parley`, `anyrender`, `usvg`, and `wgpu` builds into the
window.

*Why skip 0.3.0-beta.5?* No crate in the tree pins it. Alpha.4 pins beta.6.

### D2. Re-sync the launch copy (no `allow` attribute)

`window/launch.rs` is a copy of alpha.3's `launch_cfg_with_props` and `DioxusNativeApplication`,
marked `This crate:` at each difference. Its module doc and the struct doc name the version. The
re-sync takes alpha.4's source as the new authority:

- `dioxus_core` imports become `dioxus_vdom` where the copy names them.
- The `vello-hybrid` `cfg` guards become `vello-gpu`.
- `DocumentConfig` gains `style_threading: StyleThreading::Parallel`, as upstream does. The
  parallel style traversal is part of what makes the stack faster, and it is the upstream
  default for Dioxus Native.
- The `handle_winit_event` call takes the event loop first.
- The devtools-shortcut code is left out, because it is all under the `devtools` feature. So is
  upstream's `#[allow(unused_mut)]` on `application`: the copy writes no `allow` attribute
  (AGENTS.md), and without the devtools call the binding is not `mut`.

Every `This crate:` site stays, except the `G-Hit` sites (D3).

### D3. Retire the `G-Hit` resolve

Remove `hit_tests`, `AnimationClock`, `resolve_before_hit_testing`, the shared-document field that
exists only for them, and the frame change fact that they set. Also remove the gap row in
`docs/architecture/gui-client.md`. Beta.6 skips a dropped node, so a pointer event between a DOM
change and the next frame no longer panics. Until the next frame's resolve, the hit test reads the
paint list of the last frame, which is what the user sees on the screen. A browser does the same.

*Why not keep it as a freshness guard?* It costs a resolve outside the frame on every pointer event
after a DOM change, and its only stated reason was the panic. The pointer target that the window
reads from Blitz's hover node keeps working: it reads after each event, as before.

### D4. Pointer capture for every drag

The capturing element keeps its `MountedData` in a signal from its own `onmounted`. Its handler
calls `set_pointer_capture(event.pointer_id())` directly, in the handler and not in a `spawn`,
so the capture applies before the next pointer event. A spawned task awaits the returned future
only to log a failure at `debug`. From then on, Blitz sends that pointer's moves and its release
to that element, wherever the pointer is. The element's own `onpointermove` and `onpointerup`
drive the drag. The gesture keeps its state machine, its threshold, its Esc rule, and its cancel
on a new press.

The gesture's cancel path (Esc, a new press, `lostpointercapture`) calls
`release_pointer_capture` when it holds a capture, so a cancelled drag never leaves a capture in
place.

- The Queue: the capture waits for the drag. A press arms the gesture and captures nothing, so a
  click with no drag still reaches the row's child controls (the play mark, the hover actions).
  The Queue list element (`components/list/queue.rs`, the QUEUE level's list root) carries the
  `onpointermove`, so it sees every move over any row by bubbling. The move that crosses the
  threshold captures the pointer on that list element. A row is far taller than the threshold,
  and the list is taller still, so the crossing move lands on the list. The insertion point that
  the drag last showed is kept. A move outside the list does not change it, so a release outside
  the window drops at that point (spec "A Queue row drag ends outside the window"). The drop's
  `click` lands on the list element, which ignores it.
- The scrubber captures on the bar's press. The bar has no child control that takes a click. "Over the bar" stays a hit test of the pointer
  position against the bar's measured box (D5's size and the press-time position), so a drag off
  the bar stops seeking as before.
- The two dividers capture on their own press. A divider has no child. Their moves report the width through the drag
  callback they have today, and the existing clamp keeps the width in range. The `DividerDrag`
  root store goes.
- `lostpointercapture` on a capturing element ends its drag. A Queue row drag that is not yet
  dropped ends with no move. This covers a capture that the system takes away. Blitz releases the
  capture after the up, so the up has already dropped the drag by then.

The app root's drag routing goes: the `onpointermove`, `onpointerup`, and `onpointerleave`
handlers that `gui-component-architecture` D9 installs for the gesture, and the root's
`pointercancel` divider path. A root handler that does other work (closing popovers on a press,
the context-menu block, the wheel) stays.

During a captured drag, the hover look and the pointer target that the window reads from the
hover chain (the keyboard router's target) stay on the capturing element, because Blitz does not
refresh hover while a pointer is captured. That is intended: a drag holds hover on what it drags,
as a browser does, and Esc reaches the gesture through the same target. Hover follows the
pointer again after the release.

*Why not capture the Queue drag on the press?* The click would move from a child control to the
capturing node, and the play mark and the hover actions would stop working.

*Why not keep the root listeners and add capture beside them?* Two routes for one move would
deliver it twice. Capture makes the root route dead.

*Why does a pointer leave not cancel?* The user decided (2026-11-28) that a drag continues
outside the window. The old cancel existed only because the release was lost.

### D5. `onresize` for every size measure

Each box whose size the window reads observes itself with `onresize` and writes the size it gets:

| Today | After |
| --- | --- |
| `track_container_size` (border box, written to the size signal and the `LayoutReport`) | `onresize`, `get_border_box_size` |
| `track_width` (top bar, tab strip) | `onresize`, `get_border_box_size().width` |
| `Truncate`'s width measure | `onresize`, `get_border_box_size().width` (the box `get_client_rect` measures today) |
| LIST BASE's measured viewport height | `onresize`, `get_border_box_size().height` |
| the player stage's `--player-scale` input | `onresize`, `get_border_box_size().height` |

The 0.5 px dedupe that `track_width` uses applies to each of these. Blitz queues the resize
events in the layout resolve that changed the size, and its `resolve_and_settle` dispatches them
and resolves again before it paints. So the new layout paints in the same frame or, when the
handler's signal write needs a second render, in the next one. The spec states the bound: the
frame after the change. The first event comes from the first resolve that lays the box out,
which replaces today's "the first measure reads a zero rect" rule.

`LayoutEpoch` goes. Its last reader that is not a size measure is the cursor reveal
(`cursor_reveal.rs`, which LIST BASE takes in): it scrolls the cursor row into view when the
cursor moves or the layout changes. A layout change moves the cursor row out of view only when the
list viewport resizes or the list's scroll content changes height (an insertion above the
cursor). Rows have fixed heights per role. So LIST BASE observes `onresize` on its viewport and on
its scroll content, and the reveal re-runs on either event and on a cursor move. With no reader
left, the `LayoutEpoch` context, its bump, and the frame change fact that only the bump reads go.

The net-load frames stay. A font or an image answer arrives outside any frame, and
`present_load_frame` still presents the frame that paints it (the `loads`, `load_framed`, and
`loads_landed` state in the launch copy). Only its epoch bump goes. A box that the answer
resizes reports through its own `onresize`.

`apply_viewport_size` still writes the surface size at a window resize, so the first frame at the
new size picks the arrangement from it (the surface requirement does not change).

*Why not keep `get_client_rect` for sizes?* It is async and runs after a presented frame, so a
size change takes at least one more frame to reach the layout. `onresize` arrives from the
resolve itself.

### D6. API breaks

- The three test helpers that build `BlitzPointerId::Mouse` (in the launch, header, and
  library-panel overlay tests, if they survive `gui-component-architecture`) use the struct's
  mouse constructor. Import Blitz's `PointerKind` under an alias, because
  `mbv_ui_msg::PointerKind` has the same name.
- `parley` 0.13 keeps every item that `truncate.rs` uses (`FontContext`, `LayoutContext::new`,
  `fontique::Blob`, `ranged_builder(fcx, text, scale, quantize)`, `StyleProperty::{FontFamily,
  FontSize, FontWeight, LetterSpacing}`, `break_all_lines`, `width`), so the measure needs no code
  change. The compile confirms it.
- The paint-recorder tests read `anyrender::recording::{RenderCommand, Scene}`. They follow the
  0.15 shapes of those types.

### D7. Documentation

- ADR 0039 gets an amendment under the ADR rules (`docs/adr/README.md`): the stack is
  `dioxus-native` 0.8 alpha on Blitz 0.3 beta with the `vello-gpu` renderer (the renamed
  `vello-hybrid`). The decision itself does not change.
- `docs/architecture/gui-client.md`: the gap table loses "No `ResizeObserver`" and `G-Hit`, and
  the drag section describes capture. The container-query sentence names beta.6.
- `.agents/skills/dioxus-native-blitz/SKILL.md`: the version table, the registry paths, the
  renderer name, the gap table, and the root-context list (no `DividerDrag`, and `LayoutEpoch`
  only if it stays).

## Risks / Trade-offs

- [A compositor or X11 setup that does not keep the implicit grab sends a `PointerLeft` and no
  release.] → The capture stays, so Blitz delivers the next press to the capturing element. The
  gesture's "a new press cancels" rule sees that press, ends the stale drag with no move, and
  releases the capture (D4's cancel path). That press then does nothing else, and the user
  presses again. No drag stays armed after that press.
- [A very fast Queue drag leaves the list in the one move that crosses the threshold.] → That
  move goes to the element under the pointer, not to the list, so the drag starts on the next
  move over the list. Nothing is lost: the gesture is still armed.
- [`onresize` fires for every observed box after every layout change that moves its size, for
  example during a window-edge drag.] → Each handler writes only when the size differs by more
  than 0.5 px, and the signals it writes are the ones the epoch path wrote before, so the render
  work does not grow.
- [Parallel style traversal changes timing.] → It is upstream's default for Dioxus Native, and
  `make test PKG=mbv-gui` covers the headless documents. The look stays the user's live check.
- [Blitz beta.5 and beta.6 include many layout fixes (unrounded computed widths, shrink-to-fit,
  `display: none` subtrees, float fixes).] → A pixel can move. The headless tests do not assert
  look (the project rule), so the user's live check covers it.
- [Blitz #1792 dispatches queued events in the default `Document::poll`.] → A headless test that
  expected an event to stay queued can change. The test task runs the whole `mbv-gui` suite and
  fixes the test's setup, not the production code.

## Migration Plan

1. `gui-component-architecture` merges and archives first.
2. Tasks 1.1 to 1.4 land as one commit. The build is red between them, and that commit is green
   with today's behaviour (D1, D2, D3, D6).
3. Pointer capture (D4) and `onresize` (D5) follow as separate tasks, then the docs (D7).
4. Rollback is a revert. No persisted data changes shape.

# Design

## Context

See `proposal.md` for motivation and scope. `crates/mbv-gui` renders through Dioxus Native (`0.8.0-alpha.4`) on Blitz (`0.3.0-beta.6`) with Parley (`0.13.0`). Blitz does not paint native browser tooltips for the HTML `title` attribute. Existing window primitives directly support an app-wide tooltip system without adding dependencies or per-element wrappers:

- Blitz tracks the hovered DOM node (`BaseDocument::get_hover_node_id`), refreshes it on scroll and layout changes (`BaseDocument::refresh_hover`), clears it on `CursorLeft` (`BaseDocument::clear_hover`), and reports viewport-relative bounding rects accounting for ancestor scroll offsets (`BaseDocument::get_client_bounding_rect`).
- `src/window/launch/shell_events.rs` already walks the hovered node's ancestor chain after every window event (`apply_pointer_target`) and writes a root-provided store (`PointerTargetStore`) only when the value changes.
- `src/window/clock.rs` provides the window `Clock` (`TimerClock` in production, `RecordingClock` in tests) and `src/window/app/drain.rs` routes `WindowEvent::Timer(TimerId)` to root-owned timers.
- `src/window/app.rs` mounts root floating layers (`overlay_layer`, `ToastStack`, `DragPreviewLayer`) inside `main`, above all panels and scroll containers, with `pointer-events: none`.
- `src/window/truncate.rs` holds a process-wide Parley font context with the bundled fonts for synchronous text measurement.

**Dependencies:** None added or upgraded. Uses existing workspace crates (`dioxus-native =0.8.0-alpha.4`, `blitz-dom =0.3.0-beta.6`, `parley =0.13.0`).

## Goals / Non-Goals

**Goals:**

- One window-wide tooltip mechanism that any DOM element anywhere in `crates/mbv-gui` can opt into via a single `data-tooltip` attribute, set in the markup it paints.
- Compile-time enforcement that every `IconButton`, `BarIcon`, and `HoverAction` specifies a tooltip, with automatic tooltip emission on icon-only `Tab` controls and explicit attributes on standalone icon buttons (`HeroHeart`, Hero `more_actions`, Snapcast mute and stream controls).
- OS-style timing (500 ms show delay, 300 ms warm sibling grace window), immediate dismissal on interaction/leave/scroll/focus-loss/unmount, and post-click suppression until hover changes node.
- Single-frame accurate placement (preferred below, auto-flip above, horizontal clamping, narrow 72 px pinned-rail wrapping) with zero overflow clipping and zero idle re-renders.
- Complete retirement of dead HTML `title` attributes (including stale keybind hints) and the bespoke `[data-tip-host]` / `[data-tip]` CSS tooltip.

**Non-Goals:**

- Rich/multi-line formatted tooltips, interactive/clickable tooltips, or keyboard-focus-triggered tooltips (pointer hover only).
- Tooltips on non-icon controls (plain text buttons, dropdown pills, menu rows, list rows) in this change; they remain opt-in for future work via `data-tooltip`.
- Any changes outside `crates/mbv-gui` (no core, protocol, Owner, or config changes).

## Decisions

### D1. Attribute-driven registration (`data-tooltip`) with compile-time icon coverage

Any element opts in by setting `data-tooltip="<text>"` (empty string means no tooltip, allowing a descendant to opt out if ever needed). `pub const TOOLTIP_ATTRIBUTE: &str = "data-tooltip"` names the attribute in `src/window/tooltip.rs`; every call site paints the literal, so no attribute-building helper exists (PR 1142 review: one had no caller and was deleted).

- **Icon enforcement at the CONTROL BASE / BAR BASE boundary:**
  - `IconButtonProps`: replace `#[props(default)] pub title: Option<String>` with required `pub tooltip: String`; paint `"data-tooltip": "{props.tooltip}"` and drop `title`. Add `#[props(default)] pub onsecondary: Option<Callback<()>>` so `BarTipped` can be deleted completely (Snapcast's top-bar icon becomes a plain `BarIcon` with `onsecondary`).
  - `BarIcon`: replace `pub title: Option<String>` with required `pub tooltip: String` and add `pub onsecondary: Option<Callback<()>>`.
  - `HoverActionProps`: add required `pub tooltip: String` alongside `pub label: String` (which remains `aria-label` so `"Play {row_name}"` stays accessible while `"data-tooltip"` is `"Play"`). Drop `title`.
  - `TabProps`: emit `"data-tooltip": "{props.label}"` when `props.glyph.is_some()` (covers the 3 list layout switcher icons automatically; text tabs emit no tooltip unless passed via `attrs`).
  - `TextButtonProps`: remove dead `pub title: Option<String>`.
  - Standalone icon buttons (`HeroHeart`, Hero `more_actions` in `hero/actions.rs`, Snapcast `mute_control`, Snapcast `stream_control_button`): set `"data-tooltip"` directly and remove `title`.
  - Remove remaining dead `title` attributes across GUI components (`QueueTargetControl`, `QueueHeader` switcher, `BarFilter`, `SettingsRow::grid`, `field/clear.rs`, `field/reveal.rs`).

**Alternatives considered:**
- *Reading HTML `title` directly:* Would silently surface inconsistent legacy `title` strings (including long track names and keybind hints) on non-icon controls and muddle accessibility vs. tooltip intent.
- *A `<Tooltip>` wrapper component:* Adds wrapper DOM nodes that disturb flex layout, violates CONTROL BASE's data-only rule (no `Element` children), and suffers from stale `onpointerenter`/`onpointerleave` on scrolled or unmounted nodes.

### D2. Blitz hover-chain resolution in `launch.rs`

Add a pure extraction function `hovered_tooltip(document: &BaseDocument) -> Option<TooltipTarget>` in `src/window/tooltip/hover.rs`, called from `MbvApplication::apply_tooltip_hover(window_id)` in `src/window/launch/shell_events.rs` right alongside `apply_pointer_target`:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TooltipTarget {
    pub node_id: usize,
    pub text: String,
    pub anchor: TooltipRect,
}
```

- Walks upward from `document.get_hover_node_id()` through `node.parent`.
- Stops at the first element with a `data-tooltip` attribute: if its value is empty, returns `None`; otherwise reads `document.get_client_bounding_rect(node_id)` and returns `Some(TooltipTarget { node_id, text, anchor })`.
- Disabled `<button disabled>` elements remain hit-testable in Blitz (`app.css` sets `cursor: default` and opacity, never `pointer-events: none`), so disabled icons resolve identically to enabled icons.
- Because Blitz stores `NodeId` per DOM element, moving between two icons with identical text (for example, Play hover actions on two adjacent rows) produces a different `node_id` and updates the anchor cleanly, while moving inside the same icon (button <-> SVG path) resolves the same `node_id` and is a no-op.

**Raw winit interaction dismissal in `launch.rs`:**
Handling interaction dismissal in `MbvApplication::window_event` (rather than only on `mbv-root` Dioxus handlers) guarantees dismissal even when a button calls `event.stop_propagation()` or a focused text field consumes a keystroke:
- `WinitWindowEvent::MouseInput { state: ElementState::Pressed, .. }` -> `tooltip.dismiss(DismissKind::Interaction)` (records `suppressed_node` to the currently hovered `node_id` so the tooltip does not re-appear 500 ms after clicking while the pointer rests on the button).
- `WinitWindowEvent::KeyboardInput { event, .. }` when `event.state == ElementState::Pressed` -> `tooltip.dismiss(DismissKind::Interaction)`.
- `WinitWindowEvent::Focused(false)` -> `tooltip.dismiss(DismissKind::Interaction)` (Blitz's `WindowEvent::Focused(_)` does not call `clear_hover()`, so suppressing the currently hovered tooltip `node_id` prevents the dismissal's own `RedrawRequested` and background playhead/batch redraws from immediately re-arming a tooltip while unfocused).
- `WinitWindowEvent::MouseWheel { .. }` -> `tooltip.dismiss(DismissKind::Clear)` (scroll clears immediately; subsequent post-scroll hover resolve sees whatever is now under the pointer).
- `WinitWindowEvent::CursorLeft { .. }` -> `tooltip.dismiss(DismissKind::Clear)` (Blitz calls `clear_hover()` on pointer leave).
- On non-dismissing events (`CursorMoved`, `RedrawRequested`, `SurfaceResized`, `ScaleFactorChanged`, `MouseInput::Released`), `apply_tooltip_hover(window_id)` feeds `hovered_tooltip(&doc)` into `TooltipStore`.
- On `MouseInput::Pressed`, `KeyboardInput::Pressed`, `MouseWheel`, `CursorLeft`, and `Focused(false)`, skip `apply_tooltip_hover` for that same event so the dismissal is not immediately overwritten before the next pointer move or redraw.
- The primary button's hold (`PointerHold`) travels with those decisions: a primary press holds it, so a non-dismissing event during the hold reads no hover (a drag that captures no pointer — a scrollbar thumb, a text selection — would otherwise arm a tooltip mid-drag), and the primary release reads the hover again. A focus loss, the pointer leaving the window, and a re-dock drop the hold too, so a release the window never saw cannot stick. `tooltip_step` is the pure fold over those facts, tested without a winit event.

### D3. Pure `Clock`-driven state machine (`TooltipMachine`) and `TooltipStore`

Module layout (following `AGENTS.md`: `tooltip.rs` + `tooltip/` directory, no `mod.rs`):
- `src/window/tooltip.rs` — public constants (`TOOLTIP_ATTRIBUTE`, `SHOW_DELAY`, `WARM_GRACE`), `TooltipStore`, `VisibleTooltip`, and re-exports.
- `src/window/tooltip/machine.rs` — pure `TooltipMachine` generic/injected over `Arc<dyn Clock>` (unit-tested with `RecordingClock`, zero sleeps).
- `src/window/tooltip/hover.rs` — pure `hovered_tooltip(&BaseDocument)` extraction.
- `src/window/tooltip/place.rs` — pure `place_tooltip(anchor, bubble, viewport)` geometry + Parley text measurement helper.
- `src/window/tooltip/layer.rs` — root `TooltipLayer` Dioxus component.

Timing constants:
- `SHOW_DELAY = Duration::from_millis(500)`
- `WARM_GRACE = Duration::from_millis(300)`

States in `TooltipMachine`:

```text
  [Idle { suppressed: Option<usize> }]
       | hover(target) where Some(target.node_id) != suppressed
       v  (arm 500ms timer)
  [Pending { target, timer }]
       | on_timer(timer)
       v
  [Visible { target }]  <-- hover(other_target): instant switch, no timer
       | hover(None)
       v  (arm 300ms timer)
  [Warm { timer }]      --> hover(target): cancel timer, instant -> Visible
       | on_timer(timer)
       v
  [Idle { suppressed: None }]
```

Key transitions:
- In `Idle { suppressed }`: `hover(None)` clears `suppressed` to `None`. `hover(Some(t))` where `suppressed == Some(t.node_id)` does nothing. `hover(Some(t))` on any other node clears `suppressed`, arms a 500 ms timer, and enters `Pending`.
- In `Pending { target, timer }`: `hover(Some(t))` with the same `node_id` updates `target` in place (keeps timer). `hover(Some(t))` with a different `node_id` cancels `timer`, arms a fresh 500 ms timer, and updates `Pending`. `hover(None)` cancels `timer` and enters `Idle { suppressed: None }`.
- In `Visible { target }`: `hover(Some(t))` updates `target` immediately (handles both sibling switching and anchor/text updates on the same node, such as toggling Play/Pause if text changes without interaction). `hover(None)` arms a 300 ms timer and enters `Warm`.
- `dismiss(DismissKind::Interaction, current_hovered_node)`: cancels any armed timer and enters `Idle { suppressed: current_hovered_node }` (interaction cools the warm session too).
- `dismiss(DismissKind::Clear)`: cancels any armed timer and enters `Idle { suppressed: None }`.
- `on_timer(id) -> bool`: returns `true` if `id` matched the active `Pending` or `Warm` timer (consuming it in `src/window/app/drain.rs` beside `playhead.on_timer` and `library.on_search_timer` so it never leaks into `FiredTimers`).

**Re-render isolation (`TooltipStore`):**
- `TooltipStore` mirrors `PointerTargetStore` (`Rc<RefCell<...>>` created in `launch.rs`, passed into root context and `MbvApplication`).
- Root `App` creates `let visible_tooltip: Signal<Option<VisibleTooltip>> = use_signal(|| None);` and passes it to `TooltipStore::provide(visible_tooltip, clock)`.
- `TooltipStore` compares `machine.visible()` against the last written `Option<VisibleTooltip>` and writes the signal (inside `vdom.in_runtime` when called from `launch.rs`, or directly when called from `drain.rs`) **only when the visible tooltip changes**.
- Only `TooltipLayer` reads `visible_tooltip`. Hovering while `Pending`, moving across non-tooltipped UI, or idling triggers zero VirtualDOM renders.

### D4. Synchronous placement, flipping, clamping, and narrow-rail wrapping

In `src/window/tooltip/place.rs`:
- Reuse `truncate.rs`'s bundled Parley font context (exposing a small `pub(crate) fn measure_text_box(text: &str, style: TextStyle, max_width: Option<f32>) -> (f32, f32)` in `truncate.rs`) to compute the bubble's exact single-line or wrapped size synchronously on frame 1 using the tooltip font style (`TextStyle::sans(12.0, 500.0)`), padding (`4px` vertical, `8px` horizontal), and `1px` border.
- Viewport size comes from the existing `ViewportSize` / `container` signal in `TooltipLayer` (or `ViewportSize` passed alongside `VisibleTooltip`).
- Placement rules (`GAP = 6.0`, `EDGE_MARGIN = 6.0`, narrow rail margin `4.0` when `viewport.width <= 80.0`):
  - `max_bubble_width = (viewport.width - 2.0 * margin).max(1.0)`
  - Measure text constrained by `(max_bubble_width - HORIZONTAL_CHROME).max(1.0)` so on the 72 px pinned collapsed rail, a two-word label like `"Expand panel"` wraps cleanly inside the rail instead of overflowing.
  - Preferred Y: below anchor (`anchor.y + anchor.height + GAP`).
  - Flip above: if `preferred_y + bubble.height + margin > viewport.height` and `anchor.y - GAP - bubble.height >= margin` (or there is strictly more vertical space above than below), use `(anchor.y - GAP - bubble.height).max(margin)`.
  - Horizontal position: center on anchor (`anchor.x + (anchor.width - bubble.width) / 2.0`), then clamp to `[margin, (viewport.width - bubble.width - margin).max(margin)]`.
- `TooltipLayer` mounts once as the last child of `main` in `src/window/app.rs` (outside `if connected && attach.is_none()` so it works on every screen including pre-attach).
- `TooltipLayer` renders nothing (`rsx! {}`) when `visible` is `None`. When `Some`, it paints one `<div data-tooltip-bubble="" role="tooltip" style="position: fixed; left: {x}px; top: {y}px; max-width: {max_w}px;">{text}</div>`.
- Stylesheet (`assets/app.css`): replace `[data-tip-host]` / `[data-tip]` with `[data-tooltip-bubble]` using existing canvas popover/menu tokens (`--canvas-menu`, `--canvas-menu-border`, `--canvas-menu-shadow`, `--canvas-heading`), `z-index: 60`, `pointer-events: none`, `border-radius: 6px`, `padding: 4px 8px`, `font-size: 12px`, `font-weight: 500`, `line-height: 1.35`. No CSS transition (avoids Blitz full-window animation repaints). Regenerate `assets/app.generated.css` with `make gui-css`.

### D5. Complete clickable-icon tooltip inventory (1–2 words, no keybind hints)

Every clickable icon in `crates/mbv-gui` receives these exact tooltip labels:

| Surface | File | Icon | Tooltip |
| --- | --- | --- | --- |
| Top bar | `library_top_bar.rs` | Home | `Home` |
| Top bar | `library_top_bar.rs` | Playlists | `Playlists` |
| Top bar | `bar/tabs.rs` | Overflow left / right chevrons | `Previous tabs` / `Next tabs` |
| Top bar | `library_search_control.rs` | Search | `Search` |
| Top bar | `library_top_bar.rs` | Snapcast | `Snapcast` |
| Top bar | `library_top_bar.rs` | Settings | `Settings` |
| Top bar | `library_top_bar.rs` | Pin / Unpin | `Pin` / `Unpin` |
| Top bar | `library_top_bar.rs` | Close (when pinned) | `Close` |
| Queue header | `queue_header.rs` | New queue (`+`) | `New queue` |
| Queue header | `queue_header.rs` | Close queue (`×`) | `Close queue` |
| Queue header | `queue_header.rs` | Rename queue | `Rename queue` |
| Queue header | `bar/paint.rs` (`BarFilter`) | Filter queue | `Filter queue` |
| Queue header | `queue_header.rs` | Video in window | `Inline video` |
| Queue header | `speaker_control.rs` | Speaker | `Audio output` |
| Player transport | `queue_playback_panel/art_stage.rs` | Stop | `Stop` |
| Player transport | `queue_playback_panel/art_stage.rs` | Play / Pause | `Play` / `Pause` |
| Player transport | `queue_playback_panel/art_stage.rs` | Previous / Next | `Previous` / `Next` |
| Footers & fold | `queue_footer.rs` | Collapse panel | `Collapse panel` |
| Footers & fold | `folded_queue.rs` | Expand queue | `Expand queue` |
| Footers & fold | `hero_footer.rs` | Collapse / Expand Hero pane | `Collapse hero` / `Expand hero` |
| Collapsed rail & strip | `panel/strip.rs`, `panel/rail.rs` | Play / Pause | `Play` / `Pause` |
| Collapsed rail & strip | `panel/strip.rs`, `panel/rail.rs` | Next | `Next` |
| Collapsed rail | `panel/rail.rs` | Mute | `Mute` / `Unmute` |
| Collapsed rail | `panel/rail.rs` | Snapcast | `Snapcast` |
| Collapsed rail | `panel/rail.rs` | Unpin / Close / Expand panel | `Unpin` / `Close` / `Expand panel` |
| Library header | `list/library/header.rs` | Refresh | `Refresh` |
| Library header | `bar/field.rs` | Collapsed filter icon | `Filter` |
| Library header | `list/library/header.rs` + `control/tab.rs` | Layout switch (3 icons) | `Compact list`, `Large list`, `Thumbnails` |
| Row hover actions | `row_hover_actions.rs` + `control/hover_action.rs` | Play / Enqueue / Shuffle | `Play`, `Enqueue`, `Shuffle` |
| Row hover actions | `row_hover_actions.rs` + `control/hover_action.rs` | Expand / Collapse | `Expand` / `Collapse` |
| Hero | `hero/heart.rs` | Favourite heart | `Favourite` / `Unfavourite` |
| Hero | `hero/actions.rs` | More actions (`…`) | `More actions` |
| Text fields | `field/clear.rs` | Clear input (`×`) | `Clear` |
| Text fields | `field/reveal.rs` | Show / Hide secret | `Show` / `Hide` |
| Snapcast screen | `list/snapcast/paint.rs` | Group / Speaker mute | `Mute` / `Unmute` |
| Snapcast screen | `list/snapcast/paint.rs` | Stream transport | `Play`, `Pause`, `Previous`, `Next` |

## Risks / Trade-offs

- **Parley measurement vs. Blitz box layout parity** → Slight sub-pixel differences between Parley measurement and Blitz's final rendered bubble width are absorbed by adding a small horizontal safety cushion (2 px) and `box-sizing: border-box` on `[data-tooltip-bubble]`, plus `max-width` clamping in CSS so the bubble never overflows the viewport even if a glyph runs wide.
- **Re-dock (`Pin`/`Unpin`) window recreation** → `VirtualDom` and root contexts survive re-dock in `launch.rs`, while the old window closes and a new toplevel opens. Calling `doc.inner_mut().clear_hover()` alongside `tooltip.dismiss(DismissKind::Clear)` on `redock` ensures no stale hover position or tooltip from the closed window lingers or re-arms on the new window's first frame.
- **Updating existing tests that assert `title` or `[data-tip]`** → Existing painted-structure tests in `speaker_control/tests.rs`, `library_top_bar/tests.rs`, `queue_header/tests.rs`, `bar/tests.rs`, `row_hover_actions/tests.rs`, and `hero/heart` tests may assert the old `title` attribute or `BarTipped` markup. Those tests are updated in the same change to assert `data-tooltip` and the new short labels per `docs/invariants/14-test-ownership.md`.
- **Single-pointer hover during pointer capture (drags)** → When a drag captures the pointer on `mbv-root` (which has no `data-tooltip`), Blitz keeps hover on the capture target and `MouseInput::Pressed` already dismissed the tooltip, so dragging never pops up stray tooltips.

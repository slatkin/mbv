//! Unit tests of the tooltip framework's three pure pieces (tasks 1.1-1.3 of
//! `gui-tooltips`): the timing machine over `RecordingClock`, the hover
//! extraction over a mounted `DioxusDocument`, and the placement geometry. No
//! test opens a window, sleeps, or reaches an Owner.

use std::sync::Arc;
use std::time::{Duration, Instant};

use blitz_dom::Document as _;
use blitz_dom::NodeId;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::layout::LayoutSize;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::input::f32_from_f64;
use crate::window::layout::ViewportSize;
use crate::window::test_fixture::poll_until_idle;
use crate::window::tooltip::{
    DismissKind, SHOW_DELAY, TooltipLayer, TooltipMachine, TooltipRect, TooltipTarget,
    VisibleTooltip, WARM_GRACE, hovered_carrier, hovered_tooltip, place_tooltip,
};

// The machine, over the recording clock.

/// The machine under a [`RecordingClock`]: the timing, with nothing waiting.
struct Timing {
    /// The clock the machine arms and cancels through.
    clock: Arc<RecordingClock>,
    /// The machine under test.
    machine: TooltipMachine,
}

impl Timing {
    /// A cold machine.
    fn cold() -> Self {
        let clock = Arc::new(RecordingClock::new());
        let machine = TooltipMachine::new(Arc::clone(&clock) as Arc<dyn Clock>);
        Self { clock, machine }
    }

    /// The pointer now rests on `node`.
    fn hover(&mut self, node: usize) {
        self.machine.hover(Some(target(node)));
    }

    /// The pointer now rests on nothing tooltipped.
    fn leave(&mut self) {
        self.machine.hover(None);
    }

    /// Let `after` pass, and answer whether the machine consumed a timer that
    /// fired.
    fn pass(&mut self, after: Duration) -> bool {
        let fired = self.clock.fire_due(Instant::now() + after);
        fired.into_iter().any(|timer| self.machine.on_timer(timer))
    }

    /// Whether a deadline the machine armed is still due after `after`: it fires
    /// the due timers as the real thread would, and answers whether there were
    /// any, so an assertion fails when a dismissal left a reveal in the clock.
    fn due(&self, after: Duration) -> bool {
        !self.clock.fire_due(Instant::now() + after).is_empty()
    }

    /// The tooltip the layer would paint.
    fn shown(&self) -> Option<String> {
        self.machine
            .visible()
            .map(|visible: crate::window::tooltip::VisibleTooltip| visible.text)
    }
}

/// The target on `node`: its own text, so a test reads which node shows.
fn target(node: usize) -> TooltipTarget {
    TooltipTarget {
        node_id: node,
        text: format!("tooltip {node}"),
        anchor: TooltipRect {
            x: 0.0,
            y: 0.0,
            width: 24.0,
            height: 24.0,
        },
    }
}

/// The target on `node` carrying `text`: one control, whose label the window
/// changes under a still pointer.
fn labelled(node: usize, text: &str) -> TooltipTarget {
    TooltipTarget {
        text: text.to_owned(),
        ..target(node)
    }
}

/// Contract (design D3, "Tooltips appear after a hover delay"): a cold hover
/// shows nothing until the pointer has rested for [`SHOW_DELAY`].
#[test]
fn a_cold_hover_shows_only_after_the_delay() {
    let mut timing = Timing::cold();
    timing.hover(1);

    assert_eq!(timing.shown(), None);
    assert!(timing.pass(SHOW_DELAY), "the reveal fires at the delay");
    assert_eq!(timing.shown(), Some("tooltip 1".to_owned()));
}

/// Contract (design D3, "Hovering briefly does not show a tooltip"): leaving
/// before the delay cancels the armed reveal, so no deadline is left to fire and
/// nothing appears then or later.
#[test]
fn leaving_before_the_delay_cancels_the_reveal() {
    let mut timing = Timing::cold();
    timing.hover(1);
    timing.leave();

    assert!(
        !timing.due(SHOW_DELAY),
        "the cancelled reveal is no deadline"
    );
    assert_eq!(timing.shown(), None);
}

/// Contract (design D3, "Warm tooltip sessions switch immediately"): another
/// target while one is visible replaces it at once, with no delay.
#[test]
fn a_visible_tooltip_switches_at_once() {
    let mut timing = Timing::cold();
    timing.hover(1);
    timing.pass(SHOW_DELAY);

    timing.hover(2);

    assert_eq!(timing.shown(), Some("tooltip 2".to_owned()));
}

/// Contract (design D3, "Returning within the grace window stays warm"): a
/// target entered inside [`WARM_GRACE`] of the last one shows at once.
#[test]
fn a_target_within_the_grace_window_shows_at_once() {
    let mut timing = Timing::cold();
    timing.hover(1);
    timing.pass(SHOW_DELAY);
    timing.leave();

    assert_eq!(timing.shown(), None);
    timing.hover(2);
    assert_eq!(timing.shown(), Some("tooltip 2".to_owned()));
}

/// Contract (design D3, "Returning after the grace window resets the delay"):
/// once the cool-down ran, a target waits the whole [`SHOW_DELAY`] again.
#[test]
fn the_cool_down_ends_the_warm_session() {
    let mut timing = Timing::cold();
    timing.hover(1);
    timing.pass(SHOW_DELAY);
    timing.leave();

    assert!(
        timing.pass(WARM_GRACE),
        "the cool-down fires at the grace window"
    );
    timing.hover(2);
    assert_eq!(timing.shown(), None);
    assert!(timing.pass(SHOW_DELAY), "the cold delay applies again");
    assert_eq!(timing.shown(), Some("tooltip 2".to_owned()));
}

/// Contract (design D3, "A press before the delay cancels the reveal"): a
/// press cancels the reveal that had not shown yet and suppresses the node the
/// pointer rests on, so it shows no tooltip while the pointer stays there.
#[test]
fn a_press_before_the_delay_suppresses_the_carrier() {
    let mut timing = Timing::cold();
    timing.hover(1);

    timing.machine.dismiss(DismissKind::Interaction, Some(1));
    timing.hover(1);

    assert_eq!(timing.shown(), None);
    assert!(!timing.pass(SHOW_DELAY), "the suppressed node arms nothing");
}

/// Contract (design D3, "A visible tooltip stays until the pointer leaves its
/// item", the `gui-tooltips` user test): a press on the control whose tooltip is
/// painted leaves the bubble up. It used to suppress the carrier and take the
/// tooltip away until the pointer moved off the control.
#[test]
fn a_press_leaves_a_visible_tooltip_standing() {
    let mut timing = Timing::cold();
    timing.hover(1);
    timing.pass(SHOW_DELAY);

    timing.machine.dismiss(DismissKind::Interaction, Some(1));

    assert_eq!(timing.shown(), Some("tooltip 1".to_owned()));
}

/// Contract (design D3, "The wheel leaves a visible tooltip standing"): a wheel
/// under a still pointer does not take a painted tooltip away. It used to clear
/// it outright, so a list scrolling beneath the pointer lost its label.
#[test]
fn a_wheel_leaves_a_visible_tooltip_standing() {
    let mut timing = Timing::cold();
    timing.hover(1);
    timing.pass(SHOW_DELAY);

    timing.machine.dismiss(DismissKind::Scroll, None);

    assert_eq!(timing.shown(), Some("tooltip 1".to_owned()));
    assert!(
        !timing.due(WARM_GRACE),
        "the wheel left a cool-down armed behind the tooltip"
    );
}

/// Contract (design D3, "A label that changes under the still pointer updates in
/// place"): the press that flips Play to Pause leaves the tooltip painted, and
/// the next hover read on the same control swaps its words without a timer.
#[test]
fn a_label_change_under_a_still_pointer_updates_in_place() {
    let mut timing = Timing::cold();
    timing.machine.hover(Some(labelled(1, "Play")));
    timing.pass(SHOW_DELAY);

    timing.machine.dismiss(DismissKind::Interaction, Some(1));
    timing.machine.hover(Some(labelled(1, "Pause")));

    assert_eq!(timing.shown(), Some("Pause".to_owned()));
    assert!(!timing.due(WARM_GRACE), "the label change armed a deadline");
}

/// Contract (design D3): hover moving off the node an interaction suppressed
/// clears the suppression, so the node's tooltip shows again.
#[test]
fn moving_off_a_clicked_node_clears_the_suppression() {
    let mut timing = Timing::cold();
    timing.machine.dismiss(DismissKind::Interaction, Some(1));
    timing.leave();
    timing.hover(1);

    assert!(timing.pass(SHOW_DELAY), "the delay applies again");
    assert_eq!(timing.shown(), Some("tooltip 1".to_owned()));
}

/// Contract (design D3, "The pointer leaving the window hides the tooltip"): a
/// clear dismissal takes a painted tooltip away and suppresses nothing, so the
/// node the pointer still rests on arms its tooltip again.
#[test]
fn a_clear_dismissal_hides_and_suppresses_nothing() {
    let mut timing = Timing::cold();
    timing.hover(1);
    timing.pass(SHOW_DELAY);

    timing.machine.dismiss(DismissKind::Clear, Some(1));
    timing.hover(1);

    assert_eq!(timing.shown(), None);
    assert!(timing.pass(SHOW_DELAY), "the cleared node arms again");
}

/// Contract (design D3, "A wheel before the delay cancels the reveal"): a scroll
/// dismissal cancels the reveal that had not shown yet and suppresses nothing,
/// so a pointer that settles on the control afterwards arms the delay again.
#[test]
fn a_wheel_before_the_delay_cancels_without_suppressing() {
    let mut timing = Timing::cold();
    timing.hover(1);

    timing.machine.dismiss(DismissKind::Scroll, Some(1));
    timing.hover(1);

    assert_eq!(timing.shown(), None);
    assert!(timing.pass(SHOW_DELAY), "the scrolled node arms again");
    assert_eq!(timing.shown(), Some("tooltip 1".to_owned()));
}

// The hover extraction, over a mounted document.

/// The tooltip fixture's tree: a tooltipped button around a plain glyph, a
/// tooltipped container around an inner tooltipped button and an emptied
/// opt-out, a disabled button, and two sibling buttons with one text.
#[component]
fn TooltipFixture() -> Element {
    rsx! {
        div { style: "position: relative; width: 280px; height: 200px;",
            button {
                "data-tooltip": "Play",
                "data-test": "glyph-host",
                style: "position: absolute; left: 10px; top: 10px; width: 60px; height: 40px;",
                span { "data-test": "glyph", "▶" }
            }
            div {
                "data-tooltip": "Outer",
                "data-test": "outer",
                style: "position: absolute; left: 10px; top: 60px; width: 160px; height: 60px;",
                button {
                    "data-tooltip": "Inner",
                    "data-test": "inner",
                    style: "position: absolute; left: 10px; top: 10px; width: 60px; height: 30px;",
                    "inner"
                }
                span {
                    "data-tooltip": "",
                    "data-test": "opt-out",
                    style: "position: absolute; left: 90px; top: 10px; width: 40px; height: 30px;",
                    "off"
                }
            }
            button {
                "data-tooltip": "Close queue",
                "data-test": "disabled",
                disabled: true,
                style: "position: absolute; left: 10px; top: 130px; width: 40px; height: 30px;",
                "×"
            }
            button {
                "data-tooltip": "Play",
                "data-test": "sibling-a",
                style: "position: absolute; left: 180px; top: 10px; width: 40px; height: 30px;",
                "a"
            }
            button {
                "data-tooltip": "Play",
                "data-test": "sibling-b",
                style: "position: absolute; left: 180px; top: 130px; width: 40px; height: 30px;",
                "b"
            }
        }
    }
}

/// The laid-out fixture document.
fn document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new(TooltipFixture),
        DocumentConfig {
            viewport: Some(Viewport::new(400, 400, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    doc
}

/// The painted box carrying `marker`, in CSS pixels.
fn painted_box(doc: &DioxusDocument, marker: &str) -> TooltipRect {
    let dom = doc.inner();
    let selector = format!("[{marker}]");
    let id = dom
        .query_selector(&selector)
        .expect("the selector is valid")
        .unwrap_or_else(|| panic!("{marker} paints"));
    let rect = dom
        .get_client_bounding_rect(id)
        .expect("the box is laid out");
    TooltipRect {
        x: f32_from_f64(rect.x),
        y: f32_from_f64(rect.y),
        width: f32_from_f64(rect.width),
        height: f32_from_f64(rect.height),
    }
}

/// The tooltip the pointer resolves while it rests at `(x, y)`.
fn hover_at(doc: &DioxusDocument, x: f32, y: f32) -> Option<TooltipTarget> {
    doc.inner.borrow_mut().set_hover_to(x, y);
    hovered_tooltip(&doc.inner())
}

/// The tooltip the pointer resolves while it rests in the middle of the box
/// carrying `marker`.
fn hover(doc: &DioxusDocument, marker: &str) -> Option<TooltipTarget> {
    let anchor = painted_box(doc, marker);
    hover_at(
        doc,
        anchor.x + anchor.width / 2.0,
        anchor.y + anchor.height / 2.0,
    )
}

/// The node the element carrying `marker` is.
fn node_of(doc: &DioxusDocument, marker: &str) -> NodeId {
    doc.inner()
        .query_selector(&format!("[{marker}]"))
        .expect("the selector is valid")
        .unwrap_or_else(|| panic!("{marker} paints"))
}

/// Contract (design D2, "Resting on a child inside a tooltipped element"): the
/// glyph inside a tooltipped button resolves the button's tooltip, anchored to
/// the button's box.
#[test]
fn a_glyph_child_resolves_its_button() {
    let doc = document();
    let host = painted_box(&doc, "data-test='glyph-host'");

    let tooltip = hover(&doc, "data-test='glyph'").expect("the button carries a tooltip");

    assert_eq!(tooltip.text, "Play");
    assert_eq!(
        tooltip.anchor, host,
        "the anchor is the button's box, not the glyph's"
    );
}

/// Contract (design D2, "Nested elements with different tooltips"): the nearest
/// tooltipped ancestor decides, so an inner control beats its container.
#[test]
fn an_inner_control_beats_its_container() {
    let doc = document();

    let tooltip = hover(&doc, "data-test='inner'").expect("the inner button carries a tooltip");

    assert_eq!(tooltip.text, "Inner");
}

/// Contract (design D2): a tooltip attribute left empty is an opt-out, and it
/// answers no tooltip even inside a tooltipped container.
#[test]
fn an_emptied_tooltip_opts_out() {
    let doc = document();

    assert_eq!(hover(&doc, "data-test='opt-out'"), None);
}

/// Contract (design D2, "Hovering a disabled icon"): a disabled button stays
/// hit-testable, so its tooltip resolves as an enabled one's does.
#[test]
fn a_disabled_icon_resolves_its_tooltip() {
    let doc = document();

    let tooltip =
        hover(&doc, "data-test='disabled'").expect("the disabled button carries a tooltip");

    assert_eq!(tooltip.text, "Close queue");
}

/// Contract (design D2): two icons with one text are two targets, so sliding
/// between them moves the tooltip rather than reading as a no-op.
#[test]
fn two_icons_with_one_text_are_two_targets() {
    let doc = document();

    let first = hover(&doc, "data-test='sibling-a'").expect("the first button carries a tooltip");
    let second = hover(&doc, "data-test='sibling-b'").expect("the second button carries a tooltip");

    assert_eq!(first.text, second.text);
    assert_ne!(first.node_id, second.node_id);
}

/// Contract (design D3, "Clicking an icon dismisses its tooltip"), regression:
/// a press on a button's inner glyph suppresses the button that carries the
/// tooltip, not the glyph Blitz resolved. The dismissal used to record the
/// glyph's own id, so the button armed a reveal again under a pointer that never
/// left it.
#[test]
fn a_press_on_a_glyph_suppresses_the_button_that_carries_its_tooltip() {
    let doc = document();
    let glyph = painted_box(&doc, "data-test='glyph'");
    let host = painted_box(&doc, "data-test='glyph-host'");
    let pressed = hover_at(
        &doc,
        glyph.x + glyph.width / 2.0,
        glyph.y + glyph.height / 2.0,
    );
    assert_eq!(
        pressed.expect("the button carries a tooltip").anchor,
        host,
        "the press lands on the glyph inside the button"
    );
    assert_ne!(
        doc.inner().get_hover_node_id(),
        Some(node_of(&doc, "data-test='glyph-host'")),
        "the press's node is the glyph, one level inside the button"
    );

    let mut timing = Timing::cold();
    timing
        .machine
        .dismiss(DismissKind::Interaction, hovered_carrier(&doc.inner()));
    let resting = hover_at(&doc, host.x + host.width - 4.0, host.y + host.height - 4.0);
    timing.machine.hover(resting);

    assert_eq!(timing.shown(), None);
    assert!(
        !timing.pass(SHOW_DELAY),
        "the suppressed button armed a reveal again"
    );
}

// The placement geometry.

/// The window the placement tests place in, in CSS pixels.
const VIEWPORT: LayoutSize = LayoutSize {
    width: 400.0,
    height: 400.0,
};

/// The pinned collapsed rail (design D4), in CSS pixels.
const RAIL: LayoutSize = LayoutSize {
    width: 72.0,
    height: 400.0,
};

/// The bubble's least distance from the window's edge on a wide window, in CSS
/// pixels: the design's `EDGE_MARGIN`.
const EDGE_MARGIN: f32 = 6.0;

/// A 100 px wide, 24 px tall anchor at `(x, y)`.
fn anchor(x: f32, y: f32) -> TooltipRect {
    TooltipRect {
        x,
        y,
        width: 100.0,
        height: 24.0,
    }
}

/// A 24 px square icon at `(x, y)`, narrower than its bubble.
fn icon(x: f32, y: f32) -> TooltipRect {
    TooltipRect {
        x,
        y,
        width: 24.0,
        height: 24.0,
    }
}

/// Contract (design D4): the bubble prefers the space below its anchor, with
/// [`EDGE_MARGIN`] between them, and centres on the anchor.
#[test]
fn the_bubble_prefers_the_space_below_its_anchor() {
    let anchor = anchor(100.0, 100.0);

    let placed = place_tooltip(anchor, "Play", VIEWPORT);

    assert_eq!(placed.y, 130.0);
    assert!(placed.x > anchor.x, "a narrower bubble centres: {placed:?}");
    assert!(placed.x < anchor.x + anchor.width);
}

/// Contract (design D4, "Tooltip near the bottom edge flips above its anchor"):
/// an anchor that leaves no room below gets the bubble above it, inside the
/// window.
#[test]
fn a_bubble_flips_above_an_anchor_at_the_bottom_edge() {
    let anchor = anchor(100.0, 370.0);

    let placed = place_tooltip(anchor, "Play", VIEWPORT);

    assert!(placed.y < anchor.y, "the bubble sits above: {placed:?}");
    assert!(
        placed.y + placed.height <= anchor.y - EDGE_MARGIN + f32::EPSILON,
        "the bubble clears the anchor's gap: {placed:?}"
    );
}

/// Contract (design D4, "Tooltip near a side edge stays within the window"): an
/// anchor at the left edge clamps the bubble inside the margin.
#[test]
fn a_bubble_at_the_left_edge_clamps_inside_the_margin() {
    let icon = icon(0.0, 100.0);

    let placed = place_tooltip(icon, "Play", VIEWPORT);

    assert_eq!(placed.x, EDGE_MARGIN);
}

/// Contract (design D4): an anchor at the right edge clamps the bubble's right
/// edge inside the other margin.
#[test]
fn a_bubble_at_the_right_edge_clamps_inside_the_margin() {
    let icon = icon(VIEWPORT.width - 24.0, 100.0);

    let placed = place_tooltip(icon, "Play", VIEWPORT);

    assert!(
        (placed.x + placed.width - (VIEWPORT.width - EDGE_MARGIN)).abs() < 0.01,
        "the bubble's right edge keeps the margin: {placed:?}"
    );
}

/// Contract (design D4, the 72 px pinned collapsed rail): a two-word label wraps
/// inside the rail — a bubble no wider than the rail's margins allows, taller
/// than one line, and placed inside the rail.
#[test]
fn a_two_word_label_wraps_inside_the_pinned_rail() {
    let anchor = TooltipRect {
        x: 12.0,
        y: 100.0,
        width: 48.0,
        height: 24.0,
    };

    let placed = place_tooltip(anchor, "Expand panel", RAIL);
    let one_line = place_tooltip(anchor, "Expand panel", VIEWPORT);

    assert!((placed.max_width - (RAIL.width - 8.0)).abs() < 0.01);
    assert!(placed.width <= placed.max_width);
    assert!(
        placed.height > one_line.height,
        "the label wraps rather than overflows: {placed:?}"
    );
    assert!(placed.x >= 4.0 && placed.x + placed.width <= RAIL.width - 4.0 + 0.01);
}

// The root's layer, over a mounted root.

/// The root's tooltip contexts and the layer: what `App` provides and mounts
/// (design D3, D4), over the tooltip `visible` starts as.
fn layer_host((visible,): (Option<VisibleTooltip>,)) -> Element {
    let tooltip: Signal<Option<VisibleTooltip>> = use_signal(|| visible);
    provide_context(tooltip);
    let viewport = use_hook(ViewportSize::new);
    let provided_viewport = viewport.clone();
    let size: Signal<LayoutSize> = use_signal(|| VIEWPORT);
    use_hook(move || provided_viewport.provide(size));
    provide_context(viewport);
    rsx! {
        TooltipLayer {}
    }
}

/// A root mounting the layer over the tooltip `visible` starts as.
fn mounted_layer(visible: Option<VisibleTooltip>) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(layer_host, (visible,)),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// The painted bubble's `role` and `style`, or `None` while the layer paints no
/// bubble.
fn painted_bubble(doc: &DioxusDocument) -> Option<(String, String)> {
    let dom = doc.inner();
    let id = dom
        .query_selector("[data-tooltip-bubble]")
        .expect("the selector is valid")?;
    let node = dom.get_node(id)?;
    Some((
        node.attr("role".into())?.to_owned(),
        node.attr("style".into())?.to_owned(),
    ))
}

/// Contract (design D4): the layer paints nothing while no tooltip is visible,
/// so a hover that shows nothing shifts no layout and paints no empty bubble.
#[test]
fn the_layer_paints_no_bubble_while_no_tooltip_is_visible() {
    let doc = mounted_layer(None);

    assert_eq!(painted_bubble(&doc), None);
}

/// Contract (design D4): the layer paints the visible tooltip as a fixed
/// `role="tooltip"` bubble at the coordinates [`place_tooltip`] computed, and
/// takes no pointer input.
#[test]
fn the_layer_paints_the_visible_tooltip_where_the_placement_puts_it() {
    let anchor = anchor(100.0, 100.0);
    let tooltip = VisibleTooltip {
        text: "Play".to_owned(),
        anchor,
    };
    let placed = place_tooltip(anchor, "Play", VIEWPORT);

    let doc = mounted_layer(Some(tooltip));

    let (role, style) = painted_bubble(&doc).expect("the layer paints the bubble");
    assert_eq!(role, "tooltip");
    assert!(style.contains("position: fixed"), "{style}");
    assert!(style.contains("pointer-events: none"), "{style}");
    assert!(style.contains(&format!("left: {}px", placed.x)), "{style}");
    assert!(style.contains(&format!("top: {}px", placed.y)), "{style}");
}

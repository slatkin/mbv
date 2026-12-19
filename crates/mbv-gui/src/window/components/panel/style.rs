//! The panel's shared look (`gui-component-architecture` design D10): the box
//! every panel shape paints, the compact strip's still and progress line, the
//! ring the rail paints, the divider band, and the attributes that key each look
//! in the stylesheet. Every value is one of the panel tokens `assets/app.css`
//! sets at the look's own root, so no style here names a colour, size, or radius
//! of its own, and only this level paints them.

use dioxus_native::prelude::*;

use crate::window::arrangement::QUEUE_RAIL_WIDTH_PX;
use crate::window::panel::GuiPanelState;
use crate::window::resize::DIVIDER_WIDTH_PX;

/// One panel look: the values `assets/app.css` sets at the panel's `data-panel`
/// root. The set is closed: a shape the level does not paint has no look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PanelLook {
    /// The column a state paints its content in.
    Frame,
    /// The 72 px rail the collapse toggle paints.
    Rail,
    /// The compact strip a container shorter than 520 px paints.
    Strip,
    /// The draggable band over a column's seam.
    Divider,
}

impl PanelLook {
    /// The look's `data-panel` value.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::Rail => "rail",
            Self::Strip => "strip",
            Self::Divider => "divider",
        }
    }
}

/// The attribute that keys one look in the stylesheet.
fn look_attrs(look: PanelLook) -> Vec<Attribute> {
    vec![Attribute::new("data-panel", look.name(), None, false)]
}

/// The frame's attributes: its look and the state the measurement picked.
pub(super) fn frame_attrs(state: GuiPanelState) -> Vec<Attribute> {
    let mut attrs = look_attrs(PanelLook::Frame);
    attrs.push(Attribute::new(
        "data-panel-state",
        state.name(),
        None,
        false,
    ));
    attrs
}

/// The rail's attributes: its look and its own state marker. The rail paints
/// its frame itself, so no column wraps it.
pub(super) fn rail_attrs() -> Vec<Attribute> {
    let mut attrs = look_attrs(PanelLook::Rail);
    attrs.push(Attribute::new(
        "data-panel-state",
        GuiPanelState::Rail.name(),
        None,
        false,
    ));
    attrs
}

/// The strip's attributes: its look. The frame around it carries the state.
pub(super) fn strip_attrs() -> Vec<Attribute> {
    look_attrs(PanelLook::Strip)
}

/// The divider's attributes: its look and the drag's own look while the
/// divider holds one.
pub(super) fn divider_attrs(name: &'static str, dragging: bool) -> Vec<Attribute> {
    let mut attrs = look_attrs(PanelLook::Divider);
    attrs.push(Attribute::new("data-divider", name, None, false));
    if dragging {
        attrs.push(Attribute::new(
            "data-panel-divider-dragging",
            "",
            None,
            false,
        ));
    }
    attrs
}

/// The box every panel shape paints: the frame, the rail, and the strip share
/// these mechanics, and each look sets only the token values at its own root.
pub(super) fn panel_style() -> &'static str {
    concat!(
        "display: flex; ",
        "flex-direction: var(--panel-direction); ",
        "align-items: var(--panel-align); ",
        "height: var(--panel-height); ",
        "min-height: var(--panel-min-height); ",
        "flex-shrink: var(--panel-shrink); ",
        "padding: var(--panel-padding); ",
        "gap: var(--panel-gap); ",
        "background: var(--panel-fill); ",
    )
}

/// The rail's box: the panel box at the rail's width, which is the Queue panel's
/// collapsed width the window measures the Library column against — the
/// arrangement's number, not a look value.
pub(super) fn rail_style() -> String {
    format!("width: {QUEUE_RAIL_WIDTH_PX}px; {}", panel_style())
}

/// The divider's band: the grab width and its negative margins are the resize
/// arithmetic's numbers (`resize.rs`), so the two columns meet directly; the fill
/// and the cursor are the look's tokens.
pub(super) fn divider_style() -> String {
    format!(
        concat!(
            "width: {}px; ",
            "margin-inline: -{}px; ",
            "position: relative; ",
            "z-index: 10; ",
            "flex: none; ",
            "align-self: stretch; ",
            "border: 0; ",
            "padding: 0; ",
            "background: var(--panel-divider-fill); ",
            "cursor: var(--panel-divider-cursor); ",
        ),
        DIVIDER_WIDTH_PX,
        DIVIDER_WIDTH_PX / 2.0,
    )
}

/// The Queue divider's visible line: one pixel of `--canvas-border`, the Hero
/// pane's `border-l` look, laid on the seam's right so it sits on the Library
/// column's first pixel. It takes no pointer: the band under it keeps the drag.
pub(super) fn divider_line_style() -> String {
    format!(
        concat!(
            "position: absolute; ",
            "top: 0; ",
            "bottom: 0; ",
            "left: {}px; ",
            "width: 1px; ",
            "background: var(--canvas-border); ",
            "pointer-events: none; ",
        ),
        DIVIDER_WIDTH_PX / 2.0,
    )
}

/// The name the pinned window's edge handle carries as its `data-divider`.
const PIN_EDGE_NAME: &str = "pin-edge";

/// The pinned window's inner-edge handle attributes (`pin/edge_handle.rs`): the
/// divider's look and its drag look, under the handle's own name.
pub(crate) fn pin_edge_attrs(dragging: bool) -> Vec<Attribute> {
    divider_attrs(PIN_EDGE_NAME, dragging)
}

/// The pinned window's inner-edge handle band: the divider's look, laid absolutely
/// over the panel row's edge away from the dock, full height and above the
/// columns. `handle_on_right` places it on the right edge.
pub(crate) fn pin_edge_style(handle_on_right: bool) -> String {
    let side = if handle_on_right { "right" } else { "left" };
    format!(
        concat!(
            "position: absolute; ",
            "top: 0; ",
            "bottom: 0; ",
            "{}: 0; ",
            "width: {}px; ",
            "z-index: 10; ",
            "border: 0; ",
            "padding: 0; ",
            "background: var(--panel-divider-fill); ",
            "cursor: var(--panel-divider-cursor); ",
        ),
        side, DIVIDER_WIDTH_PX,
    )
}

/// The compact strip's still: the artwork's box at the strip's leading edge.
pub(super) fn still_style() -> &'static str {
    concat!(
        "display: flex; ",
        "flex-shrink: 0; ",
        "align-items: center; ",
        "justify-content: center; ",
        "overflow: hidden; ",
        "width: var(--panel-still-width); ",
        "height: var(--panel-still-height); ",
        "border-radius: var(--panel-still-radius); ",
    )
}

/// The compact strip's thin progress line: the track the played fraction fills.
pub(super) fn progress_track_style() -> &'static str {
    concat!(
        "display: block; ",
        "overflow: hidden; ",
        "height: var(--panel-progress-height); ",
        "border-radius: var(--panel-progress-radius); ",
        "background: var(--panel-progress-track); ",
    )
}

/// The played fraction of the strip's progress line, clamped to `[0, 1]` by the
/// playhead the strip reads.
pub(super) fn progress_fill_style(fraction: f64) -> String {
    format!(
        concat!(
            "display: block; ",
            "height: 100%; ",
            "border-radius: var(--panel-progress-radius); ",
            "width: {}%; ",
            "background: var(--panel-progress-fill); ",
        ),
        fraction * 100.0,
    )
}

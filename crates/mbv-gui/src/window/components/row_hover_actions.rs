//! The rows' hover controls (gui-row-hover-actions design D1, D2): one part
//! paints Play, Enqueue, Shuffle, and Expand/collapse in that fixed order
//! at the trailing end of a Library row, so every row surface shows the same
//! controls in the same order.
//!
//! The part holds no state and owns no behaviour. A row painter passes one
//! callback per control it offers — `None` for a control its row does not
//! have, and only the controls with a callback paint — plus the node's open
//! state, which picks the toggle's glyph: [`ChevronDown`] while the node is
//! closed and a press expands it, [`ChevronUp`] while it is open and a press
//! collapses it. Each control runs the same path as the row's gesture or its
//! right-click menu entry (design D4), so the part adds no new action.
//!
//! The part is a sibling of the row's `<button>`, never a child: the row
//! button keeps its own semantics, as the queue's controls do. A press or a
//! double-click on a control stops at the control, so it never reaches the
//! row's pick or its double-click. The reveal is `assets/app.css`'s work on
//! the row host's `:hover` (no window hover state, no rest delay): the part
//! rests hidden and paints the row's own fill (`--row-fill`) behind it while
//! it covers the row's trailing text.
//!
//! The part's [`HoverActionsLook`] picks those two places apart: the `Row` look
//! is the row's own, and the `Card` look is the summary panel's Carousel card's,
//! which `assets/app.css` centres in the card's art as an accent Play and a
//! `bg_dim` Enqueue. The look changes paint only: the part owns no act.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::hover_action::HoverAction;

/// The square one hover control paints, in CSS pixels: the Queue row's own Play
/// control reserves the same square (design D6). The control's look sets the
/// same square in `assets/app.css`, so the Queue row's own sizing of the
/// control cannot drift from the look.
pub(crate) const ROW_HOVER_ACTION_PX: u16 = 24;

/// The two places the part paints (design D5 of `gui-ui-refresh`): the list
/// row's trailing ghost controls, and the summary panel Carousel card's pair
/// centred in the card's art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HoverActionsLook {
    /// The list row's look: the small ghost controls at the row's trailing end,
    /// over the row's own fill clear of its divider.
    #[default]
    Row,
    /// The Carousel card's look: the accent Play and the `bg_dim` Enqueue, side
    /// by side in the card's art above its band.
    Card,
}

impl HoverActionsLook {
    /// The look's `data-hover-actions-look` value, which `assets/app.css` keys
    /// the look's rules on.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Row => "row",
            Self::Card => "card",
        }
    }
}

/// The props of the hover controls: one callback per control the row offers,
/// the node's open state for the toggle's glyph, and the look it paints in.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct RowHoverActionsProps {
    /// Play the row; `None` on a row that cannot play.
    #[props(default)]
    pub on_play: Option<Callback<()>>,
    /// Add the row to the queue; `None` on a row that offers no Add.
    #[props(default)]
    pub on_queue: Option<Callback<()>>,
    /// Shuffle the row's items; `None` on a row that is no collection.
    #[props(default)]
    pub on_shuffle: Option<Callback<()>>,
    /// Open or close the row's node; `None` on a row that is no tree parent.
    #[props(default)]
    pub on_toggle: Option<Callback<()>>,
    /// Whether the row's node is open: it picks the toggle's glyph, so the
    /// control shows which of the two a press does now.
    #[props(default)]
    pub open: bool,
    /// The row's own name: when it is set, the Play control's accessible name
    /// composes as `Play {row_name}`, so a list of rows exposes a distinct Play
    /// control per row. `None` leaves the plain `Play`.
    #[props(default)]
    pub row_name: Option<String>,
    /// The place the controls paint in: the list row's trailing end, or the
    /// Carousel card's art.
    #[props(default)]
    pub look: HoverActionsLook,
}

/// One control: CONTROL BASE's hover action, at the control's label, its short
/// tooltip, and its hook, whose press stops at the control before it runs
/// `onpress`.
fn action_button(
    action: &'static str,
    label: &str,
    tooltip: &str,
    onpress: Callback<()>,
    glyph: ControlGlyph,
) -> Element {
    rsx! {
        HoverAction {
            action,
            label: label.to_owned(),
            tooltip: tooltip.to_owned(),
            glyph,
            onpress,
        }
    }
}

/// The rows' hover controls: Play, Enqueue, Shuffle, and Expand/collapse,
/// each painted only while its callback is set.
#[component]
pub fn RowHoverActions(props: RowHoverActionsProps) -> Element {
    let on_play = props.on_play;
    let on_queue = props.on_queue;
    let on_shuffle = props.on_shuffle;
    let on_toggle = props.on_toggle;
    let open = props.open;
    let look = props.look.name();
    // The Play control's accessible name: the row's own name when the painter
    // passed one, so `N` rows never expose `N` identical Play buttons.
    let play_label = props
        .row_name
        .as_deref()
        .map_or_else(|| "Play".to_owned(), |name| format!("Play {name}"));
    rsx! {
        div {
            class: "row-hover-actions",
            role: "group",
            "aria-label": "Row actions",
            "data-row-hover-actions": "",
            "data-hover-actions-look": "{look}",
            if let Some(on_play) = on_play {
                { action_button("play", &play_label, "Play", on_play, ControlGlyph::Play) }
            }
            if let Some(on_queue) = on_queue {
                { action_button("queue", "Enqueue", "Enqueue", on_queue, ControlGlyph::Plus) }
            }
            if let Some(on_shuffle) = on_shuffle {
                { action_button("shuffle", "Shuffle", "Shuffle", on_shuffle, ControlGlyph::Shuffle) }
            }
            if let Some(on_toggle) = on_toggle {
                {
                    let label = if open { "Collapse" } else { "Expand" };
                    let glyph = if open {
                        ControlGlyph::ChevronUp
                    } else {
                        ControlGlyph::ChevronDown
                    };
                    action_button("toggle", label, label, on_toggle, glyph)
                }
            }
        }
    }
}

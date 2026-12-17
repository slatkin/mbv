//! TREE's collection band (change `tree-list-visual-hierarchy` design D4): a
//! tree list's top-level row — a Shows section (`RECENT`, `#`, `A…`) and a
//! Music collection. The band is the surface the well under it is cut into, so
//! it is raised where every row under it is flat: its own `--ef-bg1` fill, its
//! label in the mono face upper-cased and letter-spaced, and no line anywhere
//! on it.
//!
//! The chevron comes first and names the row's open state, the label follows
//! it, and the row's count follows the label — not the row's right end, so the
//! band reads as one phrase. The count is the neutral row's own `trailing`
//! text, so a projection that names a section's count names it here. Because
//! the count no longer sits at the trailing end, the band asks the hover
//! controls for no `--row-hover-end` inset: its only control is its
//! Expand/collapse toggle.
//!
//! The hover controls anchor in the row button's own box, not in the host, so a
//! control at their trailing end stops where the button stops. A band that
//! shares its bar with an inline switch therefore keeps its control clear of the
//! switch's options by layout: no inset is measured, and the switch option under
//! the pointer stays the option's own press.
//!
//! Every fact the row paints is data: the neutral row the core minted and the
//! window's row state. The band paints no rail, no swatch, and no divider. The
//! fill names the host's `--row-fill`, as every row's does, and the row button
//! carries it too: the button is the box the shared hover veil is painted on,
//! so the fill sits there, under the box rather than over it, and a hovered
//! band shows the veil across its whole box.
//!
//! The tree level paints the row through its sealed `paint_row` hook, so the
//! shared row host carries no tree look.
//!
//! A row that offers an inline switch (change `homevideos-grouped-tree-view`
//! design D4) paints it beside its own button while the band is open, never
//! inside it: the band's hover host is one flex bar holding the button's box
//! and the segmented control as siblings, so a switch option is its own press
//! and the row's toggle keeps the button's semantics. While the band is closed,
//! the switch stays hidden and the row button spans the whole host.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiChoiceKey, GuiRowSwitchFrame};
use crate::window::components::list::host::{face_class, row_host_style, row_markers};
use crate::window::components::list::row::LevelRow;
use crate::window::icons::{ChevronDown, ChevronRight};
use crate::window::theme::{EfToken, ef_var};
use crate::window::truncate::{TextStyle, Truncate};

use super::TreeExtra;
use super::geometry::{TREE_BAND_ROW_HEIGHT, TREE_GAP_PX, TREE_INSET_PX};

/// The gap the band keeps above its box, in logical pixels (design D4): the
/// group gap, filled with the level's own `--ef-bg0`, which separates the band
/// from the rows above it. The band's row height holds it (design D2).
const BAND_GAP_TOP_PX: f32 = 2.0;

/// The band box's height, in logical pixels (design D2, D4): the band row's
/// height less the gap above it.
const BAND_BOX_PX: f32 = TREE_BAND_ROW_HEIGHT - BAND_GAP_TOP_PX;

/// The chevron's glyph size, in CSS pixels (design D4): the brief's 12 px mark.
const CHEVRON_PX: u16 = 12;

/// The label's font size, in CSS pixels (design D4): the brief's mono 12 px.
const LABEL_FONT_PX: f32 = 12.0;

/// The label's weight (design D4): the brief's regular band label.
const LABEL_WEIGHT: f32 = 400.0;

/// The label's letter spacing, in em (design D4): the brief's 0.14 em, the
/// same tracking the app's heading face carries.
const LABEL_TRACKING_EM: f32 = 0.14;

/// The count's font size, in CSS pixels (design D4): the brief's mono 11 px.
const COUNT_FONT_PX: f32 = 11.0;

/// The inline switch's height, in CSS pixels (change
/// `homevideos-grouped-tree-view` design D4): short of the 30 px band box, so
/// the control sits inside the band rather than filling it.
const SWITCH_HEIGHT_PX: f32 = 20.0;

/// The inline switch's gap from the row button, in logical pixels (design D4):
/// the two siblings of the band's one flex bar.
const SWITCH_GAP_PX: f32 = 8.0;

/// The inline switch's option font size, in CSS pixels (design D4): the band's
/// mono face, one step under its count.
const SWITCH_FONT_PX: f32 = 10.0;

/// The box the row button paints in, and the one box the shared hover controls
/// are positioned in: `position: relative` is what anchors them, so their
/// trailing end is the button's trailing end (design D4).
const FACE_BOX: &str = "position: relative; height: 100%; box-sizing: border-box;";

/// The band's four outer boxes (design D3, D4): the strip holding the gap
/// above the band, the hover host that carries the band's raised fill as
/// `--row-fill`, the button's face box that the hover controls anchor in, and
/// the row button that wears the same fill.
struct BandBoxes {
    /// The strip: the gap above the band, in the level's own tone.
    strip: String,
    /// The hover host: the band's fill, and the flex bar a switch shares.
    host: String,
    /// The button's box, and the containing block of the hover controls.
    face: String,
    /// The row button: the same fill, so the shared hover veil shows across it.
    button: String,
}

/// The band's four outer boxes for `fill` (design D3, D4). `bar` is whether
/// the band splits its box with an inline switch (change
/// `homevideos-grouped-tree-view` design D4): the host then paints as one flex
/// bar, the face box takes the bar's remaining width, and the button fills the
/// face box.
fn band_boxes(fill: &str, bar: bool) -> BandBoxes {
    // The strip (design D4): the 2 px gap above the band in the level's own
    // tone, outside the hover host so the hover host and its hover controls
    // span only the 30 px raised band rather than jutting into the gap above
    // it.
    let strip = format!(
        "height: 100%; box-sizing: border-box; padding-top: {BAND_GAP_TOP_PX}px; background: {};",
        ef_var(EfToken::Bg0),
    );
    let host = if bar {
        format!(
            "{} display: flex; align-items: center;",
            row_host_style(fill, 0.0)
        )
    } else {
        row_host_style(fill, 0.0)
    };
    // The face box (design D4): the button's own box, and the box the shared
    // hover controls anchor in, so a control at its trailing end stops at the
    // button's trailing end — clear of a switch beside it, with no measured
    // inset. A band that shares its bar with a switch makes the box a flex item
    // of the bar, and the button fills it.
    let face = if bar {
        format!("{FACE_BOX} display: flex; align-items: center; flex: 1 1 0%; min-width: 0;")
    } else {
        FACE_BOX.to_owned()
    };
    // The button box (design D4): the band's own fill, carried by the button
    // itself rather than by the box under it, so the shared hover veil keeps
    // showing over the whole band (the stylesheet paints it on the row button)
    // while the band still paints raised. No divider, no rail. A band that
    // shares its bar with a switch gives the button the rest of the face box.
    let width = if bar {
        " flex: 1 1 0%; min-width: 0; width: auto;"
    } else {
        ""
    };
    let button = format!(
        "height: 100%; box-sizing: border-box; padding: 0; border: 0; border-radius: 0; text-align: left; cursor: pointer; background: {fill};{width}"
    );
    BandBoxes {
        strip,
        host,
        face,
        button,
    }
}

/// The band: the raised box, its state chevron, its upper-cased label, and its
/// count, in the hover host.
pub(super) fn band(paint: &LevelRow<'_, TreeExtra>) -> Element {
    let row = paint.row;
    let state = paint.state;
    let handlers = paint.handlers;
    let mut reveal = paint.reveal;
    let actions = paint.actions.clone();
    let open = state.open == Some(true);

    // The band's fill (design D3, D4): its own raised tone, the surface every
    // row under it is cut into. A press picks nothing on a band, so no other
    // fill applies. It lives on the host as `--row-fill`, so the row button and
    // the hover controls paint the same fill.
    let fill = ef_var(EfToken::Bg1);
    // The row's inline switch (change `homevideos-grouped-tree-view` design
    // D4): a zero-or-one control painted beside the row button while the band
    // is open, never inside it, so a choice is its own press and a closed band
    // hides the switch.
    let inline_switch = open
        .then_some(row.switch.as_ref())
        .flatten()
        .map(|switch| switch_bar(switch, &handlers.row_choice));
    // The band's one flex bar (design D4): a band that paints a switch shares
    // its box between the row button and the control, and every other band
    // keeps the button filling the host.
    let boxes = band_boxes(fill, inline_switch.is_some());

    // The band box (design D4): the chevron, the label, and the count, on the
    // button's fill. It paints no fill of its own, so the button's fill and the
    // veil over it show through the whole band.
    let box_style = format!(
        "height: {BAND_BOX_PX}px; width: 100%; box-sizing: border-box; display: flex; align-items: center; gap: {TREE_GAP_PX}px; padding: 0 {TREE_INSET_PX}px;"
    );

    // The label and the chevron (design D3, D4): an open band paints the green
    // tone on both, and a closed band the label's rest tone beside the count's
    // muted chevron.
    let (tone, chevron_tone) = if open {
        (ef_var(EfToken::Green), ef_var(EfToken::Green))
    } else {
        (ef_var(EfToken::Grey1), ef_var(EfToken::Grey0))
    };
    let label_css = format!(
        "font-family: var(--font-mono); font-weight: {LABEL_WEIGHT}; letter-spacing: {LABEL_TRACKING_EM}em; color: {tone};"
    );
    // The label is the row's title upper-cased in Rust (design D4), so the cut
    // measures the text the band paints.
    let label = row.cells.title.to_uppercase();
    let count = row
        .cells
        .trailing
        .as_ref()
        .filter(|trailing| !trailing.text.is_empty())
        .map(|trailing| trailing.text.clone());
    let count_css = format!(
        "font-family: var(--font-mono); font-size: {COUNT_FONT_PX}px; letter-spacing: 0; color: {};",
        ef_var(EfToken::Grey0)
    );

    let (glyph, mark) = if open {
        (
            rsx! { ChevronDown { size: CHEVRON_PX, color: chevron_tone } },
            "chevron-down",
        )
    } else {
        (
            rsx! { ChevronRight { size: CHEVRON_PX, color: chevron_tone } },
            "chevron-right",
        )
    };

    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    let row_class = face_class(row.expandable);
    rsx! {
        div {
            style: "{boxes.strip}",
            div {
                class: "row-hover-host row-hover-row",
                style: "{boxes.host}",
                // The button's face box (design D4): the hover controls' own
                // containing block, so their trailing end is the button's, and
                // a switch beside the button is never covered by them.
                div {
                    style: "{boxes.face}",
                    button {
                        "type": "button",
                        class: "{row_class}",
                        style: "{boxes.button}",
                        onclick: move |event: MouseEvent| press.call(event),
                        ondoubleclick: move |_| double.call(()),
                        oncontextmenu: move |event: MouseEvent| context.call(event),
                        onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
                        ..row_markers(row, state),
                        div {
                            style: "{box_style}",
                            span {
                                class: "flex-none",
                                style: "display: flex; align-items: center;",
                                "data-band-chevron": "{mark}",
                                {glyph}
                            }
                            Truncate {
                                text: label.clone(),
                                class: "min-w-0",
                                css: label_css,
                                style: TextStyle::mono(LABEL_FONT_PX, LABEL_WEIGHT).tracking(LABEL_TRACKING_EM),
                                attrs: vec![Attribute::new("data-list-title", label.clone(), None, false)],
                            }
                            if let Some(count) = count {
                                span {
                                    class: "flex-none",
                                    style: "{count_css}",
                                    "data-list-trailing": "{count}",
                                    "{count}"
                                }
                            }
                        }
                    }
                    {actions}
                }
                {inline_switch}
            }
        }
    }
}

/// The band's inline switch (change `homevideos-grouped-tree-view` design D4):
/// the single choice the row offers, as a segmented control beside the row
/// button. It is a `radiogroup` of `radio` buttons — never a button inside the
/// row's own button — and each option stops its press at itself, so the row's
/// own press (a toggle, or a pinned band's scroll) never runs with a choice.
/// The handler `choose` already names the row, so an option hands it only its
/// own key.
fn switch_bar(switch: &GuiRowSwitchFrame, choose: &Callback<GuiChoiceKey>) -> Element {
    // The track: the switcher's at-rest fill and the controls' border, the
    // shape the app's segmented controls carry, sized under the band's box.
    let track_style = format!(
        "display: flex; align-items: center; flex: none; height: {SWITCH_HEIGHT_PX}px; box-sizing: border-box; margin-left: {SWITCH_GAP_PX}px; margin-right: {TREE_INSET_PX}px; border: 1px solid {}; border-radius: 4px; overflow: hidden; background: {};",
        ef_var(EfToken::Bg4),
        ef_var(EfToken::Bg2),
    );
    let options: Vec<Element> = switch
        .options
        .iter()
        .map(|option| {
            // The chosen option takes the raised control fill and the primary
            // ink; the others stay on the track's own fill, muted.
            let (fill, ink) = if option.active {
                (ef_var(EfToken::Bg4), ef_var(EfToken::Fg))
            } else {
                ("transparent", ef_var(EfToken::Grey2))
            };
            let option_style = format!(
                "height: 100%; box-sizing: border-box; display: flex; align-items: center; padding: 0 6px; border: 0; border-radius: 0; cursor: pointer; background: {fill}; font-family: var(--font-mono); font-size: {SWITCH_FONT_PX}px; letter-spacing: 0; color: {ink};"
            );
            let emit = *choose;
            let key = option.key.clone();
            let label = option.label.clone();
            rsx! {
                button {
                    "type": "button",
                    role: "radio",
                    "aria-checked": "{option.active}",
                    "data-row-switch-option": "{option.key}",
                    style: "{option_style}",
                    onpointerdown: move |event: PointerEvent| event.stop_propagation(),
                    onclick: move |event: MouseEvent| {
                        event.stop_propagation();
                        emit.call(key.clone());
                    },
                    "{label}"
                }
            }
        })
        .collect();
    rsx! {
        div {
            role: "radiogroup",
            "aria-label": "{switch.label}",
            "data-row-switch": "{switch.label}",
            style: "{track_style}",
            for option in options {
                {option}
            }
        }
    }
}

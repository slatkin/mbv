//! TREE's collection band (change `tree-list-visual-hierarchy` design D4; design
//! D7 of `gui-ui-refresh`): a tree list's top-level row — a Shows section
//! (`RECENT`, `#`, `A…`) and a Music collection. The band is the surface the
//! well under it is cut into, so it is raised where every row under it is flat:
//! its own `--ef-bg1` fill, its 44 px line, its range in the heading role, and
//! no line anywhere on it.
//!
//! The chevron comes first and names the row's open state, the label follows
//! it, and the row's count follows the label — not the row's right end, so the
//! band reads as one phrase. The count is the neutral row's own `trailing`
//! text, so a projection that names a section's count names it here. Because
//! the count no longer sits at the trailing end, the band asks the hover
//! controls for no `--row-hover-end` inset: its only control is its
//! Expand/collapse toggle.
//!
//! The range is the destination's accent while the group is open: the chevron
//! and the range read `--library-accent`, which the Library panel's root writes
//! (design D4). A closed group keeps the secondary grey on its range.
//!
//! The hover controls anchor in the row button's own box, not in the host, so a
//! control at their trailing end stops where the button stops.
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

use dioxus_native::prelude::*;

use crate::window::components::list::host::{face_class, row_host_style, row_markers};
use crate::window::components::list::row::LevelRow;
use crate::window::icons::{ChevronDown, ChevronRight};
use crate::window::theme::{EfToken, ef_var};
use crate::window::tokens::TypeRole;
use crate::window::truncate::Truncate;

use super::TreeExtra;
use crate::window::components::list::geometry::{TREE_BAND_ROW_HEIGHT, TREE_GAP_PX};

use super::geometry::TREE_INSET_PX;

/// The gap the band keeps above its box, in logical pixels (design D4): the
/// group gap, filled with the level's own `--ef-bg0`, which separates the band
/// from the rows above it. The band's row height holds it (design D2).
const BAND_GAP_TOP_PX: f32 = 2.0;

/// The band box's height, in logical pixels (design D2, D4): the band row's
/// height less the gap above it.
const BAND_BOX_PX: f32 = TREE_BAND_ROW_HEIGHT - BAND_GAP_TOP_PX;

/// The chevron's glyph size, in CSS pixels (design D7 of `gui-ui-refresh`): the
/// letter-group header's 16 px mark.
const CHEVRON_PX: u16 = 16;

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
    /// The hover host: the band's fill.
    host: String,
    /// The button's box, and the containing block of the hover controls.
    face: String,
    /// The row button: the same fill, so the shared hover veil shows across it.
    button: String,
}

/// The band's four outer boxes for `fill` (design D3, D4).
fn band_boxes(fill: &str) -> BandBoxes {
    // The strip (design D4): the 2 px gap above the band in the level's own
    // tone, outside the hover host so the hover host and its hover controls
    // span only the 42 px raised band rather than jutting into the gap above
    // it.
    let strip = format!(
        "height: 100%; box-sizing: border-box; padding-top: {BAND_GAP_TOP_PX}px; background: {};",
        ef_var(EfToken::Bg0),
    );
    let host = row_host_style(fill, 0.0);
    // The face box (design D4): the button's own box, and the box the shared
    // hover controls anchor in, so a control at its trailing end stops at the
    // button's trailing end.
    let face = FACE_BOX.to_owned();
    // The button box (design D4): the band's own fill, carried by the button
    // itself rather than by the box under it, so the shared hover veil keeps
    // showing over the whole band (the stylesheet paints it on the row button)
    // while the band still paints raised. No divider, no rail.
    let button = format!(
        "height: 100%; box-sizing: border-box; padding: 0; border: 0; border-radius: 0; text-align: left; cursor: pointer; background: {fill};"
    );
    BandBoxes {
        strip,
        host,
        face,
        button,
    }
}

/// The title the band paints, upper-cased: a letter range separates its ends
/// with an en dash, and every other title paints unchanged. The shape rule is
/// two single letters joined by one hyphen — the shape `GuiLetterGroup::title`
/// mints, `A-C` through `Y-Z` — so a podcast show, a Music collection, or a
/// feed section named `TECH-WISE` keeps its own hyphen.
fn painted_title(title: &str) -> String {
    let mut chars = title.chars();
    let shape = (chars.next(), chars.next(), chars.next(), chars.next());
    let is_range = match shape {
        (Some(first), Some('-'), Some(last), None) => {
            first.is_ascii_alphabetic() && last.is_ascii_alphabetic()
        }
        _ => false,
    };
    if is_range {
        title.replace('-', "–").to_uppercase()
    } else {
        title.to_uppercase()
    }
}

/// The band: the raised box, its state chevron, its upper-cased range, and its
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
    let boxes = band_boxes(fill);

    // The band box (design D4): the chevron, the label, and the count, on the
    // button's fill. It paints no fill of its own, so the button's fill and the
    // veil over it show through the whole band.
    let box_style = format!(
        "height: {BAND_BOX_PX}px; width: 100%; box-sizing: border-box; display: flex; align-items: center; gap: {TREE_GAP_PX}px; padding: 0 {TREE_INSET_PX}px;"
    );

    // The range and the chevron (design D7 of `gui-ui-refresh`): an open group
    // paints the destination's accent on both, and a closed group the range's
    // rest tone beside the count's muted chevron. The range's rest tone is the
    // secondary grey, which keeps 4.5:1 where `--ef-grey1` did not (D3 of
    // `gui-ui-refresh`).
    let (tone, chevron_tone) = if open {
        ("var(--library-accent)", "var(--library-accent)")
    } else {
        (ef_var(EfToken::Grey2), ef_var(EfToken::Grey0))
    };
    // The range is a heading (design D7): the sans face at its own weight. The
    // cut measures the role it paints.
    let label_role = TypeRole::Heading;
    let label_css = format!("{} color: {tone};", label_role.css());
    // The painted range separates its ends with an en dash, and the row key and
    // the saved open-section value keep the hyphen, so a saved launch file still
    // names this group (design D7). The cut measures the text the band paints.
    let label = painted_title(&row.cells.title);
    let count = row
        .cells
        .trailing
        .as_ref()
        .filter(|trailing| !trailing.text.is_empty())
        .map(|trailing| trailing.text.clone());
    // The count is a number, so it keeps the mono face at the small number role
    // (D1 of `gui-ui-refresh`).
    let count_css = format!(
        "{} color: {};",
        TypeRole::SmallNumber.css(),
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
                // containing block, so their trailing end is the button's.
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
                                style: label_role.text_style(),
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
            }
        }
    }
}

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
//! controls for no `--row-hover-end` inset.
//!
//! The hover controls anchor in the row button's own box, not in the host, so a
//! control at their trailing end stops where the button stops.
//!
//! Every fact the row paints is data: the neutral row the core minted and the
//! window's row state. The band paints no rail, no swatch, and no divider. The
//! host sets `--row-fill` to the band's fill, and the row button reads that
//! custom property, so the stylesheet's hover can change the whole band's fill
//! in one place.
//!
//! The tree level paints the row through its sealed `paint_row` hook, so the
//! shared row host carries no tree look.

use dioxus_native::prelude::*;

use crate::window::components::list::host::{face_class, row_host_style, row_markers};
use crate::window::components::list::row::LevelRow;
use crate::window::icons::library::{Folder, FolderOpen};
use crate::window::icons::{ChevronDown, ChevronRight};
use crate::window::theme::{EfToken, canvas_var, ef_var};
use crate::window::truncate::{TextStyle, Truncate, text_width};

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

/// The chevron's box, in CSS pixels: the 12 px slot the label starts after, so
/// the label does not move when the glyph is larger.
const CHEVRON_BOX_PX: u16 = 12;

/// The chevron glyph's size, in CSS pixels: a 16 px Lucide glyph, which paints
/// a 4 by 8 px chevron. It overflows the 12 px box and is centred in it.
const CHEVRON_PX: u16 = 16;

/// The chevron's stroke width in Lucide units: 2.4 units at 16 px paint 1.6 px.
const CHEVRON_STROKE: f32 = 2.4;

/// A letter-group header's left inset, in logical pixels: the folder icon
/// starts 12 px from the row edge.
const LETTER_ICON_INSET_PX: f32 = 12.0;

/// A letter-group header's folder icon size, in CSS pixels.
const LETTER_ICON_PX: u16 = 16;

/// The gap between a letter-group folder icon (12..28 px) and its tile
/// (36..82 px), in logical pixels.
const LETTER_ICON_TILE_GAP_PX: f32 = 8.0;

/// A letter-group header's filled tile width, in logical pixels, for every
/// group including `#`.
const LETTER_TILE_WIDTH_PX: f32 = 46.0;

/// A letter-group header's filled tile height, in logical pixels.
const LETTER_TILE_HEIGHT_PX: f32 = 22.0;

/// A letter-group header's filled tile corner radius, in logical pixels.
const LETTER_TILE_RADIUS_PX: f32 = 4.0;

/// The gap between a letter-group tile's right edge and its count, in logical
/// pixels.
const LETTER_TILE_COUNT_GAP_PX: f32 = 10.0;

/// The label's font size, in CSS pixels (design D4): the canvas's 14 px caps.
const LABEL_FONT_PX: f32 = 14.0;

/// The label's weight (design D4): the mockup's medium band label, the same
/// weight open and closed.
const LABEL_WEIGHT: f32 = 500.0;

/// The label's letter spacing, in em (design D4): the brief's 0.14 em, the
/// same tracking the app's heading face carries.
const LABEL_TRACKING_EM: f32 = 0.14;

/// The count's font size, in CSS pixels (design D4): the brief's mono 11 px.
const COUNT_FONT_PX: f32 = 11.0;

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
    // span only the 30 px raised band rather than jutting into the gap above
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
    // The button box (design D4): the band's fill, read from the host's
    // `--row-fill`, so the stylesheet's hover can change the fill of the whole
    // band in one place. No divider, no rail.
    let button = "height: 100%; box-sizing: border-box; padding: 0; border: 0; border-radius: 0; text-align: left; cursor: pointer; background: var(--row-fill);".to_owned();
    BandBoxes {
        strip,
        host,
        face,
        button,
    }
}

/// The band: the raised box, its leading state mark, its upper-cased label,
/// and its count, in the hover host. A letter-group header replaces the
/// chevron with a Lucide folder icon (`folder` / `folder-open`) beside a fixed
/// filled tile behind the label; every other collection band keeps the chevron.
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

    // The label is the row's title upper-cased in Rust (design D4), so the cut
    // measures the text the band paints, over the style the measure reads.
    let label = row.cells.title.to_uppercase();
    let count = row
        .cells
        .trailing
        .as_ref()
        .filter(|trailing| !trailing.text.is_empty())
        .map(|trailing| trailing.text.clone());

    let inner = if row.letter_group {
        letter_group_body(&label, count.as_deref(), open)
    } else {
        collection_body(&label, count.as_deref(), open)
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
                        {inner}
                    }
                    {actions}
                }
            }
        }
    }
}

/// The count's shared text style (design D4): the brief's mono 11 px in the
/// foreground tone.
fn count_css() -> String {
    format!(
        "font-family: var(--font-mono); font-size: {COUNT_FONT_PX}px; font-weight: 400; letter-spacing: 0; \
         font-variant-numeric: tabular-nums; color: {};",
        ef_var(EfToken::Fg)
    )
}

/// A letter-group header's content: a 16 px Lucide folder icon 12 px from the
/// row edge, a 46 × 22 px rounded tile 36 px from the row edge holding the
/// centred label, and the count 10 px past the tile's right edge. Icon and
/// colour swap on `open` with fixed geometry so nothing shifts.
fn letter_group_body(label: &str, count: Option<&str>, open: bool) -> Element {
    let icon_tone = ef_var(EfToken::Fg);
    let (tile_bg, label_tone, icon_mark, tile_state, glyph) = if open {
        (
            ef_var(EfToken::Green),
            ef_var(EfToken::BgDim).to_owned(),
            "folder-open",
            "expanded",
            rsx! { FolderOpen { size: LETTER_ICON_PX, color: icon_tone, class: "flex-none" } },
        )
    } else {
        (
            ef_var(EfToken::Bg4),
            canvas_var("letter-tile-fg"),
            "folder",
            "collapsed",
            rsx! { Folder { size: LETTER_ICON_PX, color: icon_tone, class: "flex-none" } },
        )
    };
    let box_style = format!(
        "height: {BAND_BOX_PX}px; width: 100%; box-sizing: border-box; display: flex; align-items: center; gap: 0; padding: 0 {TREE_INSET_PX}px 0 {LETTER_ICON_INSET_PX}px;"
    );
    let icon_box = format!(
        "width: {LETTER_ICON_PX}px; height: {LETTER_ICON_PX}px; flex: none; display: flex; align-items: center; justify-content: center;"
    );
    let tile_style = format!(
        "width: {LETTER_TILE_WIDTH_PX}px; height: {LETTER_TILE_HEIGHT_PX}px; margin-left: {LETTER_ICON_TILE_GAP_PX}px; border-radius: {LETTER_TILE_RADIUS_PX}px; \
         box-sizing: border-box; flex: none; display: flex; align-items: center; justify-content: center; background: {tile_bg};"
    );
    let label_css = format!(
        "font-family: var(--font-mono); font-size: {LABEL_FONT_PX}px; font-weight: {LABEL_WEIGHT}; \
         letter-spacing: {LABEL_TRACKING_EM}em; line-height: 1; white-space: nowrap; text-align: center; color: {label_tone};"
    );
    let count_style = format!("{} margin-left: {LETTER_TILE_COUNT_GAP_PX}px;", count_css());
    rsx! {
        div {
            style: "{box_style}",
            span {
                class: "flex-none",
                style: "{icon_box}",
                "data-band-folder": "{icon_mark}",
                {glyph}
            }
            span {
                class: "flex-none",
                style: "{tile_style}",
                "data-band-tile": "{tile_state}",
                span {
                    style: "{label_css}",
                    "data-list-title": "{label}",
                    "{label}"
                }
            }
            if let Some(count) = count {
                span {
                    class: "flex-none",
                    style: "{count_style}",
                    "data-list-trailing": "{count}",
                    "{count}"
                }
            }
        }
    }
}

/// A non-letter-group collection band's content (design D4): the chevron, the
/// upper-cased label, and the count directly after the label.
fn collection_body(label: &str, count: Option<&str>, open: bool) -> Element {
    // The band box (design D4): the chevron, the label, and the count, on the
    // button's fill. It paints no fill of its own, so the button's fill and the
    // veil over it show through the whole band.
    let box_style = format!(
        "height: {BAND_BOX_PX}px; width: 100%; box-sizing: border-box; display: flex; align-items: center; gap: {TREE_GAP_PX}px; padding: 0 {TREE_INSET_PX}px;"
    );

    // The label and the chevron (design D3, D4): the foreground token, open or
    // closed. The open state shows in the chevron's direction alone.
    let tone = ef_var(EfToken::Fg);
    let label_style = TextStyle::sans(LABEL_FONT_PX, LABEL_WEIGHT).tracking(LABEL_TRACKING_EM);
    // The label's box carries the measured text width, so the box the cut reads
    // and the text the band paints cannot disagree. The count follows the label
    // rather than the row's right end (design D4), so the label never grows into
    // the row's free width: a box the face sizes by itself is that face's own
    // idea of the advance, and a face whose metrics differ from the measure's
    // (the headless fixture's fallback, or the layout's rounding) cuts the whole
    // label to `RECE…`. The box reports whole CSS pixels, so the width is the
    // advance rounded up; the box still shrinks with `min-width: 0`, so a label
    // too long for the band cuts as before.
    let label_width = text_width(label, &label_style).ceil();
    let label_css = format!(
        "font-family: var(--font-mono); font-size: {LABEL_FONT_PX}px; font-weight: {LABEL_WEIGHT}; letter-spacing: {LABEL_TRACKING_EM}em; width: {label_width}px; color: {tone};"
    );
    let count_css = count_css();

    let (glyph, mark) = if open {
        (
            rsx! { ChevronDown { size: CHEVRON_PX, color: tone, class: "flex-none", stroke_width: CHEVRON_STROKE } },
            "chevron-down",
        )
    } else {
        (
            rsx! { ChevronRight { size: CHEVRON_PX, color: tone, class: "flex-none", stroke_width: CHEVRON_STROKE } },
            "chevron-right",
        )
    };
    let chevron_box = format!(
        "width: {CHEVRON_BOX_PX}px; height: {CHEVRON_BOX_PX}px; flex: none; display: flex; align-items: center; justify-content: center; overflow: visible;"
    );

    rsx! {
        div {
            style: "{box_style}",
            span {
                class: "flex-none",
                style: "{chevron_box}",
                "data-band-chevron": "{mark}",
                {glyph}
            }
            Truncate {
                text: label.to_owned(),
                class: "min-w-0",
                css: label_css,
                style: label_style,
                attrs: vec![Attribute::new("data-list-title", label.to_owned(), None, false)],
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
}

//! WORKSPACE's section header (change `artist-page-album-sections` design D6;
//! change `shows-hero-season-sections` design D5): the painter of an expandable
//! `Heading` row — the artist page's one header per album, and a Shows series'
//! one header per season.
//!
//! The shared host hands an expandable heading to the level's `paint_row` hook
//! and keeps the base heading painter for a heading that opens nothing, so both
//! bodies' headers are the Workspace level's own look. The header paints one
//! line — the section's name, its subtitle while the Service names one (a
//! release year for an album, an episode count for a season), and the state
//! mark — over a rule that takes the section's swatch colour while the section
//! is open. The name paints on the app's body face (`--font-sans`) at the
//! heading weight, in the colour of its position among the body's headings
//! (design D1), and a long name truncates with the shared ellipsis instead of
//! overflowing, because Blitz paints no `text-overflow`.
//!
//! A season's open section also paints its block under the title line (change
//! `shows-hero-season-sections` design D5): the season's own image, its
//! overview wrapped and cut to the block's height, and its typed facts. The
//! block is inside the row's box and outside the title line's press button, so
//! a press on it changes nothing, and the level adds its height to the row
//! through `ListRow::extra_height` ([`SECTION_BLOCK_HEIGHT`], read by
//! `source::workspace_rows`), so every row keeps an honest height. An album
//! header paints no block: the artist page's body reads the `Tracklist` look.
//!
//! The title line is a button, and its press is the window's alone (design D4):
//! it stores the pressed section as the open one, or no section while the
//! header paints open — also while the default opened it. It sends no
//! `GuiListAct`, so the core and the Owner never see it. The row's own actions
//! — the season's Play, Enqueue, and Shuffle, built by the shared host from the
//! frame's `hover_actions` — paint at the row's trailing end, beside the
//! button, so a press on one runs the season's action and opens or closes
//! nothing. The header is no drag source: the level paints its own header
//! instead of the shared row body.
//!
//! Nothing else of the look is here: the row's height is the level's
//! ([`super::heights`]), the fold is the view's, and the facts the painter reads
//! — the position, the open state, the look, and the state a press writes —
//! arrive on [`WorkspaceCells`].

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowThumbFrame;
use crate::window::components::art_image::ArtImage;
use crate::window::components::list::host::{ROW_DIVIDER_PX, row_fill, row_host_style};
use crate::window::components::list::role_name;
use crate::window::components::list::row::LevelRow;
use crate::window::components::typed_text::TypedText;
use crate::window::icons::{ChevronDown, ChevronRight};
use crate::window::list_states::ListStates;
use crate::window::swatch::swatch_var;
use crate::window::theme::{album_header_text_style, canvas_var};
use crate::window::truncate::{TextStyle, Truncate, TruncateLines};

use super::heights::{DESCRIPTION_FONT_PX, DESCRIPTION_LINE_HEIGHT, SECTION_HEADER_HEIGHT};
use super::source::{Section, WorkspaceCells};
use super::view::WorkspaceLook;

/// The header line's font size, in CSS pixels: the name and the subtitle read at
/// it, one step above the track rows' titles (design D6, user request
/// 2026-12-10).
const HEADER_FONT_PX: f32 = 13.0;

/// The state mark's size, in CSS pixels (design D6).
const HEADER_MARK_PX: u16 = 12;

/// The header's left and right padding, in logical pixels: the table card's
/// own, so a name lines up with the titles of the tracks under it.
const HEADER_PADDING_PX: f32 = 12.0;

/// The gap between the name, the subtitle, and the state mark, in logical
/// pixels.
const HEADER_GAP_PX: f32 = 8.0;

/// The name's face and weight (design D6): the app's body face
/// ([`--font-sans`]) at the heading weight, with no letter spacing — a track
/// row's title carries none either. The measure a truncated name reads is
/// [`theme::album_header_text_style`](crate::window::theme::album_header_text_style)
/// — keep the two in step.
const SECTION_TITLE_STYLE: &str = "font-family: var(--font-sans); font-weight: 500;";

/// The open block's padding, in logical pixels: the table card's own over and
/// under the season's image (design D5).
const SECTION_BLOCK_PADDING_PX: f32 = 8.0;

/// The season's image in the open block, in logical pixels (design D5): the
/// portrait poster shape Season artwork arrives in, as the Large list layout's
/// video art box carries it.
const SECTION_BLOCK_IMAGE_WIDTH_PX: f32 = 64.0;
const SECTION_BLOCK_IMAGE_HEIGHT_PX: f32 = 96.0;

/// The image box's corner radius, in logical pixels, as a row's thumb paints it.
const SECTION_BLOCK_IMAGE_RADIUS_PX: f32 = 3.0;

/// The gap between the block's image and its text, in logical pixels.
const SECTION_BLOCK_GAP_PX: f32 = 12.0;

/// The open season block's height, in logical pixels (change
/// `shows-hero-season-sections` design D5): the season's image over the block's
/// own padding. The level adds it to the open header's row through the row's
/// `extra_height` (`source::workspace_rows`), so the closed headers keep their
/// 28 px pitch and the virtual window, the scroll extent, and the drag source
/// read the open row's real height.
pub(super) const SECTION_BLOCK_HEIGHT: f32 =
    SECTION_BLOCK_IMAGE_HEIGHT_PX + 2.0 * SECTION_BLOCK_PADDING_PX;

/// The facts line's height, in logical pixels: one line of the block's text.
const SECTION_BLOCK_FACTS_HEIGHT_PX: f32 = DESCRIPTION_LINE_HEIGHT;

/// The text column's height, in logical pixels: the block's own height less its
/// padding, which is what the overview and the facts share.
const SECTION_BLOCK_TEXT_HEIGHT_PX: f32 = SECTION_BLOCK_HEIGHT - 2.0 * SECTION_BLOCK_PADDING_PX;

/// The gap between the block's overview and its facts, in logical pixels.
const SECTION_BLOCK_TEXT_GAP_PX: f32 = 6.0;

/// The lines the overview shows before the block cuts it (design D5): the text
/// column's 96 px, less the facts line and the gap above it, over the block's
/// line height — four lines. The overview wraps to the text column's width and
/// the block cuts the rest with the shared ellipsis, because Blitz paints no
/// line clamp.
const SECTION_BLOCK_OVERVIEW_LINES: u16 = 4;

/// The overview's cut height, in logical pixels: the lines it shows at their
/// line height, which the block sets as the text box's `max-height` for the
/// frames before the box reports its width.
pub(super) const SECTION_BLOCK_OVERVIEW_CUT_HEIGHT_PX: f32 =
    SECTION_BLOCK_OVERVIEW_LINES as f32 * DESCRIPTION_LINE_HEIGHT;

/// The header's one line (design D6): the section's name in the colour of its
/// position, its subtitle while the Service names one, and the chevron its open
/// state names. A season's open section paints its block below it.
pub(super) fn section_header(paint: &LevelRow<'_, WorkspaceCells>, section: &Section) -> Element {
    let states = consume_context::<ListStates>();
    let cells = &paint.row.cells;
    let swatch = swatch_var(section.position);
    let rule = if section.open {
        swatch.clone()
    } else {
        canvas_var("border")
    };
    let expanded = if section.open { "true" } else { "false" };
    let subtitle = cells.subtitle.clone();
    let subtitle_style = format!(
        "font-size: {HEADER_FONT_PX}px; color: {};",
        canvas_var("muted")
    );
    let title_style =
        format!("font-size: {HEADER_FONT_PX}px; color: {swatch}; {SECTION_TITLE_STYLE}");
    // The row's fill and its divider reach the title line's hover controls
    // through the shared host's two custom properties (design D3): the controls'
    // cover paints the row's own fill and stops above its rule.
    let fill = row_fill(paint.state, false);
    let row_style = row_host_style(&fill, ROW_DIVIDER_PX);
    let line_style = format!(
        "height: {SECTION_HEADER_HEIGHT}px; box-sizing: border-box; border-bottom: 1px solid {rule};"
    );
    let button_style = format!(
        "height: 100%; gap: {HEADER_GAP_PX}px; padding: 0 {HEADER_PADDING_PX}px; background: none; border: 0; text-align: left; cursor: pointer;"
    );
    let id = section.id.clone();
    let next = (!section.open).then(|| paint.row.key.clone());
    let press = move |_: MouseEvent| states.set_section(&id, next.clone());
    // The row's own actions (design D5, D7): the shared host built them from the
    // frame's `hover_actions`, and the header places them at the row's trailing
    // end beside the button, so a press on one never reaches the press that
    // toggles the section.
    let actions = paint.actions.clone();
    // A season's open section heads its own block (design D5): the artist
    // page's album headers head no block, so only the `Seasons` look paints
    // one.
    let block = (section.open && paint.row.extra.look() == WorkspaceLook::Seasons)
        .then(|| section_block(paint));
    rsx! {
        div {
            class: "flex flex-col",
            style: "{row_style} box-sizing: border-box;",
            "data-list-row": role_name(paint.row.role),
            div {
                class: "row-hover-host flex w-full min-w-0 items-center",
                style: "{line_style}",
                button {
                    "type": "button",
                    class: "flex w-full min-w-0 items-center",
                    style: "{button_style}",
                    "aria-label": "{cells.title}",
                    "aria-expanded": "{expanded}",
                    onclick: press,
                    Truncate {
                        text: cells.title.clone(),
                        class: "min-w-0 flex-1".to_owned(),
                        css: title_style,
                        style: album_header_text_style(HEADER_FONT_PX),
                        attrs: vec![Attribute::new(
                            "data-list-heading",
                            cells.title.clone(),
                            None,
                            false,
                        )],
                    }
                    if let Some(subtitle) = subtitle {
                        span {
                            class: "flex-none",
                            style: "{subtitle_style}",
                            "{subtitle}"
                        }
                    }
                    {state_mark(section.open)}
                }
                {actions}
            }
            {block}
        }
    }
}

/// A season's open block (change `shows-hero-season-sections` design D5): the
/// season's own image, its overview, and its typed facts, at the one height the
/// level adds to the row. The block paints no press and carries no act: it sits
/// outside the title line's button, so a press on it changes nothing. A season
/// whose Service names no image and no overview paints neither, and the block
/// keeps its height.
///
/// The overview wraps to the text column's width and the block cuts it after the
/// lines the column holds above the facts, because Blitz paints no line clamp:
/// the shared wrapped cut ends the text in `…`, and the box's `max-height` and
/// hidden overflow clip the frames before it reports its width, so a long
/// overview never grows the row.
fn section_block(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let block_style = format!(
        "height: {SECTION_BLOCK_HEIGHT}px; box-sizing: border-box; gap: {SECTION_BLOCK_GAP_PX}px; padding: {SECTION_BLOCK_PADDING_PX}px {HEADER_PADDING_PX}px;"
    );
    let text_style = format!(
        "font-size: {DESCRIPTION_FONT_PX}px; line-height: {DESCRIPTION_LINE_HEIGHT}px; color: {};",
        canvas_var("muted")
    );
    let overview_style = format!(
        "{text_style} max-height: {SECTION_BLOCK_OVERVIEW_CUT_HEIGHT_PX}px; overflow: hidden;"
    );
    let image = paint.row.art.as_ref().and_then(season_image);
    let overview = paint
        .row
        .description
        .clone()
        .filter(|text| !text.is_empty());
    let facts = paint.row.cells.facts.clone();
    rsx! {
        div {
            class: "flex flex-none items-center",
            style: "{block_style}",
            "data-list-section-block": "",
            {image}
            div {
                class: "flex min-w-0 flex-1 flex-col",
                style: "height: {SECTION_BLOCK_TEXT_HEIGHT_PX}px; gap: {SECTION_BLOCK_TEXT_GAP_PX}px;",
                if let Some(overview) = overview {
                    TruncateLines {
                        text: overview.clone(),
                        lines: usize::from(SECTION_BLOCK_OVERVIEW_LINES),
                        class: "min-w-0".to_owned(),
                        css: overview_style,
                        style: TextStyle::sans(DESCRIPTION_FONT_PX, 400.0),
                        attrs: vec![Attribute::new(
                            "data-list-section-overview",
                            overview,
                            None,
                            false,
                        )],
                    }
                }
                if !facts.is_empty() {
                    span {
                        class: "flex-none font-mono tabular-nums",
                        style: "{text_style} height: {SECTION_BLOCK_FACTS_HEIGHT_PX}px;",
                        "data-list-section-facts": "",
                        TypedText { segments: facts, repeat: false }
                    }
                }
            }
        }
    }
}

/// The season's image in the block (design D5), `None` on a season whose
/// Service named no image: the image cover-fills the portrait box the block
/// reserves, on the shared art painter as every other image in the window.
fn season_image(thumb: &GuiRowThumbFrame) -> Option<Element> {
    let GuiRowThumbFrame::Image { art, .. } = thumb else {
        return None;
    };
    let box_style = format!(
        "width: {SECTION_BLOCK_IMAGE_WIDTH_PX}px; height: {SECTION_BLOCK_IMAGE_HEIGHT_PX}px; border-radius: {SECTION_BLOCK_IMAGE_RADIUS_PX}px; background: {};",
        canvas_var("well")
    );
    let art = art.clone();
    Some(rsx! {
        span {
            class: "relative flex flex-none items-center justify-center overflow-hidden",
            style: "{box_style}",
            "data-list-section-image": "",
            ArtImage {
                art: Some(art),
                alt: "",
                class: "h-full w-full object-cover".to_owned(),
            }
        }
    })
}

/// The state mark (design D6): the chevron that names the section's open state,
/// twelve pixels in the muted tone. It does not shrink and it is no press
/// target, so the header's press stays its own.
fn state_mark(open: bool) -> Element {
    let glyph = if open {
        rsx! { ChevronDown { size: HEADER_MARK_PX, color: canvas_var("muted") } }
    } else {
        rsx! { ChevronRight { size: HEADER_MARK_PX, color: canvas_var("muted") } }
    };
    rsx! {
        span {
            class: "pointer-events-none flex-none",
            style: "display: flex; align-items: center;",
            {glyph}
        }
    }
}

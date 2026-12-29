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
//! mark — on the `--ef-bg0` bar, over a 2 px rule in the section's swatch colour
//! that an open section and a closed one both paint (change `gui-ui-refresh`
//! design D3). The name paints on the app's body face (`--font-sans`) at the
//! heading weight, in the colour of its position among the body's headings
//! (design D1), the subtitle at 12 px in `--ef-fg`, the mark at 12 px in
//! `--ef-grey2`, and a long name truncates with the shared ellipsis instead of
//! overflowing, because Blitz paints no `text-overflow`.
//!
//! A season's open section also paints its block under the title line while the
//! Service names an overview (change `shows-hero-season-sections` design D5):
//! the overview wrapped and cut to the block's height. The block is inside the
//! row's box and outside the title line's press button, so a press on it changes
//! nothing, and the level adds its height to the row
//! through `ListRow::extra_height` ([`SECTION_BLOCK_HEIGHT`], read by
//! `source::workspace_rows`), so every row keeps an honest height. An album
//! header paints no block: the artist page's body reads the `Tracklist` look.
//! The level adds the season split's block gap to that same height (design D3),
//! which the header paints as the space over its bar, so the gap lands between
//! one season's block and the next.
//!
//! The title line is a button, and its press is the window's alone (design D4):
//! it stores the pressed section as the open one, or no section while the
//! header paints open — also while the default opened it. It sends no
//! `GuiListAct`, so the core and the Owner never see it. The row's own actions
//! — the season's Play, Enqueue, and Shuffle, built by the shared host from the
//! frame's `hover_actions` — paint on hover in the subtitle's place, left of
//! the state mark, beside the button, so a press on one runs the season's
//! action and opens or closes nothing. The header is no drag source: the level paints its own header
//! instead of the shared row body.
//!
//! Nothing else of the look is here: the row's height is the level's
//! ([`super::heights`]), the fold is the view's, and the facts the painter reads
//! — the position, the open state, the look, and the state a press writes —
//! arrive on [`WorkspaceCells`].

use dioxus_native::prelude::*;

use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::role_name;
use crate::window::components::list::row::LevelRow;
use crate::window::icons::library::{Folder, FolderOpen};
use crate::window::list_states::ListStates;
use crate::window::swatch::swatch_var;
use crate::window::theme::{EfToken, canvas_var, ef_var, section_header_text_style};
use crate::window::truncate::{TextStyle, Truncate, TruncateLines};

use super::heights::{
    DESCRIPTION_FONT_PX, DESCRIPTION_LINE_HEIGHT, DESCRIPTION_WEIGHT, SEASON_BLOCK_GAP,
    SECTION_HEADER_HEIGHT,
};
use super::source::{Section, WorkspaceCells};

/// The header line's font size, in CSS pixels: the name reads at it, one step
/// above the track rows' titles (design D6, user request 2026-12-10).
const HEADER_FONT_PX: f32 = 13.0;

/// The episode count's font size, in CSS pixels (change `gui-ui-refresh` design
/// D3): the canvas's 12 px count under its 13 px name.
const HEADER_COUNT_FONT_PX: f32 = 12.0;

/// The state mark's size, in CSS pixels (design D6).
const HEADER_MARK_PX: u16 = 14;

/// The swatch rule under the bar, in logical pixels (change `gui-ui-refresh`
/// design D3): the canvas's 2 px bottom border, inside the header's height, and
/// the space the title line's hover controls keep above it.
const HEADER_RULE_PX: f32 = 2.0;

/// The header's left and right padding, in logical pixels: the table card's
/// own, so a name lines up with the titles of the tracks under it.
const HEADER_PADDING_PX: f32 = 12.0;

/// The gap between the name, the subtitle, and the state mark, in logical
/// pixels.
const HEADER_GAP_PX: f32 = 8.0;

/// The name's face and weight (design D6): the app's body face
/// ([`--font-sans`]) at the heading weight, with no letter spacing — a track
/// row's title carries none either. The measure a truncated name reads is
/// [`theme::section_header_text_style`](crate::window::theme::section_header_text_style)
/// — keep the two in step.
const SECTION_TITLE_STYLE: &str = "font-family: var(--font-sans); font-weight: 500;";

/// The open block's padding, in logical pixels, over and under the overview.
const SECTION_BLOCK_PADDING_PX: f32 = 8.0;

/// The lines the overview shows before the block cuts it (design D5). The
/// overview wraps to the block's width and the block cuts the rest with the
/// shared ellipsis, because Blitz paints no line clamp.
const SECTION_BLOCK_OVERVIEW_LINES: u16 = 5;

/// The overview's cut height, in logical pixels: the lines it shows at their
/// line height, which the block sets as the text box's `max-height` for the
/// frames before the box reports its width.
pub(super) const SECTION_BLOCK_OVERVIEW_CUT_HEIGHT_PX: f32 =
    SECTION_BLOCK_OVERVIEW_LINES as f32 * DESCRIPTION_LINE_HEIGHT;

/// The open season block's height, in logical pixels (change
/// `shows-hero-season-sections` design D5): the overview's cut height over the
/// block's own padding. The level adds it to the open header's row through the
/// row's `extra_height` (`source::workspace_rows`), so the closed headers keep
/// their 34 px pitch and the virtual window, the scroll extent, and the drag
/// source read the open row's real height.
pub(super) const SECTION_BLOCK_HEIGHT: f32 =
    SECTION_BLOCK_OVERVIEW_CUT_HEIGHT_PX + 2.0 * SECTION_BLOCK_PADDING_PX;

/// Where the title line's hover controls end, in logical pixels from the row's
/// trailing edge: the subtitle's own end, left of the state mark. The controls
/// take the subtitle's place and leave the mark in view.
const HEADER_ACTIONS_END_PX: f32 = HEADER_PADDING_PX + HEADER_MARK_PX as f32 + HEADER_GAP_PX;

/// The header's one line (design D6): the section's name in the colour of its
/// position, its subtitle while the Service names one, and the folder icon its
/// open state names. A season's open section paints its block below it.
pub(super) fn section_header(paint: &LevelRow<'_, WorkspaceCells>, section: &Section) -> Element {
    let states = consume_context::<ListStates>();
    let cells = &paint.row.cells;
    let swatch = swatch_var(section.position);
    let expanded = if section.open { "true" } else { "false" };
    let subtitle = cells.subtitle.clone();
    let count_style = format!(
        "font-size: {HEADER_COUNT_FONT_PX}px; font-variant-numeric: tabular-nums; color: {};",
        ef_var(EfToken::Fg)
    );
    let title_style =
        format!("font-size: {HEADER_FONT_PX}px; color: {swatch}; {SECTION_TITLE_STYLE}");
    // The row's fill and its divider reach the title line's hover controls
    // through the shared host's two custom properties (design D3): the controls'
    // cover paints the row's own fill and stops above its rule.
    let fill = row_fill(paint.state, false);
    let gap = if section.gap_above {
        SEASON_BLOCK_GAP
    } else {
        0.0
    };
    let row_style = format!(
        "{} box-sizing: border-box; padding-top: {gap}px;",
        row_host_style(&fill, HEADER_RULE_PX)
    );
    // The bar (change `gui-ui-refresh` design D3): the canvas's 34 px block on
    // `--ef-bg0`, with the season's swatch as a 2 px rule under it, open or
    // closed. The rule sits inside the header's height, so no row grows.
    let line_style = format!(
        "height: {SECTION_HEADER_HEIGHT}px; box-sizing: border-box; background: {}; border-bottom: {HEADER_RULE_PX}px solid {swatch}; --row-hover-end: {HEADER_ACTIONS_END_PX}px; --list-row-hover-inset: 0px;",
        ef_var(EfToken::Bg0)
    );
    let button_style = format!(
        "height: 100%; gap: {HEADER_GAP_PX}px; padding: 0 {HEADER_PADDING_PX}px; background: none; border: 0; text-align: left; cursor: pointer;"
    );
    let id = section.id.clone();
    let next = (!section.open).then(|| paint.row.key.clone());
    let press = move |_: MouseEvent| states.set_section(&id, next.clone());
    // The row's own actions (design D5, D7): the shared host built them from the
    // frame's `hover_actions`, and the header places them over the subtitle,
    // beside the button, so a press on one never reaches the press that
    // toggles the section.
    let actions = paint.actions.clone();
    // A season's open section heads its own block (design D5).
    let block = section.block.then(|| section_block(paint));
    rsx! {
        div {
            class: "flex flex-col",
            style: "{row_style}",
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
                        style: section_header_text_style(HEADER_FONT_PX),
                        attrs: vec![Attribute::new(
                            "data-list-heading",
                            cells.title.clone(),
                            None,
                            false,
                        )],
                    }
                    if let Some(subtitle) = subtitle {
                        span {
                            class: "row-hover-trail flex-none",
                            style: "{count_style}",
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
/// season's overview, at the one height the level adds to the row. The block
/// paints no press and carries no act: it sits outside the title line's button,
/// so a press on it changes nothing.
///
/// The overview wraps to the block's width and the block cuts it after
/// [`SECTION_BLOCK_OVERVIEW_LINES`], because Blitz paints no line clamp: the
/// shared wrapped cut ends the text in `…`, and the box's `max-height` and
/// hidden overflow clip the frames before it reports its width, so a long
/// overview never grows the row.
fn section_block(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let block_style = format!(
        "height: {SECTION_BLOCK_HEIGHT}px; box-sizing: border-box; padding: {SECTION_BLOCK_PADDING_PX}px {HEADER_PADDING_PX}px;"
    );
    let overview_style = format!(
        "font-size: {DESCRIPTION_FONT_PX}px; font-weight: {DESCRIPTION_WEIGHT}; line-height: {DESCRIPTION_LINE_HEIGHT}px; color: {}; max-height: {SECTION_BLOCK_OVERVIEW_CUT_HEIGHT_PX}px; overflow: hidden;",
        canvas_var("muted")
    );
    let overview = paint.row.description.clone().unwrap_or_default();
    rsx! {
        div {
            class: "flex min-w-0 flex-none flex-col",
            style: "{block_style}",
            "data-list-section-block": "",
            TruncateLines {
                text: overview.clone(),
                lines: usize::from(SECTION_BLOCK_OVERVIEW_LINES),
                class: "min-w-0".to_owned(),
                css: overview_style,
                style: TextStyle::sans(DESCRIPTION_FONT_PX, DESCRIPTION_WEIGHT),
                attrs: vec![Attribute::new(
                    "data-list-section-overview",
                    overview,
                    None,
                    false,
                )],
            }
        }
    }
}

/// The state mark (design D6): the folder icon that names the section's open
/// state (`folder` collapsed, `folder-open` expanded), in the muted tone. It
/// does not shrink and it is no press target, so the header's press stays its
/// own.
fn state_mark(open: bool) -> Element {
    let (glyph, mark) = if open {
        (
            rsx! { FolderOpen { size: HEADER_MARK_PX, color: ef_var(EfToken::Grey2) } },
            "folder-open",
        )
    } else {
        (
            rsx! { Folder { size: HEADER_MARK_PX, color: ef_var(EfToken::Grey2) } },
            "folder",
        )
    };
    rsx! {
        span {
            class: "pointer-events-none flex-none",
            style: "display: flex; align-items: center;",
            "data-section-folder": "{mark}",
            {glyph}
        }
    }
}

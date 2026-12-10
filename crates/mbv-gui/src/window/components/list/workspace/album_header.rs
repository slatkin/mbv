//! WORKSPACE's album header (change `artist-page-album-sections` design D6): the
//! painter of an expandable `Heading` row — the artist page's one header per
//! album section.
//!
//! The shared host hands an expandable heading to the level's `paint_row` hook
//! and keeps the base heading painter for a heading that opens nothing, so the
//! artist page's headers are the Workspace level's own look. The header paints
//! one line — the album's name, its year while the Service names one, and the
//! state mark — over a rule that takes the album's swatch colour while the
//! section is open. The name paints on the app's body face (`--font-sans`) at
//! the heading weight, in the colour of its position among the body's headings
//! (design D1), and a long name truncates with the shared ellipsis instead of
//! overflowing, because Blitz paints no `text-overflow`.
//!
//! The header is a button, and its press is the window's alone (design D4): it
//! stores the pressed section as the open one, or no section while the header
//! paints open — also while the default opened it. It sends no
//! `GuiListAct`, so the core and the Owner never see it. It is no drag source,
//! paints no hover control, and opens no menu: the level paints its own header
//! instead of the shared row body.
//!
//! Nothing else of the look is here: the row's height is the level's
//! ([`super::heights`]), the fold is the view's, and the facts the painter reads
//! — the position, the open state, and the state a press writes — arrive on
//! [`WorkspaceCells`].

use dioxus_native::prelude::*;

use crate::window::components::list::role_name;
use crate::window::components::list::row::LevelRow;
use crate::window::icons::{ChevronDown, ChevronRight};
use crate::window::list_states::ListStates;
use crate::window::swatch::swatch_var;
use crate::window::theme::{album_header_text_style, canvas_var};
use crate::window::truncate::Truncate;

use super::source::{AlbumSection, WorkspaceCells};

/// The header line's font size, in CSS pixels: the name and the year read at
/// it, one step above the track rows' titles (design D6, user request
/// 2026-12-10).
const HEADER_FONT_PX: f32 = 13.0;

/// The state mark's size, in CSS pixels (design D6).
const HEADER_MARK_PX: u16 = 12;

/// The header's left and right padding, in logical pixels: the table card's
/// own, so a name lines up with the titles of the tracks under it.
const HEADER_PADDING_PX: f32 = 12.0;

/// The gap between the name, the year, and the state mark, in logical pixels.
const HEADER_GAP_PX: f32 = 8.0;

/// The name's face and weight (design D6): the app's body face
/// ([`--font-sans`]) at the heading weight, with no letter spacing — a track
/// row's title carries none either. The measure a truncated name reads is
/// [`theme::album_header_text_style`](crate::window::theme::album_header_text_style)
/// — keep the two in step.
const ALBUM_TITLE_STYLE: &str = "font-family: var(--font-sans); font-weight: 500;";

/// The header's one line (design D6): the album's name in the colour of its
/// position, its year while the Service names one, and the chevron its open
/// state names.
pub(super) fn album_header(
    paint: &LevelRow<'_, WorkspaceCells>,
    section: &AlbumSection,
) -> Element {
    let states = consume_context::<ListStates>();
    let cells = &paint.row.cells;
    let swatch = swatch_var(section.position);
    let rule = if section.open {
        swatch.clone()
    } else {
        canvas_var("border")
    };
    let expanded = if section.open { "true" } else { "false" };
    let year = cells.subtitle.clone();
    let year_style = format!(
        "font-size: {HEADER_FONT_PX}px; color: {};",
        canvas_var("muted")
    );
    let title_style =
        format!("font-size: {HEADER_FONT_PX}px; color: {swatch}; {ALBUM_TITLE_STYLE}");
    let row_style =
        format!("height: 100%; box-sizing: border-box; border-bottom: 1px solid {rule};");
    let button_style = format!(
        "height: 100%; gap: {HEADER_GAP_PX}px; padding: 0 {HEADER_PADDING_PX}px; background: none; border: 0; text-align: left; cursor: pointer;"
    );
    let id = section.id.clone();
    let next = (!section.open).then(|| paint.row.key.clone());
    let press = move |_: MouseEvent| states.set_section(&id, next.clone());
    rsx! {
        div {
            class: "flex",
            style: "{row_style}",
            "data-list-row": role_name(paint.row.role),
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
                if let Some(year) = year {
                    span {
                        class: "flex-none",
                        style: "{year_style}",
                        "{year}"
                    }
                }
                {state_mark(section.open)}
            }
        }
    }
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

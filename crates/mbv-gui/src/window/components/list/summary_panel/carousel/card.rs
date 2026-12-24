//! The summary panel Carousel's card (design D2 of `gui-ui-refresh`): the one
//! still the strip paints, the show title and the episode line on its lower
//! part, and the scrim under them.
//!
//! The card is the art alone. The still keeps the pre-refresh art box's height
//! at the card's one width, and the two lines sit on it over [`CARD_SCRIM`] —
//! the gradient by default, so the still shows above the lines, or the opaque
//! band the same constant can name. Each line is one [`Truncate`] box
//! at the style the measure reads, so a long name ends in the ellipsis the rest
//! of the window paints.
//!
//! Under the art box, outside it, the card paints one date line: the item's
//! date added, the only line the card paints off the still. It is the one
//! [`Truncate`] line the art's lines are, at the watched episode line's type in
//! `--ef-grey2`, and it paints nothing at all while the item carries no date
//! added — a card never invents a date. [`CARD_HEIGHT_PX`] is the art's height
//! plus that line and its gap, so every card keeps one height whether it paints
//! a date or not.
//!
//! The card's four states are design D2's: an unplayed card's green dot at the
//! still's top-right corner, a card in progress's track and yellow run along
//! the scrim's top edge, a watched card's grey lines and grey check circle, and
//! the 2 px ring every card carries for the stylesheet to turn green under the
//! pointer, the keyboard's focus, or the destination's pick. The band paints no
//! mark of its own: the corner's mark and the run carry the state.
//!
//! A card paints no `ListRow`: its press, double-click, right-press, hover Play
//! and Enqueue come from the frame's own row through LIST BASE's host helpers,
//! and its mark and run are the same row's play state, so a card reads and acts
//! as the panel's List mode row does.

use std::fmt::Write as _;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey, GuiRowThumbFrame};
use crate::window::components::art_image::ArtImage;
use crate::window::components::list::{RowFill, RowSender, RowState};
use crate::window::components::play_mark::{
    PLAY_MARK_GAP_PX, RowPlay, episode_progress, playing_bars,
};
use crate::window::icons::Check;
use crate::window::theme::{EfToken, canvas_var, ef_var};
use crate::window::truncate::{TextStyle, Truncate};

use super::super::super::host::{self, THUMB_ICON_PX, THUMB_PROGRESS_PX, THUMB_RADIUS_PX};

/// The art box's height, in logical pixels (design D2): the pre-refresh art
/// box's own, which the still keeps now that it is the card's face.
/// [`CARD_HEIGHT_PX`] adds the date line under it.
const CARD_ART_HEIGHT_PX: f32 = 148.0;

/// The unplayed dot's diameter, in logical pixels (design D2): 9 px of
/// `--ef-green` inside the dot's own border, so the mark is 13 px in all.
const CARD_DOT_PX: f32 = 9.0;

/// The mark ring's width, in logical pixels (design D2): the unplayed dot's
/// `--ef-bg-dim` border and the card's hover ring share it. A border, not a
/// `box-shadow`, because Blitz has no outer shadow spread.
const CARD_RING_PX: f32 = 2.0;

/// The unplayed dot's inset from the still's top and right edges, in logical
/// pixels (design D2).
const CARD_DOT_INSET_PX: f32 = 10.0;

/// The watched mark's circle, in logical pixels (design D2).
const CARD_WATCH_PX: f32 = 20.0;

/// The watched mark's check, in CSS pixels (design D2).
const CARD_WATCH_CHECK_PX: u16 = 12;

/// The watched mark's inset from the still's top and right edges, in logical
/// pixels (design D2).
const CARD_WATCH_INSET_PX: f32 = 8.0;

/// The watched card's title weight (design D2): 100 under the unplayed title's,
/// so a card played through reads as its List mode row does.
const CARD_WATCHED_TITLE_WEIGHT: f32 = 500.0;

/// The show title's size, in CSS pixels (design D2).
const CARD_TITLE_FONT_PX: f32 = 13.0;

/// The show title's weight (design D2).
const CARD_TITLE_WEIGHT: f32 = 600.0;

/// The show title's line height, in logical pixels (design D2).
const CARD_TITLE_LINE_PX: f32 = 18.0;

/// The episode line's size, in CSS pixels (design D2).
const CARD_EPISODE_FONT_PX: f32 = 12.0;

/// The episode line's weight (design D2).
const CARD_EPISODE_WEIGHT: f32 = 400.0;

/// The episode line's line height, in logical pixels (design D2).
const CARD_EPISODE_LINE_PX: f32 = 16.0;

/// The date line's line height, in logical pixels (user request 2026-12-18):
/// the episode line's own, because the date line paints at that line's type.
const CARD_DATE_LINE_PX: f32 = CARD_EPISODE_LINE_PX;

/// The gap between the art box's bottom edge and the date line, in logical
/// pixels, so the date reads as the card's own line and never as the art's.
const CARD_DATE_GAP_PX: f32 = 4.0;

/// The card's whole height, in logical pixels: the art box, the gap under it,
/// and the date line. The one number the card's box and the date line's own
/// painting derive from, so a card with a date and a card without keep one
/// height, and the strip's own height check reads it rather than a second copy.
pub(super) const CARD_HEIGHT_PX: f32 = CARD_ART_HEIGHT_PX + CARD_DATE_GAP_PX + CARD_DATE_LINE_PX;

/// The card's face (design D2): the row's fill behind the still, so a selected
/// or hovered card answers as its List mode row does, and the positioning box
/// of the card's state ring. Its height is the art box's alone, so the ring
/// frames the still and the date line under it stays outside the face.
fn face_style() -> String {
    format!(
        "position: relative; height: {CARD_ART_HEIGHT_PX}px; box-sizing: border-box; \
         border: 0; padding: 0; background: var(--row-fill); text-align: left; \
         cursor: pointer; display: flex; flex-direction: column; align-items: stretch; \
         overflow: hidden;"
    )
}

/// The scrim's box (design D2): the art's bottom edge, inside the card's
/// bounds, with the two lines one pixel apart.
const SCRIM_STYLE: &str = concat!(
    "position: absolute; left: 0; right: 0; bottom: 0; display: flex; ",
    "flex-direction: column; gap: 1px;",
);

/// The scrim the card's two lines sit on (design D2), selected by [`CARD_SCRIM`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scrim {
    /// The gradient over the art's lower part: the band's own fill at its foot,
    /// fading to nothing 100% up, so the still shows above the lines.
    Gradient,
    /// The opaque band on the art's bottom edge: no transparency, so a still
    /// never shows through the text.
    Solid,
}

/// The scrim's two variants (design D2), the default first: the gradient the
/// card paints now, and the solid band it painted before.
const CARD_SCRIMS: [Scrim; 2] = [Scrim::Gradient, Scrim::Solid];

/// The scrim every card paints (design D2): the gradient, so the art shows
/// through the lines' band. Point it at `CARD_SCRIMS[1]` for the solid band.
const CARD_SCRIM: Scrim = CARD_SCRIMS[0];

impl Scrim {
    /// The band's fill and padding (design D2), on top of [`SCRIM_STYLE`]: the
    /// gradient pads 32, 10, 8, because its top padding is the height it fades
    /// over, and the opaque band 7, 10, 8.
    fn style(self) -> String {
        match self {
            // `to top` puts offset 0 on the box's bottom edge, so the fill
            // covers the art's foot and clears upward over the 32 px above the
            // lines. The last stop is the band's own fill at no alpha, so the
            // scrim fades the fill and never a black wash.
            Self::Gradient => concat!(
                "background: linear-gradient(to top, #1e2326 0%, rgba(30,35,38,.88) 45%, ",
                "rgba(30,35,38,0) 100%); padding: 32px 10px 8px;"
            )
            .to_owned(),
            Self::Solid => format!(
                "background: {}; padding: 7px 10px 8px;",
                ef_var(EfToken::BgDim)
            ),
        }
    }
}

/// What every card of one paint shares: the width the track gives them, the
/// pick the frame names, and where their acts go (design D2).
pub(super) struct CardFacts<'a> {
    /// One card's width, in logical pixels.
    pub(super) width: f32,
    /// The item the destination's pick names, while it is one of the cards.
    pub(super) selected: Option<&'a GuiRowKey>,
    /// The panel's sender: the card's press, its double-click, its menu, and its
    /// hover controls.
    pub(super) sender: &'a RowSender,
}

/// One card of the strip (design D2): the item's still at the cards' one width
/// with its two lines on it, the item's date added under the art, and the row's
/// own press, double-click, right-press, and hover Play/Enqueue.
pub(super) fn card(row: &GuiListRowFrame, facts: &CardFacts<'_>) -> Element {
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let state = RowState {
        fill: if facts.selected == Some(&row.key) {
            RowFill::Selected
        } else {
            RowFill::Rest
        },
        ..RowState::default()
    };
    // The card's acts and markers from the frame's own row (design D2): a card
    // paints no `ListRow`, so its paint clones no row.
    let handlers = host::RowHandlers::of_row(
        row.key.clone(),
        row.role,
        row.expandable,
        state,
        facts.sender,
    );
    let fill = host::row_fill(state, false);
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    let actions = host::hover_actions(
        &row.hover_actions,
        row.role,
        &row.key,
        state.open.unwrap_or(false),
        &row.cells.title,
        facts.sender,
    );
    let key = row.key.to_string();
    let card_style = format!(
        "width: {width}px; height: {CARD_HEIGHT_PX}px; flex: none; \
         --summary-card-art-height: {CARD_ART_HEIGHT_PX}px;",
        width = facts.width
    );
    let art = card_art(
        row,
        play.and_then(episode_progress).map(f32::from),
        row_play.and_then(RowPlay::thumb_opacity),
    );
    let face_style = face_style();
    // The host stacks the face and the date line (design D2): the face's art
    // height and the line's own add to the card's one height, with no line box
    // under the face, so nothing shifts the line past it.
    let host_style = format!(
        "{} display: flex; flex-direction: column;",
        host::row_host_style(&fill, 0.0)
    );
    let date_line = card_date_line(row.date_added.as_deref());
    // The card's ring (design D2): the stylesheet's box over the face's own
    // bounds, at the row thumb's corner radius, with the border it always
    // paints — transparent at rest, `--ef-green` under the pointer, the
    // keyboard's focus, or the pick — so the state changes no width and nothing
    // shifts.
    rsx! {
        div {
            key: "{key}",
            style: "{card_style}",
            "data-summary-card": "",
            "data-pointer-row": "{key}",
            div {
                // The shared host without `row-hover-row`: the card paints no
                // hover fill of its own, so the ring is the pointer's look and
                // the still keeps its art (design D2).
                class: "row-hover-host",
                style: "{host_style}",
                button {
                    "type": "button",
                    class: "row-hover-face w-full",
                    style: "{face_style}",
                    onclick: move |event: MouseEvent| press.call(event),
                    ondoubleclick: move |_| double.call(()),
                    oncontextmenu: move |event: MouseEvent| context.call(event),
                    ..host::role_markers(row.role, state, row.playing),
                    {art}
                    span {
                        style: "border-radius: {THUMB_RADIUS_PX}px;",
                        "data-summary-card-ring": "",
                    }
                }
                {actions}
                {date_line}
            }
        }
    }
}

/// The card's date line (user request 2026-12-18): the item's date added as one
/// [`Truncate`] line under the art box, at the watched episode line's type in
/// `--ef-grey2` with tabular figures, so a date's digits never shift the line.
/// A card whose item holds no date added paints no line at all — it never
/// invents a date — and keeps its height from [`CARD_HEIGHT_PX`], so one
/// strip's cards stay aligned.
fn card_date_line(date_added: Option<&str>) -> Element {
    let Some(date) = date_added.filter(|date| !date.is_empty()) else {
        return rsx! {};
    };
    let css = format!(
        "{} height: {CARD_DATE_LINE_PX}px; margin-top: {CARD_DATE_GAP_PX}px; \
         font-variant-numeric: tabular-nums;",
        line_css(
            CARD_EPISODE_FONT_PX,
            CARD_EPISODE_WEIGHT,
            CARD_DATE_LINE_PX,
            ef_var(EfToken::Grey2),
        ),
    );
    rsx! {
        Truncate {
            text: date.to_owned(),
            class: "min-w-0",
            css,
            style: TextStyle::sans(CARD_EPISODE_FONT_PX, CARD_EPISODE_WEIGHT),
            attrs: vec![Attribute::new("data-summary-card-date", "", None, false)],
        }
    }
}

/// One card's still (design D2): the row's own art state in the card's shape,
/// the two lines on the art's lower part over [`CARD_SCRIM`], the run along the
/// scrim's top edge while the item is in progress, and the state's mark at the
/// still's top-right corner — the List rows' thumb states, at the card's
/// pixels. A card whose art is still loading paints the shared well, so the
/// card keeps its place.
fn card_art(row: &GuiListRowFrame, progress: Option<f32>, opacity: Option<f32>) -> Element {
    let mark = row.play.as_ref().and_then(RowPlay::mark_of_row);
    let box_style = format!(
        "width: 100%; height: {CARD_ART_HEIGHT_PX}px; border-radius: {THUMB_RADIUS_PX}px; \
         background: {};",
        canvas_var("well"),
    );
    // The watched look (design D2): both lines take `--ef-grey2` and the title
    // drops to weight 500; a card not played through keeps `--ef-fg` at 600.
    let watched = mark == Some(RowPlay::Played);
    let line_tone = if watched {
        ef_var(EfToken::Grey2)
    } else {
        ef_var(EfToken::Fg)
    };
    let title_weight = if watched {
        CARD_WATCHED_TITLE_WEIGHT
    } else {
        CARD_TITLE_WEIGHT
    };
    let title_css = line_css(
        CARD_TITLE_FONT_PX,
        title_weight,
        CARD_TITLE_LINE_PX,
        line_tone,
    );
    let episode_css = line_css(
        CARD_EPISODE_FONT_PX,
        CARD_EPISODE_WEIGHT,
        CARD_EPISODE_LINE_PX,
        line_tone,
    );
    let scrim_style = format!("{SCRIM_STYLE} {}", CARD_SCRIM.style());
    let run = progress.map(card_run);
    let episode = row
        .cells
        .subtitle
        .as_deref()
        .filter(|line| !line.is_empty())
        .map(|line| {
            rsx! {
                Truncate {
                    text: line.to_owned(),
                    class: "min-w-0",
                    css: episode_css,
                    style: TextStyle::sans(CARD_EPISODE_FONT_PX, CARD_EPISODE_WEIGHT),
                    attrs: vec![Attribute::new("data-summary-card-episode", "", None, false)],
                }
            }
        });
    let title_line = if row.playing {
        rsx! {
            span {
                class: "flex min-w-0 items-center",
                style: "gap: {PLAY_MARK_GAP_PX}px;",
                span {
                    class: "flex flex-none items-center",
                    {playing_bars()}
                }
                Truncate {
                    text: row.cells.title.clone(),
                    class: "min-w-0 flex-1",
                    css: title_css,
                    style: TextStyle::sans(CARD_TITLE_FONT_PX, title_weight),
                    attrs: vec![
                        Attribute::new("data-summary-card-title", "", None, false),
                    ],
                }
            }
        }
    } else {
        rsx! {
            Truncate {
                text: row.cells.title.clone(),
                class: "min-w-0",
                css: title_css,
                style: TextStyle::sans(CARD_TITLE_FONT_PX, title_weight),
                attrs: vec![
                    Attribute::new("data-summary-card-title", "", None, false),
                ],
            }
        }
    };
    rsx! {
        span {
            class: "relative flex flex-none items-center justify-center overflow-hidden",
            style: "{box_style}",
            "data-summary-card-art": "",
            {card_media(row, opacity)}
            span {
                style: "{scrim_style}",
                {run}
                {title_line}
                {episode}
            }
            {card_mark(mark)}
        }
    }
}

/// One card's art (design D2): the row's own image, the media kind's icon, or
/// the shared well a card whose art is still loading keeps its place over,
/// centred in the card's box and dimmed on a row played through.
fn card_media(row: &GuiListRowFrame, opacity: Option<f32>) -> Element {
    // The played row's dimming is the art's own layer, so the lines on the
    // scrim keep their ink: the mark states the fact, the still shows it.
    let mut style = concat!(
        "width: 100%; height: 100%; display: flex; align-items: center; ",
        "justify-content: center;"
    )
    .to_owned();
    if let Some(opacity) = opacity {
        let _ = write!(style, " opacity: {opacity};");
    }
    let body = match row.art.as_ref() {
        Some(GuiRowThumbFrame::Image { art, .. }) => rsx! {
            ArtImage {
                art: Some(art.clone()),
                alt: String::new(),
                class: "h-full w-full object-cover".to_owned(),
                style: String::new(),
            }
        },
        Some(GuiRowThumbFrame::Missing(media) | GuiRowThumbFrame::NoSource(media)) => {
            host::thumb_icon(*media, THUMB_ICON_PX)
        }
        Some(GuiRowThumbFrame::Loading(_)) | None => rsx! {},
    };
    rsx! {
        span {
            style: "{style}",
            {body}
        }
    }
}

/// The card's in-progress run (design D2): the `--ef-bg2` track along the
/// scrim's top edge, and the yellow run at the progress percent over it. The
/// run stands where a mark would, as the List rows' own resume run does.
fn card_run(progress: f32) -> Element {
    let track_style = format!(
        "left: 0; top: 0; width: 100%; height: {THUMB_PROGRESS_PX}px; background: {};",
        ef_var(EfToken::Bg2)
    );
    let run_style = format!(
        "width: {progress}%; height: 100%; background: {};",
        canvas_var("tree-swatch-3")
    );
    rsx! {
        span {
            class: "absolute",
            style: "{track_style}",
            "data-summary-card-track": "",
            span {
                style: "{run_style}",
                "data-summary-card-progress": "",
            }
        }
    }
}

/// The card's own mark (design D2): the unplayed dot, the watched circle with
/// its check, and nothing while the scrim's run carries the progress. The mark
/// sits at the still's top-right corner, over the art.
fn card_mark(mark: Option<RowPlay>) -> Element {
    match mark {
        Some(RowPlay::Unplayed) => {
            // 9 px of `--ef-green` inside a 2 px `--ef-bg-dim` border: 13 px in
            // all, 10 px in from the still's top and right edges.
            let style = format!(
                "position: absolute; top: {CARD_DOT_INSET_PX}px; right: {CARD_DOT_INSET_PX}px; \
                 width: {dot}px; height: {dot}px; box-sizing: border-box; \
                 border: {CARD_RING_PX}px solid {border}; border-radius: 50%; background: {fill};",
                dot = CARD_DOT_PX + 2.0 * CARD_RING_PX,
                border = ef_var(EfToken::BgDim),
                fill = ef_var(EfToken::Green),
            );
            rsx! {
                span {
                    style: "{style}",
                    "data-summary-card-mark": "unplayed",
                }
            }
        }
        Some(RowPlay::Played) => {
            let style = format!(
                "position: absolute; top: {CARD_WATCH_INSET_PX}px; \
                 right: {CARD_WATCH_INSET_PX}px; width: {CARD_WATCH_PX}px; \
                 height: {CARD_WATCH_PX}px; border-radius: 50%; background: {}; display: flex; \
                 align-items: center; justify-content: center;",
                ef_var(EfToken::BgDim),
            );
            rsx! {
                span {
                    style: "{style}",
                    "data-summary-card-mark": "watched",
                    Check {
                        size: CARD_WATCH_CHECK_PX,
                        color: ef_var(EfToken::Grey2).to_owned(),
                        aria_hidden: true,
                    }
                }
            }
        }
        None => rsx! {},
    }
}

/// A card line's paint (design D2): `tone` at `size`, `weight`, and `line` —
/// the values the [`TextStyle`] beside it measures with, so a cut line
/// ellipsises where the painted one ends.
fn line_css(size: f32, weight: f32, line: f32, tone: &str) -> String {
    format!("color: {tone}; font-size: {size}px; font-weight: {weight}; line-height: {line}px;")
}

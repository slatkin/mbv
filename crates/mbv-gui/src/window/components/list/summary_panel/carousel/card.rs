//! The summary panel Carousel's card (design D2 of `gui-ui-refresh`): the one
//! still the strip paints, with all four corners rounded, above the solid dim
//! plate carrying the show title and the episode line.
//!
//! The card keeps the pre-refresh art box's height at the card's one width. The
//! art box takes the space above the plate with all four corners rounded, while
//! the plate below it stays square on the bottom. Each line is one [`Truncate`]
//! box at the style the measure reads, so a long name ends in the ellipsis the
//! rest of the window paints.
//!
//! The item's date sits on the second line too: at the right of the subtitle,
//! which cuts before it, or alone on that line on a card with a title only. It
//! paints nothing at all while the item carries no date added — a card never
//! invents a date — and the card's lines then keep the whole width.
//!
//! The card's four states are design D2's: an unplayed card's green mark at the
//! still's top-right corner, a card in progress's track and yellow run along
//! the plate's top edge, a watched card's check mark in the same corner, and
//! the 2 px ring every card carries for the stylesheet to turn green under the
//! pointer, the keyboard's focus, or the destination's pick. The plate paints no
//! mark of its own: the corner's mark and the run carry the state.
//!
//! A card paints no `ListRow`: its press, double-click, right-press, hover Play
//! and Enqueue come from the frame's own row through LIST BASE's host helpers,
//! and its mark and run are the same row's play state, so a card reads and acts
//! as the panel's List mode row does.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey, GuiRowThumbFrame};
use crate::window::components::art_image::ArtImage;
use crate::window::components::list::{RowFill, RowSender, RowState};
use crate::window::components::play_mark::{
    PLAY_MARK_GAP_PX, RowPlay, episode_progress, playing_bars, unplayed_mark, watched_mark,
};
use crate::window::theme::{EfToken, canvas_var, ef_var};
use crate::window::truncate::{TextStyle, Truncate};

use super::super::super::host::{self, THUMB_ICON_PX, THUMB_PROGRESS_PX, THUMB_RADIUS_PX};

/// The card's one height, in logical pixels (design D2): the pre-refresh art
/// box's own, which the still keeps now that it is the whole card.
pub(super) const CARD_ART_HEIGHT_PX: f32 = 148.0;

/// The state mark's inset from the still's top and right edges, in logical
/// pixels (design D2): the shared 18 px mark sits 8 px in.
const CARD_MARK_INSET_PX: f32 = 8.0;

/// The watched card's title weight (design D2): 400 under the unplayed title's
/// 600, so a card played through reads as its List mode row does.
const CARD_WATCHED_TITLE_WEIGHT: f32 = 400.0;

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

/// The least gap between a cut subtitle and the date at its right, in logical
/// pixels.
const CARD_DATE_GAP_PX: f32 = 8.0;

/// The card's face (design D2): the row's fill behind the still, so a selected
/// or hovered card answers as its List mode row does, and the positioning box
/// of the card's state ring.
fn face_style() -> String {
    format!(
        "position: relative; height: {CARD_ART_HEIGHT_PX}px; box-sizing: border-box; \
         border: 0; padding: 0; background: var(--row-fill); text-align: left; \
         cursor: pointer; display: flex; flex-direction: column; align-items: stretch; \
         overflow: hidden;"
    )
}

/// The plate's box and fill (design D2): below the art box inside the card's
/// bounds, with the two lines one pixel apart on a solid dim band and no
/// rounded bottom corners.
fn plate_style() -> String {
    format!(
        "position: relative; flex: none; display: flex; flex-direction: column; \
         gap: 1px; background: {}; padding: 7px 10px 8px;",
        ef_var(EfToken::BgDim)
    )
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
/// with its two lines on it, and the row's own press, double-click,
/// right-press, and hover Play/Enqueue.
pub(super) fn card(row: &GuiListRowFrame, facts: &CardFacts<'_>) -> Element {
    let play = row.play.as_ref();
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
        "width: {width}px; height: {CARD_ART_HEIGHT_PX}px; flex: none; \
         --summary-card-art-height: {CARD_ART_HEIGHT_PX}px;",
        width = facts.width
    );
    let mark = play.and_then(RowPlay::mark_of_row);
    let art = card_art(row, mark);
    let plate = card_plate(row, mark, play.and_then(episode_progress).map(f32::from));
    let face_style = face_style();
    let host_style = host::row_host_style(&fill, 0.0);
    // The card's ring (design D2): the stylesheet's box over the face's own
    // bounds, rounded on the top corners to match the art and square on the
    // bottom around the plate, with the border it always paints — transparent
    // at rest, `--ef-green` under the pointer, the keyboard's focus, or the
    // pick — so the state changes no width and nothing shifts.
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
                    {plate}
                    span {
                        style: "border-radius: {THUMB_RADIUS_PX}px {THUMB_RADIUS_PX}px 0 0;",
                        "data-summary-card-ring": "",
                    }
                }
                {actions}
            }
        }
    }
}

/// The card's second line: the subtitle, the item's date, or both. With both,
/// the subtitle takes the width the date leaves and ends in the ellipsis
/// [`CARD_DATE_GAP_PX`] before it, and the date sits at the line's right end and
/// never cuts. A card that carries neither paints no second line.
fn card_second_line(subtitle: Option<&str>, date: Option<&str>) -> Element {
    let subtitle = subtitle.filter(|line| !line.is_empty());
    let date = date.filter(|date| !date.is_empty());
    let text = subtitle.map(|line| {
        let css = line_css(
            CARD_EPISODE_FONT_PX,
            CARD_EPISODE_WEIGHT,
            CARD_EPISODE_LINE_PX,
            ef_var(EfToken::Fg),
        );
        rsx! {
            Truncate {
                text: line.to_owned(),
                class: "min-w-0 flex-1",
                css,
                style: TextStyle::sans(CARD_EPISODE_FONT_PX, CARD_EPISODE_WEIGHT),
                attrs: vec![Attribute::new("data-summary-card-episode", "", None, false)],
            }
        }
    });
    let date = date.map(|date| {
        let css = line_css(
            CARD_EPISODE_FONT_PX,
            CARD_EPISODE_WEIGHT,
            CARD_EPISODE_LINE_PX,
            &canvas_var("type-date"),
        );
        rsx! {
            span {
                class: "flex-none",
                style: "{css} white-space: nowrap;",
                "data-summary-card-date": "",
                "{date}"
            }
        }
    });
    if text.is_none() && date.is_none() {
        return rsx! {};
    }
    rsx! {
        span {
            class: "flex min-w-0",
            style: "gap: {CARD_DATE_GAP_PX}px;",
            {text}
            {date}
        }
    }
}

/// One card's still (design D2): the row's own art state in the card's shape
/// with all four corners rounded, and the state's mark at the still's top-right
/// corner. A card whose art is still loading paints the dim well, so the card
/// keeps its place.
fn card_art(row: &GuiListRowFrame, mark: Option<RowPlay>) -> Element {
    let box_style = format!(
        "border-radius: {THUMB_RADIUS_PX}px; background: {};",
        ef_var(EfToken::BgDim),
    );
    rsx! {
        span {
            class: "relative flex flex-1 min-h-0 w-full items-center justify-center overflow-hidden",
            style: "{box_style}",
            "data-summary-card-art": "",
            {card_media(row)}
            {card_mark(mark)}
        }
    }
}

/// One card's text plate below the still (design D2): the two lines on a solid
/// dim band with square bottom corners, and the run along its top edge while
/// the item is in progress.
fn card_plate(row: &GuiListRowFrame, mark: Option<RowPlay>, progress: Option<f32>) -> Element {
    // The watched look (design D2): the title drops to weight 400; a card not
    // played through keeps weight 600. Both lines paint the foreground token.
    let watched = mark == Some(RowPlay::Played);
    let line_tone = ef_var(EfToken::Fg);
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
    let plate = plate_style();
    let run = progress.map(card_run);
    let second_line = card_second_line(row.cells.subtitle.as_deref(), row.date_added.as_deref());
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
            style: "{plate}",
            "data-summary-card-plate": "",
            {run}
            {title_line}
            {second_line}
        }
    }
}

/// One card's art (design D2): the row's own image or the media kind's icon,
/// centred in the card's box. A card whose art is still loading paints no
/// art, so the dim well behind it keeps the card's place.
fn card_media(row: &GuiListRowFrame) -> Element {
    let style = concat!(
        "width: 100%; height: 100%; display: flex; align-items: center; ",
        "justify-content: center;"
    );
    let body = match row.art.as_ref() {
        Some(GuiRowThumbFrame::Image { art, .. }) => rsx! {
            ArtImage {
                art: Some(art.clone()),
                alt: String::new(),
                class: "h-full w-full object-cover".to_owned(),
                style: String::new(),
                uncapped: true,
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
/// plate's top edge, and the yellow run at the progress percent over it. The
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

/// The card's own mark (design D2): the shared unplayed or watched mark at the
/// still's top-right corner, and nothing while the plate's run carries the
/// progress.
fn card_mark(mark: Option<RowPlay>) -> Element {
    let inset =
        format!("position: absolute; top: {CARD_MARK_INSET_PX}px; right: {CARD_MARK_INSET_PX}px;");
    match mark {
        Some(RowPlay::Unplayed) => rsx! {
            span {
                style: "{inset}",
                "data-summary-card-mark": "unplayed",
                {unplayed_mark()}
            }
        },
        Some(RowPlay::Played) => rsx! {
            span {
                style: "{inset}",
                "data-summary-card-mark": "watched",
                {watched_mark()}
            }
        },
        None => rsx! {},
    }
}

/// A card line's paint (design D2): `tone` at `size`, `weight`, and `line` —
/// the values the [`TextStyle`] beside it measures with, so a cut line
/// ellipsises where the painted one ends.
fn line_css(size: f32, weight: f32, line: f32, tone: &str) -> String {
    format!("color: {tone}; font-size: {size}px; font-weight: {weight}; line-height: {line}px;")
}

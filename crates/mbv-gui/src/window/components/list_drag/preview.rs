//! The drag preview layer (`gui-native-drag-and-drop` design D8): the card a
//! running list drag shows over every panel, at the grab offset the user took
//! the row at.
//!
//! The window root mounts the layer once, last, so the card paints over the
//! panels, the Settings screen, the modals, and the toast stack: an absolutely
//! positioned anchor with `pointer-events: none` at `z-index: 60`, above the
//! toast stack's 40. It takes no pointer input and reports no layout region.
//!
//! It paints nothing until the drag has started: a press that has not moved
//! past the threshold is still a click ([`ListDragSession::started`]). The card
//! is at most 240 px wide, one line per text: a 32 px art square, the pressed
//! row's title, its kind or subtitle, and a `+N` badge while the drag carries
//! more rows. Its top-left corner is the pointer minus the grab offset
//! ([`origin`]), so the card stays under the pointer when the user grabs a wide
//! Library row far from its leading edge.
//!
//! Everything the card shows comes from the session's own preview
//! ([`ListDragSession::preview`]), so the layer holds no second copy of a row's
//! data and fetches nothing.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowMediaKind, GuiRowThumbFrame};
use crate::window::components::art_image::ArtImage;
use crate::window::components::gesture::DragPoint;
use crate::window::components::list_drag::{DragPreview, ListDragSession};
use crate::window::icons::library::BookOpen;
use crate::window::icons::{EighthNotes, MonitorPlay};
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, Truncate};

/// The card's widest width, in logical pixels (design D8).
const CARD_MAX_WIDTH_PX: f32 = 240.0;

/// The card's art square's edge, in logical pixels (design D8).
const ART_PX: f32 = 32.0;

/// The art square's corner radius, in logical pixels: the list row's thumb
/// radius.
const ART_RADIUS_PX: f32 = 3.0;

/// The card's padding around the art square and the text, in logical pixels.
const CARD_PAD_PX: f32 = 6.0;

/// The card's corner radius, in logical pixels: the toast card's radius.
const CARD_RADIUS_PX: f32 = 6.0;

/// The card's height, in logical pixels: the art square and its padding top and
/// bottom. The grab's y clamp holds the pointer inside it (design D8).
const CARD_HEIGHT_PX: f32 = ART_PX + 2.0 * CARD_PAD_PX;

/// The least the card keeps to the pointer's left, in logical pixels: the grab's
/// x lower bound (design D8).
const GRAB_MIN_X_PX: f32 = 8.0;

/// The most the card keeps to the pointer's left, in logical pixels: the grab's
/// x upper bound, the widest card less [`GRAB_MIN_X_PX`] (design D8).
const GRAB_MAX_X_PX: f32 = CARD_MAX_WIDTH_PX - GRAB_MIN_X_PX;

/// The title's font size, in logical pixels.
const TITLE_FONT_PX: f32 = 13.0;

/// The subtitle's font size, in logical pixels.
const SUBTITLE_FONT_PX: f32 = 11.0;

/// The media kind icon's size inside an art square with no image, in logical
/// pixels.
const ICON_PX: u16 = 16;

/// The badge's font size, in logical pixels.
const BADGE_FONT_PX: f32 = 11.0;

/// The layer's placement (design D8): an empty anchor at the window's top-left,
/// over the toast stack's `z-index: 40`, which takes no pointer input and lets
/// the card's own absolute box place it in the window's pixels.
const LAYER_STYLE: &str = concat!(
    "position: absolute; left: 0; top: 0; width: 0; height: 0; ",
    "z-index: 60; pointer-events: none;",
);

/// The card's top-left corner for a pointer at `pointer` that grabbed the row at
/// `grab` (design D8): the pointer minus the grab offset, with the offset held
/// inside the card's own bounds — `grab.x` in `[8, 232]` and `grab.y` in the
/// card's height — so a press far from a wide row's leading edge leaves the card
/// under the pointer, and the pointer never falls outside the card.
#[must_use]
fn origin(pointer: DragPoint, grab: DragPoint) -> DragPoint {
    DragPoint {
        x: pointer.x - grab.x.clamp(GRAB_MIN_X_PX, GRAB_MAX_X_PX),
        y: pointer.y - grab.y.clamp(0.0, CARD_HEIGHT_PX),
    }
}

/// The card's style at `at`: its place in the window, its widest width and its
/// height, and the canvas popover's chrome — the fill, border, shadow, and
/// radius the toast cards paint — so the card reads as one floating surface.
fn card_style(at: DragPoint) -> String {
    format!(
        "position: absolute; left: {}px; top: {}px; max-width: {CARD_MAX_WIDTH_PX}px; \
         height: {CARD_HEIGHT_PX}px; \
         background: {}; border: 1px solid {}; box-shadow: {}; border-radius: {CARD_RADIUS_PX}px; \
         padding: {CARD_PAD_PX}px; color: {};",
        at.x,
        at.y,
        canvas_var("popover"),
        canvas_var("popover-border"),
        canvas_var("popover-shadow"),
        canvas_var("text"),
    )
}

/// The art square's style: the fixed square on the recessed fill, which a
/// row's thumb also sits on.
fn art_style() -> String {
    format!(
        "width: {ART_PX}px; height: {ART_PX}px; border-radius: {ART_RADIUS_PX}px; background: {};",
        canvas_var("well"),
    )
}

/// The title's style: the card's ink, at the size the [`TextStyle`] mirrors.
fn title_style() -> String {
    format!(
        "font-size: {TITLE_FONT_PX}px; font-weight: 600; color: {};",
        canvas_var("text"),
    )
}

/// The subtitle's style: the muted second line, at the size the [`TextStyle`]
/// mirrors.
fn subtitle_style() -> String {
    format!(
        "font-size: {SUBTITLE_FONT_PX}px; color: {};",
        canvas_var("muted"),
    )
}

/// The badge's style: a pill in the raised action fill, so the count reads as a
/// chip beside the title and never as part of it. The count takes tabular
/// figures (change `gui-ui-refresh` design D1).
fn badge_style() -> String {
    format!(
        "border-radius: 9999px; padding: 0 6px; font-size: {BADGE_FONT_PX}px; \
         font-variant-numeric: tabular-nums; background: {}; color: {};",
        canvas_var("action"),
        canvas_var("text"),
    )
}

/// The card's 32 px art square (design D8): the pressed row's art through the
/// window's one art painter, or the media kind's icon while the row names no
/// image — as a list row's thumb paints both.
fn art_square(thumb: Option<&GuiRowThumbFrame>) -> Element {
    let body = match thumb {
        Some(GuiRowThumbFrame::Image { art, square, .. }) => {
            let class = if *square {
                "h-full w-full object-contain"
            } else {
                "h-full w-full object-cover"
            };
            rsx! {
                ArtImage { art: Some(art.clone()), alt: "", class: class.to_owned() }
            }
        }
        // A fetch in flight paints the fill alone, as a list row's thumb does.
        None | Some(GuiRowThumbFrame::Loading(_)) => rsx! {},
        Some(GuiRowThumbFrame::Missing(media) | GuiRowThumbFrame::NoSource(media)) => {
            media_icon(*media)
        }
    };
    rsx! {
        span {
            class: "relative flex flex-none items-center justify-center overflow-hidden",
            style: "{art_style()}",
            {body}
        }
    }
}

/// The media kind icon a card with no image paints: the audio notes or the video
/// screen, at 16 px in the muted tone.
fn media_icon(media: GuiRowMediaKind) -> Element {
    let color = canvas_var("muted");
    match media {
        GuiRowMediaKind::Audio => rsx! {
            EighthNotes { size: ICON_PX, color }
        },
        GuiRowMediaKind::Video => rsx! {
            MonitorPlay { size: ICON_PX, color }
        },
        GuiRowMediaKind::Book => rsx! {
            BookOpen { size: ICON_PX, color }
        },
    }
}

/// The drag preview layer (design D8). It reads the session's own preview, so it
/// paints one card while a drag has started and paints nothing otherwise.
#[component]
pub fn DragPreviewLayer() -> Element {
    let Some(session) = try_consume_context::<ListDragSession>() else {
        return rsx! {};
    };
    // The read subscribes the layer to the drag, so the motion that crosses the
    // threshold repaints it into the card.
    let preview = session.preview();
    if !session.started() {
        return rsx! {};
    }
    let (Some(preview), Some(pointer), Some(grab)) = (preview, session.pointer(), session.grab())
    else {
        return rsx! {};
    };
    let at = origin(pointer, grab);
    rsx! {
        div {
            style: "{LAYER_STYLE}",
            "data-drag-preview-layer": "",
            {card(&preview, at)}
        }
    }
}

/// One drag's card at `at`: the art square, the one-line title and subtitle, and
/// the `+N` badge while the drag carries more than the pressed row.
fn card(preview: &DragPreview, at: DragPoint) -> Element {
    let subtitle = preview.subtitle.clone().filter(|text| !text.is_empty());
    rsx! {
        div {
            class: "flex items-center gap-2",
            style: "{card_style(at)}",
            "data-drag-preview": "",
            {art_square(preview.art.as_ref())}
            span {
                class: "flex min-w-0 flex-col gap-0.5",
                Truncate {
                    text: preview.title.clone(),
                    css: title_style(),
                    style: TextStyle::sans(TITLE_FONT_PX, 600.0),
                    attrs: vec![Attribute::new("data-drag-preview-title", "", None, false)],
                }
                if let Some(subtitle) = subtitle {
                    Truncate {
                        text: subtitle,
                        css: subtitle_style(),
                        style: TextStyle::sans(SUBTITLE_FONT_PX, 400.0),
                        attrs: vec![
                            Attribute::new("data-drag-preview-subtitle", "", None, false),
                        ],
                    }
                }
            }
            if preview.more > 0 {
                span {
                    class: "flex-none",
                    style: "{badge_style()}",
                    "data-drag-preview-more": "",
                    "+{preview.more}"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

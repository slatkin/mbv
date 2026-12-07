//! LIST BASE's row art thumb (design D3, D6): the 72 × 40 box on the recessed
//! fill, the image or the media kind's icon inside it, and the row's resume run
//! along the box's bottom edge. Every list that paints a thumb paints this one,
//! so the box cannot drift between destinations.
//!
//! The thumb takes the neutral [`GuiRowThumbFrame`]: the cached image with its
//! fit, the fetch in flight, the source's answer of no image, or a row kind with
//! no art source. Every state carries the media kind: the icon it names is what
//! this thumb paints without an image, and the media-shaped layout the row
//! paints in takes its box shape from it. A whole (square or portrait) image
//! sits on no fill; a landscape image cover-fills the box. A played row's thumb
//! dims by its layer alpha, never a `filter`, which the renderer drops.

use std::fmt::Write as _;

use dioxus_native::prelude::*;

use crate::art::GuiArtRef;
use crate::bridge::frame::list::{GuiRowMediaKind, GuiRowThumbFrame};
use crate::window::components::art_image::ArtImage;
use crate::window::icons::{EighthNotes, MonitorPlay};
use crate::window::theme::canvas_var;

/// The thumb box's width in logical pixels (design D3). The row width a flat
/// list fits its Fact columns into reserves it (gui-library-first-layout design
/// D8), so the host hands it to the level.
pub(in crate::window::components::list) const THUMB_WIDTH_PX: f32 = 72.0;

/// The thumb box's height in logical pixels (design D3).
const THUMB_HEIGHT_PX: f32 = 40.0;

/// The side of a square image inside the thumb box: the box's height, centred,
/// so the image shows whole.
const THUMB_SQUARE_PX: f32 = THUMB_HEIGHT_PX;

/// The thumb box's corner radius (design D3).
const THUMB_RADIUS_PX: f32 = 3.0;

/// The media kind icon's size inside a thumb with no image.
const THUMB_ICON_PX: u16 = 16;

/// The thumb's progress track and fill height, along the box's bottom edge.
const THUMB_PROGRESS_PX: f32 = 3.0;

/// One row's art thumb, `None` on a row that paints none.
pub(super) fn row_thumb(
    thumb: Option<&GuiRowThumbFrame>,
    progress: Option<f32>,
    opacity: Option<f32>,
) -> Option<Element> {
    Some(paint_thumb(thumb?, progress, opacity))
}

/// The thumb box: the fixed landscape shape every row shares.
fn paint_thumb(thumb: &GuiRowThumbFrame, progress: Option<f32>, opacity: Option<f32>) -> Element {
    let whole = matches!(thumb, GuiRowThumbFrame::Image { square: true, .. });
    let box_fill = if whole {
        "transparent".to_owned()
    } else {
        canvas_var("well")
    };
    let mut box_style = format!(
        "width: {THUMB_WIDTH_PX}px; height: {THUMB_HEIGHT_PX}px; border-radius: {THUMB_RADIUS_PX}px; background: {box_fill};"
    );
    if let Some(opacity) = opacity {
        let _ = write!(box_style, " opacity: {opacity};");
    }
    let body = match thumb {
        GuiRowThumbFrame::Image {
            art, square: true, ..
        } => {
            let square_style = format!(
                "height: {THUMB_SQUARE_PX}px; width: auto; max-width: {THUMB_WIDTH_PX}px; border-radius: {THUMB_RADIUS_PX}px;"
            );
            thumb_image(art.clone(), "object-contain", &square_style)
        }
        GuiRowThumbFrame::Image {
            art, square: false, ..
        } => thumb_image(art.clone(), "h-full w-full object-cover", ""),
        // A fetch in flight paints the well alone, as the loading fill does.
        GuiRowThumbFrame::Loading(_) => rsx! {},
        GuiRowThumbFrame::Missing(media) | GuiRowThumbFrame::NoSource(media) => thumb_icon(*media),
    };
    rsx! {
        span {
            class: "relative flex flex-none items-center justify-center overflow-hidden",
            style: "{box_style}",
            "data-list-thumb": "{thumb_state(thumb)}",
            {body}
            if let Some(progress) = progress {
                // The row's resume position: the track along the box's bottom
                // edge and the accent fill over it, at the frame's percent.
                span {
                    class: "absolute",
                    style: "left: 0; bottom: 0; width: 100%; height: {THUMB_PROGRESS_PX}px; background: var(--canvas-thumb-track);",
                }
                span {
                    class: "absolute",
                    style: "left: 0; bottom: 0; height: {THUMB_PROGRESS_PX}px; width: {progress}%; background: var(--canvas-partial);",
                    "data-list-thumb-progress": "",
                }
            }
        }
    }
}

/// The art state word the thumb hook carries.
fn thumb_state(thumb: &GuiRowThumbFrame) -> &'static str {
    match thumb {
        GuiRowThumbFrame::Image { .. } => "image",
        GuiRowThumbFrame::Loading(_) => "loading",
        GuiRowThumbFrame::Missing(_) => "missing",
        GuiRowThumbFrame::NoSource(_) => "none",
    }
}

/// The media kind icon a thumb with no image paints: the audio notes or the
/// video screen, in the muted tone.
fn thumb_icon(media: GuiRowMediaKind) -> Element {
    let color = canvas_var("muted");
    match media {
        GuiRowMediaKind::Audio => rsx! {
            EighthNotes { size: THUMB_ICON_PX, color }
        },
        GuiRowMediaKind::Video => rsx! {
            MonitorPlay { size: THUMB_ICON_PX, color }
        },
    }
}

/// The image an image-state thumb paints: a landscape image cover-fills the box,
/// and a square or portrait image shows whole at the box's height, centred, on
/// no fill, with rounded corners.
fn thumb_image(art: GuiArtRef, class: &str, style: &str) -> Element {
    rsx! {
        ArtImage { art: Some(art), alt: "", class: class.to_owned(), style: style.to_owned() }
    }
}

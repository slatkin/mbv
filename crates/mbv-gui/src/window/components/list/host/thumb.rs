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
//!
//! The Large List layout's rows paint a media-shaped box instead (gui-library-
//! first-layout design D9): 64 × 96 px for a video item and 96 × 96 px for an
//! audio one, on every thumb state, so the box is the item's shape before its
//! image arrives. The box never reads the loaded image's pixels: a Large image
//! cover-fills the box even while the cached image was fetched for the Compact
//! box (the row image sizes are design D10's own work), and the picture fills
//! the box uncapped, so a rendition with fewer pixels of its own cannot paint a
//! thumb smaller than the tile beside it (user report 2026-12-20: Thumbnails
//! tiles shrank and expanded as the list scrolled).

use std::fmt::Write as _;

use dioxus_native::prelude::*;

use crate::art::GuiArtRef;
use crate::bridge::frame::list::{GuiRowMediaKind, GuiRowThumbFrame};
use crate::gui_core::GuiListLayout;
use crate::window::components::art_image::ArtImage;
use crate::window::icons::{EighthNotes, MonitorPlay};
use crate::window::theme::canvas_var;

/// The Compact thumb box's width in logical pixels (design D3). The row width a
/// flat list fits its Fact columns into reserves it through [`thumb_width`]
/// (gui-library-first-layout design D8), so the host hands it to the level.
pub(in crate::window::components::list) const THUMB_WIDTH_PX: f32 = 72.0;

/// The thumb box's height in logical pixels (design D3).
const THUMB_HEIGHT_PX: f32 = 40.0;

/// The Large layout's art box for a video item, in logical pixels: the item's
/// portrait shape (gui-library-first-layout design D9).
const LARGE_VIDEO_WIDTH_PX: f32 = 64.0;
const LARGE_VIDEO_HEIGHT_PX: f32 = 96.0;

/// The Large layout's art box for an audio item, in logical pixels: the item's
/// square shape (gui-library-first-layout design D9).
const LARGE_AUDIO_WIDTH_PX: f32 = 96.0;
const LARGE_AUDIO_HEIGHT_PX: f32 = 96.0;

/// A tree root row's art box, in logical pixels (change
/// `tree-list-visual-hierarchy` design D2, D6): the tree's own landscape box,
/// shorter than the Compact one so the root row's 44 px height holds it.
pub(in crate::window::components::list) const TREE_THUMB_WIDTH_PX: f32 = 58.0;
const TREE_THUMB_HEIGHT_PX: f32 = 32.0;

/// The thumb box's corner radius (design D3), which the summary panel's card
/// shares for its art box.
pub(in crate::window::components::list) const THUMB_RADIUS_PX: f32 = 3.0;

/// The media kind icon's size inside a thumb with no image, which the summary
/// panel's card shares.
pub(in crate::window::components::list) const THUMB_ICON_PX: u16 = 16;

/// The thumb's progress track and fill height, along the box's bottom edge,
/// which the summary panel's card shares for its run.
pub(in crate::window::components::list) const THUMB_PROGRESS_PX: f32 = 3.0;

/// The width a layout's art box reserves in a row's cell layout, in logical
/// pixels (design D3; gui-library-first-layout design D8, D9): the Compact
/// box's 72 px, and the Large layout's widest box, the 96 px audio one.
///
/// The reservation is the widest box the layout paints, not the box of the row
/// at hand: a list's Fact column fit is one fit for every row, so a Large row's
/// 64 px video box leaves 32 px spare and the 96 px audio box cannot push the
/// title below its minimum.
#[must_use]
pub(in crate::window::components::list) const fn thumb_width(layout: GuiListLayout) -> f32 {
    match layout {
        GuiListLayout::Large => LARGE_AUDIO_WIDTH_PX,
        GuiListLayout::Compact | GuiListLayout::Thumbnails => THUMB_WIDTH_PX,
    }
}

/// The art box's width and height, in logical pixels (design D3;
/// gui-library-first-layout design D9): the Compact layout's 72 × 40 landscape
/// box, and the Large layout's media-shaped box, which takes the item's kind on
/// every thumb state.
#[must_use]
const fn box_size(layout: GuiListLayout, media: GuiRowMediaKind) -> (f32, f32) {
    match (layout, media) {
        (GuiListLayout::Large, GuiRowMediaKind::Video) => {
            (LARGE_VIDEO_WIDTH_PX, LARGE_VIDEO_HEIGHT_PX)
        }
        (GuiListLayout::Large, GuiRowMediaKind::Audio) => {
            (LARGE_AUDIO_WIDTH_PX, LARGE_AUDIO_HEIGHT_PX)
        }
        (GuiListLayout::Compact | GuiListLayout::Thumbnails, _) => {
            (THUMB_WIDTH_PX, THUMB_HEIGHT_PX)
        }
    }
}

/// One row's art thumb in `layout`, `None` on a row that paints none.
pub(super) fn row_thumb(
    thumb: Option<&GuiRowThumbFrame>,
    layout: GuiListLayout,
    progress: Option<f32>,
    opacity: Option<f32>,
) -> Option<Element> {
    let thumb = thumb?;
    let media = media_of(thumb);
    let (width, height) = box_size(layout, media);
    // Only the Compact box shows a whole image: a Large box is the item's own
    // shape, so its image cover-fills the box whatever shape it was fetched in.
    let whole = layout != GuiListLayout::Large
        && matches!(thumb, GuiRowThumbFrame::Image { square: true, .. });
    Some(paint_thumb(thumb, width, height, whole, progress, opacity))
}

/// A tree root row's art thumb (change `tree-list-visual-hierarchy` design D2,
/// D6): the tree's own 58 × 32 box, painted by the same internals as
/// [`row_thumb`] — the image, the media kind's icon, and the resume run. The
/// box is the item's landscape shape, so an image cover-fills it whatever shape
/// it was fetched in, as a Large row's box does.
pub(in crate::window::components::list) fn tree_row_thumb(
    thumb: Option<&GuiRowThumbFrame>,
    progress: Option<f32>,
    opacity: Option<f32>,
) -> Option<Element> {
    let thumb = thumb?;
    Some(paint_thumb(
        thumb,
        TREE_THUMB_WIDTH_PX,
        TREE_THUMB_HEIGHT_PX,
        false,
        progress,
        opacity,
    ))
}

/// A Thumbnails tile's art box at the pixels the level's grid gave it
/// (gui-library-first-layout design D9): the item's own shape, so its image
/// cover-fills the box whatever shape it was fetched in, and the row's resume
/// run along its bottom edge. A tile whose row carries no art thumb paints the
/// empty well, so the tile keeps its art box's place.
pub(super) fn tile_thumb(
    thumb: Option<&GuiRowThumbFrame>,
    width: f32,
    height: f32,
    progress: Option<f32>,
    opacity: Option<f32>,
) -> Element {
    // A row with no art thumb has no media kind to shape a box for; the square
    // well is the shape every state of such a tile paints.
    let empty = GuiRowThumbFrame::Loading(GuiRowMediaKind::Audio);
    paint_thumb(
        thumb.unwrap_or(&empty),
        width,
        height,
        false,
        progress,
        opacity,
    )
}

/// The thumb box at `width` and `height`: the fixed landscape shape a Compact
/// row paints, the media-shaped one a Large row paints, and the tile's own box
/// (design D3, D9). `whole` shows a square image whole instead of cover-filling
/// the box, which only the Compact box does.
fn paint_thumb(
    thumb: &GuiRowThumbFrame,
    width: f32,
    height: f32,
    whole: bool,
    progress: Option<f32>,
    opacity: Option<f32>,
) -> Element {
    let media = media_of(thumb);
    let box_fill = if whole {
        "transparent".to_owned()
    } else {
        canvas_var("well")
    };
    let mut box_style = format!(
        "width: {width}px; height: {height}px; border-radius: {THUMB_RADIUS_PX}px; background: {box_fill};"
    );
    if let Some(opacity) = opacity {
        let _ = write!(box_style, " opacity: {opacity};");
    }
    let body = match thumb {
        GuiRowThumbFrame::Image { art, .. } if whole => {
            let square_style = format!(
                "height: {height}px; width: auto; max-width: {width}px; border-radius: {THUMB_RADIUS_PX}px;"
            );
            thumb_image(art.clone(), "object-contain", &square_style)
        }
        GuiRowThumbFrame::Image { art, .. } => {
            thumb_image(art.clone(), "h-full w-full object-cover", "")
        }
        // A fetch in flight paints the well alone, as the loading fill does.
        GuiRowThumbFrame::Loading(_) => rsx! {},
        GuiRowThumbFrame::Missing(_) | GuiRowThumbFrame::NoSource(_) => {
            thumb_icon(media, THUMB_ICON_PX)
        }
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

/// The media kind every thumb state carries: the icon a thumb with no image
/// paints, the shape the Large layout's box takes, and the shape a Thumbnails
/// tile's art box takes (gui-library-first-layout design D9).
pub(in crate::window::components::list) fn media_of(thumb: &GuiRowThumbFrame) -> GuiRowMediaKind {
    match thumb {
        GuiRowThumbFrame::Image { media, .. }
        | GuiRowThumbFrame::Loading(media)
        | GuiRowThumbFrame::Missing(media)
        | GuiRowThumbFrame::NoSource(media) => *media,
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

/// The media kind icon a thumb with no image paints, at `size`: the audio notes
/// or the video screen, in the muted tone. A level that paints an art box of its
/// own shape — the summary panel's card — paints the same icon.
pub(in crate::window::components::list) fn thumb_icon(
    media: GuiRowMediaKind,
    size: u16,
) -> Element {
    let color = canvas_var("muted");
    match media {
        GuiRowMediaKind::Audio => rsx! {
            EighthNotes { size, color }
        },
        GuiRowMediaKind::Video => rsx! {
            MonitorPlay { size, color }
        },
    }
}

/// The image an image-state thumb paints: a landscape image cover-fills the box,
/// and a square or portrait image shows whole at the box's height, centred, on
/// no fill, with rounded corners.
///
/// The image paints uncapped, so the box's pixels stay the layout's on every
/// load state: the natural-size cap would shrink a rendition smaller than the
/// box in either direction, and a Thumbnails tile or a Large row whose rendition
/// is shorter than its media shape would paint a smaller picture than the tile
/// beside it. `object-fit` crops or fits the image inside the box instead.
fn thumb_image(art: GuiArtRef, class: &str, style: &str) -> Element {
    rsx! {
        ArtImage {
            art: Some(art),
            alt: "",
            class: class.to_owned(),
            style: style.to_owned(),
            uncapped: true,
        }
    }
}

//! The Library Hero's artwork arm (gui-hero-design-polish design D2, the
//! rework of `LibraryHeroArt`): every art paints inside a rounded frame, with
//! no bezel or stroke around it. The box is the first part of the stacked
//! column (`gui-library-first-layout` design D3), so it takes the column's
//! inner width — the pane width less the stack's padding — whatever the item's
//! shape (user direction 2026-12-07). Once art paints, it fills that width
//! instead of shrinking to the image file's own pixel count. The box's height
//! stays inside the pinned header's budget (task 8.3, user direction
//! 2026-12-07), so the parts scrolling under the header always keep their room.
//!
//! `attr` names the destination's own attributes (`data-library-shows-hero-art`),
//! so a destination's tests keep their hook.

use std::fmt::Write as _;

use dioxus_native::prelude::*;

use crate::art::GuiArtRef;
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::window::components::art_image::ArtImage;
use crate::window::components::hero::frame::own;
use crate::window::theme::canvas_var;

/// The box height per arm while art loads, in CSS pixels: the aspect the
/// artwork shape reserves. Paintable art takes its height from its own aspect
/// at the arm's width.
const ART_HEIGHT: [f32; 3] = [
    169.0, // landscape
    300.0, // square
    450.0, // portrait
];

/// The tallest the art box grows, in CSS pixels (task 8.3, user direction
/// 2026-12-07): the Hero pins this box and the title above its scrolling body,
/// so the box's height is what the body's room is made of. The pinned header
/// spends its 18 px gap, the title's own line (about 20 px, more while it
/// wraps) and its 18 px bottom padding, with no top padding, so a 320 px box
/// keeps the body at least 144 px even under a three-line title at the
/// shortest pane the Hero pans in Wide (560 px: the arrangement's 600 px
/// threshold less the 40 px Status bar). The cap holds the empty reserve and a
/// painted still alike: taller art is cropped inside the box, never stretched,
/// so its aspect stays its own.
pub(super) const ART_MAX_HEIGHT_PX: f32 = 320.0;

/// The frame's look: no bezel or stroke around the art, whose corners are
/// rounded and clipped by the frame itself (user request 2026-12-04).
const FRAME_STYLE: &str =
    "border-radius: 10px; overflow: hidden; box-sizing: border-box; position: relative;";

/// The box's text while no art is carried.
const DEFAULT_PLACEHOLDER: &str = "[No art · the window's placeholder]";

/// The props of the art box (the `LibraryHeroArt` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroArtProps {
    /// The artwork box the Hero reserves, from the artwork policy.
    pub shape: GuiArtShapeFrame,
    /// The fetched artwork, or `None` while the item declares none.
    pub art: Option<GuiArtRef>,
    /// The item's title: the image's alternative text.
    pub title: String,
    /// The destination's own attribute prefix, as in `shows` or `home`;
    /// empty for Music, whose attributes are `data-library-hero-*`.
    pub attr: &'static str,
    /// The box's text while no art is carried.
    #[props(default)]
    pub placeholder: Option<String>,
}

/// The shape's wire name, as the former union spells it.
fn shape_wire(shape: GuiArtShapeFrame) -> &'static str {
    match shape {
        GuiArtShapeFrame::Landscape => "landscape",
        GuiArtShapeFrame::Square => "square",
        GuiArtShapeFrame::Portrait => "portrait",
    }
}

/// The art reference's kind, as the former client `art?.kind` reads it.
fn art_kind(art: Option<&GuiArtRef>) -> &'static str {
    match art {
        Some(GuiArtRef::Image { .. }) => "image",
        Some(GuiArtRef::Placeholder { .. }) => "placeholder",
        Some(GuiArtRef::Loading) => "loading",
        None => "none",
    }
}

/// Whether the arm is the landscape box beside the text column.
fn band(shape: GuiArtShapeFrame) -> bool {
    shape == GuiArtShapeFrame::Landscape
}

/// Whether the reference names paintable art: an image or the placeholder
/// fills the box the shape reserves. Only a loading reference keeps the
/// empty reserve box.
fn paintable(art: Option<&GuiArtRef>) -> bool {
    art.is_some_and(|art| *art != GuiArtRef::Loading)
}

/// The arm's index into [`ART_HEIGHT`]: the aspect the shape reserves.
fn height_index(shape: GuiArtShapeFrame) -> usize {
    match shape {
        GuiArtShapeFrame::Landscape => 0,
        GuiArtShapeFrame::Square => 1,
        GuiArtShapeFrame::Portrait => 2,
    }
}

/// The art box's own hooks: the art kind paints
/// always, the shape with it.
fn box_attrs(
    attr: &'static str,
    art: Option<&GuiArtRef>,
    shape: GuiArtShapeFrame,
) -> Vec<Attribute> {
    let kind = art_kind(art);
    vec![
        Attribute::new(own(attr, "art"), kind, None, false),
        Attribute::new(own(attr, "art-shape"), shape_wire(shape), None, false),
    ]
}

/// The Library Hero's artwork box: the inset frame's sizing per arm and the art over the placeholder fill.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroArt(props: LibraryHeroArtProps) -> Element {
    let band = band(props.shape);
    let paintable = paintable(props.art.as_ref());
    let art_height = ART_HEIGHT[height_index(props.shape)];

    // The root's placement in the Hero's stacked column (design D3 of
    // `gui-library-first-layout`): the box takes the column's inner width, so
    // it fills the pane between the stack's padding whatever the art's shape
    // (user direction 2026-12-07), and it stays inside the height the pinned
    // header can spend, so the parts under it keep the body alive. The corners
    // round here too, so the cropped box keeps the frame's shape.
    // The artwork is decorative and must take no pointer input: the inner
    // box can be taller than the cap (a tall image at the pane's width), and
    // the clipped overflow still hit-tests under the title and the scrolling
    // body. Without this, the art swallows the clicks on the meta links, the
    // action pills, and the overview control below it (user report
    // 2026-12-19).
    let root_style = format!(
        "position: relative; flex: none; min-width: 0; width: 100%; max-height: {ART_MAX_HEIGHT_PX}px; border-radius: 10px; overflow: hidden; pointer-events: none;"
    );

    // The frame's width: every arm fills the box its root sized. A loaded
    // image fills this frame instead of stopping at its own pixel count, so a
    // low-resolution still does not shrink inside the Hero.
    let mut frame = FRAME_STYLE.to_owned();
    let _ = write!(frame, " width: 100%;");

    // The art area's own sizing inside the frame. While art loads, the area
    // reserves the shape's box. Once art paints, it fills the frame's width and
    // takes its height from the image's own aspect. Either way the root's cap
    // bounds the visible box, so an over-tall reservation and an over-tall
    // painted still are cropped here instead of squeezed.
    let mut area = "overflow: hidden; border-radius: 10px;".to_owned();
    if paintable {
        let _ = write!(area, " width: 100%; height: auto;");
    } else if band {
        let _ = write!(
            area,
            " width: 100%; aspect-ratio: 16 / 9; box-sizing: border-box;"
        );
    } else {
        let _ = write!(area, " width: 100%; height: {art_height}px;");
    }
    let _ = write!(
        area,
        " background: {}; display: flex; align-items: center; justify-content: center;",
        canvas_var("library-raise")
    );

    let placeholder = props
        .placeholder
        .unwrap_or_else(|| DEFAULT_PLACEHOLDER.to_owned());
    let muted = canvas_var("muted");
    let attrs = box_attrs(props.attr, props.art.as_ref(), props.shape);

    rsx! {
        div {
            style: "{root_style}",
            ..attrs,
            div {
                style: "{frame}",
                div {
                    class: "flex items-center justify-center",
                    style: "{area}",
                    ArtImage {
                        art: props.art.clone(),
                        alt: props.title.clone(),
                        class: "block".to_owned(),
                        uncapped: true,
                        style: "width: 100%; height: auto;".to_owned(),
                        fallback: Some(rsx! {
                            span {
                                class: "font-mono",
                                style: "font-size: 13px; color: {muted};",
                                "{placeholder}"
                            }
                        }),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

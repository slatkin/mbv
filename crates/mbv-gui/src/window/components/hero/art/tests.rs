//! Headless regression tests of the Hero artwork's sizing contract: paintable
//! art fills the box its shape reserves instead of shrinking to the image file's
//! own pixel count. The test measures layout only; no window, server, sleep, or
//! core state takes part.

use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::LibraryHeroArt;
use crate::art::{GuiArtRef, art_url};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;

/// The width the test offers the artwork arm, in CSS pixels: the pane's inner
/// width, the pane less the stack's padding, which the art box fills.
const OFFERED_WIDTH: f32 = 640.0;

#[derive(Clone, Copy)]
struct FixtureProps {
    shape: GuiArtShapeFrame,
}

/// The root: the contexts `ArtImage` reads, and the artwork box inside a
/// fixed-width offer. The box's own layout decides how much of that offer the
/// image takes.
fn art_app(props: FixtureProps) -> Element {
    let FixtureProps { shape } = props;
    let events = use_hook(ArtEvents::new);
    let fired = use_hook(FiredTimers::new);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(events);
    provide_context(fired);
    provide_context(clock as Arc<dyn Clock>);

    rsx! {
        div {
            style: "width: {OFFERED_WIDTH}px;",
            LibraryHeroArt {
                shape,
                art: Some(GuiArtRef::Image {
                    src: art_url("card/low-resolution"),
                }),
                title: "Item",
                attr: "",
            }
        }
    }
}

/// The laid-out width of the painted `img`, in CSS pixels.
fn painted_image_width(doc: &DioxusDocument) -> f32 {
    let dom = doc.inner();
    let node = dom
        .query_selector("img")
        .expect("the selector is valid")
        .expect("paintable art paints an img");
    let rect = dom
        .get_client_bounding_rect(node)
        .expect("the img is laid out");
    crate::window::input::f32_from_f64(rect.width)
}

/// Build the document and let the first render and effects land.
fn built(shape: GuiArtShapeFrame) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(art_app, FixtureProps { shape }),
        DocumentConfig {
            viewport: Some(Viewport::new(800, 700, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    for _ in 0..8 {
        if !doc.poll(None) {
            break;
        }
    }
    doc.inner.borrow_mut().resolve(0.0);
    doc
}

/// Contract (2026-11-29 regression; user direction 2026-12-07): the Hero's
/// art box is the column's inner width — the pane width less its padding — for
/// every shape, so paintable art fills that width instead of stopping at the
/// file's natural pixel size or at a narrower cap. No bezel takes a share of
/// that width.
#[rstest]
#[case::landscape(GuiArtShapeFrame::Landscape)]
#[case::square(GuiArtShapeFrame::Square)]
#[case::portrait(GuiArtShapeFrame::Portrait)]
fn paintable_art_fills_the_arm_the_shape_reserves(#[case] shape: GuiArtShapeFrame) {
    let doc = built(shape);

    let width = painted_image_width(&doc);
    assert!(
        (width - OFFERED_WIDTH).abs() < 1.0,
        "the {shape:?} image painted {width}px wide, expected the offered {OFFERED_WIDTH}px"
    );
}

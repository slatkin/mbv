//! Headless regression tests of the Hero artwork's sizing contract: landscape
//! and portrait art fill the pane's offered width, while square art stays
//! square — capped at `ART_MAX_HEIGHT_PX` and centred in a wider pane, and
//! shrinking to fit a narrower one — instead of cropping into a landscape box.
//! The test measures layout only; no window, server, sleep, or core state takes
//! part.

use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::{ART_MAX_HEIGHT_PX, LibraryHeroArt};
use crate::art::{GuiArtRef, art_url};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;

/// A wide offered column width, in CSS pixels: wider than `ART_MAX_HEIGHT_PX`,
/// as the resizable Wide Hero pane (368–568 px, inner 336–536 px) and Narrow
/// overlay are.
const OFFERED_WIDTH: f32 = 640.0;

/// A narrow offered column width, in CSS pixels: narrower than
/// `ART_MAX_HEIGHT_PX`, so square art must still shrink to fit its column.
const NARROW_WIDTH: f32 = 240.0;

#[derive(Clone, PartialEq)]
struct FixtureProps {
    shape: GuiArtShapeFrame,
    offered_width: f32,
    art: Option<GuiArtRef>,
}

/// The root: the contexts `ArtImage` reads, and the artwork box inside a
/// fixed-width offer. The box's own layout decides how much of that offer the
/// image takes.
fn art_app(props: FixtureProps) -> Element {
    let FixtureProps {
        shape,
        offered_width,
        art,
    } = props;
    let events = use_hook(ArtEvents::new);
    let fired = use_hook(FiredTimers::new);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(events);
    provide_context(fired);
    provide_context(clock as Arc<dyn Clock>);

    rsx! {
        div {
            "data-offer": "",
            style: "display: flex; flex-direction: column; width: {offered_width}px;",
            LibraryHeroArt {
                shape,
                art,
                title: "Item",
                attr: "",
            }
        }
    }
}

/// The laid-out bounding rectangle `(x, y, width, height)` of `selector`, in
/// CSS pixels.
fn box_rect(doc: &DioxusDocument, selector: &str) -> (f32, f32, f32, f32) {
    let dom = doc.inner();
    let node = dom
        .query_selector(selector)
        .expect("the selector is valid")
        .expect("the expected node is painted");
    let rect = dom
        .get_client_bounding_rect(node)
        .expect("the node is laid out");
    (
        crate::window::input::f32_from_f64(rect.x),
        crate::window::input::f32_from_f64(rect.y),
        crate::window::input::f32_from_f64(rect.width),
        crate::window::input::f32_from_f64(rect.height),
    )
}

/// Build the document and let the first render and effects land.
fn built(shape: GuiArtShapeFrame, offered_width: f32, art: Option<GuiArtRef>) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            art_app,
            FixtureProps {
                shape,
                offered_width,
                art,
            },
        ),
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

/// Contract (2026-11-29 regression; user direction 2026-12-07; user report
/// 2026-12-24): landscape and portrait Hero art fill the column's inner width,
/// while square Hero art (Music albums, Podcasts) caps its width at
/// `ART_MAX_HEIGHT_PX` (320 px) and centres inside a wider column — and shrinks
/// to fit a narrower one — so square album art never crops into a landscape
/// rectangle.
#[rstest]
#[case::landscape_fills_wide(GuiArtShapeFrame::Landscape, OFFERED_WIDTH, OFFERED_WIDTH, 0.0)]
#[case::portrait_fills_wide(GuiArtShapeFrame::Portrait, OFFERED_WIDTH, OFFERED_WIDTH, 0.0)]
#[case::square_caps_and_centres_in_wide(
    GuiArtShapeFrame::Square,
    OFFERED_WIDTH,
    ART_MAX_HEIGHT_PX,
    (OFFERED_WIDTH - ART_MAX_HEIGHT_PX) / 2.0
)]
#[case::square_fills_narrow(GuiArtShapeFrame::Square, NARROW_WIDTH, NARROW_WIDTH, 0.0)]
fn paintable_art_sizes_to_its_shape_contract(
    #[case] shape: GuiArtShapeFrame,
    #[case] offered_width: f32,
    #[case] expected_width: f32,
    #[case] expected_left: f32,
) {
    let doc = built(
        shape,
        offered_width,
        Some(GuiArtRef::Image {
            src: art_url("card/low-resolution"),
        }),
    );

    let (offer_x, _, _, _) = box_rect(&doc, "[data-offer]");
    let (x, _, width, _) = box_rect(&doc, "img");
    let offset = x - offer_x;
    assert!(
        (width - expected_width).abs() < 1.0,
        "the {shape:?} image painted {width}px wide in {offered_width}px, expected {expected_width}px"
    );
    assert!(
        (offset - expected_left).abs() < 1.0,
        "the {shape:?} image painted at offset {offset}px in {offered_width}px, expected {expected_left}px"
    );
}

/// Contract (user report 2026-12-24): while square Hero art is loading, its
/// placeholder reserve stays square (`width == height`) at both wide and narrow
/// column widths, matching the loaded square image without cropping or jumping.
#[rstest]
#[case::wide(OFFERED_WIDTH, ART_MAX_HEIGHT_PX)]
#[case::narrow(NARROW_WIDTH, NARROW_WIDTH)]
fn square_loading_reserve_stays_square(#[case] offered_width: f32, #[case] expected_side: f32) {
    let doc = built(
        GuiArtShapeFrame::Square,
        offered_width,
        Some(GuiArtRef::Loading),
    );

    let (_, _, width, height) = box_rect(&doc, "[data-library-hero-art]");
    assert!(
        (width - expected_side).abs() < 1.0 && (height - expected_side).abs() < 1.0,
        "the square loading box painted {width}x{height}px in {offered_width}px, expected {expected_side}x{expected_side}px"
    );
}

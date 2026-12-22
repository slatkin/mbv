//! Every Library icon's paint (design D1 of `add-miniview-navigation-rail`):
//! each icon the core mints paints one svg, and its svg holds the mark,
//! whichever family draws it. No test opens a window, sleeps, or reaches the
//! core.

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::{ControlGlyph, GlyphPaint};
use crate::gui_core::GuiLibraryIcon;

/// A glyph's box and stroke: the 18 px control box the bars paint.
const PAINT: GlyphPaint = GlyphPaint {
    size: 18,
    stroke: 2.0,
};

/// The glyph's class in the test document, as a control hands one over.
const CLASS: &str = "glyph-test";

/// A document that paints one Library glyph per icon in `GuiLibraryIcon::ALL`,
/// each in a box the test selects.
fn glyph_document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |icons: Vec<GuiLibraryIcon>| {
                rsx! {
                    for icon in icons {
                        span { "data-glyph": "", {ControlGlyph::Library(icon).paint(PAINT, CLASS)} }
                    }
                }
            },
            GuiLibraryIcon::ALL.to_vec(),
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// The painted node count of `selector`.
fn painted(doc: &DioxusDocument, selector: &str) -> usize {
    doc.inner()
        .query_selector_all(selector)
        .expect("the selector is valid")
        .len()
}

/// The number of the painted glyphs whose svg holds no mark.
fn empty_glyphs(doc: &DioxusDocument) -> usize {
    let dom = doc.inner();
    dom.query_selector_all("[data-glyph] svg")
        .expect("the selector is valid")
        .into_iter()
        .filter(|id| {
            dom.get_node(*id)
                .is_none_or(|node| node.children.is_empty())
        })
        .count()
}

/// Contract (design D1; spec *Each library type has one icon*): every icon in
/// the registry paints one svg, and that svg draws the mark.
#[test]
fn every_library_icon_paints_one_svg_with_content() {
    let doc = glyph_document();

    assert_eq!(
        painted(&doc, "[data-glyph] svg"),
        GuiLibraryIcon::ALL.len(),
        "an icon painted no svg of its own, or more than one"
    );
    assert_eq!(
        empty_glyphs(&doc),
        0,
        "an icon painted an svg with no mark in it"
    );
}

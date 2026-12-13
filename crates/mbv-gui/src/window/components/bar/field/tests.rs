//! Headless tests of the bar's field slot (user request 2026-12-13): the rule
//! that picks the form from the measured width, and the two forms the slot
//! paints — the field on the band, the Search icon with the field in a card
//! under it. The slot is its own layout parent, so a resolved host box of a
//! chosen width is the whole fixture.

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::{INLINE_MIN_WIDTH_PX, filter_collapses};
use crate::window::components::bar::BarField;
use crate::window::components::field::look::FieldLook;
use crate::window::test_fixture::{MountedBoxes as _, poll_until_idle};

/// The slot in a host box `width` CSS pixels wide, as the band's title slot
/// hands it its room. The host is the fixture: the slot's own box is laid out
/// at the host's width.
#[component]
fn SlotHost(width: u32, open: bool) -> Element {
    let field = BarField {
        look: FieldLook::Filter,
        value: "kind".to_owned(),
        label: "Filter".to_owned(),
        placeholder: Some("Filter".to_owned()),
        open,
        clear: Some("Clear filter".to_owned()),
        attrs: Vec::new(),
        input_attrs: vec![Attribute::new("data-filter-input", "", None, false)],
        on_input: Callback::new(|_: String| {}),
        on_focus: Callback::new(|()| {}),
        on_commit: Callback::new(|()| {}),
        on_cancel: Callback::new(|()| {}),
    };
    rsx! {
        div { style: "display: flex; width: {width}px; height: 40px;",
            { field.paint() }
        }
    }
}

/// The slot at `width`, opened the way the window opens it: built, then one
/// laid-out frame, so the slot's own `onresize` write lands in it.
fn slot_at(width: u32, open: bool) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(SlotHost, SlotHostProps { width, open }),
        DocumentConfig {
            viewport: Some(Viewport::new(800, 200, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.lay_out();
    poll_until_idle(&mut doc);
    doc
}

/// The painted node count of `selector`.
fn painted(doc: &DioxusDocument, selector: &str) -> usize {
    doc.inner()
        .query_selector_all(selector)
        .expect("the selector is valid")
        .len()
}

/// Contract (user request 2026-12-13): the width rule. A line with no measured
/// width yet paints the field, a line narrower than a readable field paints the
/// icon, and the threshold itself keeps the field.
#[test]
fn the_width_rule_keeps_the_field_until_the_line_is_too_narrow() {
    assert!(
        !filter_collapses(0.0),
        "an unmeasured line paints the field"
    );
    assert!(
        filter_collapses(INLINE_MIN_WIDTH_PX - 1.0),
        "a line under the field's minimum paints the icon"
    );
    assert!(
        !filter_collapses(INLINE_MIN_WIDTH_PX),
        "the threshold itself still holds the field"
    );
}

/// Contract (user request 2026-12-13): a line with room paints the filter field
/// on the heading line, one field and no icon.
#[test]
fn a_roomy_line_paints_the_field_where_the_heading_holds_it() {
    let doc = slot_at(400, true);

    assert_eq!(painted(&doc, "[data-filter-input]"), 1, "one field");
    assert_eq!(painted(&doc, "[data-library-filter-icon]"), 0, "no icon");
    assert_eq!(
        painted(&doc, "[data-library-filter-dropdown]"),
        0,
        "no card"
    );
}

/// Contract (user request 2026-12-13): a line too narrow for the field paints
/// the Search icon in its place, so the heading's mark and name are never
/// painted over.
#[test]
fn a_narrow_line_paints_the_search_icon_in_place_of_the_field() {
    let doc = slot_at(100, false);

    assert_eq!(painted(&doc, "[data-filter-input]"), 0, "no field");
    assert_eq!(painted(&doc, "[data-library-filter-icon]"), 1, "one icon");
    assert_eq!(
        painted(&doc, "[data-library-filter-dropdown]"),
        0,
        "no card"
    );
}

/// Contract (user request 2026-12-13): the open fact a press on the collapsed
/// icon arms paints the field in a card under the icon, over the rows, and the
/// icon stays for the next press.
#[test]
fn the_collapsed_icon_opens_the_field_in_a_card_under_it() {
    let doc = slot_at(100, true);

    assert_eq!(painted(&doc, "[data-library-filter-icon]"), 1, "the icon");
    assert_eq!(
        painted(&doc, "[data-library-filter-dropdown] [data-filter-input]"),
        1,
        "the field paints inside the card"
    );
    assert_eq!(
        painted(&doc, "[data-filter-input]"),
        1,
        "the field paints once while the line holds the icon"
    );
}

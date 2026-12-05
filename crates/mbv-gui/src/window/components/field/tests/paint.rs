//! FIELD BASE's painted structure for a required field and a refused field
//! (change `per-source-settings-pages`, design D11): the ` *` mark after the
//! label with its `aria-required` input, and the error line under the input
//! with the field's invalid edge. The test mounts the field in a headless
//! document and reads the tree Blitz holds; no window opens, and nothing
//! reaches the core.

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::super::input::Field;
use super::super::look::FieldLook;

/// The refusal a refused field paints.
const REFUSAL: &str = "Server URL is required";

/// A document whose root mounts one Settings field, required or not, refused or
/// not.
fn mounted(required: bool, error: Option<&'static str>) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |(required, error): (bool, Option<&'static str>)| {
                rsx! {
                    Field {
                        look: FieldLook::Settings,
                        label: Some("Server URL".to_owned()),
                        aria_label: "Emby server URL",
                        value: String::new(),
                        required,
                        error: error.map(str::to_owned),
                        on_input: move |_: String| {},
                    }
                }
            },
            (required, error),
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// The count of the nodes `selector` matches in `doc`.
fn painted(doc: &DioxusDocument, selector: &str) -> usize {
    doc.inner()
        .query_selector_all(selector)
        .expect("the selector is valid")
        .len()
}

/// The one input's `attr`, where the field painted it once.
fn input_attr(doc: &DioxusDocument, attr: &str) -> Option<String> {
    let dom = doc.inner();
    let inputs = dom
        .query_selector_all("[data-field-input]")
        .expect("the selector is valid");
    assert_eq!(inputs.len(), 1, "the field painted one input");
    dom.get_node(inputs[0])
        .and_then(|node| node.attr(attr.into()))
        .map(str::to_owned)
}

/// Contract (change `per-source-settings-pages`, design D11): a required field
/// paints the ` *` mark after its label and names the demand on its input, and
/// an optional field paints neither.
#[rstest]
#[case::required(true, 1)]
#[case::optional(false, 0)]
fn the_required_mark_follows_the_requirement(#[case] required: bool, #[case] marks: usize) {
    let doc = mounted(required, None);

    assert_eq!(
        painted(&doc, "[data-field-required]"),
        marks,
        "the mark paints exactly for a required field"
    );
    assert_eq!(
        input_attr(&doc, "aria-required").as_deref(),
        Some(if required { "true" } else { "false" }),
        "the input states whether the form demands a value"
    );
}

/// Contract (change `per-source-settings-pages`, design D11): a required field's
/// mark is the ` *` text, so it reads as the mark and no accessibility name.
#[test]
fn the_required_mark_is_the_space_and_asterisk() {
    let doc = mounted(true, None);
    let dom = doc.inner();
    let marks = dom
        .query_selector_all("[data-field-required]")
        .expect("the selector is valid");
    let mark = dom.get_node(marks[0]).expect("the mark is in the document");

    assert_eq!(mark.text_content(), " *", "the mark is a space and `*`");
    assert_eq!(
        mark.attr("aria-hidden".into()),
        Some("true"),
        "the mark adds no word to the field's name"
    );
}

/// Contract (change `per-source-settings-pages`, design D11): a refused field
/// paints its message under the input, marks the field invalid, and takes the
/// invalid border token on its input.
#[test]
fn a_refused_field_paints_its_error_line() {
    let doc = mounted(true, Some(REFUSAL));
    let dom = doc.inner();
    let lines = dom
        .query_selector_all("[data-field-error]")
        .expect("the selector is valid");

    assert_eq!(lines.len(), 1, "the refused field paints one error line");
    let line = dom
        .get_node(lines[0])
        .expect("the error line is in the document");
    assert_eq!(
        line.text_content(),
        REFUSAL,
        "the error line paints the refusal's message"
    );
    assert!(
        line.attr("style".into())
            .is_some_and(|style| style.contains("var(--field-invalid-ink)")),
        "the error line paints the destructive ink"
    );
    assert_eq!(
        painted(&doc, "[data-field-invalid]"),
        1,
        "the refused field marks its frame"
    );
    assert_eq!(
        input_attr(&doc, "aria-invalid").as_deref(),
        Some("true"),
        "the refused input states that it is invalid"
    );
    assert!(
        input_attr(&doc, "style")
            .as_deref()
            .is_some_and(|style| style.contains("var(--field-invalid-border)")),
        "the refused input paints the invalid border"
    );
}

/// Contract (change `per-source-settings-pages`, design D11): an accepted field
/// paints no error line and keeps its look's own border.
#[test]
fn an_accepted_field_paints_no_error_line() {
    let doc = mounted(true, None);

    assert_eq!(
        painted(&doc, "[data-field-error]"),
        0,
        "an accepted field paints no error line"
    );
    assert_eq!(
        painted(&doc, "[data-field-invalid]"),
        0,
        "an accepted field marks nothing invalid"
    );
    assert_eq!(
        input_attr(&doc, "aria-invalid").as_deref(),
        Some("false"),
        "the accepted input states that it is valid"
    );
}

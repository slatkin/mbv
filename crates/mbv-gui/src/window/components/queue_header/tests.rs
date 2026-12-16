//! The Queue header's icon tooltips (`gui-tooltips` design D5): every clickable
//! icon the band paints carries its short one-to-two-word action label through
//! the window's one tooltip attribute, and none carries a keybind hint. The
//! band's slots are data, so no test here opens a window, sleeps, or waits.

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::QueueHeader;
use crate::bridge::frame::queue::{GuiQueueHeaderFacts, GuiQueueSummary};
use crate::window::sections::Sections;

/// The queue summary the header reads: a named `Default` queue whose close,
/// rename, and video-in-window controls all act, so the band paints every icon
/// design D5 lists.
fn summary() -> GuiQueueSummary {
    GuiQueueSummary {
        remaining: 2,
        next_title: None,
        tail_secs: Some(43 * 60),
        filter: String::new(),
        filter_active: false,
        total_secs: 9 * 60 * 60,
        total_partial: false,
        marked_secs: None,
        marked_partial: false,
        video_in_window: Some(false),
        header: GuiQueueHeaderFacts {
            shown_name: "Default".to_owned(),
            shown_len: 26,
            close_disabled: false,
            rename_disabled: false,
        },
    }
}

/// A mounted Queue header over the section stores its controls read. The
/// Speaker control mounts its own dropdown facts, so the stores are in context
/// and every icon the band paints reaches a store it knows.
fn built() -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |summary: GuiQueueSummary| {
                provide_context(use_hook(Sections::new));
                rsx! {
                    QueueHeader {
                        summary,
                        chooser_open: false,
                        close_enabled: true,
                        rename_enabled: true,
                        chooser_state: None,
                        chooser_targets: Vec::new(),
                    }
                }
            },
            summary(),
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// The `attribute` an element matching `selector` paints, if it paints one.
fn attribute_of(doc: &DioxusDocument, selector: &str, attribute: &str) -> Option<String> {
    let dom = doc.inner();
    let id = dom
        .query_selector(selector)
        .expect("the selector is valid")?;
    dom.get_node(id)?
        .attr(blitz_dom::LocalName::from(attribute))
        .map(str::to_owned)
}

/// Contract (design D5 of `gui-tooltips`): each of the header's icons names its
/// short action, never the keybind chord that runs the same act.
#[rstest]
#[case::new_queue("[data-new-queue]", "New queue")]
#[case::close_queue("[data-close-queue]", "Close queue")]
#[case::rename_queue("[data-rename-queue]", "Rename queue")]
#[case::filter_queue("[data-filter]", "Filter queue")]
#[case::inline_video("[data-video-in-window]", "Inline video")]
fn a_header_icon_carries_its_short_action_tooltip(#[case] selector: &str, #[case] tooltip: &str) {
    let doc = built();
    assert_eq!(
        attribute_of(&doc, selector, "data-tooltip").as_deref(),
        Some(tooltip)
    );
}

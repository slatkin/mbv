//! The Queue header's icon tooltips (`gui-tooltips` design D5) and pinned
//! icon-only dropdown contracts: every clickable icon the band paints carries
//! its short one-to-two-word action label through the window's one tooltip
//! attribute, and while pinned both the playback-target and Queue-chooser
//! dropdowns hide their text and count to paint icons and chevrons only.

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::QueueHeader;
use crate::bridge::frame::queue::{GuiQueueHeaderFacts, GuiQueueSummary};
use crate::window::app::views::MiniView;
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::sections::Sections;

/// The queue summary the header reads: a named `Default` queue and the
/// video-in-window toggle, so the band paints every icon design D5 lists.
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
        },
    }
}

/// A mounted Queue header over the section stores its controls read, with the
/// given window pin state in context.
fn built(pin: PinState) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |(summary, pin): (GuiQueueSummary, PinState)| {
                let mut sections = use_hook(Sections::new);
                let mut playback = sections.playback.cloned();
                playback.host = "This machine".to_owned();
                sections.playback.set(playback);
                provide_context(sections);
                provide_context(use_signal(|| pin));
                rsx! {
                    QueueHeader {
                        summary,
                        chooser_open: false,
                        chooser_state: None,
                        chooser_targets: Vec::new(),
                    }
                }
            },
            (summary(), pin),
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// Whether `selector` matches any painted node.
fn presents(doc: &DioxusDocument, selector: &str) -> bool {
    let dom = doc.inner();
    matches!(dom.query_selector(selector), Ok(Some(_)))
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
#[case::filter_queue("[data-filter]", "Filter queue")]
fn a_header_icon_carries_its_short_action_tooltip(#[case] selector: &str, #[case] tooltip: &str) {
    let doc = built(PinState::Unpinned);
    assert_eq!(
        attribute_of(&doc, selector, "data-tooltip").as_deref(),
        Some(tooltip)
    );
}

/// Contract (user request 2026-12-23): while unpinned, the playback-target and
/// Queue-chooser dropdowns paint their labels and count; while pinned, both
/// paint icons and chevrons only, with short tooltips.
#[test]
fn unpinned_header_dropdowns_paint_labels_and_count() {
    let doc = built(PinState::Unpinned);
    assert!(presents(
        &doc,
        "[data-target=\"playbackTarget\"] [data-control-label]"
    ));
    assert!(presents(&doc, "[data-queue-chooser] [data-control-label]"));
    assert!(presents(&doc, "[data-queue-chooser] [data-control-count]"));
    assert!(!presents(
        &doc,
        "[data-target=\"playbackTarget\"][data-control-icon-only]"
    ));
    assert!(!presents(
        &doc,
        "[data-queue-chooser][data-control-icon-only]"
    ));
}

/// Contract (user request 2026-12-23): in pinned mode, both the session
/// (playback-target) and Queue-chooser dropdowns are icon-only and carry short
/// tooltips.
#[rstest]
#[case::queue_view(PinState::Pinned { view: PinnedView::Queue, pick: MiniView::Queue })]
#[case::full_view(PinState::Pinned { view: PinnedView::Full, pick: MiniView::Queue })]
fn pinned_header_dropdowns_are_icon_only(#[case] pin: PinState) {
    let doc = built(pin);
    assert!(presents(
        &doc,
        "[data-target=\"playbackTarget\"][data-control-icon-only]"
    ));
    assert!(!presents(
        &doc,
        "[data-target=\"playbackTarget\"] [data-control-label]"
    ));
    assert_eq!(
        attribute_of(&doc, "[data-target=\"playbackTarget\"]", "data-tooltip").as_deref(),
        Some("Playback target")
    );
    assert!(presents(
        &doc,
        "[data-queue-chooser][data-control-icon-only]"
    ));
    assert!(!presents(&doc, "[data-queue-chooser] [data-control-label]"));
    assert!(!presents(&doc, "[data-queue-chooser] [data-control-count]"));
    assert_eq!(
        attribute_of(&doc, "[data-queue-chooser]", "data-tooltip").as_deref(),
        Some("Queue chooser")
    );
}

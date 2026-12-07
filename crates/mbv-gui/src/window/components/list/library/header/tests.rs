//! Headless tests of the list header's Service mark (task 8.5 of
//! `add-subsonic-service`): a destination's frame names the Service, and the
//! header paints that Service's own mark. The test mounts the header in a
//! headless document and reads the mark's hook; no window opens and nothing
//! reaches the core.

use std::sync::Arc;

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape, GuiServiceMarkFrame,
};
use crate::bridge::intent::GuiListAct;
use crate::window::list_states::{ListState, ListStates};

use super::library_list_header;

/// A frame whose header carries `mark` alone: the destination's Service mark
/// and no control.
fn frame(mark: GuiServiceMarkFrame) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library-list"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Mark(mark),
            sort: None,
            layout: None,
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            expand_all: false,
            collapse_all: false,
        }),
        rows: Arc::from(Vec::new()),
        letters: None,
        notice: None,
    }
}

/// A document whose root mounts the list header of the `mark` destination.
fn mounted(mark: GuiServiceMarkFrame) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |mark: GuiServiceMarkFrame| {
                let frame = frame(mark);
                let state = ListState::default();
                let states = ListStates::new();
                let send = Callback::new(|_: GuiListAct| {});
                rsx! { {library_list_header(&frame, &state, &states, send)} }
            },
            mark,
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// The marks the mounted header paints, as their `data-library-list-mark` slug.
fn painted_slugs(doc: &DioxusDocument) -> Vec<String> {
    let dom = doc.inner();
    let nodes = dom
        .query_selector_all("[data-library-list-mark]")
        .expect("the selector is valid");
    nodes
        .iter()
        .filter_map(|node| dom.get_node(*node))
        .filter_map(|node| {
            node.attr("data-library-list-mark".into())
                .map(str::to_owned)
        })
        .collect()
}

/// Contract (task 8.5): a destination's header paints its own Service's mark,
/// so a Subsonic destination resolves the Subsonic mark and an Emby
/// destination still resolves its own.
#[rstest]
#[case::subsonic(GuiServiceMarkFrame::Subsonic, "subsonic")]
#[case::emby(GuiServiceMarkFrame::Emby, "emby")]
fn a_destination_header_paints_its_own_service_mark(
    #[case] mark: GuiServiceMarkFrame,
    #[case] slug: &str,
) {
    let doc = mounted(mark);
    assert_eq!(painted_slugs(&doc), vec![slug.to_owned()]);
}

//! The Snapcast screen's repaint: the rows ride the Snapcast section store, so a
//! store write repaints the screen with no other section write.

use std::cell::RefCell;
use std::rc::Rc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::SnapcastScreen;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame,
};
use crate::window::components::list::viewport::RowLayout;
use crate::window::components::list::{ListRow, snapcast_list_id};
use crate::window::components::snapcast::SnapcastControls;
use crate::window::list_states::ListStates;
use crate::window::sections::{SectionRef, Sections};
use crate::window::test_fixture::poll_until_idle;
use mbv_core::service_runtime::ServiceState;

/// The stores the root builds, which the test writes through.
type Handles = Rc<RefCell<Option<(Sections, ListStates)>>>;

/// The root's properties: the stores' handle, as the dom's owned props carry
/// it.
type Props = (Handles,);

/// The root: the contexts the section reads, and the section itself.
fn app(props: Props) -> Element {
    let (handle,) = props;
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    let states = use_hook(ListStates::new);
    provide_context(states.clone());
    let command = use_callback(|_: crate::gui_core::GuiSnapcastCommand| {});
    provide_context(SnapcastControls::new(command));
    handle.borrow_mut().replace((sections, states));
    rsx! {
        SnapcastScreen {}
    }
}

/// A Snapcast frame over one group holding two Snapclients, in the Ready
/// state the rows paint under.
fn snapcast_frame(group: &str, first: &str, second: &str) -> GuiSnapcastFrame {
    let client = |name: &str| GuiSnapcastClientFrame {
        key: GuiRowKey::new(format!("client:{name}")),
        id: name.to_owned(),
        group_id: group.to_owned(),
        name: name.to_owned(),
        volume_percent: Some(40),
        muted: false,
        latency_ms: Some(0),
        this_machine: false,
    };
    GuiSnapcastFrame {
        state: ServiceState::Ready,
        state_label: "Ready",
        host: Some("music.local:1780".to_owned()),
        groups: vec![GuiSnapcastGroupFrame {
            key: GuiRowKey::new(format!("group:{group}")),
            id: group.to_owned(),
            name: group.to_owned(),
            stream_id: None,
            muted: false,
            volume: None,
            clients: vec![client(first), client(second)],
        }],
        ..GuiSnapcastFrame::not_configured()
    }
}

/// The painted screen over a Snapcast frame in the Snapcast store, with the viewport measured so the
/// base paints its rows.
fn built(snapcast: GuiSnapcastFrame) -> Fixture {
    let handle: Handles = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(app, (Rc::clone(&handle),)),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Dark)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let (mut sections, states) = handle.borrow().clone().expect("the root built the stores");
    doc.vdom.in_runtime(move || {
        sections.snapcast.set(SectionRef::new(snapcast));
    });
    poll_until_idle(&mut doc);
    states.measure(
        &snapcast_list_id(),
        &[] as &[ListRow<GuiRowKey, ()>],
        &RowLayout::default(),
        None,
        480.0,
        560.0,
    );
    poll_until_idle(&mut doc);
    Fixture { doc, sections }
}

struct Fixture {
    doc: DioxusDocument,
    sections: Sections,
}

impl Fixture {
    /// Write `snapcast` into the Snapcast section store, as the batch task
    /// would, and let the repaint land.
    fn set_snapcast(&mut self, snapcast: GuiSnapcastFrame) {
        let mut snapcast_signal = self.sections.snapcast;
        self.doc
            .vdom
            .in_runtime(move || snapcast_signal.set(SectionRef::new(snapcast)));
        poll_until_idle(&mut self.doc);
    }
}

/// The `data-snapcast-id` values on every painted row, in paint order.
fn painted_ids(doc: &DioxusDocument) -> Vec<String> {
    let dom = doc.inner();
    let Ok(nodes) = dom.query_selector_all("[data-snapcast-id]") else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr("data-snapcast-id".into()))
                .map(str::to_owned)
        })
        .collect()
}

/// Contract (the stale-repaint finding, PR 1091 review): the screen paints the
/// Snapcast section store's rows, and a store write repaints them, so a
/// server-driven change reaches the rows while the user watches the screen.
#[test]
fn a_snapcast_store_write_repaints_the_rows() {
    let mut fixture = built(snapcast_frame("downstairs", "kitchen", "living"));
    assert_eq!(
        painted_ids(&fixture.doc),
        vec!["downstairs", "kitchen", "living"],
        "the card paints the store's rows"
    );

    fixture.set_snapcast(snapcast_frame("office", "desk", "attic"));
    assert_eq!(
        painted_ids(&fixture.doc),
        vec!["office", "desk", "attic"],
        "the store write repaints the rows"
    );
}

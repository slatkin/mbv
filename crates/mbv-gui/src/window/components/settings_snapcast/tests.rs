//! The Snapcast section's painted card (`SettingsSnapcast`): the rows ride
//! the Snapcast section store, so a store write repaints the card without a
//! Settings section write. The pane width is the section's one computed
//! value, which the volume tracks and the header's narrow drop read.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::SettingsSnapcast;
use super::pane_width;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame,
};
use crate::bridge::layout::LayoutSize;
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::components::list::viewport::RowLayout;
use crate::window::components::list::{ListRow, snapcast_list_id};
use crate::window::components::snapcast::SnapcastControls;
use crate::window::list_states::ListStates;
use crate::window::sections::{SectionRef, Sections};
use crate::window::settings::state::SettingsState;
use crate::window::test_fixture::poll_until_idle;
use mbv_core::service_runtime::ServiceState;

/// Contract: a Mini screen's content pane is the whole window, so the section
/// drops the sidebar from its measure; a two-pane screen subtracts it. Both
/// clamp to the content column's cap and least width.
#[rstest::rstest]
#[case::wide_with_sidebar(1300.0, false, 900.0)]
#[case::narrow_with_sidebar(800.0, false, 464.0)]
#[case::least_with_sidebar(500.0, false, 320.0)]
#[case::mini_full_width(800.0, true, 704.0)]
fn the_pane_width_drops_the_sidebar_in_mini_and_clamps(
    #[case] window_width: f32,
    #[case] mini: bool,
    #[case] expected: f32,
) {
    let window = LayoutSize {
        width: window_width,
        height: 600.0,
    };
    assert_eq!(pane_width(window, mini), expected);
}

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
    let (sender, _receiver) = mpsc::channel::<CoreInput>();
    let state = use_hook(move || SettingsState::new(CoreLink::new(sender)));
    provide_context(state.clone());
    let states = use_hook(ListStates::new);
    provide_context(states.clone());
    let command = use_callback(|_: crate::gui_core::GuiSnapcastCommand| {});
    provide_context(SnapcastControls::new(command));
    handle.borrow_mut().replace((sections, states));
    rsx! {
        SettingsSnapcast {}
    }
}

/// A settings frame whose shown section is the Snapcast page.
fn settings_frame() -> GuiSettingsFrame {
    GuiSettingsFrame {
        section: GuiSettingsSection::ServiceSnapcast,
        sections: Vec::new(),
        content: GuiSettingsContent::ServiceSnapcast {
            snapcast: Box::default(),
        },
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

/// The painted card over a Settings frame in the Settings store and a
/// Snapcast frame in the Snapcast store, with the viewport measured so the
/// base paints its rows.
fn built(settings: GuiSettingsFrame, snapcast: GuiSnapcastFrame) -> Fixture {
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
        sections.settings.set(Some(SectionRef::new(settings)));
        sections.snapcast.set(SectionRef::new(snapcast));
    });
    poll_until_idle(&mut doc);
    states.measure(
        &snapcast_list_id(),
        &[] as &[ListRow<GuiRowKey, ()>],
        &RowLayout::default(),
        None,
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

/// Contract (the stale-repaint finding, PR 1091 review): the card paints the
/// Snapcast section store's rows, and a store write repaints them with no
/// Settings section write, so a server-driven change reaches the rows while
/// the user watches the section.
#[test]
fn a_snapcast_store_write_repaints_the_rows() {
    let mut fixture = built(
        settings_frame(),
        snapcast_frame("downstairs", "kitchen", "living"),
    );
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

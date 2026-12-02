//! Headless tests of SNAPCAST LIST's painted structure (`add-snapcast-service`
//! task 7.5): the screen's rows paint in the frame's order — each group, then
//! its Snapclients — and each row paints its mute state, its volume control, and
//! this machine's mark. The row data and the level's painter are data, so the
//! test reads the painted document and presses nothing: the controls' commands
//! are the screen's own tests (`components/snapcast/tests.rs`). No test opens a
//! window, types into a field, or waits.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame, GuiSnapcastOfflineFrame,
    GuiSnapcastStreamFrame, GuiSnapcastThisMachineFrame,
};
use crate::core_thread::CoreInput;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use crate::window::components::list::viewport::RowLayout;
use crate::window::components::list::{ListRow, SnapcastView};
use crate::window::components::snapcast::{SnapcastControls, StreamPicker};
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;
use crate::window::test_fixture::poll_until_idle;
use mbv_core::service_runtime::ServiceState;

use super::view::snapcast_list_id;

/// The list state the root built, which the test measures the viewport through.
type BuiltStates = Rc<RefCell<Option<ListStates>>>;

/// The root: the contexts the level reads, and the level over the fixture
/// frame.
fn screen(props: (GuiSnapcastFrame, BuiltStates)) -> Element {
    let (frame, built) = props;
    let states = use_hook(ListStates::new);
    built.borrow_mut().replace(states.clone());
    provide_context(states);
    let (sender, _receiver) = mpsc::channel::<CoreInput>();
    provide_context(CoreLink::new(sender));
    let picker = use_signal(|| None::<StreamPicker>);
    let command = use_callback(|_: GuiSnapcastCommand| {});
    let controls = SnapcastControls { command, picker };
    let frame = use_hook(|| SectionRef::new(frame));
    rsx! {
        SnapcastView { frame, controls }
    }
}

/// Build the screen over `frame`, with a measured viewport so the base paints
/// its rows (a headless document resolves no layout, so the test reports the
/// height the shell would measure).
fn built(frame: GuiSnapcastFrame) -> DioxusDocument {
    let built: BuiltStates = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(screen, (frame, Rc::clone(&built))),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Dark)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let states = built
        .borrow()
        .clone()
        .expect("the root built the list state");
    states.measure(
        &snapcast_list_id(),
        &[] as &[ListRow<GuiRowKey, ()>],
        &RowLayout::default(),
        None,
        900.0,
    );
    poll_until_idle(&mut doc);
    doc
}
/// The values of `attribute` on every node that carries it, in paint order.
fn attribute_values(doc: &DioxusDocument, attribute: &str) -> Vec<String> {
    let dom = doc.inner();
    let selector = format!("[{attribute}]");
    let Ok(nodes) = dom.query_selector_all(&selector) else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr(attribute.into()))
                .map(str::to_owned)
        })
        .collect()
}

/// Whether the selector names a node in the painted screen.
fn presents(doc: &DioxusDocument, selector: &str) -> bool {
    matches!(doc.inner().query_selector(selector), Ok(Some(_)))
}

/// One Snapclient row.
fn client(
    id: &str,
    name: &str,
    muted: bool,
    volume: i64,
    this_machine: bool,
) -> GuiSnapcastClientFrame {
    GuiSnapcastClientFrame {
        key: GuiRowKey::new(format!("client:{id}")),
        id: id.to_owned(),
        group_id: "group".to_owned(),
        name: name.to_owned(),
        volume_percent: Some(volume),
        muted,
        latency_ms: Some(0),
        this_machine,
        last_seen_sec: None,
    }
}

/// One group row over its Snapclients.
fn group(
    id: &str,
    name: &str,
    stream: &str,
    muted: bool,
    volume: i64,
    clients: Vec<GuiSnapcastClientFrame>,
) -> GuiSnapcastGroupFrame {
    GuiSnapcastGroupFrame {
        key: GuiRowKey::new(format!("group:{id}")),
        id: id.to_owned(),
        name: name.to_owned(),
        stream_id: Some(stream.to_owned()),
        muted,
        volume: Some(volume),
        clients,
    }
}

/// One stream row.
fn stream(id: &str, status: &str) -> GuiSnapcastStreamFrame {
    GuiSnapcastStreamFrame {
        key: GuiRowKey::new(format!("stream:{id}")),
        id: id.to_owned(),
        status: Some(status.to_owned()),
        title: None,
        artist: None,
        album: None,
        art_url: None,
        controls: Vec::new(),
    }
}

/// The fixture: two groups, the first holding two Snapclients and the second
/// one, with the second client this machine's and the last one muted.
fn frame() -> GuiSnapcastFrame {
    GuiSnapcastFrame {
        state: ServiceState::Ready,
        state_label: "Ready",
        host: Some("music.local:1780".to_owned()),
        groups: vec![
            group(
                "downstairs",
                "Downstairs",
                "default",
                false,
                58,
                vec![
                    client("kitchen", "Kitchen", false, 46, false),
                    client("living", "Living room", false, 70, true),
                ],
            ),
            group(
                "office",
                "Office",
                "radio",
                true,
                32,
                vec![client("desk", "Desk", true, 0, false)],
            ),
        ],
        streams: vec![stream("default", "playing"), stream("radio", "idle")],
        offline: GuiSnapcastOfflineFrame {
            key: GuiRowKey::new("snapcast-offline"),
            count: 0,
            clients: Vec::new(),
        },
        this_machine: Some(GuiSnapcastThisMachineFrame {
            id: "living".to_owned(),
            connected: true,
        }),
    }
}

/// Contract (spec `gui-snapcast-screen` *The screen lists each group with its
/// Snapclients*): the rows paint in the frame's order, each group's Snapclients
/// under it.
#[test]
fn the_rows_paint_group_then_clients_in_frame_order() {
    let doc = built(frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-id"),
        vec!["downstairs", "kitchen", "living", "office", "desk"]
    );
}

/// Contract (task 7.5): every row paints a volume control and a mute control.
#[test]
fn every_row_paints_its_volume_and_mute_controls() {
    let doc = built(frame());
    let volumes = attribute_values(&doc, "data-snapcast-volume");
    assert_eq!(volumes, vec!["58", "46", "70", "32", "0"]);
    assert_eq!(attribute_values(&doc, "data-snapcast-mute").len(), 5);
}

/// Contract (task 7.5): a muted row paints its mute state, and an unmuted one
/// paints the opposite.
#[test]
fn a_row_paints_its_mute_state() {
    let doc = built(frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-muted"),
        vec!["false", "false", "false", "true", "true"]
    );
}

/// Contract (spec `gui-snapcast-screen` *The screen marks this machine's
/// Snapclient*): the row the frame marks paints this machine's badge, once.
#[test]
fn this_machines_row_paints_the_mark() {
    let doc = built(frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-this-machine").len(),
        1
    );
    assert!(presents(&doc, "[data-snapcast-this-machine]"));
}

/// Contract (task 7.5): a group row paints its stream choice, and a Snapclient
/// row paints none.
#[test]
fn a_group_row_paints_its_stream_choice() {
    let doc = built(frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream"),
        vec!["default", "radio"]
    );
}

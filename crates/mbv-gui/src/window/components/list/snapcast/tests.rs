//! Headless tests of SNAPCAST LIST's painted structure (`add-snapcast-service`
//! tasks 7.5, 7.6, 7.7): the screen's rows paint in the frame's order — each
//! group, its Snapclients, then the Streams heading and its rows — and each row
//! paints its mute state, its volume control, this machine's mark, its
//! metadata, and only the play controls its stream allows. The Offline section
//! paints its count while closed and each disconnected Snapclient's last-seen
//! time while open, and a screen that is not Ready paints the state instead of
//! the rows. A Snapclient's row menu paints its latency and the groups it can
//! move to, or Delete while it is offline, and a stream's menu paints only the
//! controls its properties allow. The row data and the level's painter are
//! data, so the tests read the painted document: the controls' commands are the
//! screen's own tests (`components/snapcast/tests.rs`). One test drives the
//! shell's right press through the document, so the row menu's opening point is
//! the pointer's. The two gestures the level resolves without a document are
//! `tests/acts.rs`. No test opens a window, types into a field, or waits.

mod acts;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, Point, PointerCoords,
    PointerDetails, UiEvent,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame, GuiSnapcastOfflineFrame,
    GuiSnapcastStreamFrame, GuiSnapcastThisMachineFrame,
};
use crate::core_thread::CoreInput;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::list::viewport::RowLayout;
use crate::window::components::list::{ListRow, SnapcastView};
use crate::window::components::snapcast::last_seen::{now_secs, relative_age_label};
use crate::window::components::snapcast::{RowMenu, SnapcastControls, StreamPicker};
use crate::window::input::f32_from_f64;
use crate::window::list_states::{ListStates, RenameDraft};
use crate::window::menu_anchor::MenuAnchor;
use crate::window::sections::SectionRef;
use crate::window::test_fixture::poll_until_idle;
use mbv_client_core::StreamControlCommand;
use mbv_core::service_runtime::ServiceState;

use super::view::snapcast_list_id;

/// The list state the root built, which the test measures the viewport through.
type BuiltStates = Rc<RefCell<Option<ListStates>>>;

/// The properties the root is built with: the frame, the state hook, whether
/// the Offline section starts open, the open row menu, its latency draft, the
/// marked Snapclients, and the open rename draft.
type Props = (
    GuiSnapcastFrame,
    BuiltStates,
    bool,
    Option<RowMenu>,
    Option<String>,
    Vec<String>,
    Option<RenameDraft>,
);

/// The root: the contexts the level reads, and the level over the fixture
/// frame.
fn screen(props: Props) -> Element {
    let (frame, built, open_offline, row_menu, draft, marked_ids, rename_draft) = props;
    let states = use_hook(ListStates::new);
    built.borrow_mut().replace(states.clone());
    provide_context(states);
    let (sender, _receiver) = mpsc::channel::<CoreInput>();
    provide_context(CoreLink::new(sender));
    // A right press keeps the pointer point its menu paints at here, as the
    // app's root scope does.
    provide_context(use_hook(MenuAnchor::new));
    // A stream row paints its reported art, so the document needs the three
    // contexts `ArtImage` reads: the answers, the fired timers, and the clock.
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(clock);
    let picker = use_signal(|| None::<StreamPicker>);
    let offline_open = use_signal(|| open_offline);
    let row_menu = use_signal(|| row_menu);
    let latency_draft = use_signal(|| draft);
    let marked = use_signal(|| marked_ids);
    let rename = use_signal(|| rename_draft);
    let command = use_callback(|_: GuiSnapcastCommand| {});
    let controls = SnapcastControls {
        command,
        picker,
        offline_open,
        row_menu,
        latency_draft,
        marked,
        rename,
    };
    let frame = use_hook(|| SectionRef::new(frame));
    rsx! {
        SnapcastView { frame, controls }
    }
}

/// Build the screen over `frame`, with a measured viewport so the base paints
/// its rows (a headless document resolves no layout, so the test reports the
/// height the shell would measure). The Offline section starts closed.
fn built(frame: GuiSnapcastFrame) -> DioxusDocument {
    built_with(frame, false)
}

/// Build the screen over `frame` with the Offline section's given open state.
fn built_with(frame: GuiSnapcastFrame, open_offline: bool) -> DioxusDocument {
    built_full(frame, open_offline, None, None, Vec::new(), None)
}

/// Build the screen over `frame` with the row menu's row open and its latency
/// text held.
fn built_with_menu(frame: GuiSnapcastFrame, key: &str, draft: Option<&str>) -> DioxusDocument {
    built_full(
        frame,
        true,
        Some(RowMenu {
            key: GuiRowKey::new(key),
            x: 120.0,
            y: 80.0,
        }),
        draft.map(str::to_owned),
        Vec::new(),
        None,
    )
}

/// Build the screen over `frame` with `marked` marked and the `rename` draft
/// open.
fn built_marked(
    frame: GuiSnapcastFrame,
    marked: Vec<String>,
    rename: Option<RenameDraft>,
) -> DioxusDocument {
    built_full(frame, false, None, None, marked, rename)
}

/// Build the screen over `frame` with every window fact the level reads.
fn built_full(
    frame: GuiSnapcastFrame,
    open_offline: bool,
    row_menu: Option<RowMenu>,
    draft: Option<String>,
    marked: Vec<String>,
    rename: Option<RenameDraft>,
) -> DioxusDocument {
    let built: BuiltStates = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            screen,
            (
                frame,
                Rc::clone(&built),
                open_offline,
                row_menu,
                draft,
                marked,
                rename,
            ),
        ),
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

/// The value of `attribute` on the one node that carries `marker`.
fn marked_attribute(doc: &DioxusDocument, marker: &str, attribute: &str) -> Option<String> {
    let dom = doc.inner();
    let selector = format!("[{marker}]");
    let node = dom.query_selector(&selector).ok().flatten()?;
    dom.get_node(node)
        .and_then(|node| node.attr(attribute.into()))
        .map(str::to_owned)
}

/// The point the row `row_selector` names covers at its name cell's centre.
fn name_cell_point(doc: &DioxusDocument, row_selector: &str) -> (f32, f32) {
    let selector = format!("{row_selector} [data-snapcast-name]");
    let node = doc
        .inner()
        .query_selector(&selector)
        .expect("the selector is valid")
        .expect("the row paints its name cell");
    let rect = doc
        .inner()
        .get_client_bounding_rect(node)
        .expect("the row is laid out");
    (
        f32_from_f64(rect.x + rect.width / 2.0),
        f32_from_f64(rect.y + rect.height / 2.0),
    )
}

/// The pointer event the shell builds at `coords` for `button`.
fn pointer_event(
    coords: PointerCoords,
    button: MouseEventButton,
    buttons: MouseEventButtons,
) -> BlitzPointerEvent {
    BlitzPointerEvent {
        id: BlitzPointerId::mouse(),
        is_primary: true,
        coords,
        button,
        buttons,
        mods: Modifiers::default(),
        details: PointerDetails::default(),
        element: Point::default(),
        active_pointers: Arc::default(),
    }
}

/// A right press and release at `x`/`y`: what the shell delivers before Blitz
/// raises the row's context menu.
fn context_press(doc: &mut DioxusDocument, x: f32, y: f32) {
    let coords = PointerCoords {
        page_x: x,
        page_y: y,
        screen_x: x,
        screen_y: y,
        client_x: x,
        client_y: y,
    };
    doc.handle_ui_event(UiEvent::PointerMove(pointer_event(
        coords,
        MouseEventButton::Main,
        MouseEventButtons::None,
    )));
    doc.handle_ui_event(UiEvent::PointerDown(pointer_event(
        coords,
        MouseEventButton::Secondary,
        MouseEventButtons::Secondary,
    )));
    doc.handle_ui_event(UiEvent::PointerUp(pointer_event(
        coords,
        MouseEventButton::Secondary,
        MouseEventButtons::None,
    )));
}

/// The text of every node that carries `marker`, in paint order.
fn marked_texts(doc: &DioxusDocument, marker: &str) -> Vec<String> {
    let dom = doc.inner();
    let selector = format!("[{marker}]");
    let Ok(nodes) = dom.query_selector_all(&selector) else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| dom.get_node(id).map(blitz_dom::Node::text_content))
        .collect()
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

/// One stream row with no metadata and no play controls.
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

/// One stream row that reports metadata, art, and the play controls its
/// properties allow.
fn rich_stream() -> GuiSnapcastStreamFrame {
    GuiSnapcastStreamFrame {
        key: GuiRowKey::new("stream:default"),
        id: "default".to_owned(),
        status: Some("playing".to_owned()),
        title: Some("Track title".to_owned()),
        artist: Some("Artist".to_owned()),
        album: Some("Album".to_owned()),
        art_url: Some("http://music.local/art/1.jpg".to_owned()),
        controls: vec![
            StreamControlCommand::Previous,
            StreamControlCommand::Pause,
            StreamControlCommand::Next,
        ],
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

/// The fixture with one rich stream row: the fixture's group rows over a stream
/// that reports metadata, art, and play controls.
fn streams_frame() -> GuiSnapcastFrame {
    GuiSnapcastFrame {
        streams: vec![rich_stream()],
        ..frame()
    }
}

/// The fixture with two disconnected Snapclients in the Offline section, the
/// first last seen three hours ago.
fn offline_frame() -> GuiSnapcastFrame {
    let hour = 3_600;
    let mut garage = client("garage", "Garage", false, 0, false);
    garage.last_seen_sec = Some(i64::try_from(now_secs()).unwrap_or_default() - 3 * hour);
    let mut patio = client("patio", "Patio", false, 0, false);
    patio.last_seen_sec = Some(i64::try_from(now_secs()).unwrap_or_default() - 30 * hour);
    GuiSnapcastFrame {
        offline: GuiSnapcastOfflineFrame {
            key: GuiRowKey::new("snapcast-offline"),
            count: 2,
            clients: vec![garage, patio],
        },
        ..frame()
    }
}

/// The fixture with the Service in `state`, keeping the host it tries.
fn not_ready_frame(state: ServiceState, label: &'static str) -> GuiSnapcastFrame {
    GuiSnapcastFrame {
        state,
        state_label: label,
        groups: Vec::new(),
        streams: Vec::new(),
        offline: GuiSnapcastOfflineFrame {
            key: GuiRowKey::new("snapcast-offline"),
            count: 0,
            clients: Vec::new(),
        },
        ..frame()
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

/// Contract (spec `gui-snapcast-screen` *The screen lists each stream with its
/// metadata* and *A controllable stream shows its play controls*): a stream
/// row paints its name, its status, its title, artist, album, and art, with
/// only the play controls its properties allow, in their order.
#[test]
fn a_controllable_stream_paints_its_metadata_and_controls() {
    let doc = built(streams_frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-id"),
        vec!["default"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-status"),
        vec!["playing"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-title"),
        vec!["Track title"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-artist"),
        vec!["Artist"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-album"),
        vec!["Album"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-art"),
        vec!["image"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-control"),
        vec!["previous", "pause", "next"]
    );
}

/// Contract (spec `gui-snapcast-screen` *A controllable stream shows its play
/// controls* *A stream allows no control* and *A stream has no metadata*): a
/// stream with no properties and no metadata paints its name and status only.
#[test]
fn a_stream_with_no_properties_paints_name_and_status_only() {
    let doc = built(GuiSnapcastFrame {
        streams: vec![stream("radio", "idle")],
        ..frame()
    });
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-id"),
        vec!["radio"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-status"),
        vec!["idle"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-control"),
        Vec::<String>::new()
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-title"),
        Vec::<String>::new()
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-stream-art"),
        vec!["none"]
    );
}

/// Contract (spec `gui-snapcast-screen` *Offline Snapclients fold into their own
/// section*): the closed section paints its count and the names, and no
/// disconnected Snapclient's row.
#[test]
fn the_closed_offline_section_paints_its_count_and_no_rows() {
    let doc = built(offline_frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-offline-count"),
        vec!["2"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-offline-open"),
        vec!["false"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-offline-names"),
        vec!["Garage, Patio"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-id"),
        vec!["downstairs", "kitchen", "living", "office", "desk"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-last-seen"),
        Vec::<String>::new()
    );
}

/// Contract (spec `gui-snapcast-screen` *Offline Snapclients fold into their own
/// section* *The user opens the Offline section*): an opened section paints each
/// disconnected Snapclient's row with the time it was last seen.
#[test]
fn an_open_offline_row_paints_its_last_seen_time() {
    let doc = built_with(offline_frame(), true);
    assert_eq!(
        attribute_values(&doc, "data-snapcast-offline-open"),
        vec!["true"]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-id"),
        vec![
            "downstairs",
            "kitchen",
            "living",
            "office",
            "desk",
            "garage",
            "patio"
        ]
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-last-seen"),
        vec!["3 h ago", "1 d ago"]
    );
}

/// Contract (task 7.6): while Snapcast is Not configured the screen paints the
/// state and the action that opens Settings at Services, and no rows.
#[test]
fn the_not_configured_screen_paints_its_setup_action() {
    let doc = built(not_ready_frame(
        ServiceState::NotConfigured,
        "Not configured",
    ));
    assert!(presents(&doc, "[data-snapcast-state=\"not-configured\"]"));
    assert!(presents(&doc, "[data-snapcast-open-setup]"));
    assert_eq!(
        attribute_values(&doc, "data-snapcast-id"),
        Vec::<String>::new()
    );
}

/// Contract (spec `gui-snapcast-screen` *The screen shows the Service state when
/// it is not Ready*): the Unavailable screen paints the state and the host it
/// tries, and offers no setup action.
#[test]
fn the_unavailable_screen_paints_the_host() {
    let doc = built(not_ready_frame(ServiceState::Unavailable, "Unavailable"));
    assert!(presents(&doc, "[data-snapcast-state=\"unavailable\"]"));
    assert_eq!(
        attribute_values(&doc, "data-snapcast-host"),
        vec!["music.local:1780"]
    );
    assert!(!presents(&doc, "[data-snapcast-open-setup]"));
}

/// Contract (spec `gui-snapcast-screen` *The screen marks this machine's
/// Snapclient*): while play-here is on and the server lists this machine's
/// Snapclient as not connected, the screen says so with its identity.
#[test]
fn an_unconnected_this_machine_paints_its_notice() {
    let doc = built(GuiSnapcastFrame {
        this_machine: Some(GuiSnapcastThisMachineFrame {
            id: "mbv-desk".to_owned(),
            connected: false,
        }),
        ..frame()
    });
    assert!(presents(&doc, "[data-snapcast-this-machine-not-connected]"));
    assert_eq!(
        attribute_values(&doc, "data-snapcast-this-machine-id"),
        vec!["mbv-desk"]
    );
}

/// Contract (task 7.6): the last-seen label keeps the smallest humane unit, and
/// an instant the clock reads as ahead of now reads as "just now".
#[test]
fn the_last_seen_label_picks_the_smallest_humane_unit() {
    assert_eq!(relative_age_label(1_000, 1_030), "just now");
    assert_eq!(relative_age_label(1_000, 1_240), "4 min ago");
    assert_eq!(relative_age_label(1_000, 10_000), "2 h ago");
    assert_eq!(relative_age_label(1_000, 1_000_000), "11 d ago");
}

/// Contract (spec `gui-snapcast-screen` *Latency is set with a slider while
/// audio plays*, *Snapclients move between groups*, *A connected Snapclient
/// offers no Delete*; task 7.7): a connected Snapclient's menu paints the
/// latency row and one move entry per other group plus a group of its own, and
/// no Delete.
#[test]
fn a_connected_clients_menu_has_latency_and_moves() {
    let doc = built_with_menu(frame(), "client:kitchen", None);
    assert_eq!(attribute_values(&doc, "data-menu-range"), vec!["Latency"]);
    assert!(presents(&doc, "[data-menu-range-slider]"));
    assert_eq!(
        marked_attribute(&doc, "data-menu-range-slider", "aria-valuemin"),
        Some("0".to_owned())
    );
    assert_eq!(
        marked_texts(&doc, "data-menu-label-text"),
        vec!["Downstairs", "Office", "A group of its own"]
    );
    assert_eq!(
        attribute_values(&doc, "data-menu-entry-tone"),
        Vec::<String>::new()
    );
}

/// Contract (spec `gui-snapcast-screen` *An offline Snapclient can be deleted*,
/// *A connected Snapclient offers no Delete*; task 7.7): an offline Snapclient's
/// menu paints Delete as its destructive entry and no latency row.
#[test]
fn an_offline_clients_menu_has_delete() {
    let doc = built_with_menu(offline_frame(), "client:garage", None);
    assert_eq!(marked_texts(&doc, "data-menu-label-text"), vec!["Delete"]);
    assert_eq!(
        attribute_values(&doc, "data-menu-entry-tone"),
        vec!["destructive"]
    );
    assert_eq!(
        attribute_values(&doc, "data-menu-range"),
        Vec::<String>::new()
    );
}

/// Contract (task 7.7): a typed latency past the slider's end paints the slider
/// at its end while the value field keeps the typed text.
#[test]
fn a_latency_past_the_end_paints_the_slider_at_its_end() {
    let doc = built_with_menu(frame(), "client:kitchen", Some("900"));
    assert_eq!(
        marked_attribute(&doc, "data-menu-range-slider", "aria-valuenow"),
        Some("500".to_owned())
    );
    assert!(
        marked_attribute(&doc, "data-menu-range-fill", "style")
            .is_some_and(|style| style.contains("width: 100%"))
    );
}

/// Contract (task 7.7): a stream row's menu paints only the play controls its
/// properties allow, and no latency row.
#[test]
fn a_stream_rows_menu_holds_only_its_controls() {
    let doc = built_with_menu(streams_frame(), "stream:default", None);
    assert_eq!(
        marked_texts(&doc, "data-menu-label-text"),
        vec!["previous", "pause", "next"]
    );
    assert_eq!(
        attribute_values(&doc, "data-menu-range"),
        Vec::<String>::new()
    );
}

/// Contract (task 7.7): a stream that allows no control, a group row, and the
/// Offline header open no menu.
#[test]
fn a_row_without_a_menu_paints_none() {
    let doc = built_with_menu(frame(), "stream:radio", None);
    assert!(!presents(&doc, "[data-menu]"));
    let doc = built_with_menu(frame(), "group:downstairs", None);
    assert!(!presents(&doc, "[data-menu]"));
}

/// Contract (spec `gui-snapcast-screen` *Latency is set with a slider while
/// audio plays*, *Snapclients move between groups*): a right press on a row
/// with a menu — a connected Snapclient, an offline one, or a controllable
/// stream — opens that row's menu at the pointer's point.
#[rstest]
#[case::a_connected_client(frame(), false, "[data-snapcast-id=\"kitchen\"]")]
#[case::an_offline_client(offline_frame(), true, "[data-snapcast-id=\"garage\"]")]
#[case::a_stream(streams_frame(), false, "[data-snapcast-stream-id=\"default\"]")]
fn a_right_press_opens_a_rows_menu_at_the_pointer(
    #[case] frame: GuiSnapcastFrame,
    #[case] open_offline: bool,
    #[case] row: &str,
) {
    let mut doc = built_with(frame, open_offline);
    // A headless document resolves no layout until asked, so the press has a
    // laid-out row to land on.
    doc.inner.borrow_mut().resolve(0.0);
    let (x, y) = name_cell_point(&doc, row);
    context_press(&mut doc, x, y);
    poll_until_idle(&mut doc);
    let style = marked_attribute(&doc, "data-row-menu", "style").expect("the row menu paints");
    assert!(style.contains(&format!("--popup-left: {x}px;")), "{style}");
    assert!(style.contains(&format!("--popup-top: {y}px;")), "{style}");
}

/// Contract (task 7.7): a marked Snapclient row paints its mark, and a row the
/// window did not mark paints none.
#[test]
fn a_marked_row_paints_its_mark() {
    let doc = built_marked(
        frame(),
        vec!["kitchen".to_owned(), "living".to_owned()],
        None,
    );
    assert_eq!(
        attribute_values(&doc, "data-snapcast-marked").len(),
        2,
        "the marked rows did not paint their mark"
    );
}

/// Contract (spec `gui-snapcast-screen` *Groups and Snapclients are renamed in
/// place*): the renamed row's name cell paints the rename draft's text instead
/// of its name.
#[test]
fn a_renamed_row_paints_the_draft_in_place() {
    let draft = RenameDraft {
        key: GuiRowKey::new("client:kitchen"),
        draft: "Kitchen Shelf".to_owned(),
    };
    let doc = built_marked(frame(), Vec::new(), Some(draft));
    assert_eq!(
        attribute_values(&doc, "data-snapcast-rename"),
        vec!["Kitchen Shelf"]
    );
    assert!(
        !attribute_values(&doc, "data-snapcast-name").contains(&"Kitchen".to_owned()),
        "the renamed row painted its old name too"
    );
}

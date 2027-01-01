//! Headless tests of the Snapcast screen's row presses (`add-snapcast-service`
//! tasks 7.5, 7.7): the one press path a painted control calls sends the row's
//! command, addressed by the row's Snapserver id. The row menu's move, latency,
//! and delete presses take the same path, a typed latency sends its command, a
//! move from a marked row takes every marked Snapclient, and a rename's Enter
//! sends the typed name while its Esc sends nothing. A Snapclient row offers no
//! stream press. The volume slider's pointer map is pure, so its range needs no
//! layout. No test opens a window, types into a field, or waits.

use crate::core_thread::test_input_channel;
use std::cell::RefCell;
use std::rc::Rc;

use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::controls::{
    RowMenu, SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, cancel_rename,
    commit_latency, commit_rename, latency_draft, latency_ms, latency_slider_ms,
    press_snapcast_row,
};
use crate::bridge::frame::list::GuiRowKey;
use crate::core_thread::{CoreInput, CoreInputSender, TestInputReceiver};
use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use crate::window::input::slider_value_at;
use crate::window::list_states::RenameDraft;
use mbv_client_core::{SnapcastMoveTarget, StreamControlCommand};

mod keys;

/// The built controls and the press they name, as the root hands them over.
type Built = Rc<RefCell<Option<SnapcastControls>>>;

/// The root's properties: the core's sender, the built controls, the marked
/// Snapclients, and the open rename draft.
type Props = (CoreInputSender, Built, Vec<String>, Option<RenameDraft>);

/// The root: it builds the controls in its own scope, where their callbacks
/// find their owner, and hands them to the test.
fn controls_root(props: Props) -> Element {
    let (sender, built, marked_ids, rename_draft) = props;
    let link = use_hook(move || CoreLink::new(sender));
    let command = use_callback(move |command: GuiSnapcastCommand| link.snapcast(command));
    let picker = use_signal(|| None::<StreamPicker>);
    let row_menu = use_signal(|| None::<RowMenu>);
    let latency_draft = use_signal(|| None::<String>);
    let marked = use_signal(|| marked_ids);
    let rename = use_signal(|| rename_draft);
    built.borrow_mut().replace(SnapcastControls {
        command,
        picker,
        row_menu,
        latency_draft,
        marked,
        rename,
        track: use_signal(|| crate::window::components::snapcast::track_width(900.0)),
        narrow: use_signal(|| false),
    });
    rsx! {}
}

/// A fixture holding the controls and the commands the core link received.
struct Fixture {
    /// The document that owns the runtime the controls' callbacks belong to; it
    /// lives as long as the fixture.
    _doc: DioxusDocument,
    controls: SnapcastControls,
    receiver: TestInputReceiver,
}

impl Fixture {
    fn new() -> Self {
        Self::window(Vec::new(), None)
    }

    /// A fixture over a screen holding `marked` and the open `rename` draft.
    fn window(marked: Vec<String>, rename: Option<RenameDraft>) -> Self {
        let (sender, receiver) = test_input_channel();
        let built: Built = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(controls_root, (sender, Rc::clone(&built), marked, rename)),
            DocumentConfig::default(),
        );
        doc.initial_build();
        let controls = built.borrow().clone().expect("the root built the controls");
        Self {
            _doc: doc,
            controls,
            receiver,
        }
    }

    /// The Snapcast commands the core link received, in send order.
    fn commands(&mut self) -> Vec<GuiSnapcastCommand> {
        self.receiver
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::Snapcast(command) => Some(command),
                _ => None,
            })
            .collect()
    }

    /// The open rename draft, `None` while no rename is open.
    fn rename(&self) -> Option<RenameDraft> {
        self.controls.rename.peek().clone()
    }
}

/// Contract (task 7.5): a row's control press sends the row's command, by its
/// Snapserver id.
#[rstest]
#[case::client_mute(
    SnapcastTarget::Client("kitchen".to_owned()),
    SnapcastPress::Mute,
    GuiSnapcastCommand::ToggleClientMute { id: "kitchen".to_owned() }
)]
#[case::client_volume(
    SnapcastTarget::Client("kitchen".to_owned()),
    SnapcastPress::Volume(40),
    GuiSnapcastCommand::SetClientVolume { id: "kitchen".to_owned(), percent: 40 }
)]
#[case::group_mute(
    SnapcastTarget::Group("downstairs".to_owned()),
    SnapcastPress::Mute,
    GuiSnapcastCommand::ToggleGroupMute { group_id: "downstairs".to_owned() }
)]
#[case::group_volume(
    SnapcastTarget::Group("downstairs".to_owned()),
    SnapcastPress::Volume(0),
    GuiSnapcastCommand::SetGroupVolume { group_id: "downstairs".to_owned(), percent: 0 }
)]
#[case::group_stream(
    SnapcastTarget::Group("downstairs".to_owned()),
    SnapcastPress::Stream("radio"),
    GuiSnapcastCommand::SetGroupStream { group_id: "downstairs".to_owned(), stream_id: "radio".to_owned() }
)]
#[case::stream_control(
    SnapcastTarget::Stream("default".to_owned()),
    SnapcastPress::StreamControl(StreamControlCommand::Next),
    GuiSnapcastCommand::StreamControl { stream_id: "default".to_owned(), command: StreamControlCommand::Next }
)]
#[case::client_latency(
    SnapcastTarget::Client("kitchen".to_owned()),
    SnapcastPress::SetLatency(140),
    GuiSnapcastCommand::SetLatency { id: "kitchen".to_owned(), ms: 140 }
)]
#[case::client_move_to_group(
    SnapcastTarget::Client("kitchen".to_owned()),
    SnapcastPress::MoveTo(Some("office")),
    GuiSnapcastCommand::MoveClients {
        ids: vec!["kitchen".to_owned()],
        target: SnapcastMoveTarget::Group("office".to_owned())
    }
)]
#[case::client_move_to_own_group(
    SnapcastTarget::Client("kitchen".to_owned()),
    SnapcastPress::MoveTo(None),
    GuiSnapcastCommand::MoveClients {
        ids: vec!["kitchen".to_owned()],
        target: SnapcastMoveTarget::OwnGroup
    }
)]
fn a_press_sends_its_rows_command(
    #[case] target: SnapcastTarget,
    #[case] press: SnapcastPress<'_>,
    #[case] expected: GuiSnapcastCommand,
) {
    let mut fixture = Fixture::new();
    press_snapcast_row(&fixture.controls, &target, press);
    assert_eq!(fixture.commands(), vec![expected]);
}

/// Contract (task 7.5): a Snapclient row offers no stream choice, so a stream
/// press on it sends nothing.
#[test]
fn a_client_row_sends_no_stream_command() {
    let mut fixture = Fixture::new();
    let target = SnapcastTarget::Client("kitchen".to_owned());
    press_snapcast_row(&fixture.controls, &target, SnapcastPress::Stream("radio"));
    assert_eq!(fixture.commands(), Vec::new());
}

/// Contract (`add-snapcast-service` task 7.7): the value field's Enter sends the
/// latency its text names, including a value past the slider's end, and an
/// empty or non-numeric text sends nothing.
#[rstest]
#[case::typed("140", Some(GuiSnapcastCommand::SetLatency { id: "kitchen".to_owned(), ms: 140 }))]
#[case::past_the_slider("900", Some(GuiSnapcastCommand::SetLatency { id: "kitchen".to_owned(), ms: 900 }))]
#[case::empty("", None)]
fn a_typed_latency_sends_its_command(
    #[case] text: &str,
    #[case] expected: Option<GuiSnapcastCommand>,
) {
    let mut fixture = Fixture::new();
    let target = SnapcastTarget::Client("kitchen".to_owned());
    assert_eq!(
        commit_latency(&fixture.controls, &target, text),
        expected.is_some()
    );
    assert_eq!(fixture.commands(), expected.into_iter().collect::<Vec<_>>());
}

/// Contract (`add-snapcast-service` design D6, task 7.7): the value field keeps
/// digits only, at most five, and the slider's painted value stays inside its
/// range while the sent value does not.
#[rstest]
#[case::digits_kept("1a4", "14", Some(14))]
#[case::five_digits("123456", "12345", Some(12_345))]
#[case::no_digits("ms", "", None)]
fn a_latency_draft_names_its_milliseconds(
    #[case] text: &str,
    #[case] draft: &str,
    #[case] ms: Option<i64>,
) {
    assert_eq!(latency_draft(text), draft);
    assert_eq!(latency_ms(text), ms);
}

/// Contract (`add-snapcast-service` design D6, task 7.7): a typed latency past
/// the slider's end paints the slider at its end.
#[rstest]
#[case::inside(250, 250)]
#[case::past_the_end(900, 500)]
#[case::below_zero(-10, 0)]
fn the_slider_paints_a_latency_inside_its_range(#[case] value: i64, #[case] painted: i64) {
    assert_eq!(latency_slider_ms(value), painted);
}

/// Contract (task 7.5): the volume slider's pointer map covers the track's
/// whole range, and a pointer past either end stays inside it.
#[rstest]
#[case::left_edge(0.0, 0)]
#[case::middle(70.0, 50)]
#[case::right_edge(140.0, 100)]
#[case::past_the_right_edge(200.0, 100)]
#[case::past_the_left_edge(-8.0, 0)]
fn the_slider_maps_a_pointer_offset_to_a_percent(#[case] x: f64, #[case] percent: i64) {
    assert_eq!(slider_value_at(x, 140.0, 0, 100), percent);
}

/// Contract (user request 2026-12-03: the Snapcast screen's row menu and stream
/// pick close on a press outside them): `close_open_cards` clears the open
/// stream pick, the open row menu, and the latency draft the menu held.
#[test]
fn closing_the_cards_clears_the_pick_the_menu_and_the_draft() {
    let mut fixture = Fixture::new();
    fixture.controls.picker.set(Some(StreamPicker {
        group_id: "downstairs".to_owned(),
        x: 10.0,
        y: 12.0,
        selected: 0,
    }));
    fixture.controls.row_menu.set(Some(RowMenu {
        key: GuiRowKey::new("client:kitchen"),
        x: 10.0,
        y: 12.0,
    }));
    fixture.controls.latency_draft.set(Some("25".to_owned()));

    fixture.controls.close_open_cards();

    assert!(fixture.controls.picker.peek().is_none());
    assert!(fixture.controls.row_menu.peek().is_none());
    assert!(fixture.controls.latency_draft.peek().is_none());
}

/// Contract (spec `gui-snapcast-screen` *Snapclients move between groups*): a
/// move from a marked row's menu takes every marked Snapclient.
#[test]
fn a_marked_move_sends_every_marked_snapclient() {
    let mut fixture = Fixture::window(vec!["kitchen".to_owned(), "living".to_owned()], None);
    let target = SnapcastTarget::Client("kitchen".to_owned());
    press_snapcast_row(
        &fixture.controls,
        &target,
        SnapcastPress::MoveTo(Some("office")),
    );
    assert_eq!(
        fixture.commands(),
        vec![GuiSnapcastCommand::MoveClients {
            ids: vec!["kitchen".to_owned(), "living".to_owned()],
            target: SnapcastMoveTarget::Group("office".to_owned()),
        }]
    );
}

/// Contract (spec `gui-snapcast-screen` *Groups and Snapclients are renamed in
/// place*): Enter sends the name the draft holds for the row it names, and
/// closes the draft.
#[rstest]
#[case::client(
    SnapcastTarget::Client("kitchen".to_owned()),
    "client:kitchen",
    GuiSnapcastCommand::RenameClient {
        id: "kitchen".to_owned(),
        name: "Kitchen Shelf".to_owned()
    }
)]
#[case::group(
    SnapcastTarget::Group("downstairs".to_owned()),
    "group:downstairs",
    GuiSnapcastCommand::RenameGroup {
        group_id: "downstairs".to_owned(),
        name: "Kitchen Shelf".to_owned()
    }
)]
fn a_rename_enter_sends_the_typed_name(
    #[case] target: SnapcastTarget,
    #[case] key: &str,
    #[case] expected: GuiSnapcastCommand,
) {
    let draft = RenameDraft {
        key: GuiRowKey::new(key),
        draft: "Kitchen Shelf".to_owned(),
    };
    let mut fixture = Fixture::window(Vec::new(), Some(draft));
    assert!(commit_rename(&fixture.controls, &target));
    assert_eq!(fixture.commands(), vec![expected]);
    assert_eq!(fixture.rename(), None);
}

/// Contract (spec `gui-snapcast-screen` *Groups and Snapclients are renamed in
/// place*): Esc cancels the rename and sends nothing.
#[test]
fn a_rename_escape_sends_nothing() {
    let draft = RenameDraft {
        key: GuiRowKey::new("client:kitchen"),
        draft: "Kitchen Shelf".to_owned(),
    };
    let mut fixture = Fixture::window(Vec::new(), Some(draft));
    cancel_rename(&fixture.controls);
    assert_eq!(fixture.commands(), Vec::new());
    assert_eq!(fixture.rename(), None);
}

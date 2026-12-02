//! Headless tests of the Snapcast screen's row presses (`add-snapcast-service`
//! task 7.5): the one press path a painted control calls sends the row's
//! command, addressed by the row's Snapserver id, and a Snapclient row offers
//! no stream press. The volume slider's pointer map is pure, so its range needs
//! no layout. No test opens a window, types into a field, or waits.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::controls::{
    SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, press_snapcast_row,
    volume_pct_at,
};
use crate::core_thread::CoreInput;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use mbv_client_core::StreamControlCommand;

/// The built controls and the press they name, as the root hands them over.
type Built = Rc<RefCell<Option<SnapcastControls>>>;

/// The root: it builds the controls in its own scope, where their callbacks
/// find their owner, and hands them to the test.
fn controls_root(props: (Sender<CoreInput>, Built)) -> Element {
    let (sender, built) = props;
    let link = use_hook(move || CoreLink::new(sender));
    let command = use_callback(move |command: GuiSnapcastCommand| link.snapcast(command));
    let picker = use_signal(|| None::<StreamPicker>);
    let offline_open = use_signal(|| false);
    built.borrow_mut().replace(SnapcastControls {
        command,
        picker,
        offline_open,
    });
    rsx! {}
}

/// A fixture holding the controls and the commands the core link received.
struct Fixture {
    /// The document that owns the runtime the controls' callbacks belong to; it
    /// lives as long as the fixture.
    _doc: DioxusDocument,
    controls: SnapcastControls,
    receiver: Receiver<CoreInput>,
}

impl Fixture {
    fn new() -> Self {
        let (sender, receiver) = channel();
        let built: Built = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(controls_root, (sender, Rc::clone(&built))),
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

/// Contract (task 7.5): the slider's pointer map covers the track's whole
/// range, and a pointer past either end stays inside it.
#[rstest]
#[case::left_edge(0.0, 0)]
#[case::middle(70.0, 50)]
#[case::right_edge(140.0, 100)]
#[case::past_the_right_edge(200.0, 100)]
#[case::past_the_left_edge(-8.0, 0)]
fn the_slider_maps_a_pointer_offset_to_a_percent(#[case] x: f64, #[case] percent: i64) {
    assert_eq!(volume_pct_at(x, 140.0), percent);
}

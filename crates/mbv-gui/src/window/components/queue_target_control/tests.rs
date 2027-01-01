//! Headless painted-structure test of the playback-target chooser's local row
//! (task 5.3 of `local-audio-output`, design D9): the row paints the current
//! output device of mbv's audio under its label, takes no press of its own, and
//! the chooser lists no output device as a row.

use crate::core_thread::test_input_channel;
use std::cell::RefCell;
use std::rc::Rc;

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::{AttachedTargetKind, NowPlayingMediaKind};

use super::QueueTargetControl;
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiQueuePlayback, GuiTargetChoice, GuiTargetKey, GuiTransportAvailability,
};
use crate::core_thread::{CoreInputSender, TestInputReceiver};
use crate::window::channel::CoreLink;
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;

/// The fixture root's props: the mock core pair's sender and the handle the
/// section stores leave through.
#[derive(Clone)]
struct FixtureProps {
    sender: CoreInputSender,
    handle: Rc<RefCell<Option<Sections>>>,
}

/// The root: the section stores and the link, around the header's
/// playback-target control.
fn target_control_app(props: FixtureProps) -> Element {
    let FixtureProps { sender, handle } = props;
    provide_context(CoreLink::new(sender));
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    handle.borrow_mut().replace(sections);
    rsx! {
        QueueTargetControl {}
    }
}

/// A mounted playback-target control over the mock core.
struct Fixture {
    doc: DioxusDocument,
    /// Held so the link's sends land: this test reads no send.
    _receiver: TestInputReceiver,
}

impl Fixture {
    /// The mounted control, with an open chooser whose rows are `choices`.
    fn with_chooser(choices: Vec<GuiTargetChoice>) -> Self {
        let (sender, receiver) = test_input_channel();
        let handle: Rc<RefCell<Option<Sections>>> = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                target_control_app,
                FixtureProps {
                    sender,
                    handle: Rc::clone(&handle),
                },
            ),
            DocumentConfig::default(),
        );
        doc.initial_build();
        let sections = handle
            .borrow_mut()
            .take()
            .expect("the root handed the section stores over");
        let playback = GuiQueuePlayback {
            host: "This machine".to_owned(),
            host_is_remote: false,
            attached_target: AttachedTargetKind::default(),
            shown: true,
            show_controls: true,
            now_playing_title: None,
            now_playing_media: NowPlayingMediaKind::default(),
            parent_line: None,
            episode_badge: None,
            availability: GuiTransportAvailability {
                stop: false,
                next: false,
                previous: false,
            },
            status_indicators: None,
            artwork: None,
            track_chips: None,
            target_choices: choices.clone(),
            controls: GuiPlayerControls::default(),
        };
        let mut written = sections.clone();
        doc.vdom.in_runtime(move || {
            written.playback.set(playback);
            written.overlay.set(Some(GuiOverlayFrame::TargetChooser {
                cursor: 0,
                choices,
                refreshing: false,
            }));
        });
        let mut fixture = Self {
            doc,
            _receiver: receiver,
        };
        poll_until_idle(&mut fixture.doc);
        fixture
    }

    /// The text of the first node the selector names.
    fn text_of(&self, selector: &str) -> String {
        let dom = self.doc.inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")
            .unwrap_or_else(|| panic!("{selector} paints"));
        dom.get_node(id)
            .expect("the node is in the document")
            .text_content()
    }

    /// Whether the selector names a painted node.
    fn presents(&self, selector: &str) -> bool {
        let dom = self.doc.inner();
        matches!(dom.query_selector(selector), Ok(Some(_)))
    }
}

/// A chooser row: its stable key, its label, and the subtitle the frame gives
/// the local row.
fn choice(key: GuiTargetKey, label: &str, subtitle: Option<&str>) -> GuiTargetChoice {
    let is_active = matches!(key, GuiTargetKey::Local);
    GuiTargetChoice {
        key,
        label: label.to_owned(),
        is_active,
        is_direct_peer: false,
        subtitle: subtitle.map(str::to_owned),
    }
}

/// Spec "The playback-target chooser shows the local output device": the local
/// row paints the current device under its label, and the chooser lists no
/// output device as a row of its own.
#[test]
fn the_chooser_local_row_paints_the_device_as_a_subtitle() {
    let fixture = Fixture::with_chooser(vec![
        choice(GuiTargetKey::Local, "This machine", Some("FiiO K7")),
        choice(
            GuiTargetKey::Emby("session-1".to_owned()),
            "Living Room",
            None,
        ),
    ]);

    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"0\"] [data-menu-subtitle]"),
        "FiiO K7"
    );
    assert!(
        fixture.presents("[data-chooser-entry=\"0\"][data-menu-entry-subtitle]"),
        "the local row grows to hold its subtitle"
    );
    assert!(
        !fixture.presents("[data-chooser-entry=\"1\"] [data-menu-subtitle]"),
        "a remote row carries no subtitle"
    );
    assert!(
        fixture.text_of("[data-chooser-menu]").contains("FiiO K7"),
        "the device paints as a subtitle, not as a row of the chooser"
    );
}

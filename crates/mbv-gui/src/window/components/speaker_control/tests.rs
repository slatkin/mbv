//! Headless painted-structure tests of the status row's Speaker control and its
//! dropdown (task 5.1 and 5.2 of `local-audio-output`, design D8): the icon on
//! both status row forms with its availability's tooltip, and the card's
//! heading, volume range row, mute row, separator, and device rows with their
//! checked, system-default, cursor, and disabled facts. The fixture mounts the
//! real bars, so no test opens a window, reads a rect, or reaches `PipeWire`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::AudioOutputAvailability;

use crate::bridge::frame::chrome::GuiStatusBar;
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::speaker::{
    GuiSpeaker, GuiSpeakerControl, GuiSpeakerRow, GuiSpeakerRowKind,
};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::components::library_status_bar::LibraryStatusBar;
use crate::window::components::queue_footer::QueueFooter;
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;

const FIIO: &str = "alsa_output.usb-fiio";
const BUILT_IN: &str = "alsa_output.pci-built-in";
const HEADSET: &str = "bluez_output.headset";

/// The status row form the fixture mounts: the Library Status bar, the Queue
/// footer while the Library panel is hidden, or the Queue footer beside that
/// panel.
#[derive(Clone, Copy)]
enum Form {
    Library,
    FooterAlone,
    FooterBeside,
}

/// The fixture root's props: the mock core pair's sender, the handle the
/// contexts leave through, and the form to paint.
#[derive(Clone)]
struct FixtureProps {
    sender: Sender<CoreInput>,
    handle: Rc<RefCell<Option<Sections>>>,
    form: Form,
}

/// The root: the section stores and the link, around the status row `form`
/// names.
fn status_row_app(props: FixtureProps) -> Element {
    let FixtureProps {
        sender,
        handle,
        form,
    } = props;
    provide_context(CoreLink::new(sender));
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    handle.borrow_mut().replace(sections);
    match form {
        Form::Library => rsx! {
            LibraryStatusBar {
                status: GuiStatusBar {
                    prefix_armed: false,
                },
            }
        },
        Form::FooterAlone => rsx! {
            QueueFooter {}
        },
        Form::FooterBeside => rsx! {
            QueueFooter {
                library_visible: true,
            }
        },
    }
}

/// A mounted status row over the mock core.
struct Fixture {
    doc: DioxusDocument,
    /// Held so the link's sends land: no test reads it here, because the press
    /// paths are the leaves' (`leaves/tests.rs`).
    _receiver: Receiver<CoreInput>,
    sections: Sections,
}

impl Fixture {
    /// The mounted status row of `form`, with no dropdown open and `PipeWire`
    /// reporting `availability`.
    fn new(form: Form, availability: AudioOutputAvailability) -> Self {
        let (sender, receiver) = channel();
        let handle: Rc<RefCell<Option<Sections>>> = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                status_row_app,
                FixtureProps {
                    sender,
                    handle: Rc::clone(&handle),
                    form,
                },
            ),
            DocumentConfig::default(),
        );
        doc.initial_build();
        let mut sections = handle
            .borrow_mut()
            .take()
            .expect("the root handed the section stores over");
        sections.speaker.set(GuiSpeakerControl { availability });
        let mut fixture = Self {
            doc,
            _receiver: receiver,
            sections,
        };
        fixture.poll();
        fixture
    }

    /// Poll the document until its renders land, as the fixture's one wait.
    fn poll(&mut self) {
        poll_until_idle(&mut self.doc);
    }

    /// Write the section values inside the document's runtime, as the core
    /// thread's drain does, and paint the result.
    fn show(&mut self, control: GuiSpeakerControl, overlay: Option<GuiOverlayFrame>) {
        let mut sections = self.sections.clone();
        self.doc.vdom.in_runtime(move || {
            sections.speaker.set(control);
            sections.overlay.set(overlay);
        });
        self.poll();
    }

    /// Whether the selector names a painted node.
    fn presents(&self, selector: &str) -> bool {
        let dom = self.doc.inner();
        matches!(dom.query_selector(selector), Ok(Some(_)))
    }

    /// The number of nodes the selector names.
    fn count(&self, selector: &str) -> usize {
        let dom = self.doc.inner();
        dom.query_selector_all(selector)
            .expect("the selector is valid")
            .len()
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

    /// The attribute of the first node the selector names.
    fn attr_of(&self, selector: &str, attribute: &str) -> Option<String> {
        let dom = self.doc.inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")?;
        dom.get_node(id)?
            .attr(blitz_dom::LocalName::from(attribute))
            .map(str::to_owned)
    }
}

/// This machine's two sinks, the built-in card the system default, and mbv's
/// own choice when it made one.
fn rows(chosen: Option<&str>, disabled: bool) -> Vec<GuiSpeakerRow> {
    let device = |name: &str, label: &str, system_default: bool| GuiSpeakerRow {
        row: GuiSpeakerRowKind::Device(name.to_owned()),
        label: Some(label.to_owned()),
        checked: chosen == Some(name),
        system_default,
        disabled,
    };
    vec![
        GuiSpeakerRow {
            row: GuiSpeakerRowKind::Volume,
            label: None,
            checked: false,
            system_default: false,
            disabled: false,
        },
        GuiSpeakerRow {
            row: GuiSpeakerRowKind::Mute,
            label: None,
            checked: false,
            system_default: false,
            disabled: false,
        },
        GuiSpeakerRow {
            row: GuiSpeakerRowKind::SystemDefault,
            label: None,
            checked: chosen.is_none(),
            system_default: false,
            disabled,
        },
        device(FIIO, "FiiO K7", false),
        device(BUILT_IN, "Built-in Audio", true),
        device(HEADSET, "WH-1000XM5", false),
    ]
}

/// The open dropdown's frame part while mbv's audio is local.
fn local_speaker(cursor: usize) -> GuiSpeaker {
    GuiSpeaker {
        cursor,
        volume: 40,
        volume_max: 100,
        muted: false,
        availability: AudioOutputAvailability::Local {
            current_device: Some("FiiO K7".to_owned()),
        },
        rows: rows(Some(FIIO), false),
    }
}

/// The open dropdown's frame part while the audio plays on the Cast receiver
/// "Living Room": the device part is disabled and its rows still paint.
fn remote_speaker() -> GuiSpeaker {
    GuiSpeaker {
        cursor: 0,
        volume: 40,
        volume_max: 100,
        muted: true,
        availability: AudioOutputAvailability::Remote {
            where_label: "Living Room".to_owned(),
        },
        rows: rows(Some(FIIO), true),
    }
}

/// Spec "The status row carries the Speaker control": the icon paints on the
/// Library Status bar's right end, and on the Queue footer line while the
/// Library panel is hidden — never on the footer beside that panel, which owns
/// its own bar's control.
#[test]
fn the_control_paints_on_both_status_row_forms() {
    let availability = AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    };
    let library = Fixture::new(Form::Library, availability.clone());
    let footer = Fixture::new(Form::FooterAlone, availability.clone());
    let beside = Fixture::new(Form::FooterBeside, availability);

    assert!(
        library.presents("[data-library-status] [data-speaker-control]"),
        "the Library Status bar carries the control"
    );
    assert!(
        footer.presents("[data-footer-line] [data-speaker-control]"),
        "the footer line carries the control while the Library panel is hidden"
    );
    assert!(
        !beside.presents("[data-speaker-control]"),
        "the footer beside the Library panel paints no second control"
    );
}

/// Spec "The tooltip names the device": the control's tooltip names the current
/// output device while mbv's audio is local, and the place where it plays
/// otherwise, with a plain statement while `PipeWire` is unreachable.
#[test]
fn the_tooltip_names_the_device_or_where_the_audio_plays() {
    let cases = [
        (
            AudioOutputAvailability::Local {
                current_device: Some("FiiO K7".to_owned()),
            },
            "FiiO K7",
        ),
        (
            AudioOutputAvailability::Local {
                current_device: None,
            },
            "Audio output",
        ),
        (
            AudioOutputAvailability::Remote {
                where_label: "Living Room".to_owned(),
            },
            "Living Room",
        ),
        (
            AudioOutputAvailability::Unavailable,
            "Audio output unavailable",
        ),
    ];
    for (availability, expected) in cases {
        let fixture = Fixture::new(Form::Library, availability);
        assert_eq!(
            fixture
                .attr_of("[data-speaker-control]", "title")
                .as_deref(),
            Some(expected)
        );
    }
}

/// Spec "The dropdown lists the output devices of this machine" and "The
/// dropdown controls the player volume and mute": the open card paints its
/// heading, the volume range row at the shown owner's volume, the mute row, a
/// paint-only separator, "System default", and one row per sink with the
/// checked, system-default, and cursor marks.
#[test]
fn the_local_dropdown_paints_its_heading_volume_mute_and_device_rows() {
    let mut fixture = Fixture::new(
        Form::Library,
        AudioOutputAvailability::Local {
            current_device: Some("FiiO K7".to_owned()),
        },
    );
    fixture.show(
        GuiSpeakerControl {
            availability: AudioOutputAvailability::Local {
                current_device: Some("FiiO K7".to_owned()),
            },
        },
        Some(GuiOverlayFrame::SpeakerDropdown(local_speaker(3))),
    );

    assert_eq!(
        fixture.text_of("[data-menu-heading]"),
        "Audio output: FiiO K7"
    );
    assert_eq!(
        fixture.attr_of("[data-menu-range]", "data-menu-range"),
        Some("Volume".to_owned())
    );
    assert_eq!(
        fixture.attr_of("[data-menu-range-slider]", "aria-valuenow"),
        Some("40".to_owned()),
        "the slider rests at the shown owner's volume"
    );
    assert_eq!(
        fixture.attr_of("[data-menu-range-slider]", "aria-valuemax"),
        Some("100".to_owned()),
        "the slider's range is the owner's maximum"
    );
    assert_eq!(fixture.text_of("[data-menu-range-unit]"), "%");
    assert_eq!(
        fixture.attr_of("[data-menu-range-value]", "data-menu-range-value"),
        Some("40".to_owned())
    );
    assert!(
        fixture.presents("[data-chooser-entry=\"mute\"] [data-control=\"checkbox\"]"),
        "the mute row paints its toggle"
    );
    assert!(
        !fixture.presents("[data-chooser-entry=\"mute\"] [data-control-current]"),
        "an unmuted owner leaves the toggle clear"
    );
    assert_eq!(
        fixture.count("[data-menu-divider]"),
        1,
        "one separator divides the volume and mute rows from the device part"
    );
    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"default\"] [data-menu-label-text]"),
        "System default"
    );
    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"alsa_output.usb-fiio\"] [data-menu-label-text]"),
        "FiiO K7"
    );
    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"bluez_output.headset\"] [data-menu-label-text]"),
        "WH-1000XM5"
    );
}

/// Spec "The dropdown lists the output devices of this machine": the chosen
/// sink's row carries the checked mark, the system default sink its own mark,
/// and the core's cursor row the current mark.
#[test]
fn the_local_dropdown_marks_the_checked_device_the_default_and_the_cursor() {
    let mut fixture = Fixture::new(
        Form::Library,
        AudioOutputAvailability::Local {
            current_device: Some("FiiO K7".to_owned()),
        },
    );
    fixture.show(
        GuiSpeakerControl {
            availability: AudioOutputAvailability::Local {
                current_device: Some("FiiO K7".to_owned()),
            },
        },
        Some(GuiOverlayFrame::SpeakerDropdown(local_speaker(3))),
    );

    assert_eq!(
        fixture.attr_of(
            "[data-chooser-entry=\"alsa_output.usb-fiio\"] [data-menu-mark]",
            "data-menu-mark"
        ),
        Some("check".to_owned()),
        "the chosen sink's row paints the check"
    );
    assert!(
        fixture.presents("[data-chooser-entry=\"alsa_output.usb-fiio\"][data-menu-entry-current]"),
        "the cursor rests on the chosen sink's row"
    );
    assert!(
        fixture.presents(
            "[data-chooser-entry=\"alsa_output.pci-built-in\"] [data-menu-trail=\"default\"]"
        ),
        "the system default sink carries its own mark"
    );
    assert!(
        !fixture.presents(
            "[data-chooser-entry=\"bluez_output.headset\"] [data-menu-trail=\"default\"]"
        ),
        "a sink that is not the system default carries no default mark"
    );
}

/// Spec "The device part is disabled when the audio is not local": the header
/// names where the audio plays, the volume part stays active, and every device
/// row paints disabled and takes no press.
#[test]
fn the_remote_dropdown_paints_disabled_device_rows_under_the_place_it_plays() {
    let availability = AudioOutputAvailability::Remote {
        where_label: "Living Room".to_owned(),
    };
    let mut fixture = Fixture::new(Form::Library, availability.clone());
    fixture.show(
        GuiSpeakerControl {
            availability: availability.clone(),
        },
        Some(GuiOverlayFrame::SpeakerDropdown(remote_speaker())),
    );

    assert_eq!(
        fixture.text_of("[data-menu-heading]"),
        "Audio plays on Living Room"
    );
    assert!(
        fixture.presents("[data-menu-range]"),
        "the volume part stays active"
    );
    assert!(
        fixture
            .attr_of("[data-chooser-entry=\"mute\"]", "aria-disabled")
            .is_none(),
        "the mute row stays active"
    );
    for entry in [
        "default",
        "alsa_output.usb-fiio",
        "alsa_output.pci-built-in",
        "bluez_output.headset",
    ] {
        let selector = format!("[data-chooser-entry=\"{entry}\"]");
        assert!(
            fixture.presents(&format!("{selector}[data-menu-entry-disabled]")),
            "the row {entry} paints disabled"
        );
        assert_eq!(
            fixture.attr_of(&selector, "aria-disabled"),
            Some("true".to_owned()),
            "the row {entry} states that it takes no press"
        );
    }
}

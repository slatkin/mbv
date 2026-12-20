//! Headless painted-structure tests of the Queue header's Speaker control and
//! its dropdown (task 5.1 and 5.2 of `local-audio-output`, design D8): the icon
//! on the header bar with its availability's tooltip, and the card's heading,
//! volume range row, mute row, separator, and device rows with their checked,
//! system-default, cursor, and disabled facts. The fixture mounts the real Queue
//! header under a window root of the window's own press, so one test presses the
//! value field and the rest read the painted tree. No test opens a window or
//! reaches `PipeWire`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::AudioOutputAvailability;

use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::queue::{GuiQueueHeaderFacts, GuiQueueSummary};
use crate::bridge::frame::speaker::{
    GuiSpeaker, GuiSpeakerControl, GuiSpeakerRow, GuiSpeakerRowKind, GuiSpeakerRowMarks,
};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::components::queue_header::QueueHeader;
use crate::window::input::f32_from_f64;
use crate::window::sections::Sections;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

/// The fixture stylesheet: the popup card's real placement mechanics from
/// `assets/app.css` — `[data-popup]` consumes all four edges from the look's
/// tokens, the chooser look sets `--popup-top` and `--popup-left`, and the
/// placement's own inline properties win over both — so the card's computed box
/// is the real one and the geometry test reads where the placement lands it.
/// The 200 px min-width stands in for the chooser's 260 px and gives the one
/// press test a box to land in; no synthetic min-height papers over the card's
/// real sizing.
const FIXTURE_CSS: &str = concat!(
    ":root { --popup-position: absolute; --popup-height: auto; }",
    "[data-popup] { position: var(--popup-position); top: var(--popup-top); ",
    "right: var(--popup-right); bottom: var(--popup-bottom); left: var(--popup-left); ",
    "height: var(--popup-height); min-width: 200px; }",
    "[data-popup='chooser'] { --popup-top: calc(100% + 4px); --popup-left: 0; }",
);

const FIIO: &str = "alsa_output.usb-fiio";
const BUILT_IN: &str = "alsa_output.pci-built-in";
const HEADSET: &str = "bluez_output.headset";

/// The fixture root's props: the mock core pair's sender, the container width,
/// an optional author stylesheet mounted as a `<style>` element, and the handle
/// the contexts leave through.
#[derive(Clone)]
struct FixtureProps {
    sender: Sender<CoreInput>,
    handle: Rc<RefCell<Option<Sections>>>,
    width_px: u32,
    author_css: Option<&'static str>,
}

/// The root: the section stores and the link, around the Queue header.
fn header_app(props: FixtureProps) -> Element {
    let FixtureProps {
        sender,
        handle,
        width_px,
        author_css,
    } = props;
    let link = CoreLink::new(sender);
    provide_context(link.clone());
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    handle.borrow_mut().replace(sections);
    rsx! {
        if let Some(css) = author_css {
            style { "{css}" }
        }
        // The window root's press (`gui-component-architecture` design D9): a
        // press no control claimed sends the outside press that closes the open
        // overlay. The size gives the header, at the column's top, the free
        // space below it that the card needs, so the card that opens downward
        // lands inside the window.
        div {
            style: "width: {width_px}px; height: 700px;",
            onpointerdown: move |_event: PointerEvent| link.outside_press(),
            QueueHeader {
                summary: summary(),
                chooser_open: false,
                close_enabled: false,
                rename_enabled: false,
                chooser_state: None,
                chooser_targets: Vec::new(),
            }
        }
    }
}

/// The queue summary the header reads: `Default` with two slots left. The
/// Speaker control reads none of it, and the header's other controls need
/// facts, never a live queue.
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
        video_in_window: None,
        header: GuiQueueHeaderFacts {
            shown_name: "Default".to_owned(),
            shown_len: 26,
            close_disabled: true,
            rename_disabled: true,
        },
    }
}

/// A mounted Queue header over the mock core.
struct Fixture {
    doc: DioxusDocument,
    /// What the root's press and the controls' acts sent: the press path a
    /// painted control reaches, read as the outside press the window root sends
    /// for a press no control claimed.
    receiver: Receiver<CoreInput>,
    sections: Sections,
}

impl Fixture {
    /// The mounted Queue header, with no dropdown open and `PipeWire`
    /// reporting `availability`.
    fn new(availability: AudioOutputAvailability) -> Self {
        Self::build(
            availability,
            900,
            Viewport::new(900, 700, 1.0, ColorScheme::Light),
            Some(FIXTURE_CSS),
            None,
        )
    }

    /// The mounted Queue header with the real author stylesheet at a given
    /// logical width and viewport, so a layout test measures the real
    /// `app.generated.css` rules at the pinned Queue width and `HiDPI` scale.
    fn with_author_sheet(
        availability: AudioOutputAvailability,
        width_px: u32,
        viewport: Viewport,
        author_css: &'static str,
    ) -> Self {
        Self::build(availability, width_px, viewport, None, Some(author_css))
    }

    fn build(
        availability: AudioOutputAvailability,
        width_px: u32,
        viewport: Viewport,
        ua_css: Option<&str>,
        author_css: Option<&'static str>,
    ) -> Self {
        let (sender, receiver) = channel();
        let handle: Rc<RefCell<Option<Sections>>> = Rc::new(RefCell::new(None));
        let mut ua_stylesheets = vec![blitz_dom::UserAgentStylesheet::default_sheet()];
        if let Some(css) = ua_css {
            ua_stylesheets.push(blitz_dom::UserAgentStylesheet::parse(css));
        }
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                header_app,
                FixtureProps {
                    sender,
                    handle: Rc::clone(&handle),
                    width_px,
                    author_css,
                },
            ),
            // A laid-out window: the card's placement and the press a test
            // dispatches both need a resolved document at a real size, and the
            // card's box comes from the popup tokens the fixture sets.
            DocumentConfig {
                viewport: Some(viewport),
                ua_stylesheets,
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        doc.inner.borrow_mut().resolve(0.0);
        let mut sections = handle
            .borrow_mut()
            .take()
            .expect("the root handed the section stores over");
        sections.speaker.set(GuiSpeakerControl {
            availability,
            muted: false,
        });
        let mut fixture = Self {
            doc,
            receiver,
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

    /// Dispatch one press at the centre of the first node the selector names,
    /// as the window's pointer delivers one: the test claims only that the
    /// press landed inside that node.
    fn press_on(&mut self, selector: &str) {
        // A node the last render painted has no layout until a resolve runs, so
        // the press measures the box the window paints, not a stale zero. The
        // poll between the resolves lands the restyle before the layout pass.
        self.doc.inner.borrow_mut().resolve(0.0);
        self.poll();
        self.doc.inner.borrow_mut().resolve(0.0);
        let (x, y) = {
            let dom = self.doc.inner();
            let id = dom
                .query_selector(selector)
                .expect("the selector is valid")
                .unwrap_or_else(|| panic!("{selector} paints"));
            let rect = dom
                .get_client_bounding_rect(id)
                .expect("the node is laid out");
            (
                f32_from_f64(rect.x + rect.width / 2.0),
                f32_from_f64(rect.y + rect.height / 2.0),
            )
        };
        self.doc.handle_ui_event(pointer(
            PointerKind::Down,
            x,
            y,
            PointerKind::Down.buttons(),
        ));
        self.poll();
    }

    /// The outside presses the mock core received, in arrival order: the window
    /// root sends one for each press no control claimed.
    fn outside_presses(&self) -> usize {
        self.receiver
            .try_iter()
            .filter(|input| matches!(input, CoreInput::OutsidePress))
            .count()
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

    /// The laid-out border box of the first node the selector names, as
    /// `(x, y, width, height)`: the box the window paints, after a resolve so
    /// the node's layout is the current render's.
    fn rect_of(&self, selector: &str) -> (f64, f64, f64, f64) {
        self.doc.inner.borrow_mut().resolve(0.0);
        let dom = self.doc.inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")
            .unwrap_or_else(|| panic!("{selector} paints"));
        let rect = dom
            .get_client_bounding_rect(id)
            .expect("the node is laid out");
        (rect.x, rect.y, rect.width, rect.height)
    }
}

/// This machine's two sinks, the built-in card the system default, and mbv's
/// own choice when it made one.
fn rows(chosen: Option<&str>, disabled: bool) -> Vec<GuiSpeakerRow> {
    let device = |name: &str, label: &str, system_default: bool| GuiSpeakerRow {
        row: GuiSpeakerRowKind::Device(name.to_owned()),
        label: Some(label.to_owned()),
        marks: GuiSpeakerRowMarks {
            checked: chosen == Some(name),
            system_default,
            auto: false,
        },
        disabled,
    };
    vec![
        GuiSpeakerRow {
            row: GuiSpeakerRowKind::Volume,
            label: None,
            marks: GuiSpeakerRowMarks::default(),
            disabled: false,
        },
        GuiSpeakerRow {
            row: GuiSpeakerRowKind::Mute,
            label: None,
            marks: GuiSpeakerRowMarks::default(),
            disabled: false,
        },
        GuiSpeakerRow {
            row: GuiSpeakerRowKind::SystemDefault,
            label: None,
            marks: GuiSpeakerRowMarks {
                checked: chosen.is_none(),
                system_default: false,
                auto: false,
            },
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

/// Spec "The Queue header carries the Speaker control": the header paints
/// exactly one control, at its trailing edge, and no other bar paints one.
#[test]
fn the_queue_header_paints_one_speaker_control() {
    let fixture = Fixture::new(AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    });

    assert_eq!(
        fixture.count("[data-queue-header] [data-bar-trail] [data-speaker-control]"),
        1,
        "the header's trailing edge carries the control"
    );
    assert_eq!(
        fixture.count("[data-speaker-control]"),
        1,
        "the header paints the window's only control"
    );
}

/// Contract (design D5 of `gui-tooltips`, `local-audio-output` "The Queue header
/// carries the Speaker control and dropdown"): the control's tooltip is the one
/// short action label — the tooltip names the control, never the device the card
/// names — and no dead HTML `title` remains.
#[test]
fn the_control_carries_the_short_audio_output_tooltip() {
    let fixture = Fixture::new(AudioOutputAvailability::Remote {
        where_label: "Living Room".to_owned(),
    });
    assert_eq!(
        fixture
            .attr_of("[data-speaker-control]", "data-tooltip")
            .as_deref(),
        Some("Audio output")
    );
    assert_eq!(fixture.attr_of("[data-speaker-control]", "title"), None);
}

/// Spec "The dropdown lists the output devices of this machine" and "The
/// dropdown controls the player volume and mute": the open card paints its
/// heading, the volume range row at the shown owner's volume, the mute row, a
/// paint-only separator, "System default", and one row per sink with the
/// checked, system-default, and cursor marks.
#[test]
fn the_local_dropdown_paints_its_heading_volume_mute_and_device_rows() {
    let mut fixture = Fixture::new(AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    });
    fixture.show(
        GuiSpeakerControl {
            availability: AudioOutputAvailability::Local {
                current_device: Some("FiiO K7".to_owned()),
            },
            muted: false,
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
    let mut fixture = Fixture::new(AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    });
    fixture.show(
        GuiSpeakerControl {
            availability: AudioOutputAvailability::Local {
                current_device: Some("FiiO K7".to_owned()),
            },
            muted: false,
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
    let mut fixture = Fixture::new(availability.clone());
    fixture.show(
        GuiSpeakerControl {
            availability: availability.clone(),
            muted: false,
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

/// Review defect of PR 1097, and the Queue header decision of 2026-12-06: the
/// chooser look sets `--popup-top: calc(100% + 4px)` and `--popup-left: 0`, and
/// `[data-popup]` consumes all four edges, so a placement must name each edge
/// it wants. The placement puts the card's top one gap below the anchor, resets
/// `left` to `auto` so the measured `right` wins, and resets `bottom` to `auto`
/// so the card sizes to its rows. The card then lies below the anchor with its
/// trailing edge at the control, inside the window.
#[test]
fn the_card_opens_below_the_control_within_the_window() {
    let availability = AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    };
    let mut fixture = Fixture::new(availability.clone());
    fixture.show(
        GuiSpeakerControl {
            availability,
            muted: false,
        },
        Some(GuiOverlayFrame::SpeakerDropdown(local_speaker(3))),
    );

    let (menu_x, menu_y, menu_w, _) = fixture.rect_of("[data-speaker-menu]");
    let (anchor_x, anchor_y, anchor_w, anchor_h) = fixture.rect_of("[data-speaker-anchor]");

    assert!(
        menu_y >= anchor_y + anchor_h - 0.5,
        "the card's top edge ({menu_y}) must sit at or below the anchor's bottom ({anchor_y} + {anchor_h})"
    );
    assert!(
        (menu_x + menu_w - (anchor_x + anchor_w)).abs() <= 0.5,
        "the card's trailing edge ({menu_x} + {menu_w}) must sit flush with the anchor's right edge ({anchor_x} + {anchor_w}), not at its left"
    );
}

/// Spec "The dropdown controls the player volume and mute", user request
/// 2026-12-06: the volume row's slider is its one control. The value paints as
/// text beside the label, and the row holds no field to type in.
#[test]
fn the_volume_row_takes_no_typed_value() {
    let availability = AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    };
    let mut fixture = Fixture::new(availability.clone());
    fixture.show(
        GuiSpeakerControl {
            availability,
            muted: false,
        },
        Some(GuiOverlayFrame::SpeakerDropdown(local_speaker(3))),
    );

    assert!(
        !fixture.presents("[data-menu-range] input"),
        "the volume row paints no text field beside its slider"
    );
    assert_eq!(
        fixture.attr_of("[data-menu-range-value]", "data-menu-range-value"),
        Some("40".to_owned()),
        "the value still paints as text"
    );
}

/// Spec "The dropdown controls the player volume and mute", user request
/// 2026-12-06: the slider fills the card, so the track spans the row rather
/// than a fixed fraction of it.
#[test]
fn the_volume_slider_fills_the_row() {
    let availability = AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    };
    let mut fixture = Fixture::new(availability.clone());
    fixture.show(
        GuiSpeakerControl {
            availability,
            muted: false,
        },
        Some(GuiOverlayFrame::SpeakerDropdown(local_speaker(3))),
    );

    let style = fixture
        .attr_of("[data-menu-range-slider]", "style")
        .unwrap_or_default();

    assert!(
        style.contains("width: 100%"),
        "the track spans its row: {style}"
    );
}

/// Spec "The dropdown controls the player volume and mute", review defect of
/// 2026-12-06: the card stops a press at itself. The window root closes the open
/// overlay on every press it receives, so without the card's inside press a
/// press on the value's label would arrive as an outside press and dismiss the
/// dropdown.
#[test]
fn a_press_on_the_value_label_does_not_dismiss_the_dropdown() {
    let availability = AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_owned()),
    };
    let mut fixture = Fixture::new(availability.clone());
    fixture.show(
        GuiSpeakerControl {
            availability,
            muted: false,
        },
        Some(GuiOverlayFrame::SpeakerDropdown(local_speaker(3))),
    );

    fixture.press_on("[data-menu-range-value]");

    assert_eq!(
        fixture.outside_presses(),
        0,
        "the press on the value field bubbled past the card to the window root"
    );
}

/// Regression: on a pinned Queue window (400 logical px, including at 2x `HiDPI`
/// scale) with a long `PipeWire` device name, the Speaker dropdown must stay
/// within the window's horizontal bounds instead of overflowing off the left
/// edge.
#[test]
fn the_pinned_dropdown_stays_within_the_window_with_long_device_names() {
    const APP_CSS: &str = include_str!("../../../../assets/app.generated.css");
    let long_device = "Alder Lake PCH-P High Definition Audio Controller Speaker + Headphones";
    let availability = AudioOutputAvailability::Local {
        current_device: Some(long_device.to_owned()),
    };
    let mut speaker = local_speaker(3);
    speaker.availability = availability.clone();
    speaker.rows.push(GuiSpeakerRow {
        row: GuiSpeakerRowKind::Device("alsa_output.pci-long".to_owned()),
        label: Some(long_device.to_owned()),
        marks: GuiSpeakerRowMarks {
            checked: true,
            system_default: true,
            auto: false,
        },
        disabled: false,
    });
    let mut fixture = Fixture::with_author_sheet(
        availability.clone(),
        400,
        Viewport::new(800, 1400, 2.0, ColorScheme::Light),
        APP_CSS,
    );
    fixture.show(
        GuiSpeakerControl {
            availability,
            muted: false,
        },
        Some(GuiOverlayFrame::SpeakerDropdown(speaker)),
    );

    let (menu_x, _menu_y, menu_w, _) = fixture.rect_of("[data-speaker-menu]");
    let (trail_x, _, trail_w, _) = fixture
        .rect_of("[data-chooser-entry=\"alsa_output.pci-long\"] [data-menu-trail=\"default\"]");

    assert!(
        menu_x >= 0.0,
        "the card's left edge ({menu_x}) must not overflow past the left edge of the 400 px pinned window (width {menu_w})"
    );
    assert!(
        menu_x + menu_w <= 400.5,
        "the card's right edge ({menu_x} + {menu_w}) must stay inside the 400 px pinned window"
    );
    assert!(
        trail_x + trail_w <= menu_x + menu_w + 0.5,
        "the long device row's trailing badge ({trail_x} + {trail_w}) must stay inside the card ({menu_x} + {menu_w})"
    );
}

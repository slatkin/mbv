//! Headless tests of the Settings screen (D16): the screen root's pointer
//! press contracts the former client `window` listeners owned: the open pick
//! menu closes with no send, and the settings cursor hides. The press
//! contract rides the handler function the root's `onpointerdown` calls one
//! line each (a headless document cannot fire a DOM pointerdown). The core
//! channel is a mock pair; no test opens a window, sleeps, or reaches the
//! core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::{SettingsScreen, screen_press};
use crate::bridge::frame::settings::services::{
    GuiSettingsSetup, GuiSettingsSnapcast, GuiSettingsSnapcastSetup,
};
use crate::bridge::frame::settings::{
    GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection, GuiSettingsSectionSlot,
};
use crate::core_thread::CoreInput;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::sections::{SectionRef, Sections};
use crate::window::settings::state::SettingsState;

/// What the root hands the test: the section stores and the Settings store.
type FixtureHandles = (Sections, SettingsState);

#[derive(Clone)]
struct FixtureProps {
    sender: Sender<CoreInput>,
    arrangement: GuiArrangement,
    handle: Rc<RefCell<Option<FixtureHandles>>>,
}

/// The root: creates the stores once, provides them, and paints the screen.
fn settings_app(props: FixtureProps) -> Element {
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    let state = use_hook(|| SettingsState::new(CoreLink::new(props.sender)));
    provide_context(state.clone());
    props.handle.borrow_mut().replace((sections, state));
    rsx! {
        SettingsScreen { arrangement: props.arrangement }
    }
}

struct Fixture {
    doc: DioxusDocument,
    sections: Sections,
    state: SettingsState,
    receiver: Receiver<CoreInput>,
}

impl Fixture {
    /// Write the Settings section's frame, as the drain task would.
    fn set_frame(&mut self, frame: GuiSettingsFrame) {
        let mut settings = self.sections.settings;
        self.doc
            .vdom
            .in_runtime(move || settings.set(Some(SectionRef::new(frame))));
        self.poll_until_idle();
    }

    /// Fold one frame into the interaction state, as the root's sync does.
    fn sync_frame(&mut self, frame: &GuiSettingsFrame) {
        let state = self.state.clone();
        let frame = frame.clone();
        self.doc
            .vdom
            .in_runtime(move || state.sync_settings_frame(Some(&frame)));
        self.poll_until_idle();
    }

    /// The Settings commands the core link received, in send order.
    fn settings_commands(&self) -> Vec<crate::gui_core::GuiSettingsCommand> {
        self.receiver
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::Settings(command) => Some(command),
                _ => None,
            })
            .collect()
    }

    /// Poll the document until the effects have run and their re-renders
    /// landed (a fixed poll count with a tripwire: never an unbounded wait).
    fn poll_until_idle(&mut self) {
        for _ in 0..8 {
            if !self.doc.poll(None) {
                return;
            }
        }
        panic!("document did not become idle");
    }
}

/// A settings frame over `section`, with that section's name painted.
/// The enabled slots the frame's sidebar lists.
fn slots(sections: &[GuiSettingsSection]) -> Vec<GuiSettingsSectionSlot> {
    sections
        .iter()
        .copied()
        .map(|section| GuiSettingsSectionSlot {
            section,
            enabled: true,
        })
        .collect()
}

/// A settings frame over `section`, with that section's name painted.
fn frame(section: GuiSettingsSection) -> GuiSettingsFrame {
    GuiSettingsFrame {
        section,
        sections: slots(&[
            GuiSettingsSection::Services,
            GuiSettingsSection::Playback,
            GuiSettingsSection::Mpv,
        ]),
        content: GuiSettingsContent::Rows { rows: Vec::new() },
    }
}

/// The built screen over the carried frame and arrangement.
fn built(section: GuiSettingsSection, arrangement: GuiArrangement) -> Fixture {
    let (sender, receiver) = channel();
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            settings_app,
            FixtureProps {
                sender,
                arrangement,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    let (sections, state) = handle
        .borrow_mut()
        .take()
        .expect("the root handed the stores over");
    let mut fixture = Fixture {
        doc,
        sections,
        state,
        receiver,
    };
    let carried = frame(section);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    fixture
}

/// Contract (`SettingsPickButton.test.ts`, task 8.3's wiring requirement): a
/// press outside the menu closes it and sends nothing. The press rides the
/// handler the screen root's `onpointerdown` calls.
#[test]
fn a_press_outside_the_menu_closes_it_and_sends_nothing() {
    let mut fixture = built(GuiSettingsSection::Playback, GuiArrangement::Narrow);
    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || {
        state.open_pick_menu(
            "subtitleLanguage",
            "English",
            &[String::new(), "English".to_owned()],
        );
    });
    fixture.poll_until_idle();

    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || screen_press(&state));
    fixture.poll_until_idle();

    assert!(fixture.state.pick_menu.peek().is_none(), "the menu closed");
    assert!(
        fixture.settings_commands().is_empty(),
        "the close sent nothing"
    );
}

/// Contract: a
/// press on the screen hides the settings cursor, like `:focus-visible` in
/// reverse. The press rides the handler the screen root's `onpointerdown`
/// calls.
#[test]
fn a_press_on_the_screen_hides_the_settings_cursor() {
    let mut fixture = built(GuiSettingsSection::Playback, GuiArrangement::Narrow);
    let state = fixture.state.clone();
    fixture
        .doc
        .vdom
        .in_runtime(move || state.show_settings_cursor());
    fixture.poll_until_idle();
    assert!(fixture.state.ui.peek().keyboard, "the cursor shows");

    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || screen_press(&state));
    fixture.poll_until_idle();

    assert!(!fixture.state.ui.peek().keyboard, "the cursor hid");
}

/// Contract (the status line's key set by width): a Mini screen paints the
/// three keys its narrow band fits, and a wide screen the full five.
#[rstest]
#[case::mini(GuiArrangement::Mini, 3)]
#[case::wide(GuiArrangement::Wide, 5)]
fn the_status_line_paints_the_keys_its_width_fits(
    #[case] arrangement: GuiArrangement,
    #[case] keys: usize,
) {
    let fixture = built(GuiSettingsSection::Panel, arrangement);
    let hints = fixture
        .doc
        .inner()
        .query_selector_all("[data-settings-hint]")
        .expect("the selector is valid");
    assert_eq!(hints.len(), keys, "the status line paints {keys} keys");
}

/// A Services frame whose only Service content is the Snapcast card.
fn services_frame(snapcast: GuiSettingsSnapcast) -> GuiSettingsFrame {
    GuiSettingsFrame {
        section: GuiSettingsSection::Services,
        sections: slots(&[GuiSettingsSection::Services]),
        content: GuiSettingsContent::Services {
            services: Vec::new(),
            emby_setup: GuiSettingsSetup::default(),
            audiobookshelf_setup: GuiSettingsSetup::default(),
            snapcast: Box::new(snapcast),
        },
    }
}

/// A Snapcast projection in `state`, with a saved setup when `host` names one.
fn snapcast(state: &str, host: Option<&str>) -> GuiSettingsSnapcast {
    GuiSettingsSnapcast {
        state: state.to_owned(),
        host: host.map(str::to_owned),
        port: host.map(|_| 1780),
        play_here: false,
        snapclient_host: None,
        snapclient_port: None,
        setup: GuiSettingsSnapcastSetup {
            host: host.map_or_else(String::new, str::to_owned),
            port: host.map_or_else(String::new, |_| "1780".to_owned()),
            ..GuiSettingsSnapcastSetup::default()
        },
    }
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*, the Sources pane's visible fields): the Services pane
/// paints the Snapcast card with its state badge and its setup fields while
/// it is Not configured, and no play-here setting, which needs a saved setup.
#[test]
fn the_services_pane_paints_snapcast_while_not_configured() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = services_frame(snapcast("Not configured", None));
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let painted = |selector: &str| {
        fixture
            .doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .len()
    };

    assert_eq!(painted("[data-settings-card]"), 1, "one Snapcast card");
    assert_eq!(painted("[data-settings-state-pill=\"Not configured\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastHost\"]"), 1);
    assert_eq!(painted("[data-settings-play-here]"), 0);
    assert_eq!(painted("[data-settings-snapcast-preferences]"), 0);
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*, the Sources pane's visible fields): the configured card
/// paints the Snapclient host and port fields over its saved values; the Play
/// here toggle lives on the Snapcast page, not here.
#[test]
fn the_services_pane_paints_snapcast_while_ready() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = services_frame(snapcast("Ready", Some("music.local")));
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let painted = |selector: &str| {
        fixture
            .doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .len()
    };

    assert_eq!(painted("[data-settings-state-pill=\"Ready\"]"), 1);
    assert_eq!(painted("[data-settings-play-here]"), 0);
    assert_eq!(painted("[data-settings-field=\"snapclientHost\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientPort\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastHost\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastPort\"]"), 1);
}

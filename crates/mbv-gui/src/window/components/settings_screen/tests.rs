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
    GuiServiceAction, GuiServiceActionIntent, GuiServiceEntry, GuiSettingsService,
    GuiSettingsSetup, GuiSettingsSnapcast, GuiSettingsSnapcastSetup,
};
use crate::bridge::frame::settings::{
    GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection, GuiSettingsSectionSlot,
};
use crate::bridge::keys::{DomKey, DomModifiers, KeyTarget};
use crate::core_thread::CoreInput;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::input::KeyOutcome;
use crate::window::sections::{SectionRef, Sections};
use crate::window::settings::entries::settings_entries;
use crate::window::settings::keys::route_settings_key;
use crate::window::settings::state::{SettingsForm, SettingsState, entry_id_string};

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
/// The enabled slots the frame's sidebar lists, each with the section it
/// nests under.
fn slots(sections: &[GuiSettingsSection]) -> Vec<GuiSettingsSectionSlot> {
    sections
        .iter()
        .copied()
        .map(|section| GuiSettingsSectionSlot {
            section,
            enabled: true,
            parent: crate::gui_core::GuiSettingsSection::from(section)
                .parent_section()
                .map(GuiSettingsSection::from),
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
    services_card_frame(Vec::new(), snapcast)
}

/// A Services frame over the carried Service cards and Snapcast card.
fn services_card_frame(
    services: Vec<GuiSettingsService>,
    snapcast: GuiSettingsSnapcast,
) -> GuiSettingsFrame {
    GuiSettingsFrame {
        section: GuiSettingsSection::Services,
        sections: slots(&[GuiSettingsSection::Services]),
        content: GuiSettingsContent::Services {
            services,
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
        snapclient_player: mbv_config::Player::Pulse,
        snapclient_mixer: None,
        snapclient_soundcard: None,
        snapclient_latency_ms: None,
        tls: false,
        setup: GuiSettingsSnapcastSetup {
            host: host.map_or_else(String::new, str::to_owned),
            port: host.map_or_else(String::new, |_| "1780".to_owned()),
            committed: [
                host.map_or_else(String::new, str::to_owned),
                host.map_or_else(String::new, |_| "1780".to_owned()),
                String::new(),
                String::new(),
                String::new(),
            ],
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
/// paints the Snapclient preference fields — host, port, the player and mixer
/// picks, and, under the ALSA player that applies them, the soundcard and the
/// local latency — over its saved values; the Play here toggle lives on the
/// Snapcast page, not here.
#[test]
fn the_services_pane_paints_snapcast_while_ready() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = services_frame(GuiSettingsSnapcast {
        snapclient_player: mbv_config::Player::Alsa,
        ..snapcast("Ready", Some("music.local"))
    });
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
    assert_eq!(painted("[data-settings-field=\"snapclientPlayer\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientMixer\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientSoundcard\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientLatency\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastHost\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastPort\"]"), 1);
}

/// One keydown as the DOM names it.
fn key(value: &str) -> DomKey {
    DomKey {
        key: value.to_owned(),
        code: String::new(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers::default(),
    }
}

/// Whether a painted text field holds the document's focus: the fact that
/// decides where Blitz types a key it does not prevent.
fn a_field_holds_the_dom_focus(fixture: &Fixture) -> bool {
    let dom = fixture.doc.inner();
    let field = dom.get_focussed_node_id();
    dom.query_selector_all("[data-field-input]")
        .expect("the selector is valid")
        .into_iter()
        .any(|input| Some(input) == field)
}

/// An Emby card as a Not configured Service carries it: the card paints its
/// setup well and footer whatever actions the core offers (the core still
/// offers setup and retry, and the card's painted control is its own footer).
fn emby_not_configured() -> GuiSettingsService {
    GuiSettingsService {
        entry: GuiServiceEntry::Emby,
        name: "Emby".to_owned(),
        state: "Not configured".to_owned(),
        context: String::new(),
        actions: vec![GuiServiceAction {
            intent: GuiServiceActionIntent::SetupEmby,
            label: "Set up Emby".to_owned(),
        }],
    }
}

/// Settle the paint and the DOM events it queued: the focus an ask sets is
/// queued as a DOM event, so the field's own `focusin` runs on the poll after
/// it — and a key routed before that would race it.
fn settle(fixture: &mut Fixture) {
    fixture.poll_until_idle();
    fixture.poll_until_idle();
}

/// Route one keydown against the carried frame, outside the paint.
fn press(fixture: &mut Fixture, frame: &GuiSettingsFrame, name: &str) -> KeyOutcome {
    let state = fixture.state.clone();
    let frame = frame.clone();
    let key = key(name);
    let outcome = fixture
        .doc
        .vdom
        .in_runtime(move || route_settings_key(&key, &frame, &state, KeyTarget::None));
    fixture.poll_until_idle();
    outcome
}

/// Contract (spec `gui-settings-screen`, the Services setup wells): the wells
/// paint at all times, so they must not take the keyboard when the section
/// opens — entering Services leaves every screen key with the router, and a
/// movement key walks the sidebar (PR 1091 review, 2026-12-03).
#[test]
fn entering_services_with_no_form_opened_leaves_the_screens_keys_with_the_router() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let mut carried = services_card_frame(
        vec![emby_not_configured()],
        snapcast("Not configured", None),
    );
    carried.sections = slots(&[GuiSettingsSection::Services, GuiSettingsSection::Playback]);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    assert_eq!(
        fixture
            .doc
            .inner()
            .query_selector_all("[data-settings-setup]")
            .expect("the selector is valid")
            .len(),
        2,
        "the Emby and Snapcast setup wells paint"
    );

    assert!(
        fixture.state.ui.peek().text_field.is_none(),
        "no always-visible well arms a text-field hold on mount"
    );
    assert!(
        !a_field_holds_the_dom_focus(&fixture),
        "no setup field takes the DOM focus on mount"
    );

    let outcome = press(&mut fixture, &carried, "ArrowDown");

    assert_eq!(
        outcome,
        KeyOutcome::Handled,
        "the movement key is the screen's, not the field's"
    );
    assert_eq!(
        fixture.state.ui.peek().sidebar_cursor,
        1,
        "the sidebar cursor moved"
    );
}

/// Contract (spec `gui-settings-screen`, the Services setup wells, PR 1091
/// review 2026-12-03): Esc in a setup field cancels the form *and* hands the
/// keyboard back — the hold and the field's DOM focus are one fact, so both
/// drop with the Esc — and a second press on that field asks again and types.
/// The second press's ask rides the field's own focus handler; the test drives
/// its state side (`ask_settings_field`), because a headless document cannot
/// dispatch a DOM focus event. That a real click on a focused field fires the
/// handler needs the live window.
#[test]
fn esc_in_a_setup_field_gives_the_keyboard_back() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let mut carried = services_frame(snapcast("Not configured", None));
    carried.sections = slots(&[GuiSettingsSection::Services, GuiSettingsSection::Playback]);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || {
        state.ask_settings_field(SettingsForm::SnapcastSetup, "snapcastHost");
    });
    settle(&mut fixture);
    assert_eq!(
        fixture.state.ui.peek().text_field,
        Some(SettingsForm::SnapcastSetup),
        "the setup field holds the keyboard"
    );
    assert!(
        a_field_holds_the_dom_focus(&fixture),
        "the asked-for field takes the DOM focus"
    );

    let outcome = press(&mut fixture, &carried, "Escape");

    assert_eq!(outcome, KeyOutcome::Handled, "the field's Esc cancels");
    assert!(
        fixture.state.ui.peek().text_field.is_none(),
        "the hold drops with the cancel"
    );
    assert!(
        !a_field_holds_the_dom_focus(&fixture),
        "the field gives the DOM focus back"
    );
    assert_eq!(
        press(&mut fixture, &carried, "ArrowDown"),
        KeyOutcome::Handled,
        "a later movement key reaches the screen"
    );
    assert_eq!(
        fixture.state.ui.peek().sidebar_cursor,
        1,
        "and walks the sidebar"
    );

    // The second press's state side: the field's own focus asks again.
    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || {
        state.ask_settings_field(SettingsForm::SnapcastSetup, "snapcastHost");
    });
    settle(&mut fixture);

    assert_eq!(
        press(&mut fixture, &carried, "a"),
        KeyOutcome::Text,
        "a second press on the field types instead of the screen's keys"
    );
}

/// Contract (spec `gui-settings-screen` *keyboard reachability*): Enter on a
/// setup well's field entry puts the keyboard in that field — the keyboard's
/// way into an always-visible well, which mounts with no hold (PR 1091 review,
/// 2026-12-03).
#[test]
fn enter_on_a_services_field_entry_focuses_that_field() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = services_card_frame(
        vec![emby_not_configured()],
        snapcast("Not configured", None),
    );
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let state = fixture.state.clone();
    fixture
        .doc
        .vdom
        .in_runtime(move || state.switch_settings_pane());
    fixture.poll_until_idle();

    let outcome = press(&mut fixture, &carried, "Enter");
    settle(&mut fixture);

    assert_eq!(outcome, KeyOutcome::Handled, "the entry's Enter acts");
    assert!(
        fixture.settings_commands().is_empty(),
        "a field entry asks for the field and sends no command"
    );
    assert_eq!(
        fixture.state.ui.peek().text_field,
        Some(SettingsForm::EmbySetup),
        "the hold arms with the act"
    );
    let dom = fixture.doc.inner();
    let first = dom
        .query_selector("[data-settings-field=\"serverUrl\"]")
        .expect("the selector is valid")
        .expect("the Emby server URL field paints");
    assert_eq!(
        dom.get_focussed_node_id(),
        Some(first),
        "the field the entry names holds the DOM focus"
    );
}

/// Contract (spec `gui-settings-screen` *keyboard reachability*, task 9's
/// visible fields): the Services cursor walks the Snapcast setup well's
/// fields, and Enter on one puts the keyboard in it, so a keyboard user
/// reaches the Snapcast host field an always-visible well paints (PR 1091
/// review, 2026-12-03).
#[test]
fn the_keyboard_reaches_the_snapcast_host_field() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = services_frame(snapcast("Not configured", None));
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let state = fixture.state.clone();
    fixture
        .doc
        .vdom
        .in_runtime(move || state.switch_settings_pane());
    fixture.poll_until_idle();

    assert_eq!(
        press(&mut fixture, &carried, "ArrowDown"),
        KeyOutcome::Handled,
        "the cursor walks to the port field"
    );
    assert_eq!(
        press(&mut fixture, &carried, "ArrowUp"),
        KeyOutcome::Handled,
        "and back to the host field"
    );
    assert_eq!(
        press(&mut fixture, &carried, "Enter"),
        KeyOutcome::Handled,
        "the field's Enter asks for it"
    );
    settle(&mut fixture);

    assert!(
        fixture.settings_commands().is_empty(),
        "asking for a field sends no command"
    );
    assert_eq!(
        fixture.state.ui.peek().text_field,
        Some(SettingsForm::SnapcastSetup),
        "the Snapcast hold arms with the act"
    );
    let dom = fixture.doc.inner();
    let host = dom
        .query_selector("[data-settings-field=\"snapcastHost\"]")
        .expect("the selector is valid")
        .expect("the Snapcast host field paints");
    assert_eq!(
        dom.get_focussed_node_id(),
        Some(host),
        "the Snapcast host field holds the DOM focus"
    );
}

/// The `data-settings-entry` ids on every painted control, in paint order.
fn painted_entry_ids(fixture: &Fixture) -> Vec<String> {
    let dom = fixture.doc.inner();
    let Ok(nodes) = dom.query_selector_all("[data-settings-entry]") else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr("data-settings-entry".into()))
                .map(str::to_owned)
        })
        .collect()
}

/// A Feeds card: the Manage feeds action at its head's end and no well.
fn feeds_card() -> GuiSettingsService {
    GuiSettingsService {
        entry: GuiServiceEntry::Feeds,
        name: "Feeds".to_owned(),
        state: "Ready".to_owned(),
        context: "3 subscriptions".to_owned(),
        actions: vec![GuiServiceAction {
            intent: GuiServiceActionIntent::ManageFeeds,
            label: "Manage feeds".to_owned(),
        }],
    }
}

/// Contract (PR 1091 review, the Services keyboard path): the content cursor
/// visits exactly the controls the card paints — each well's fields, then its
/// footer's four buttons, and Feeds' one head action — in paint order, so no
/// invisible Service action stays a cursor stop and no painted control is
/// unreachable.
#[test]
fn the_services_cursor_visits_exactly_the_painted_controls_in_paint_order() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = services_card_frame(
        vec![emby_not_configured(), feeds_card()],
        snapcast("Ready", Some("music.local")),
    );
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    let painted = painted_entry_ids(&fixture);
    let entries: Vec<String> = settings_entries(&carried.content, &[])
        .iter()
        .map(entry_id_string)
        .collect();

    assert_eq!(
        painted, entries,
        "the cursor's stops are the painted controls, in paint order"
    );
    assert_eq!(
        painted.len(),
        21,
        "Emby's three fields and four buttons, Feeds' one action, and Snapcast's \
         two Snapclient fields under the Pulse player, its player and mixer picks, \
         five setup fields (host, port, and the three TLS paths, add-snapcast-wss), \
         and four buttons"
    );
}

/// Whether the painted mixer pick carries the control cursor face.
fn the_mixer_pick_paints_the_cursor_face(fixture: &Fixture) -> bool {
    fixture
        .doc
        .inner()
        .query_selector_all("[data-settings-field=\"snapclientMixer\"][data-control-cursor]")
        .expect("the selector is valid")
        .len()
        == 1
}

/// Walk the content cursor from the well's first Snapclient field to the
/// mixer pick: the host, the port, and the player pick come before it under the
/// Pulse player this frame carries.
fn walk_to_the_mixer_pick(fixture: &mut Fixture, frame: &GuiSettingsFrame) {
    for _ in 0..3 {
        assert_eq!(
            press(fixture, frame, "ArrowDown"),
            KeyOutcome::Handled,
            "the cursor walks the well's fields"
        );
    }
}

/// Contract (change `snapclient-local-options`): the mixer pick is a content
/// cursor stop, so it paints the cursor face the well's text fields paint
/// while the content cursor rests on it, and none while it rests elsewhere.
#[test]
fn the_mixer_pick_paints_the_cursor_face_when_the_cursor_rests_on_it() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = services_frame(snapcast("Ready", Some("music.local")));
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let state = fixture.state.clone();
    fixture
        .doc
        .vdom
        .in_runtime(move || state.switch_settings_pane());
    fixture.poll_until_idle();

    assert!(
        !the_mixer_pick_paints_the_cursor_face(&fixture),
        "the cursor starts on the well's first field"
    );

    walk_to_the_mixer_pick(&mut fixture, &carried);

    assert!(
        the_mixer_pick_paints_the_cursor_face(&fixture),
        "the mixer pick paints the cursor face"
    );
}

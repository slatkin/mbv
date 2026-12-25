//! Headless tests of the Settings screen's window-content logic (D16): the
//! contracts of `rows.test.ts`, `keys.test.ts`, `feeds.test.ts`, and
//! `playlists.test.ts` under `lib/settings/`, plus the pick-menu key
//! contracts of `SettingsPickButton.test.ts`. The harness builds a
//! `DioxusDocument` whose root creates the store and runs each scenario in
//! one effect over a mock core link, so no test opens a window or sleeps,
//! and no IPC runs. The asserted commands are the neutral shapes the core
//! thread receives.

use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::PanelConfig;

use crate::bridge::frame::settings::rows::{GuiSettingChoice, GuiSettingRow, GuiSettingRowKind};
use crate::bridge::frame::settings::{
    GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection, GuiSettingsSectionSlot,
};
use crate::bridge::keys::{DomKey, DomModifiers, KeyTarget};
use crate::core_thread::CoreInput;
use crate::window::app::views::MiniView;
use crate::window::channel::CoreLink;
use crate::window::pin::host::PinAvailability;
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::sections::Sections;
use crate::window::settings::pin::PinnedSettings;
use crate::window::settings::state::SettingsState;

mod feeds;
mod fill;
mod keys;
mod library_icons;
mod opds;
mod pin;
mod rows;
mod services;

/// The facts one scenario recorded, in its run order.
type Facts = Arc<Mutex<Vec<String>>>;

/// One scenario the harness runs against the built store.
type Scenario = Rc<dyn Fn(&SettingsState, &Facts)>;

/// The pinned context a scenario starts from: the pin view, the startup
/// `[panel]` config the sections carry, and the host the launch provides.
#[derive(Clone)]
struct PinnedFixture {
    view: PinnedView,
    panel: PanelConfig,
    host: Rc<PinAvailability>,
}

/// What the harness builds the store from: the core channel, the recorder, the
/// scenario, and the pinned context when the scenario needs one.
#[derive(Clone)]
struct Fixture {
    tx: mpsc::Sender<CoreInput>,
    facts: Facts,
    scenario: Scenario,
    pinned: Option<PinnedFixture>,
}

/// The root: creates the store once and runs the scenario in one effect.
fn harness(fixture: Fixture) -> Element {
    let Fixture {
        tx,
        facts,
        scenario,
        pinned,
    } = fixture;
    let state = use_hook(move || build_store(tx, pinned));
    use_effect(move || {
        scenario(&state, &facts);
    });
    rsx! {
        div { "settings-harness" }
    }
}

/// The store the harness mounts: the plain store, or the store with the
/// pinned context attached (design D9) over a fresh pin signal and sections.
fn build_store(tx: mpsc::Sender<CoreInput>, pinned: Option<PinnedFixture>) -> SettingsState {
    let state = SettingsState::new(CoreLink::new(tx));
    let Some(pinned) = pinned else {
        return state;
    };
    let pin = Signal::new(PinState::Pinned {
        view: pinned.view,
        pick: MiniView::Queue,
    });
    let sections = Sections::with_panel_config(pinned.panel);
    state.with_pin(PinnedSettings::new(pin, sections, Some(pinned.host)))
}

/// Run one scenario against a fresh store and return the facts it recorded
/// and the commands the core link received. Bounded by construction: the
/// effect runs once and the poll loop stops when the document goes idle.
fn run(
    scenario: impl Fn(&SettingsState, &Facts) + 'static,
) -> (Vec<String>, mpsc::Receiver<CoreInput>) {
    run_with(None, scenario)
}

/// [`run`] over a store with the pinned context attached.
fn run_pinned(
    pinned: PinnedFixture,
    scenario: impl Fn(&SettingsState, &Facts) + 'static,
) -> (Vec<String>, mpsc::Receiver<CoreInput>) {
    run_with(Some(pinned), scenario)
}

fn run_with(
    pinned: Option<PinnedFixture>,
    scenario: impl Fn(&SettingsState, &Facts) + 'static,
) -> (Vec<String>, mpsc::Receiver<CoreInput>) {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let facts: Facts = Arc::new(Mutex::new(Vec::new()));
    let fixture = Fixture {
        tx,
        facts: Arc::clone(&facts),
        scenario: Rc::new(move |state: &SettingsState, recorded: &Facts| {
            scenario(state, recorded);
        }),
        pinned,
    };
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(harness, fixture),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let recorded = facts.lock().expect("facts").clone();
    (recorded, rx)
}

/// Poll the document until its effects have run and their re-renders landed.
fn poll_until_idle(doc: &mut DioxusDocument) {
    for _ in 0..8 {
        if !doc.poll(None) {
            return;
        }
    }
    panic!("document did not become idle");
}

/// The Settings commands the scenario sent, as the core thread receives them.
fn settings_commands(rx: &mpsc::Receiver<CoreInput>) -> Vec<crate::gui_core::GuiSettingsCommand> {
    let mut commands = Vec::new();
    while let Ok(input) = rx.try_recv() {
        if let CoreInput::Settings(command) = input {
            commands.push(command);
        }
    }
    commands
}

/// One keydown as the DOM names it.
fn dom(value: &str) -> DomKey {
    DomKey {
        key: value.to_owned(),
        code: String::new(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers {
            shift_key: false,
            ctrl_key: false,
            alt_key: false,
        },
    }
}

/// One keydown with Shift held, as the DOM names it.
fn dom_shifted(value: &str) -> DomKey {
    let mut key = dom(value);
    key.modifiers.shift_key = true;
    key
}

/// Route one keydown against the frame and record the outcome.
fn press(state: &SettingsState, facts: &Facts, name: &str, value: &str, frame: &GuiSettingsFrame) {
    press_key(state, facts, name, &dom(value), frame);
}

/// Route one prepared keydown against the frame and record the outcome.
fn press_key(
    state: &SettingsState,
    facts: &Facts,
    name: &str,
    key: &DomKey,
    frame: &GuiSettingsFrame,
) {
    let outcome = super::keys::route_settings_key(key, frame, state, KeyTarget::None);
    facts
        .lock()
        .expect("facts")
        .push(format!("{name}={outcome:?}"));
}

/// A settings frame over `section` with the sidebar's full section list and
/// the carried content. Every listed section is enabled: only a test of the
/// disabled row builds its slot apart.
fn frame(
    section: GuiSettingsSection,
    sections: &[GuiSettingsSection],
    content: GuiSettingsContent,
) -> GuiSettingsFrame {
    GuiSettingsFrame {
        section,
        sections: sections
            .iter()
            .copied()
            .map(|section| GuiSettingsSectionSlot {
                section,
                parent: crate::gui_core::GuiSettingsSection::from(section)
                    .parent_section()
                    .map(GuiSettingsSection::from),
            })
            .collect(),
        content,
    }
}

/// A toggle row as the frame carries one.
fn toggle_row(key: &str, label: &str, flag: bool) -> GuiSettingRow {
    GuiSettingRow {
        key: key.to_owned(),
        label: label.to_owned(),
        kind: GuiSettingRowKind::Toggle,
        value: if flag { "on" } else { "off" }.to_owned(),
        flag: Some(flag),
        choices: None,
        choices_kind: None,
        values: None,
    }
}

/// One choice of a choice-list row.
fn choice(id: &str, label: &str, selected: bool) -> GuiSettingChoice {
    GuiSettingChoice {
        id: id.to_owned(),
        label: label.to_owned(),
        selected,
    }
}

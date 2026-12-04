//! Headless tests of the Services section's Snapcast card (spec
//! `gui-settings-screen`, `add-snapcast-service`, the Sources pane's visible
//! fields): the card the Snapcast content projects while it is Not configured
//! and while it is Ready, the always-visible setup fields over the committed
//! values, and the command each of the form's four actions sends. The card is
//! data (design D2), so these tests read the data the card is built from and
//! press the same buttons its painted controls report; the screen's own paint
//! of that data is the card level's work. No test opens a window, types into
//! a field, or waits.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use dioxus_native::prelude::dioxus_vdom::AttributeValue;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::Mixer;

use super::snapcast::snapcast_card;
use crate::bridge::frame::settings::services::{GuiSettingsService, GuiSettingsSetup};
use crate::bridge::frame::settings::services::{GuiSettingsSnapcast, GuiSettingsSnapcastSetup};
use crate::bridge::frame::settings::{
    GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection, GuiSettingsSectionSlot,
};
use crate::core_thread::CoreInput;
use crate::gui_core::{GuiSettingsCommand, SnapcastSettingsCommand};
use crate::window::channel::CoreLink;
use crate::window::components::popup::menu::entry::MenuFlag;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCardBlock, SettingsCardData, SettingsCardTrail, SettingsRowPick,
    SettingsWellBlock, SettingsWellData, SettingsWellField, SettingsWellValue,
};
use crate::window::sections::SectionRef;
use crate::window::settings::state::{SettingsForm, SettingsState};
use crate::window::test_fixture::poll_until_idle;

/// The built card and the store it reads, as the root hands them over.
type Built = Rc<RefCell<Option<(SettingsCardData, SettingsState)>>>;

#[derive(Clone)]
struct CardProps {
    sender: Sender<CoreInput>,
    snapcast: GuiSettingsSnapcast,
    built: Built,
}

/// The root: it builds the store and the card in its own scope, where the
/// callbacks find their owner, and hands both to the test. The card's buttons
/// send their commands straight through the store's link, as the pane's own
/// footer does.
fn card_root(props: CardProps) -> Element {
    let CardProps {
        sender,
        snapcast,
        built,
    } = props;
    let state = use_hook(|| SettingsState::new(CoreLink::new(sender)));
    let frame = SectionRef::new(services_frame(snapcast));
    let data = snapcast_card(&state, &frame, None);
    built.borrow_mut().replace((data, state));
    rsx! {}
}

struct Fixture {
    /// The document that owns the runtime the callbacks belong to; it lives as
    /// long as the fixture, and its renders hand over the rebuilt card.
    doc: DioxusDocument,
    receiver: Receiver<CoreInput>,
    data: SettingsCardData,
    /// The store the card's callbacks read and write; its clones share the
    /// storage, so the card's callbacks mutate this one.
    state: SettingsState,
    /// The card and the store the root built last.
    built: Built,
}

impl Fixture {
    fn new(snapcast: GuiSettingsSnapcast) -> Self {
        let (sender, receiver) = channel();
        let built = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                card_root,
                CardProps {
                    sender,
                    snapcast,
                    built: Rc::clone(&built),
                },
            ),
            DocumentConfig::default(),
        );
        doc.initial_build();
        let (data, state) = built
            .borrow()
            .as_ref()
            .expect("the root built the card")
            .clone();
        Self {
            doc,
            receiver,
            data,
            state,
            built,
        }
    }

    /// The card the root built.
    fn card(&self) -> &SettingsCardData {
        &self.data
    }

    /// The card the root builds again after a press wrote the store: the
    /// pending render lands, and the rebuilt card replaces the one it built
    /// first.
    fn rebuilt_card(&mut self) -> SettingsCardData {
        poll_until_idle(&mut self.doc);
        self.built
            .borrow()
            .as_ref()
            .map(|(data, _)| data.clone())
            .expect("the root built the card again")
    }

    /// The Settings commands the core link received, in send order.
    fn commands(&mut self) -> Vec<GuiSettingsCommand> {
        self.receiver
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::Settings(command) => Some(command),
                _ => None,
            })
            .collect()
    }
}

/// A Services frame whose Snapcast card is the one the test builds: the card
/// reads its facts off the shown frame, as the pane hands it over.
fn services_frame(snapcast: GuiSettingsSnapcast) -> GuiSettingsFrame {
    GuiSettingsFrame {
        section: GuiSettingsSection::Services,
        sections: vec![GuiSettingsSectionSlot {
            section: GuiSettingsSection::Services,
            enabled: true,
        }],
        content: GuiSettingsContent::Services {
            services: Vec::<GuiSettingsService>::new(),
            emby_setup: GuiSettingsSetup::default(),
            audiobookshelf_setup: GuiSettingsSetup::default(),
            snapcast: Box::new(snapcast),
        },
    }
}

/// A Snapcast projection that has no saved setup.
fn not_configured() -> GuiSettingsSnapcast {
    GuiSettingsSnapcast {
        state: "Not configured".to_owned(),
        host: None,
        port: None,
        play_here: false,
        snapclient_host: None,
        snapclient_port: None,
        snapclient_mixer: None,
        snapclient_soundcard: None,
        snapclient_latency_ms: None,
        setup: GuiSettingsSnapcastSetup::default(),
    }
}

/// A Snapcast projection with a saved setup whose form carries its committed
/// values and whose Snapclient overrides are unset, so its fields are empty
/// and name the values they default to.
fn ready() -> GuiSettingsSnapcast {
    GuiSettingsSnapcast {
        state: "Ready".to_owned(),
        host: Some("music.local".to_owned()),
        port: Some(1780),
        play_here: false,
        snapclient_host: None,
        snapclient_port: None,
        snapclient_mixer: None,
        snapclient_soundcard: None,
        snapclient_latency_ms: None,
        setup: GuiSettingsSnapcastSetup {
            host: "music.local".to_owned(),
            port: "1780".to_owned(),
            ..GuiSettingsSnapcastSetup::default()
        },
    }
}

/// A configured Snapcast projection whose saved Snapclient mixer is `mixer`.
fn saved_mixer(mixer: Option<Mixer>) -> GuiSettingsSnapcast {
    GuiSettingsSnapcast {
        snapclient_mixer: mixer,
        ..ready()
    }
}

/// The mixer choice the Snapclient preferences well paints.
fn mixer_pick(data: &SettingsCardData) -> &SettingsRowPick {
    well_blocks(data)
        .into_iter()
        .find_map(|block| match block {
            SettingsWellBlock::Choice(choice) if choice.pick.setting == "snapclientMixer" => {
                Some(&choice.pick)
            }
            _ => None,
        })
        .expect("the preferences well paints the mixer choice")
}

/// The labels of the mixer menu's entries, in paint order.
fn mixer_labels(pick: &SettingsRowPick) -> Vec<&str> {
    pick.entries
        .iter()
        .map(|entry| entry.label.as_str())
        .collect()
}

/// The labels of the mixer menu's entries the saved mixer marks.
fn mixer_chosen(pick: &SettingsRowPick) -> Vec<&str> {
    pick.entries
        .iter()
        .filter(|entry| entry.flags.contains(&MenuFlag::Chosen))
        .map(|entry| entry.label.as_str())
        .collect()
}

/// The state badge the card's heading paints.
fn badge(data: &SettingsCardData) -> String {
    match data.trail.clone() {
        Some(SettingsCardTrail::State(state)) => state.label,
        _ => panic!("the Snapcast card paints its state badge"),
    }
}

/// The read-only values the card paints, `None` while Snapcast is Not
/// configured.
fn values(data: &SettingsCardData) -> Vec<&SettingsWellValue> {
    well_blocks(data)
        .into_iter()
        .filter_map(|block| match block {
            SettingsWellBlock::Value(value) => Some(value),
            _ => None,
        })
        .collect()
}

/// Every block of the card's wells, a field grid's own blocks included.
fn well_blocks(data: &SettingsCardData) -> Vec<&SettingsWellBlock> {
    fn walk<'a>(blocks: &'a [SettingsWellBlock], out: &mut Vec<&'a SettingsWellBlock>) {
        for block in blocks {
            out.push(block);
            if let SettingsWellBlock::Grid(inner) = block {
                walk(inner, out);
            }
        }
    }
    let mut out = Vec::new();
    for block in &data.body {
        if let SettingsCardBlock::Well(well) = block {
            walk(&well.blocks, &mut out);
        }
    }
    out
}

/// The action buttons the card's footer paints, in paint order.
fn actions(data: &SettingsCardData) -> Vec<&SettingsActionData> {
    data.body
        .iter()
        .find_map(|block| match block {
            SettingsCardBlock::Footer(actions) => Some(actions.iter().collect()),
            _ => None,
        })
        .expect("the card paints its footer actions")
}

/// The fields the card's wells paint, in paint order.
fn fields(data: &SettingsCardData) -> Vec<&SettingsWellField> {
    well_blocks(data)
        .into_iter()
        .filter_map(|block| match block {
            SettingsWellBlock::Field(field) => Some(field),
            _ => None,
        })
        .collect()
}

/// The field names the card's wells paint, in paint order.
fn field_names(data: &SettingsCardData) -> Vec<String> {
    fields(data)
        .into_iter()
        .filter_map(|field| {
            field.input_attrs.iter().find_map(|attr| match &attr.value {
                AttributeValue::Text(name) if attr.name == "data-settings-field" => {
                    Some(name.clone())
                }
                _ => None,
            })
        })
        .collect()
}

/// The field the card's wells paint at `name`.
fn field<'a>(data: &'a SettingsCardData, name: &str) -> &'a SettingsWellField {
    fields(data)
        .into_iter()
        .find(|field| {
            field.input_attrs.iter().any(|attr| {
                attr.name == "data-settings-field"
                    && matches!(&attr.value, AttributeValue::Text(text) if text == name)
            })
        })
        .expect("the card paints the named field")
}

/// The action the card's footer paints at `label`.
fn action<'a>(data: &'a SettingsCardData, label: &str) -> &'a SettingsActionData {
    actions(data)
        .into_iter()
        .find(|action| action.label == label)
        .expect("the card paints the named action")
}

/// The notice the card's wells paint at `name`, or `None`.
fn notice(data: &SettingsCardData, name: &str) -> Option<String> {
    well_blocks(data).into_iter().find_map(|block| match block {
        SettingsWellBlock::Notice(text) => text
            .attrs
            .iter()
            .any(|attr| attr.name == name)
            .then(|| text.text.clone()),
        _ => None,
    })
}

/// The footer's label-and-disabled pairs, the dirty and saved gates the paint
/// carries.
fn footer(data: &SettingsCardData) -> Vec<(&str, bool)> {
    actions(data)
        .into_iter()
        .map(|action| (action.label.as_str(), action.disabled))
        .collect()
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*, the Sources pane's visible fields): Not configured shows
/// the state, the empty setup fields over no saved setup, and no play-here
/// setting or Snapclient field, which need a saved setup. No value is saved,
/// so the form's Test and Clear grey out.
#[test]
fn the_not_configured_card_shows_its_state_and_empty_setup_fields() {
    let fixture = Fixture::new(not_configured());
    let data = fixture.card();

    assert_eq!(data.title.as_deref(), Some("Snapcast"));
    assert_eq!(badge(data), "Not configured");
    assert!(values(data).is_empty(), "no Snapclient field paints");
    assert_eq!(
        field_names(data),
        ["snapcastHost", "snapcastPort"],
        "the setup fields always paint"
    );
    assert_eq!(field(data, "snapcastHost").value, "");
    assert_eq!(field(data, "snapcastPort").value, "");
    assert_eq!(
        footer(data),
        [
            ("Save", true),
            ("Cancel", true),
            ("Test", true),
            ("Clear", true)
        ],
        "nothing is saved and the empty form is not dirty"
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*, the Sources pane's visible fields): Ready shows the saved
/// setup's values in the setup fields and the Snapclient host and port, whose
/// empty fields name the values they default to. The form matches the
/// committed setup, so Save and Cancel grey out, and a setup is saved, so
/// Test and Clear act.
#[test]
fn the_ready_card_shows_the_saved_values_in_its_fields() {
    let fixture = Fixture::new(ready());
    let data = fixture.card();

    assert_eq!(badge(data), "Ready");
    assert_eq!(
        field(data, "snapcastHost").value,
        "music.local",
        "the setup field shows the saved host"
    );
    assert_eq!(field(data, "snapcastPort").value, "1780");
    assert_eq!(
        field(data, "snapclientHost").placeholder,
        Some("music.local (default)".to_owned()),
        "the empty Snapclient host names the Snapcast host it defaults to"
    );
    assert_eq!(
        field(data, "snapclientPort").placeholder.as_deref(),
        Some("1704 (default)"),
        "the empty port names the port it defaults to"
    );
    assert_eq!(field(data, "snapclientHost").value, "");
    assert_eq!(field(data, "snapclientPort").value, "");
    assert_eq!(
        field(data, "snapclientSoundcard").placeholder.as_deref(),
        Some("Default device"),
        "the empty soundcard names the device it defaults to"
    );
    assert_eq!(
        field(data, "snapclientLatency").placeholder.as_deref(),
        Some("Default latency (ms)"),
        "the empty latency names the latency it defaults to"
    );
    assert_eq!(field(data, "snapclientSoundcard").value, "");
    assert_eq!(field(data, "snapclientLatency").value, "");
    assert_eq!(
        footer(data),
        [
            ("Save", true),
            ("Cancel", true),
            ("Test", false),
            ("Clear", false),
        ],
        "the form matches the saved setup and a setup is saved"
    );
}

/// Contract (the Sources pane's dirty rule): a form whose fields differ from
/// the committed setup enables Save and Cancel, and a form's Save submits it.
#[test]
fn a_dirty_form_enables_save_and_cancel_and_save_submits() {
    let mut dirty = ready();
    dirty.setup.host = "new.local".to_owned();
    let mut fixture = Fixture::new(dirty);
    let data = fixture.card();

    assert_eq!(
        footer(data),
        [
            ("Save", false),
            ("Cancel", false),
            ("Test", false),
            ("Clear", false),
        ]
    );

    action(data, "Save").onpress.expect("Save acts").call(());

    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::Submit
        )],
        "the form's submit starts the validation"
    );
}

/// Contract (the Sources pane's form actions): Cancel reverts the form, Test
/// checks the typed values without a save, and Clear empties the form and
/// raises the removal confirmation.
#[test]
fn cancel_test_and_clear_send_their_commands() {
    let mut fixture = Fixture::new(ready());
    let data = fixture.card();

    action(data, "Cancel")
        .onpress
        .expect("Cancel acts")
        .call(());
    action(data, "Test").onpress.expect("Test acts").call(());
    action(data, "Clear").onpress.expect("Clear acts").call(());

    assert_eq!(
        fixture.commands(),
        [
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::CancelSetup),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::Test {
                host: "music.local".to_owned(),
                port: "1780".to_owned(),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SetupForm {
                host: String::new(),
                port: String::new(),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::Remove),
        ]
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast play-here
/// settings*, change `snapclient-local-options`): each Snapclient field saves
/// its own value at once, and an empty port or latency clears the override so
/// the default applies.
#[test]
fn the_snapclient_fields_send_their_saved_values() {
    let mut fixture = Fixture::new(ready());
    let data = fixture.card().clone();
    let host = field(&data, "snapclientHost").clone();
    let port = field(&data, "snapclientPort").clone();
    let soundcard = field(&data, "snapclientSoundcard").clone();
    let latency = field(&data, "snapclientLatency").clone();

    host.on_input.call("pc.local".to_owned());
    port.on_input.call(String::new());
    soundcard.on_input.call("alsa_output.hdmi".to_owned());
    latency.on_input.call("150".to_owned());
    latency.on_input.call(String::new());

    assert_eq!(
        fixture.commands(),
        [
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientHost {
                host: "pc.local".to_owned(),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientPort { port: None }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientSoundcard {
                soundcard: "alsa_output.hdmi".to_owned(),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientLatency {
                latency_ms: Some(150),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientLatency {
                latency_ms: None,
            }),
        ]
    );
}

/// The card's well that carries the attribute `name` (the marker a well
/// paints for the consumer's query).
fn well_with_attr<'a>(data: &'a SettingsCardData, name: &str) -> &'a SettingsWellData {
    data.body
        .iter()
        .find_map(|block| match block {
            SettingsCardBlock::Well(well) if well.attrs.iter().any(|attr| attr.name == name) => {
                Some(well)
            }
            _ => None,
        })
        .expect("the card paints the named well")
}

/// Contract (spec `gui-settings-screen`, PR 1091 review 2026-12-03): a press
/// into a Snapclient preference field arms the preferences hold, so the
/// field's blur drops it and Enter sends no setup command — the Snapclient
/// fields save each keystroke, so Enter has nothing left to send.
#[test]
fn a_press_into_a_snapclient_field_arms_the_preferences_hold() {
    let mut fixture = Fixture::new(ready());
    let data = fixture.card().clone();
    let content = services_frame(ready()).content;

    field(&data, "snapclientHost")
        .on_focus
        .expect("the field asks for the keyboard")
        .call(());
    assert_eq!(
        fixture.state.ui.peek().text_field,
        Some(SettingsForm::SnapcastPreferences),
        "the press arms the hold for the preferences form, not the setup form"
    );

    well_with_attr(&data, "data-settings-snapcast-preferences")
        .on_focus_out
        .expect("the well drops the hold")
        .call(());
    assert_eq!(
        fixture.state.ui.peek().text_field,
        None,
        "the well's blur matches the armed hold and drops it"
    );

    fixture.state.submit_settings_form(&content);
    assert_eq!(
        fixture.commands(),
        [],
        "Enter in a Snapclient field sends no setup command"
    );
}

/// Contract (the Sources pane's form notices): the attempt's error lands in
/// the form's alert line, and the Test answer's success lands in its own line.
#[test]
fn the_form_paints_its_error_and_its_success() {
    let mut failed = ready();
    failed.setup.error = "Connection refused".to_owned();
    let fixture = Fixture::new(failed);
    assert_eq!(
        notice(fixture.card(), "data-settings-setup-error").as_deref(),
        Some("Connection refused"),
    );

    let mut checked = ready();
    checked.setup.success = "Snapcast setup checks out".to_owned();
    let fixture = Fixture::new(checked);
    assert_eq!(
        notice(fixture.card(), "data-settings-setup-success").as_deref(),
        Some("Snapcast setup checks out"),
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*): the setup form paints the values it carries while its
/// validation runs, so the typed host and port stay in the fields until the
/// setup completes (user requirement 2026-12-02).
#[test]
fn the_setup_form_paints_the_typed_values_while_it_validates() {
    let fixture = Fixture::new(GuiSettingsSnapcast {
        setup: GuiSettingsSnapcastSetup {
            host: "snapserver.local".to_owned(),
            port: "1780".to_owned(),
            busy: true,
            error: "Validating Snapcast setup…".to_owned(),
            ..GuiSettingsSnapcastSetup::default()
        },
        ..not_configured()
    });
    let data = fixture.card();

    assert_eq!(field(data, "snapcastHost").value, "snapserver.local");
    assert_eq!(field(data, "snapcastPort").value, "1780");
}

/// Contract (change `snapclient-local-options`, spec `snapcast-snapclient` *The
/// Settings screen shows the local snapclient options*): the closed mixer field
/// names the saved mixer, and a setup that saves none shows the default.
#[test]
fn the_closed_mixer_field_names_the_saved_mixer_or_the_default() {
    let saved = Fixture::new(saved_mixer(Some(Mixer::Script)));
    assert_eq!(mixer_pick(saved.card()).value, "script");

    let unset = Fixture::new(ready());
    assert_eq!(
        mixer_pick(unset.card()).value,
        "Default",
        "no saved mixer paints the default the argument falls back to"
    );
}

/// Contract (the same spec requirement): the mixer field's menu offers exactly
/// the four mixer values, with the saved one marked.
#[test]
fn the_mixer_menu_lists_the_four_mixers_and_marks_the_saved_one() {
    let mut fixture = Fixture::new(saved_mixer(Some(Mixer::Hardware)));
    let press = mixer_pick(fixture.card()).onpress;
    fixture.doc.vdom.in_runtime(move || press.call(()));

    let data = fixture.rebuilt_card();
    let pick = mixer_pick(&data);

    assert!(pick.expanded, "the press opens the mixer menu");
    assert_eq!(
        mixer_labels(pick),
        ["software", "hardware", "script", "none"]
    );
    assert_eq!(mixer_chosen(pick), ["hardware"]);
}

/// Contract (change `snapclient-local-options` design D6): a press on a mixer
/// entry sends the Snapclient mixer command that saves it and signals the local
/// Owner.
#[test]
fn choosing_a_mixer_sends_the_mixer_command() {
    let mut fixture = Fixture::new(saved_mixer(Some(Mixer::Hardware)));
    let select = mixer_pick(fixture.card()).on_select;

    select.call(0);

    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::SnapclientMixer {
                mixer: Some(Mixer::Software),
            }
        )],
    );
}

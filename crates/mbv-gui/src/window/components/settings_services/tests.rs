//! Headless tests of the Services section's Snapcast card (spec
//! `gui-settings-screen`, `add-snapcast-service`): the card the Snapcast
//! content projects while it is Not configured and while it is Ready, and the
//! command each of its controls sends. The card is data (design D2), so these
//! tests read the data the card is built from and press the same entry ids its
//! painted controls report; the screen's own paint of that data is the card
//! level's work. No test opens a window, types into a field, or waits.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use dioxus_native::prelude::dioxus_vdom::AttributeValue;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::snapcast_card;
use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::services::{GuiSettingsSnapcast, GuiSettingsSnapcastSetup};
use crate::core_thread::CoreInput;
use crate::gui_core::GuiSettingsCommand;
use crate::window::channel::CoreLink;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCardBlock, SettingsCardData, SettingsCardTrail, SettingsInk,
    SettingsRowSlot, SettingsRowSwitch, SettingsWellBlock, SettingsWellField,
};
use crate::window::settings::entries::settings_entries;
use crate::window::settings::state::SettingsState;

/// The built card and the press its controls call, as the root hands them over.
type Built = Rc<RefCell<Option<(SettingsCardData, Callback<String>)>>>;

#[derive(Clone)]
struct CardProps {
    sender: Sender<CoreInput>,
    snapcast: GuiSettingsSnapcast,
    built: Built,
}

/// The root: it builds the store and the card in its own scope, where the
/// callbacks find their owner, and hands both to the test. A control's press
/// resolves through the section's full entry list, as the screen's own press
/// does.
fn card_root(props: CardProps) -> Element {
    let CardProps {
        sender,
        snapcast,
        built,
    } = props;
    let state = use_hook(|| SettingsState::new(CoreLink::new(sender)));
    let content = GuiSettingsContent::Services {
        services: Vec::new(),
        setup: None,
        snapcast: snapcast.clone(),
    };
    let press_content = content.clone();
    let press_state = state.clone();
    let onpress = Callback::new(move |id: String| {
        press_state.press_settings_entry(&settings_entries(&press_content, &[]), &id);
    });
    let data = snapcast_card(&state, &snapcast, &onpress, None);
    built.borrow_mut().replace((data, onpress));
    rsx! {}
}

struct Fixture {
    /// The document that owns the runtime the callbacks belong to; it lives as
    /// long as the fixture.
    _doc: DioxusDocument,
    built: Built,
    receiver: Receiver<CoreInput>,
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
        Self {
            _doc: doc,
            built,
            receiver,
        }
    }

    /// The card the root built.
    fn card(&self) -> SettingsCardData {
        self.built
            .borrow()
            .as_ref()
            .expect("the root built the card")
            .0
            .clone()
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

/// A Snapcast projection that has no saved setup.
fn not_configured() -> GuiSettingsSnapcast {
    GuiSettingsSnapcast {
        state: "Not configured".to_owned(),
        host: None,
        port: None,
        play_here: false,
        snapclient_host: None,
        snapclient_port: None,
        setup: None,
    }
}

/// A Snapcast projection with a saved setup whose Snapclient overrides are
/// unset, so its fields are empty and name their defaults.
fn ready() -> GuiSettingsSnapcast {
    GuiSettingsSnapcast {
        state: "Ready".to_owned(),
        host: Some("music.local".to_owned()),
        port: Some(1780),
        play_here: false,
        snapclient_host: None,
        snapclient_port: None,
        setup: None,
    }
}

/// The state badge the card's heading paints.
fn badge(data: &SettingsCardData) -> String {
    match data.trail.clone() {
        Some(SettingsCardTrail::State(state)) => state.label,
        _ => panic!("the Snapcast card paints its state badge"),
    }
}

/// The play-here switch the card paints, `None` while Snapcast is Not
/// configured.
fn play_here(data: &SettingsCardData) -> Option<&SettingsRowSwitch> {
    data.body.iter().find_map(|block| match block {
        SettingsCardBlock::Row(row) => row.trailing.iter().find_map(|slot| match slot {
            SettingsRowSlot::Switch(switch) => Some(switch),
            _ => None,
        }),
        _ => None,
    })
}

/// The line the card paints at `ink`.
fn notice(data: &SettingsCardData, ink: SettingsInk) -> Option<String> {
    data.body.iter().find_map(|block| match block {
        SettingsCardBlock::Notice(notice) if notice.ink == ink => Some(notice.text.clone()),
        _ => None,
    })
}

/// The action buttons the card paints, in paint order.
fn actions(data: &SettingsCardData) -> Vec<&SettingsActionData> {
    data.body
        .iter()
        .find_map(|block| match block {
            SettingsCardBlock::Actions(actions) => Some(actions.iter().collect()),
            _ => None,
        })
        .expect("the card paints its actions")
}

/// The fields the card's wells paint, in paint order.
fn fields(data: &SettingsCardData) -> Vec<&SettingsWellField> {
    data.body
        .iter()
        .filter_map(|block| match block {
            SettingsCardBlock::Well(well) => Some(&well.blocks),
            _ => None,
        })
        .flatten()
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

/// The action the card paints at `label`.
fn action<'a>(data: &'a SettingsCardData, label: &str) -> &'a SettingsActionData {
    actions(data)
        .into_iter()
        .find(|action| action.label == label)
        .expect("the card paints the named action")
}

/// The action a well of the card paints at `label`: a form's own button.
fn well_action<'a>(data: &'a SettingsCardData, label: &str) -> &'a SettingsActionData {
    data.body
        .iter()
        .filter_map(|block| match block {
            SettingsCardBlock::Well(well) => Some(&well.blocks),
            _ => None,
        })
        .flatten()
        .filter_map(|block| match block {
            SettingsWellBlock::Actions(actions) => Some(actions.iter()),
            _ => None,
        })
        .flatten()
        .find(|action| action.label == label)
        .expect("the card's well paints the named action")
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*): Not configured shows the state and the one Set up action,
/// and no play-here setting or Snapclient field, which need a saved setup.
#[test]
fn the_not_configured_card_shows_its_state_and_set_up() {
    let fixture = Fixture::new(not_configured());
    let data = fixture.card();

    assert_eq!(data.title.as_deref(), Some("Snapcast"));
    assert_eq!(badge(&data), "Not configured");
    assert!(play_here(&data).is_none(), "no play-here toggle paints");
    assert!(fields(&data).is_empty(), "no Snapclient field paints");
    assert_eq!(
        actions(&data)
            .iter()
            .map(|action| action.label.as_str())
            .collect::<Vec<_>>(),
        ["Set up"]
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast play-here
/// settings*): Ready shows the saved server, the play-here toggle, and the
/// Snapclient host and port, whose empty fields name the values they default
/// to; Remove and Replace are its actions.
#[test]
fn the_ready_card_shows_the_saved_setup_and_its_fields() {
    let fixture = Fixture::new(ready());
    let data = fixture.card();

    assert_eq!(badge(&data), "Ready");
    assert_eq!(
        notice(&data, SettingsInk::Dim).as_deref(),
        Some("Server music.local:1780")
    );
    assert_eq!(
        play_here(&data).map(|switch| switch.checked),
        Some(false),
        "the saved play-here preference paints"
    );
    let host_default = "music.local (default)".to_owned();
    assert_eq!(
        field(&data, "snapclientHost").placeholder,
        Some(host_default),
        "the empty host names the Snapcast host it defaults to"
    );
    assert_eq!(
        field(&data, "snapclientPort").placeholder.as_deref(),
        Some("1704 (default)"),
        "the empty port names the port it defaults to"
    );
    assert_eq!(field(&data, "snapclientHost").value, "");
    assert_eq!(field(&data, "snapclientPort").value, "");
    assert_eq!(
        actions(&data)
            .iter()
            .map(|action| action.label.as_str())
            .collect::<Vec<_>>(),
        ["Remove", "Replace"]
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast play-here
/// settings*): the play-here toggle saves the flipped preference at once, so a
/// saved `true` sends `false` and the core saves it.
#[test]
fn the_play_here_toggle_sends_the_flipped_preference() {
    let mut fixture = Fixture::new(GuiSettingsSnapcast {
        play_here: true,
        ..ready()
    });
    let data = fixture.card();
    let switch = play_here(&data).expect("the ready card paints the toggle");

    switch.onpress.call(());

    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::SnapcastPlayHere { on: false }]
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast play-here
/// settings*): each Snapclient field saves its own value at once, and an empty
/// port clears the override so the default applies.
#[test]
fn the_snapclient_fields_send_their_saved_values() {
    let mut fixture = Fixture::new(ready());
    let data = fixture.card();
    let host = field(&data, "snapclientHost").clone();
    let port = field(&data, "snapclientPort").clone();

    host.on_input.call("pc.local".to_owned());
    port.on_input.call(String::new());

    assert_eq!(
        fixture.commands(),
        [
            GuiSettingsCommand::SnapcastSnapclientHost {
                host: "pc.local".to_owned(),
            },
            GuiSettingsCommand::SnapcastSnapclientPort { port: None },
        ]
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*): Replace opens the setup form over the saved setup, Remove
/// raises the confirmation, and Set up opens the same form with no setup behind
/// it, its port carrying the default control port (user requirement
/// 2026-12-02: the form opens with 1780 prefilled).
#[test]
fn the_snapcast_actions_send_their_commands() {
    let ready_actions = {
        let mut fixture = Fixture::new(ready());
        let data = fixture.card();
        action(&data, "Replace")
            .onpress
            .expect("Replace acts")
            .call(());
        action(&data, "Remove")
            .onpress
            .expect("Remove acts")
            .call(());
        fixture.commands()
    };
    assert_eq!(
        ready_actions,
        [
            GuiSettingsCommand::SnapcastSetupForm {
                host: "music.local".to_owned(),
                port: "1780".to_owned(),
            },
            GuiSettingsCommand::SnapcastRemove,
        ]
    );

    let mut fixture = Fixture::new(not_configured());
    let data = fixture.card();
    action(&data, "Set up")
        .onpress
        .expect("Set up acts")
        .call(());
    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::SnapcastSetupForm {
            host: String::new(),
            port: "1780".to_owned(),
        }]
    );
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast play-here
/// settings*): while its setup form is open the card paints only the form, so
/// the saved server line and the Snapclient preferences do not paint beside
/// the form that still edits them (user requirement 2026-12-02).
#[test]
fn the_open_setup_form_hides_the_saved_setup_and_its_fields() {
    let fixture = Fixture::new(GuiSettingsSnapcast {
        setup: Some(GuiSettingsSnapcastSetup {
            host: "snapserver.local".to_owned(),
            port: "1780".to_owned(),
            busy: false,
            error: String::new(),
        }),
        ..ready()
    });
    let data = fixture.card();

    assert_eq!(
        notice(&data, SettingsInk::Dim),
        None,
        "the saved server line waits for the form to close"
    );
    assert!(play_here(&data).is_none(), "no play-here toggle paints");
    assert_eq!(
        field_names(&data),
        ["snapcastHost", "snapcastPort"],
        "the form's own fields are the only fields that paint"
    );
    assert_eq!(field(&data, "snapcastHost").value, "snapserver.local");
    assert_eq!(field(&data, "snapcastPort").value, "1780");
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*): the form paints the values it carries while its validation
/// runs, so the typed host and port stay in the fields until the setup
/// completes (user requirement 2026-12-02).
#[test]
fn the_setup_form_paints_the_typed_values_while_it_validates() {
    let fixture = Fixture::new(GuiSettingsSnapcast {
        setup: Some(GuiSettingsSnapcastSetup {
            host: "snapserver.local".to_owned(),
            port: "1780".to_owned(),
            busy: true,
            error: "Validating Snapcast setup…".to_owned(),
        }),
        ..not_configured()
    });
    let data = fixture.card();

    assert_eq!(field(&data, "snapcastHost").value, "snapserver.local");
    assert_eq!(field(&data, "snapcastPort").value, "1780");
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast Service
/// and its setup*): the setup form's fields fill its draft and its submit
/// starts the validation, whose progress the form's button shows.
#[test]
fn the_setup_form_sends_its_fields_and_its_submit() {
    let mut fixture = Fixture::new(GuiSettingsSnapcast {
        setup: Some(GuiSettingsSnapcastSetup {
            host: "music.local".to_owned(),
            port: "1780".to_owned(),
            busy: false,
            error: String::new(),
        }),
        ..not_configured()
    });
    let data = fixture.card();
    let host = field(&data, "snapcastHost").clone();
    let port = field(&data, "snapcastPort").clone();

    host.on_input.call("snapserver.local".to_owned());
    port.on_input.call("1780".to_owned());
    well_action(&data, "Set up")
        .onpress
        .expect("the form submits")
        .call(());

    assert_eq!(
        fixture.commands(),
        [
            GuiSettingsCommand::SnapcastSetupForm {
                host: "snapserver.local".to_owned(),
                port: "1780".to_owned(),
            },
            GuiSettingsCommand::SnapcastSetupForm {
                host: "music.local".to_owned(),
                port: "1780".to_owned(),
            },
            GuiSettingsCommand::SnapcastSubmit,
        ]
    );
}

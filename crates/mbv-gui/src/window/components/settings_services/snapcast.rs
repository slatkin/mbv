//! The Snapcast Service's card in the Services section (spec
//! `gui-settings-screen`, `add-snapcast-service`): its state, its Snapclient
//! fields, its always-visible setup form, and the form's four footer actions.
//! The card is SETTINGS ROW data built here, while the parent owns the pane
//! and the other three Services.
//!
//! Every field and every footer button is a content entry, in paint order
//! (`settings::entries` walks the same lists), and Enter on a field puts the
//! keyboard in it — the keyboard's way into a well the card always paints.

use dioxus_native::prelude::*;
use mbv_config::Mixer;

use crate::bridge::frame::settings::GuiSettingsFrame;
use crate::bridge::frame::settings::services::GuiSettingsSnapcast;
use crate::bridge::settings::{GuiSettingsCommand, SnapcastSettingsCommand};
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::settings_row::{
    SettingsCardBlock, SettingsCardData, SettingsCardTrail, SettingsInk, SettingsNotice,
    SettingsRowPick, SettingsWellBlock, SettingsWellChoice, SettingsWellData, SettingsWellField,
};
use crate::window::sections::SectionRef;
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{
    SNAPCAST_PREFERENCE_FIELDS, SNAPCAST_SETUP_FIELDS, SNAPCLIENT_MIXER_FIELD, SetupCard,
    mark_fields,
};
use crate::window::settings::state::{SNAPCLIENT_MIXERS, SettingsForm, SettingsState};

use super::{form_actions, service_state};

/// The Snapcast Service's card (spec `gui-settings-screen`,
/// `add-snapcast-service`), painted after the other Services: its state badge,
/// and — while it is configured — the Snapclient preference fields (the host
/// and port overrides, the soundcard, and the local latency), whose empty
/// fields name the values they default to, and its always-visible setup
/// fields, which carry the saved setup (the Sources pane's visible fields, so
/// no entry button opens a form). Its footer carries the form's four actions.
pub(super) fn snapcast_card(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    cursor_id: Option<&str>,
) -> SettingsCardData {
    let snapcast = frame.content.snapcast();
    let mut body = Vec::new();
    if snapcast.configured() {
        body.push(SettingsCardBlock::Well(snapcast_preferences_well(
            settings, snapcast, cursor_id,
        )));
    }
    body.push(SettingsCardBlock::Well(snapcast_setup_well(
        settings, snapcast, cursor_id,
    )));
    body.push(SettingsCardBlock::Footer(form_actions(
        settings,
        frame,
        SetupCard::Snapcast,
        cursor_id,
    )));
    SettingsCardData {
        title: Some("Snapcast".to_owned()),
        label: Some("Snapcast".to_owned()),
        mark: Some(ServiceMark::Snapcast),
        trail: Some(SettingsCardTrail::State(service_state(&snapcast.state))),
        body,
        attrs: vec![Attribute::new(
            "data-settings-service",
            "snapcast",
            None,
            false,
        )],
        ..SettingsCardData::default()
    }
}

/// The Snapclient preference fields' well (spec `gui-settings-screen`, change
/// `snapclient-local-options`): each field shows its saved value, and its empty
/// state names the value it defaults to — the Snapcast host, the streaming port
/// 1704, the default output device, and the default local latency — beside the
/// mixer choice. A keystroke saves its field and sends it to the local Owner
/// process at once. A click into a field arms the hold and the ask together
/// through the field's own focus, as every setup field does (`mark_fields`).
fn snapcast_preferences_well(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    cursor_id: Option<&str>,
) -> SettingsWellData {
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let mut fields = snapclient_fields(settings, snapcast);
    mark_fields(
        settings,
        &mut fields,
        &SNAPCAST_PREFERENCE_FIELDS,
        SetupCard::Snapcast,
        SettingsForm::SnapcastPreferences,
        cursor_id,
    );
    let mut blocks: Vec<SettingsWellBlock> =
        fields.into_iter().map(SettingsWellBlock::Field).collect();
    blocks.push(SettingsWellBlock::Choice(snapclient_mixer_choice(
        settings, snapcast, cursor_id,
    )));
    SettingsWellData {
        blocks: vec![SettingsWellBlock::Grid(blocks)],
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(SettingsForm::SnapcastPreferences);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(SettingsForm::SnapcastPreferences);
        })),
        attrs: vec![Attribute::new(
            "data-settings-snapcast-preferences",
            "",
            None,
            false,
        )],
    }
}

/// The four Snapclient preference fields, in paint order: the host, the port,
/// the soundcard, and the latency, each naming the value it defaults to while
/// it is empty.
fn snapclient_fields(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> Vec<SettingsWellField> {
    let host_settings = settings.clone();
    let port_settings = settings.clone();
    let soundcard_settings = settings.clone();
    let latency_settings = settings.clone();
    let host_default = snapcast
        .host
        .clone()
        .unwrap_or_else(|| "Snapcast host".to_owned());
    vec![
        PreferenceField {
            label: "Snapclient host",
            name: "snapclientHost",
            placeholder: format!("{host_default} (default)"),
            value: snapcast.snapclient_host.clone().unwrap_or_default(),
            on_input: Callback::new(move |host: String| {
                host_settings.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::SnapclientHost { host },
                ));
            }),
        },
        PreferenceField {
            label: "Snapclient port",
            name: "snapclientPort",
            placeholder: "1704 (default)".to_owned(),
            value: snapcast
                .snapclient_port
                .map(|port| port.to_string())
                .unwrap_or_default(),
            on_input: Callback::new(move |port: String| {
                port_settings.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::SnapclientPort {
                        port: snapcast_port(&port),
                    },
                ));
            }),
        },
        PreferenceField {
            label: "Snapclient soundcard",
            name: "snapclientSoundcard",
            placeholder: "Default device".to_owned(),
            value: snapcast.snapclient_soundcard.clone().unwrap_or_default(),
            on_input: Callback::new(move |soundcard: String| {
                soundcard_settings
                    .link
                    .settings(GuiSettingsCommand::Snapcast(
                        SnapcastSettingsCommand::SnapclientSoundcard { soundcard },
                    ));
            }),
        },
        PreferenceField {
            label: "Snapclient latency",
            name: "snapclientLatency",
            placeholder: "Default latency (ms)".to_owned(),
            value: snapcast
                .snapclient_latency_ms
                .map(|latency| latency.to_string())
                .unwrap_or_default(),
            on_input: Callback::new(move |latency: String| {
                latency_settings.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::SnapclientLatency {
                        latency_ms: snapcast_latency(&latency),
                    },
                ));
            }),
        },
    ]
    .into_iter()
    .map(PreferenceField::paint)
    .collect()
}

/// One field of the Snapclient preference well: its caption, the
/// `data-settings-field` name (`SNAPCAST_PREFERENCE_FIELDS` names the same one,
/// so the cursor walks it), the text an empty field shows, the saved value it
/// paints, and the command its keystroke sends.
struct PreferenceField {
    label: &'static str,
    name: &'static str,
    placeholder: String,
    value: String,
    on_input: Callback<String>,
}

impl PreferenceField {
    /// The field the well paints. `mark_fields` adds the cursor, the ask, and
    /// the entry id once the well lists all of its fields.
    fn paint(self) -> SettingsWellField {
        SettingsWellField {
            label: self.label.to_owned(),
            aria_label: self.label.to_owned(),
            placeholder: Some(self.placeholder),
            secret: false,
            value: self.value,
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                self.name,
                None,
                false,
            )],
            on_input: self.on_input,
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
        }
    }
}

/// The Snapclient mixer field's help line (change `snapclient-local-options`,
/// design D5's risk note): a hardware mixer forwards the server's volume to the
/// sound card, so a card with no hardware volume control leaves that slider with
/// nothing to move.
const SNAPCLIENT_MIXER_HELP: &str =
    "A hardware mixer needs the sound card's volume control, or the server volume does nothing.";

/// The Snapclient mixer field (change `snapclient-local-options`, spec
/// `snapcast-snapclient`): the frame's saved mixer on the pick, and the four
/// values in its menu — the saved one marked as the choice, and the open menu's
/// cursor marked as the cursor. A menu row's press runs
/// [`SettingsState::choose_snapclient_mixer`], which sends the mixer command.
/// A press on the pick and the content cursor's Enter on its entry open the
/// same menu on the saved value, and the open menu's keys ride the screen
/// router.
fn snapclient_mixer_choice(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    let open = settings.ui.read().snapclient_mixer_menu;
    let current = snapcast.snapclient_mixer;
    let id = entry_id::service_field(SetupCard::Snapcast, SNAPCLIENT_MIXER_FIELD);
    // The pick is the well's one stop that is not a text field, so it reads its
    // own cursor fact here, as `mark_fields` does for the fields.
    let cursor = cursor_id == Some(id.as_str());
    let toggle = settings.clone();
    let choose = settings.clone();
    let inside = settings.clone();
    let entries: Vec<MenuEntry> = SNAPCLIENT_MIXERS
        .iter()
        .enumerate()
        .map(|(index, mixer)| MenuEntry {
            label: mixer.as_str().to_owned(),
            flags: mixer_entry_flags(*mixer, index, current, open),
            ..MenuEntry::default()
        })
        .collect();
    SettingsWellChoice {
        caption: "Snapclient mixer".to_owned(),
        help: Some(SNAPCLIENT_MIXER_HELP.to_owned()),
        pick: SettingsRowPick {
            setting: SNAPCLIENT_MIXER_FIELD.to_owned(),
            label: "Snapclient mixer".to_owned(),
            value: mixer_label(current),
            menu_label: "Snapclient mixer".to_owned(),
            expanded: open.is_some(),
            cursor,
            entries,
            onpress: Callback::new(move |()| toggle.toggle_snapclient_mixer_menu(current)),
            on_select: Callback::new(move |index: usize| choose.choose_snapclient_mixer(index)),
            on_inside: Callback::new(move |()| inside.hide_settings_cursor()),
            attrs: vec![
                Attribute::new("data-settings-field", SNAPCLIENT_MIXER_FIELD, None, false),
                // The pick is the well's one control that is not a text field,
                // so it marks its own content-cursor stop (change
                // `snapclient-local-options`).
                Attribute::new("data-settings-entry", id, None, false),
            ],
        },
    }
}

/// The flags one mixer entry paints: the saved mixer is the chosen entry, and
/// the entry the open menu's cursor rests on is the current one.
fn mixer_entry_flags(
    mixer: Mixer,
    index: usize,
    current: Option<Mixer>,
    open: Option<usize>,
) -> Vec<MenuFlag> {
    let mut flags = Vec::new();
    if current == Some(mixer) {
        flags.push(MenuFlag::Chosen);
    }
    if open == Some(index) {
        flags.push(MenuFlag::Current);
    }
    flags
}

/// The painted name of the saved mixer, against [`Mixer::as_str`]'s argument
/// spelling: the default when the setup names none.
fn mixer_label(mixer: Option<Mixer>) -> String {
    mixer.map_or_else(|| "Default".to_owned(), |mixer| mixer.as_str().to_owned())
}

/// A typed Snapclient port: the number it names, and `None` for an empty or
/// unparsable field, which clears the override so the default 1704 applies.
fn snapcast_port(text: &str) -> Option<u16> {
    text.trim().parse().ok()
}

/// A typed Snapclient latency in milliseconds, read as [`snapcast_port`] reads
/// the port: `None` for an empty or unparsable field clears the override so the
/// default latency applies.
fn snapcast_latency(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

/// The Snapcast setup form's well (the Sources pane's visible fields): the
/// host and the port over the core's draft, and the attempt's error and
/// success. The well mounts with the section, so it takes no keyboard then: its
/// first field holds the DOM focus while the keyboard was asked for it, and a
/// click into either field asks for the keyboard with the hold through the
/// field's own focus (`mark_fields`).
fn snapcast_setup_well(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    cursor_id: Option<&str>,
) -> SettingsWellData {
    let setup = &snapcast.setup;
    let host_settings = settings.clone();
    let port_settings = settings.clone();
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let mut fields = vec![
        SettingsWellField {
            label: "Host".to_owned(),
            aria_label: "Snapcast host".to_owned(),
            placeholder: Some("music.local".to_owned()),
            secret: false,
            value: setup.host.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "snapcastHost",
                None,
                false,
            )],
            // Each field sends only itself (as the preferences well above
            // sends each override field), so a keystroke never carries the
            // other field's value captured at a stale render — a cross-field
            // keystroke inside one frame window used to revert it (PR 1091
            // review, 2026-12-03).
            on_input: Callback::new(move |host: String| {
                host_settings.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::SetupHost { host },
                ));
            }),
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
        },
        SettingsWellField {
            label: "Port".to_owned(),
            aria_label: "Snapcast port".to_owned(),
            placeholder: Some("1780 (default)".to_owned()),
            secret: false,
            value: setup.port.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "snapcastPort",
                None,
                false,
            )],
            on_input: Callback::new(move |port: String| {
                port_settings.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::SetupPort { port },
                ));
            }),
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
        },
    ];
    mark_fields(
        settings,
        &mut fields,
        &SNAPCAST_SETUP_FIELDS,
        SetupCard::Snapcast,
        SetupCard::Snapcast.form(),
        cursor_id,
    );
    let mut blocks: Vec<SettingsWellBlock> = vec![SettingsWellBlock::Grid(
        fields.into_iter().map(SettingsWellBlock::Field).collect(),
    )];
    if !setup.error.is_empty() {
        blocks.push(SettingsWellBlock::Notice(
            SettingsNotice::new(setup.error.clone(), SettingsInk::Destructive)
                .alert()
                .attrs(vec![Attribute::new(
                    "data-settings-setup-error",
                    "",
                    None,
                    false,
                )]),
        ));
    }
    if !setup.success.is_empty() {
        blocks.push(SettingsWellBlock::Notice(
            SettingsNotice::new(setup.success.clone(), SettingsInk::Accent).attrs(vec![
                Attribute::new("data-settings-setup-success", "", None, false),
            ]),
        ));
    }
    SettingsWellData {
        blocks,
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(SettingsForm::SnapcastSetup);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(SettingsForm::SnapcastSetup);
        })),
        attrs: vec![Attribute::new(
            "data-settings-setup",
            "snapcast",
            None,
            false,
        )],
    }
}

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
    SettingsWellText,
};
use crate::window::sections::SectionRef;
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{
    SNAPCAST_SETUP_FIELDS, SNAPCLIENT_MIXER_FIELD, SNAPCLIENT_PLAYER_FIELD, SetupCard,
    SnapclientControl, mark_fields, snapclient_controls,
};
use crate::window::settings::state::{
    SNAPCLIENT_MIXERS, SNAPCLIENT_PLAYERS, SettingsForm, SettingsState, snapclient_choice_index,
};

use super::{form_actions, service_state};

/// The Snapcast Service's card (spec `gui-settings-screen`,
/// `add-snapcast-service`), painted after the other Services: its state badge,
/// and — while it is configured — the Snapclient preference fields (the host
/// and port overrides and the player and mixer picks, plus the soundcard and
/// the local latency that the ALSA player alone applies), whose empty fields
/// name the values they default to, and its always-visible setup fields, which
/// carry the saved setup (the Sources pane's visible fields, so no entry button
/// opens a form). Its footer carries the form's four actions.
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
/// player and mixer picks. A keystroke saves its field and sends it to the
/// local Owner process at once. A click into a field arms the hold and the ask
/// together through the field's own focus, as every setup field does
/// (`mark_fields`).
///
/// The well paints the controls [`snapclient_controls`] names for the saved
/// player, and the content cursor walks the same list: the soundcard and the
/// latency apply only under the ALSA player, so under the Pulse player they are
/// neither painted nor a cursor stop.
fn snapcast_preferences_well(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    cursor_id: Option<&str>,
) -> SettingsWellData {
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let controls = snapclient_controls(snapcast.snapclient_player);
    let mut fields = snapclient_fields(settings, snapcast, &controls);
    mark_fields(
        settings,
        &mut fields,
        &snapclient_field_names(&controls),
        SetupCard::Snapcast,
        SettingsForm::SnapcastPreferences,
        cursor_id,
    );
    let mut painted = fields.into_iter();
    let mut blocks: Vec<SettingsWellBlock> = Vec::new();
    for control in &controls {
        match control {
            SnapclientControl::Player => blocks.push(SettingsWellBlock::Choice(
                snapclient_player_choice(settings, snapcast, cursor_id),
            )),
            SnapclientControl::Mixer => blocks.push(SettingsWellBlock::Choice(
                snapclient_mixer_choice(settings, snapcast, cursor_id),
            )),
            _ => {
                if let Some(field) = painted.next() {
                    blocks.push(SettingsWellBlock::Field(field));
                }
            }
        }
    }
    SettingsWellData {
        blocks: vec![
            SettingsWellBlock::Text(SettingsWellText::new(
                SNAPCLIENT_ALSA_HELP,
                SettingsInk::Muted,
            )),
            SettingsWellBlock::Grid(blocks),
        ],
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

/// The text-field names of `controls`, in paint order: the names [`mark_fields`]
/// pairs with the fields [`snapclient_fields`] builds from the same list. A
/// pick marks itself, so it is not in this list.
fn snapclient_field_names(controls: &[SnapclientControl]) -> Vec<&'static str> {
    controls
        .iter()
        .filter(|control| !control.is_pick())
        .map(|control| control.wire())
        .collect()
}

/// The Snapclient preference well's text fields, in paint order, from the same
/// control list the well paints: the host and port overrides, then — under the
/// ALSA player only — the soundcard and the latency.
fn snapclient_fields(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    controls: &[SnapclientControl],
) -> Vec<SettingsWellField> {
    controls
        .iter()
        .filter_map(|control| snapclient_field(settings, snapcast, *control))
        .collect()
}

/// One Snapclient preference text field, or `None` for a pick: a pick paints
/// itself, so it names no well field.
fn snapclient_field(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    control: SnapclientControl,
) -> Option<SettingsWellField> {
    let host_default = snapcast
        .host
        .clone()
        .unwrap_or_else(|| "Snapcast host".to_owned());
    let link = settings.clone();
    let field = match control {
        SnapclientControl::Host => PreferenceField {
            label: "Snapclient host",
            name: control.wire(),
            placeholder: format!("{host_default} (default)"),
            value: snapcast.snapclient_host.clone().unwrap_or_default(),
            on_input: Callback::new(move |host: String| {
                send_snapclient(&link, SnapcastSettingsCommand::SnapclientHost { host });
            }),
        },
        SnapclientControl::Port => PreferenceField {
            label: "Snapclient port",
            name: control.wire(),
            placeholder: "1704 (default)".to_owned(),
            value: snapcast
                .snapclient_port
                .map(|port| port.to_string())
                .unwrap_or_default(),
            on_input: Callback::new(move |port: String| {
                send_snapclient(
                    &link,
                    SnapcastSettingsCommand::SnapclientPort {
                        port: snapcast_port(&port),
                    },
                );
            }),
        },
        SnapclientControl::Soundcard => PreferenceField {
            label: "Snapclient soundcard",
            name: control.wire(),
            placeholder: "Default device".to_owned(),
            value: snapcast.snapclient_soundcard.clone().unwrap_or_default(),
            on_input: Callback::new(move |soundcard: String| {
                send_snapclient(
                    &link,
                    SnapcastSettingsCommand::SnapclientSoundcard { soundcard },
                );
            }),
        },
        SnapclientControl::Latency => PreferenceField {
            label: "Snapclient latency",
            name: control.wire(),
            placeholder: "Default latency (ms)".to_owned(),
            value: snapcast
                .snapclient_latency_ms
                .map(|latency| latency.to_string())
                .unwrap_or_default(),
            on_input: Callback::new(move |latency: String| {
                let latency_ms = match latency_edit(&latency) {
                    LatencyEdit::Clear => Some(None),
                    LatencyEdit::Set(latency_ms) => Some(Some(latency_ms)),
                    LatencyEdit::Keep => None,
                };
                if let Some(latency_ms) = latency_ms {
                    send_snapclient(
                        &link,
                        SnapcastSettingsCommand::SnapclientLatency { latency_ms },
                    );
                }
            }),
        },
        SnapclientControl::Player | SnapclientControl::Mixer => return None,
    };
    Some(field.paint())
}

/// Send one Snapclient preference command through the card's link: the one path
/// every field's keystroke and every pick's choice takes.
fn send_snapclient(settings: &SettingsState, command: SnapcastSettingsCommand) {
    settings
        .link
        .settings(GuiSettingsCommand::Snapcast(command));
}

/// One field of the Snapclient preference well: its caption, the
/// `data-settings-field` name (`SnapclientControl::wire` names the same one, so
/// the cursor walks it), the text an empty field shows, the saved value it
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

/// The preference well's help line (change `snapclient-local-options`): the
/// soundcard and the latency are ALSA options, so a Pulse setup paints no field
/// for either.
const SNAPCLIENT_ALSA_HELP: &str = "The soundcard and latency need the ALSA player.";

/// The Snapclient player pick's help line: the ALSA player opens the soundcard
/// itself, which is why the two fields below it appear only under it.
const SNAPCLIENT_PLAYER_HELP: &str =
    "Pulse follows the system audio device; ALSA opens the soundcard below.";

/// The Snapclient mixer pick's help line (change `snapclient-local-options`,
/// design D5's risk note): a hardware mixer forwards the server's volume to the
/// sound card, so a card with no hardware volume control leaves that slider with
/// nothing to move.
const SNAPCLIENT_MIXER_HELP: &str =
    "A hardware mixer needs the sound card's volume control, or the server volume does nothing.";

/// One pick of the Snapclient preference well: its `data-settings-field` name,
/// its caption and help line, the menu's entry labels in menu order, and the
/// row the saved choice sits on.
struct SnapclientPick {
    field: &'static str,
    caption: &'static str,
    help: Option<&'static str>,
    labels: Vec<String>,
    chosen: usize,
}

/// One Snapclient pick (change `snapclient-local-options`, spec
/// `snapcast-snapclient`): the saved choice's painted label, and the menu's
/// entries — the saved one marked as the chosen one and the entry the open
/// menu's cursor rests on marked as the cursor. A menu row's press runs
/// [`SettingsState::choose_snapclient_choice`], which sends that row's command.
/// A press on the pick and the content cursor's Enter on its entry open the same
/// menu, and the open menu's keys ride the screen router.
fn snapclient_pick_choice(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    pick: SnapclientPick,
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    let SnapclientPick {
        field,
        caption,
        help,
        labels,
        chosen,
    } = pick;
    let open = settings
        .ui
        .read()
        .snapclient_choice_menu
        .filter(|menu| menu.field == field)
        .map(|menu| menu.cursor);
    let id = entry_id::service_field(SetupCard::Snapcast, field);
    // A pick is a well control that is not a text field, so it reads its own
    // cursor fact here, as `mark_fields` does for the fields.
    let cursor = cursor_id == Some(id.as_str());
    let toggle = settings.clone();
    let choose = settings.clone();
    let inside = settings.clone();
    let menu_snapcast = snapcast.clone();
    let entries: Vec<MenuEntry> = labels
        .iter()
        .enumerate()
        .map(|(index, label)| MenuEntry {
            label: label.clone(),
            flags: choice_entry_flags(index, chosen, open),
            ..MenuEntry::default()
        })
        .collect();
    SettingsWellChoice {
        caption: caption.to_owned(),
        help: help.map(str::to_owned),
        pick: SettingsRowPick {
            setting: field.to_owned(),
            label: caption.to_owned(),
            value: labels.get(chosen).cloned().unwrap_or_default(),
            menu_label: caption.to_owned(),
            expanded: open.is_some(),
            cursor,
            entries,
            onpress: Callback::new(move |()| {
                toggle.toggle_snapclient_choice_menu(&menu_snapcast, field);
            }),
            on_select: Callback::new(move |index: usize| {
                choose.choose_snapclient_choice(field, index);
            }),
            on_inside: Callback::new(move |()| inside.hide_settings_cursor()),
            attrs: vec![
                Attribute::new("data-settings-field", field, None, false),
                // A pick is a control that is not a text field, so it marks its
                // own content-cursor stop (change `snapclient-local-options`).
                Attribute::new("data-settings-entry", id, None, false),
            ],
        },
    }
}

/// The Snapclient player pick: the two backends in [`SNAPCLIENT_PLAYERS`] order,
/// with the saved one — Pulse while the record names none — marked.
fn snapclient_player_choice(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    snapclient_pick_choice(
        settings,
        snapcast,
        SnapclientPick {
            field: SNAPCLIENT_PLAYER_FIELD,
            caption: "Snapclient player",
            help: Some(SNAPCLIENT_PLAYER_HELP),
            labels: SNAPCLIENT_PLAYERS
                .iter()
                .map(|player| player.as_str().to_owned())
                .collect(),
            chosen: snapclient_choice_index(&SNAPCLIENT_PLAYERS, Some(snapcast.snapclient_player)),
        },
        cursor_id,
    )
}

/// The Snapclient mixer pick: the default row (no `--mixer` argument) and the
/// four mixers, with the saved one marked.
fn snapclient_mixer_choice(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    snapclient_pick_choice(
        settings,
        snapcast,
        SnapclientPick {
            field: SNAPCLIENT_MIXER_FIELD,
            caption: "Snapclient mixer",
            help: Some(SNAPCLIENT_MIXER_HELP),
            labels: SNAPCLIENT_MIXERS
                .iter()
                .map(|mixer| mixer_label(*mixer))
                .collect(),
            chosen: snapclient_choice_index(&SNAPCLIENT_MIXERS, Some(snapcast.snapclient_mixer)),
        },
        cursor_id,
    )
}

/// The flags one pick entry paints: the entry the pick shows now is the chosen
/// one, and the entry the open menu's cursor rests on is the current one.
fn choice_entry_flags(index: usize, chosen: usize, open: Option<usize>) -> Vec<MenuFlag> {
    let mut flags = Vec::new();
    if index == chosen {
        flags.push(MenuFlag::Chosen);
    }
    if open == Some(index) {
        flags.push(MenuFlag::Current);
    }
    flags
}

/// The painted name of one mixer row, against [`Mixer::as_str`]'s argument
/// spelling: the default row, which passes no `--mixer` argument.
fn mixer_label(mixer: Option<Mixer>) -> String {
    mixer.map_or_else(|| "Default".to_owned(), |mixer| mixer.as_str().to_owned())
}

/// A typed Snapclient port: the number it names, and `None` for an empty or
/// unparsable field, which clears the override so the default 1704 applies.
fn snapcast_port(text: &str) -> Option<u16> {
    text.trim().parse().ok()
}

/// What one keystroke in the latency field asks of the saved option.
enum LatencyEdit {
    /// The field is empty: clear the option, so the default latency applies.
    Clear,
    /// The text names a latency the field accepts.
    Set(u32),
    /// The text names no acceptable latency: keep the saved option, and send
    /// nothing.
    Keep,
}

/// Read one latency keystroke. Only an empty field clears the option: text that
/// names no latency — a partial `1.`, a unit suffix, or a value past
/// [`mbv_config::MAX_SNAPCLIENT_LATENCY_MS`] — keeps the saved option, so a
/// mistyped key can never blank the field or drop the digits around it.
fn latency_edit(text: &str) -> LatencyEdit {
    let text = text.trim();
    if text.is_empty() {
        return LatencyEdit::Clear;
    }
    match text.parse::<u32>() {
        Ok(latency_ms) if latency_ms <= mbv_config::MAX_SNAPCLIENT_LATENCY_MS => {
            LatencyEdit::Set(latency_ms)
        }
        _ => LatencyEdit::Keep,
    }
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

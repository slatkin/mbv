//! A Services card's setup form, as the paint and the content cursor both read
//! it (PR 1091 review, 2026-12-03): the three footer buttons with their enabled
//! facts, the fields each well paints, and the field lists the fill writes and
//! the Submit sends (change `unify-service-setup-lifecycle`, design D2, D4).
//! One module owns both sides' answers, so the cursor's stops and the paint's
//! controls cannot disagree: the card paints the buttons and fields this module
//! lists, and the card's entries walk the same lists.
//!
//! The enabled facts are the connection page's rule: Save and Test answer an
//! attempt that is not running, and Remove answers a saved setup. A footer
//! button that is not enabled is painted unavailable and refuses its
//! activation, so a disabled control never runs its command.
//!
//! The picks' builders live here too (change `unify-service-setup-lifecycle`,
//! design D9): the Snapclient mixer and player menus, and the Emby and Subsonic
//! forms' Library layout menu, so the paint and the content cursor's activation
//! open one menu from one list.

use dioxus_native::prelude::*;

use mbv_client_core::forms::{
    AUDIOBOOKSHELF_SETUP_RULES, EMBY_LAYOUT_FIELD, EMBY_SETUP_RULES, FormFieldRule,
    LAYOUT_ALBUM_ONLY, LAYOUT_GROUPED, OPDS_SETUP_RULES, SNAPCAST_SETUP_RULES,
    SUBSONIC_LAYOUT_FIELD, SUBSONIC_SETUP_RULES,
};

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::services::{
    GuiSettingsSetup, GuiSettingsSnapcast, GuiSetupService,
};
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::SettingsWellField;
use mbv_client_core::state::shell_reads::SetupAttempt;

use super::entries::entry_id;
use super::state::{
    ChoiceMenu, SNAPCLIENT_MIXERS, SNAPCLIENT_PLAYERS, SettingsForm, SettingsState,
};

/// The field names the Snapcast form's picks answer to, re-exported from the
/// form's rules so the well's pick and the content cursor name one field
/// (change `unify-service-setup-lifecycle`, design D2).
pub use mbv_client_core::forms::{SNAPCLIENT_MIXER_FIELD, SNAPCLIENT_PLAYER_FIELD};

/// The Snapcast form's connection fields' count: the host, the port, and the
/// three certificate paths, which come before the local Snapclient's own.
const CONNECTION_FIELDS: usize = 5;

/// The Snapcast fields the card paints, in rule order, over the facts it reads
/// (change `unify-service-setup-lifecycle`, design D10): the connection's five —
/// the host, the port, the CA certificate, the client certificate, and the
/// client key — then the local Snapclient's host, port, soundcard, latency,
/// player, and mixer while a setup is saved. The soundcard and the latency apply
/// only under the ALSA player, so under the Pulse player they are absent from
/// this list — not painted, and not a cursor stop. `player` is the form's own
/// player pick — the value its field holds, see [`snapclient_player`] — so
/// picking ALSA reveals the two fields in the same Save, before any Save has
/// written the pick. The paint and the content cursor both walk this list, so
/// a field cannot paint without a stop.
#[must_use]
pub fn snapcast_field_names(configured: bool, player: mbv_config::Player) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = SNAPCAST_SETUP_RULES[..CONNECTION_FIELDS]
        .iter()
        .map(|rule| rule.name)
        .collect();
    if !configured {
        return names;
    }
    names.extend([
        mbv_client_core::forms::SNAPCLIENT_HOST_FIELD,
        mbv_client_core::forms::SNAPCLIENT_PORT_FIELD,
    ]);
    if player == mbv_config::Player::Alsa {
        names.extend([
            mbv_client_core::forms::SNAPCLIENT_SOUNDCARD_FIELD,
            mbv_client_core::forms::SNAPCLIENT_LATENCY_FIELD,
        ]);
    }
    names.extend([SNAPCLIENT_PLAYER_FIELD, SNAPCLIENT_MIXER_FIELD]);
    names
}

/// The player the form's player pick shows: the value its field holds, or the
/// Pulse player an empty field shows — the player the Save writes for a field
/// that names none (change `unify-service-setup-lifecycle`, design D2).
#[must_use]
pub fn snapclient_player(values: &[String]) -> mbv_config::Player {
    pick_value(values, SNAPCLIENT_PLAYER_FIELD)
        .and_then(mbv_config::Player::parse)
        .unwrap_or_default()
}

/// The mixer the form's mixer pick shows: the value its field holds, and
/// `None` — the Snapclient's own default mixer — for an empty field.
#[must_use]
pub fn snapclient_mixer(values: &[String]) -> Option<mbv_config::Mixer> {
    pick_value(values, SNAPCLIENT_MIXER_FIELD).and_then(mbv_config::Mixer::parse)
}

/// One Snapcast form value by the field's name, or `None` for a field the
/// card's rules do not declare.
fn pick_value<'a>(values: &'a [String], field: &str) -> Option<&'a str> {
    let index = field_index(SetupCard::Snapcast, field)?;
    values.get(index).map(String::as_str)
}

/// The menu the pick `field` opens, or `None` for a field that is no pick
/// (change `unify-service-setup-lifecycle`, design D2): its cursor rests on the
/// choice the form's own field holds, so a press on the pick and Enter on its
/// entry open one menu from one list.
#[must_use]
pub fn pick_menu(field: &str, values: &[String]) -> Option<ChoiceMenu> {
    match field {
        SNAPCLIENT_PLAYER_FIELD => Some(ChoiceMenu::new(
            SNAPCLIENT_PLAYER_FIELD,
            &SNAPCLIENT_PLAYERS,
            Some(snapclient_player(values)),
        )),
        SNAPCLIENT_MIXER_FIELD => Some(ChoiceMenu::new(
            SNAPCLIENT_MIXER_FIELD,
            &SNAPCLIENT_MIXERS,
            Some(snapclient_mixer(values)),
        )),
        EMBY_LAYOUT_FIELD => Some(layout_menu(SetupCard::Emby, EMBY_LAYOUT_FIELD, values)),
        SUBSONIC_LAYOUT_FIELD => Some(layout_menu(
            SetupCard::Subsonic,
            SUBSONIC_LAYOUT_FIELD,
            values,
        )),
        _ => None,
    }
}

/// What choosing row `cursor` of a settings pick menu does: updates a setup
/// form's draft field, or sends a direct settings command for a formless pick
/// such as the Filesystem layout selector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickChoice {
    FormField { card: SetupCard, value: String },
    Command(crate::bridge::settings::GuiSettingsCommand),
}

/// The action one row of the pick `field` takes, or `None` for a field that is
/// no pick and a cursor past its rows (design D2; Filesystem task 7.5).
#[must_use]
pub fn pick_choice(field: &str, cursor: usize) -> Option<PickChoice> {
    match field {
        SNAPCLIENT_PLAYER_FIELD => {
            SNAPCLIENT_PLAYERS
                .get(cursor)
                .map(|player| PickChoice::FormField {
                    card: SetupCard::Snapcast,
                    value: player.as_str().to_owned(),
                })
        }
        SNAPCLIENT_MIXER_FIELD => SNAPCLIENT_MIXERS.get(cursor).map(|mixer| {
            let value = mixer.map_or_else(String::new, |mixer| mixer.as_str().to_owned());
            PickChoice::FormField {
                card: SetupCard::Snapcast,
                value,
            }
        }),
        EMBY_LAYOUT_FIELD => Some(PickChoice::FormField {
            card: SetupCard::Emby,
            value: layout_at(cursor)?.to_owned(),
        }),
        SUBSONIC_LAYOUT_FIELD => Some(PickChoice::FormField {
            card: SetupCard::Subsonic,
            value: layout_at(cursor)?.to_owned(),
        }),
        FILESYSTEM_LAYOUT_FIELD => Some(PickChoice::Command(
            crate::bridge::settings::GuiSettingsCommand::FilesystemLayout {
                layout: layout_at(cursor)?.to_owned(),
            },
        )),
        _ => None,
    }
}

/// The Filesystem page's Library layout pick's `data-settings-field` name
/// (change `add-filesystem-service`, task 7.5). The pick is no form field — the
/// page carries no connection form — so the name is the page's own, and the
/// choice menu and the cursor's entry both read it from here.
pub const FILESYSTEM_LAYOUT_FIELD: &str = "filesystemLayout";

/// The Library layouts the Emby, Subsonic, and Filesystem picks offer, in menu
/// order (change `unify-service-setup-lifecycle`, design D9): the value the
/// pick holds and the label it paints. The grouped shape, the default, comes
/// first.
pub const LAYOUTS: [(&str, &str); 2] = [
    (LAYOUT_GROUPED, "Groups, then albums"),
    (LAYOUT_ALBUM_ONLY, "Albums only"),
];

/// The row [`LAYOUTS`] lists the layout value `layout` on, or the first row for
/// a value it names none of: the row an open pick menu's cursor rests on, for
/// the layout in force.
#[must_use]
pub fn layout_choice_index(layout: &str) -> usize {
    LAYOUTS
        .iter()
        .position(|(value, _)| *value == layout)
        .unwrap_or_default()
}

/// The label [`LAYOUTS`] gives the layout value `layout`, empty for a value it
/// names none of: the label a layout pick paints for the layout in force.
#[must_use]
pub fn layout_label(layout: &str) -> &'static str {
    LAYOUTS
        .iter()
        .find(|(value, _)| *value == layout)
        .map_or("", |(_, label)| *label)
}

/// The name of the Library layout pick a card paints, `None` for a card whose
/// form carries none.
#[must_use]
pub fn layout_field(card: SetupCard) -> Option<&'static str> {
    match card {
        SetupCard::Emby => Some(EMBY_LAYOUT_FIELD),
        SetupCard::Subsonic => Some(SUBSONIC_LAYOUT_FIELD),
        SetupCard::Audiobookshelf | SetupCard::Opds | SetupCard::Snapcast => None,
    }
}

/// The layout a card's pick shows now: the value its field holds, or the
/// grouped default a form the fill has not reached yet paints — the value the
/// commit writes for a field that names none.
#[must_use]
pub fn layout_value(card: SetupCard, values: &[String]) -> &str {
    layout_field(card)
        .and_then(|field| field_index(card, field))
        .and_then(|index| values.get(index))
        .filter(|value| !value.is_empty())
        .map_or(LAYOUT_GROUPED, String::as_str)
}

/// The row a card's Library layout pick shows now: the layout its field holds,
/// or the first row while it names none of them.
#[must_use]
pub fn layout_index(card: SetupCard, values: &[String]) -> usize {
    layout_choice_index(layout_value(card, values))
}

/// The menu a card's Library layout pick opens (change
/// `unify-service-setup-lifecycle`, design D9): the two layouts the spec names,
/// with the cursor on the layout the form shows now. A pick is a field of the
/// form (design D2), so the menu reads the field the fill wrote and carries no
/// saved fact of its own — and the same builder serves the paint and the
/// content cursor's activation, as the Snapclient picks' does.
#[must_use]
pub fn layout_menu(card: SetupCard, field: &'static str, values: &[String]) -> ChoiceMenu {
    let layouts = LAYOUTS.map(|(value, _)| value);
    ChoiceMenu::new(field, &layouts, Some(layout_value(card, values)))
}

/// The layout value the pick's row `index` names, or `None` for a cursor past
/// its rows: the value one choice writes into the form's field.
#[must_use]
fn layout_at(index: usize) -> Option<&'static str> {
    LAYOUTS.get(index).map(|(value, _)| *value)
}

/// One Service page that paints the setup footer (the page's visible
/// fields): Emby, Audiobookshelf, Subsonic, OPDS, and the Snapcast card. Feeds
/// paints no footer, so it names no setup card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupCard {
    Emby,
    Audiobookshelf,
    Subsonic,
    /// The OPDS catalog's setup card (change `add-opds-ebook-reader`, design
    /// D3): the server URL, the username, and the password, with no Library
    /// layout pick.
    Opds,
    Snapcast,
}

impl SetupCard {
    /// The card's wire name, as its entry ids name it.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Emby => "emby",
            Self::Audiobookshelf => "audiobookshelf",
            Self::Subsonic => "subsonic",
            Self::Opds => "opds",
            Self::Snapcast => "snapcast",
        }
    }

    /// The form the card's setup well edits: the fact the router's text-field
    /// hold and the cursor's field entries name.
    #[must_use]
    pub fn form(self) -> SettingsForm {
        match self {
            Self::Emby => SettingsForm::EmbySetup,
            Self::Audiobookshelf => SettingsForm::AudiobookshelfSetup,
            Self::Subsonic => SettingsForm::SubsonicSetup,
            Self::Opds => SettingsForm::OpdsSetup,
            Self::Snapcast => SettingsForm::SnapcastSetup,
        }
    }

    /// The bridge Service whose `SetupSave` and `SetupTest` commands carry
    /// this card's fields (design D2).
    #[must_use]
    pub fn setup_service(self) -> GuiSetupService {
        match self {
            Self::Emby => GuiSetupService::Emby,
            Self::Audiobookshelf => GuiSetupService::Audiobookshelf,
            Self::Subsonic => GuiSetupService::Subsonic,
            Self::Opds => GuiSetupService::Opds,
            Self::Snapcast => GuiSetupService::Snapcast,
        }
    }
}

/// One of a setup card's three footer buttons, as the paint and the cursor
/// name it (change `unify-service-setup-lifecycle`, design D7: the form has no
/// Cancel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FooterAction {
    /// Submits every field of the card's form.
    Save,
    /// Checks the typed values without saving them.
    Test,
    /// Removes the saved setup after its confirmation, leaving the fields as
    /// they are.
    Remove,
}

impl FooterAction {
    /// The action's wire name, as its entry id names it.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::Test => "test",
            Self::Remove => "remove",
        }
    }

    /// The button's painted label. Save paints its progress label while its
    /// own validation runs, as the connection page's Save does.
    #[must_use]
    pub fn label(self, busy: bool) -> &'static str {
        match self {
            Self::Save if busy => "Checking…",
            Self::Save => "Save",
            Self::Test => "Test",
            Self::Remove => "Remove server…",
        }
    }

    /// The button kind the card paints.
    #[must_use]
    pub fn kind(self) -> ButtonKind {
        match self {
            Self::Save => ButtonKind::Primary,
            Self::Test => ButtonKind::Secondary,
            Self::Remove => ButtonKind::Destructive,
        }
    }
}

/// The three footer buttons a setup card paints, in paint order: Remove at the
/// footer's leading edge, apart from Test and Save at the trailing edge (change
/// `unify-service-setup-lifecycle`, design D7). The content cursor walks this
/// list too, so its stops are the painted controls in the painted order.
pub const FOOTER_ACTIONS: [FooterAction; 3] =
    [FooterAction::Remove, FooterAction::Test, FooterAction::Save];

/// The facts a card's footer reads: whether a saved setup exists (which gates
/// Remove) and which attempt the form runs, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupFacts {
    pub configured: bool,
    /// The attempt the form runs: the one fact the spec's availability rule
    /// reads, because a Test arms no Save busy flag of its own.
    pub attempt: SetupAttempt,
}

impl SetupFacts {
    /// Whether an attempt runs — a Save or a Test — which is the one fact the
    /// spec's availability rule names: Save and Test act while no attempt runs.
    #[must_use]
    pub fn attempt_running(self) -> bool {
        self.attempt.running()
    }

    /// Whether the Save's own validation runs, which paints its busy label.
    #[must_use]
    pub fn saving(self) -> bool {
        self.attempt.saving()
    }

    /// Whether one action acts on these facts. Save and Test act while no
    /// attempt runs — the dirty check is gone, so a Save sends whatever the
    /// fields hold and a Test checks those fields whatever is saved (change
    /// `unify-service-setup-lifecycle`, design D2, D7), and Remove needs a
    /// saved setup to remove.
    #[must_use]
    pub fn enables(self, action: FooterAction) -> bool {
        match action {
            FooterAction::Save | FooterAction::Test => !self.attempt_running(),
            FooterAction::Remove => self.configured,
        }
    }
}

/// The facts one card's footer reads, off the shown frame.
#[must_use]
pub fn setup_facts(card: SetupCard, content: &GuiSettingsContent) -> SetupFacts {
    match card {
        SetupCard::Emby => {
            let setup = content.emby_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                attempt: setup.attempt,
            }
        }
        SetupCard::Audiobookshelf => {
            let setup = content.audiobookshelf_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                attempt: setup.attempt,
            }
        }
        SetupCard::Subsonic => {
            let setup = content.subsonic_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                attempt: setup.attempt,
            }
        }
        SetupCard::Opds => {
            let setup = content.opds_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                attempt: setup.attempt,
            }
        }
        SetupCard::Snapcast => {
            let snapcast = content.snapcast();
            SetupFacts {
                configured: snapcast.configured(),
                attempt: snapcast.setup.attempt,
            }
        }
    }
}

/// Whether the Service one card belongs to is enabled (change
/// `per-source-settings-pages`, design D8): a disabled Service's connection
/// settings paint inactive and accept no edit or submission, whatever its form
/// holds. Read off the shown frame's own facts.
#[must_use]
pub fn service_enabled(card: SetupCard, content: &GuiSettingsContent) -> bool {
    match card {
        SetupCard::Emby => content.emby_setup().enabled,
        SetupCard::Audiobookshelf => content.audiobookshelf_setup().enabled,
        SetupCard::Subsonic => content.subsonic_setup().enabled,
        SetupCard::Opds => content.opds_setup().enabled,
        SetupCard::Snapcast => content.snapcast().enabled,
    }
}

/// Whether one card's footer action acts: the fact the paint reads for its
/// disabled state and the cursor's activation reads before it sends. A disabled
/// Service's actions do not act, whatever its form holds.
#[must_use]
pub fn footer_acts(card: SetupCard, action: FooterAction, content: &GuiSettingsContent) -> bool {
    service_enabled(card, content) && setup_facts(card, content).enables(action)
}

/// Mark each of a well's fields with the facts both sides read: the entry id
/// the content cursor names it by, whether the cursor rests on it, and whether
/// it is the field the keyboard was asked for. Each field carries its own name
/// in its rule (change `per-source-settings-pages`, design D11), and the cursor
/// walks the painted ids, so a field cannot miss its stop. A control that is not
/// a text field — the Snapclient player and mixer picks — marks itself, so it
/// names no field here.
/// `form` is the form the well holds, which the field's ask and the well's
/// blur must name together: a card can paint more than one well, so each well
/// passes its own form and the ask never derives it from the card. The card
/// stays the entry-id source, because the cursor walks the painted ids. The
/// asked fact and the input's own focus ask both read `settings`, so the ask
/// arms here with the field's focus callback (PR 1091 review, 2026-12-03).
pub fn mark_fields(
    settings: &SettingsState,
    fields: &mut [SettingsWellField],
    card: SetupCard,
    form: SettingsForm,
    cursor_id: Option<&str>,
) {
    let ask = settings.ui.peek().focus_request.clone();
    for field in fields {
        let name = field.rule.name;
        let id = entry_id::service_field(card, name);
        let reveal_id = entry_id::service_reveal(card, name);
        // A secret field also paints its show/hide control's entry (change
        // `unify-service-setup-lifecycle`, design D6). The control stands in
        // the field, so the field's own cursor fill marks the control's stop.
        if let Some(reveal) = field.reveal.as_mut() {
            field.cursor |= cursor_id == Some(reveal_id.as_str());
            reveal.attrs.push(Attribute::new(
                "data-settings-entry",
                reveal_id,
                None,
                false,
            ));
        }
        field.cursor |= cursor_id == Some(id.as_str());
        field.open = Some(ask.as_ref().is_some_and(|ask| ask.focuses(form, name)));
        let ask_settings = settings.clone();
        let ask_field = String::from(name);
        field.on_focus = Some(Callback::new(move |()| {
            ask_settings.ask_settings_field(form, &ask_field);
        }));
        field
            .input_attrs
            .push(Attribute::new("data-settings-entry", id, None, false));
    }
}

/// The field rules one card's window-held list follows (change
/// `unify-service-setup-lifecycle`, design D2): they give the count, the order,
/// and which field is the secret.
#[must_use]
fn field_rules(card: SetupCard) -> &'static [FormFieldRule] {
    match card {
        SetupCard::Emby => &EMBY_SETUP_RULES,
        SetupCard::Audiobookshelf => &AUDIOBOOKSHELF_SETUP_RULES,
        SetupCard::Subsonic => &SUBSONIC_SETUP_RULES,
        SetupCard::Opds => &OPDS_SETUP_RULES,
        SetupCard::Snapcast => &SNAPCAST_SETUP_RULES,
    }
}

/// One card's field rules, in the order its window-held list follows (design
/// D2): the names the fill's backfill walks beside the filled values.
#[must_use]
pub fn card_rules(card: SetupCard) -> &'static [FormFieldRule] {
    field_rules(card)
}

/// The index of `field` in a card's rule order, or `None` when no field
/// answers to that name.
#[must_use]
pub fn field_index(card: SetupCard, field: &str) -> Option<usize> {
    field_rules(card).iter().position(|rule| rule.name == field)
}

/// Whether the field `name` fills from the frame's committed values (design
/// D4): the server URL, the account name, and the Emby and Subsonic layout
/// picks — every field but the secrets, which fill empty because no frame
/// carries a credential. A committed value that arrives after the fill
/// backfills its empty field (see `state::sync`).
#[must_use]
pub fn fills_from_saved(name: &str) -> bool {
    matches!(
        name,
        "serverUrl" | "username" | EMBY_LAYOUT_FIELD | SUBSONIC_LAYOUT_FIELD
    )
}

/// The empty field values a card the fill has not reached yet paints: one
/// empty value per field, in rule order.
#[must_use]
pub fn empty_values(card: SetupCard) -> Vec<String> {
    vec![String::new(); field_rules(card).len()]
}

/// The values a connection page fills with (change
/// `unify-service-setup-lifecycle`, design D4): the saved values in rule order,
/// with the secret field empty. A filled secret is empty because an empty field
/// keeps the saved credential and no frame carries one. The Snapcast card fills
/// through [`snapcast_values`]: its frame carries all eleven committed values.
#[must_use]
pub fn filled_values(card: SetupCard, committed: &GuiSettingsSetup) -> Vec<String> {
    field_rules(card)
        .iter()
        .map(|rule| saved_value(rule.name, committed))
        .collect()
}

/// The Snapcast card's field values (change `unify-service-setup-lifecycle`,
/// design D4, D10): the frame's committed eleven values, in
/// [`SNAPCAST_SETUP_RULES`] order — the connection's five and the local
/// Snapclient's six. The form has no secret, so every value fills from the
/// saved one.
#[must_use]
pub fn snapcast_values(snapcast: &GuiSettingsSnapcast) -> Vec<String> {
    snapcast.setup.committed.to_vec()
}

/// The saved value the field `name` fills with: the server URL and the account
/// name come from the frame's committed values, the Emby and Subsonic layout
/// picks from the layout in force, and every other field — the secret — fills
/// empty (design D4).
fn saved_value(name: &str, committed: &GuiSettingsSetup) -> String {
    match name {
        "serverUrl" => committed.committed_server_url.clone(),
        "username" => committed.committed_username.clone(),
        // A layout pick fills from the layout in force, so it shows the shape
        // the configuration names (change `unify-service-setup-lifecycle`,
        // design D9). A form with no pick leaves this empty.
        EMBY_LAYOUT_FIELD | SUBSONIC_LAYOUT_FIELD => committed.layout.clone(),
        _ => String::new(),
    }
}

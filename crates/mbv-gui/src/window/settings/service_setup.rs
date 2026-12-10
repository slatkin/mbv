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
//! design D9): the Snapclient mixer and player menus, and the Subsonic form's
//! Library layout menu, so the paint and the content cursor's activation open
//! one menu from one list.

use dioxus_native::prelude::*;

use mbv_client_core::forms::{
    AUDIOBOOKSHELF_SETUP_RULES, EMBY_SETUP_RULES, FormFieldRule, SNAPCAST_SETUP_RULES,
    SUBSONIC_LAYOUT_ALBUM_ONLY, SUBSONIC_LAYOUT_FIELD, SUBSONIC_LAYOUT_GROUPED,
    SUBSONIC_SETUP_RULES,
};

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::services::{
    GuiSettingsSetup, GuiSettingsSnapcast, GuiSetupService,
};
use crate::bridge::settings::SnapcastSettingsCommand;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::SettingsWellField;

use super::entries::entry_id;
use super::state::{
    ChoiceMenu, SNAPCLIENT_MIXERS, SNAPCLIENT_PLAYERS, SettingsForm, SettingsState,
};

/// The Snapclient player control's name, as the well's pick and the content
/// cursor name it (change `snapclient-local-options`): a choice control, which
/// Enter opens instead of typing into.
pub const SNAPCLIENT_PLAYER_FIELD: &str = "snapclientPlayer";

/// The Snapclient mixer control's name, as the well's pick and the content
/// cursor name it (change `snapclient-local-options`): a choice control, which
/// Enter opens instead of typing into.
pub const SNAPCLIENT_MIXER_FIELD: &str = "snapclientMixer";

/// One control of the Snapcast card's Snapclient preference well, in paint
/// order (change `snapclient-local-options`): the text fields, and the two
/// picks. The well paints these controls and the content cursor walks the same
/// list, so the cursor visits exactly the controls the well paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapclientControl {
    Host,
    Port,
    Player,
    Soundcard,
    Latency,
    Mixer,
}

impl SnapclientControl {
    /// The `data-settings-field` name the well paints and the cursor walks.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Host => "snapclientHost",
            Self::Port => "snapclientPort",
            Self::Player => SNAPCLIENT_PLAYER_FIELD,
            Self::Soundcard => "snapclientSoundcard",
            Self::Latency => "snapclientLatency",
            Self::Mixer => SNAPCLIENT_MIXER_FIELD,
        }
    }
}

/// The Snapcast card's Snapclient preference well's controls for `player`, in
/// paint order: the host and port overrides, the player pick, the soundcard
/// and the local latency, then the mixer pick. The soundcard and the latency
/// apply only under the ALSA player, so under the Pulse player they are absent
/// from this list — not painted, and not a cursor stop. The well paints only
/// while Snapcast has a saved setup.
#[must_use]
pub fn snapclient_controls(player: mbv_config::Player) -> Vec<SnapclientControl> {
    let mut controls = vec![
        SnapclientControl::Host,
        SnapclientControl::Port,
        SnapclientControl::Player,
    ];
    if player == mbv_config::Player::Alsa {
        controls.push(SnapclientControl::Soundcard);
        controls.push(SnapclientControl::Latency);
    }
    controls.push(SnapclientControl::Mixer);
    controls
}

/// The pick menu one Snapclient pick control opens: its control, the rows it
/// offers, and the cursor on the choice it shows now.
///
/// `None` for a text control. The paint and the content cursor's activation
/// both read this, so a press on the pick and Enter on its entry open the same
/// menu.
#[must_use]
pub fn snapclient_choice_menu(field: &str, snapcast: &GuiSettingsSnapcast) -> Option<ChoiceMenu> {
    match field {
        SNAPCLIENT_MIXER_FIELD => Some(ChoiceMenu::new(
            SNAPCLIENT_MIXER_FIELD,
            &SNAPCLIENT_MIXERS,
            Some(snapcast.snapclient_mixer),
        )),
        SNAPCLIENT_PLAYER_FIELD => Some(ChoiceMenu::new(
            SNAPCLIENT_PLAYER_FIELD,
            &SNAPCLIENT_PLAYERS,
            Some(snapcast.snapclient_player),
        )),
        _ => None,
    }
}

/// The command the pick `field` sends for the row `cursor` names, or `None`
/// for a text control or a cursor past the pick's rows.
#[must_use]
pub fn snapclient_choice_command(field: &str, cursor: usize) -> Option<SnapcastSettingsCommand> {
    match field {
        SNAPCLIENT_MIXER_FIELD => SNAPCLIENT_MIXERS
            .get(cursor)
            .copied()
            .map(|mixer| SnapcastSettingsCommand::SnapclientMixer { mixer }),
        SNAPCLIENT_PLAYER_FIELD => SNAPCLIENT_PLAYERS
            .get(cursor)
            .copied()
            .map(|player| SnapcastSettingsCommand::SnapclientPlayer { player }),
        _ => None,
    }
}

/// The Library layouts the Subsonic form's pick offers, in menu order (change
/// `unify-service-setup-lifecycle`, design D9): the value the form's field
/// holds and the label the pick paints. The grouped shape comes first because
/// it is the one the spec names first, and a form that holds no value shows the
/// album-only default the commit would write.
pub const SUBSONIC_LAYOUTS: [(&str, &str); 2] = [
    (SUBSONIC_LAYOUT_GROUPED, "Groups, then albums"),
    (SUBSONIC_LAYOUT_ALBUM_ONLY, "Albums only"),
];

/// The layout the Subsonic form's pick shows now: the value its field holds, or
/// the album-only default a form the fill has not reached yet paints — the
/// value the commit writes for a field that names none.
#[must_use]
fn subsonic_layout_value(values: &[String]) -> &str {
    field_index(SetupCard::Subsonic, SUBSONIC_LAYOUT_FIELD)
        .and_then(|index| values.get(index))
        .filter(|value| !value.is_empty())
        .map_or(SUBSONIC_LAYOUT_ALBUM_ONLY, String::as_str)
}

/// The row the Subsonic form's Library layout pick shows now: the layout its
/// field holds, or the first row while it names none of them.
#[must_use]
pub fn subsonic_layout_index(values: &[String]) -> usize {
    let current = subsonic_layout_value(values);
    SUBSONIC_LAYOUTS
        .iter()
        .position(|(value, _)| *value == current)
        .unwrap_or(0)
}

/// The menu the Subsonic form's Library layout pick opens (change
/// `unify-service-setup-lifecycle`, design D9): the two layouts the spec names,
/// with the cursor on the layout the form shows now. A pick is a field of the
/// form (design D2), so the menu reads the field the fill wrote and carries no
/// saved fact of its own — and the same builder serves the paint and the
/// content cursor's activation, as the Snapclient picks' does.
#[must_use]
pub fn subsonic_layout_menu(values: &[String]) -> ChoiceMenu {
    ChoiceMenu {
        field: SUBSONIC_LAYOUT_FIELD,
        cursor: subsonic_layout_index(values),
        entries: SUBSONIC_LAYOUTS.len(),
    }
}

/// The layout value the pick's row `index` names, or `None` for a cursor past
/// its rows: the value one choice writes into the form's field.
#[must_use]
pub fn subsonic_layout_at(index: usize) -> Option<&'static str> {
    SUBSONIC_LAYOUTS.get(index).map(|(value, _)| *value)
}

/// One Service page that paints the setup footer (the page's visible
/// fields): Emby, Audiobookshelf, Subsonic, and the Snapcast card. Feeds paints
/// no footer, so it names no setup card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupCard {
    Emby,
    Audiobookshelf,
    Subsonic,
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

    /// The button's painted label. Save paints its progress label while the
    /// attempt runs, as the connection page's Save does.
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
/// Remove) and whether an attempt runs (which gates Save and Test).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupFacts {
    pub configured: bool,
    pub busy: bool,
}

impl SetupFacts {
    /// Whether one action acts on these facts. Save and Test act while no
    /// attempt runs — the dirty check is gone, so a Save sends whatever the
    /// fields hold and a Test checks those fields whatever is saved (change
    /// `unify-service-setup-lifecycle`, design D2, D7), and Remove needs a
    /// saved setup to remove.
    #[must_use]
    pub fn enables(self, action: FooterAction) -> bool {
        match action {
            FooterAction::Save | FooterAction::Test => !self.busy,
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
                busy: setup.busy,
            }
        }
        SetupCard::Audiobookshelf => {
            let setup = content.audiobookshelf_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                busy: setup.busy,
            }
        }
        SetupCard::Subsonic => {
            let setup = content.subsonic_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                busy: setup.busy,
            }
        }
        SetupCard::Snapcast => {
            let snapcast = content.snapcast();
            SetupFacts {
                configured: snapcast.configured(),
                busy: snapcast.setup.busy,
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
/// passes its own form and the ask never derives it from the card (the
/// Snapcast preferences well's hold is not its card's setup form). The card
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
        SetupCard::Snapcast => &SNAPCAST_SETUP_RULES,
    }
}

/// The index of `field` in a card's rule order, or `None` when no field
/// answers to that name.
#[must_use]
pub fn field_index(card: SetupCard, field: &str) -> Option<usize> {
    field_rules(card).iter().position(|rule| rule.name == field)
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
/// through [`snapcast_values`]: its frame carries the committed five fields.
#[must_use]
pub fn filled_values(card: SetupCard, committed: &GuiSettingsSetup) -> Vec<String> {
    field_rules(card)
        .iter()
        .map(|rule| saved_value(rule.name, committed))
        .collect()
}

/// The Snapcast card's field values (change `unify-service-setup-lifecycle`,
/// design D4): the frame's committed five fields, in
/// [`SNAPCAST_SETUP_RULES`] order. The form has no secret, so every value
/// fills from the saved one.
#[must_use]
pub fn snapcast_values(snapcast: &GuiSettingsSnapcast) -> Vec<String> {
    snapcast.setup.committed.to_vec()
}

/// The saved value the field `name` fills with: the server URL and the account
/// name come from the frame's committed values, and every other field — the
/// secret — fills empty (design D4).
fn saved_value(name: &str, committed: &GuiSettingsSetup) -> String {
    match name {
        "serverUrl" => committed.committed_server_url.clone(),
        "username" => committed.committed_username.clone(),
        // The Subsonic form's pick fills from the layout in force, so it shows
        // the shape the configuration names (change
        // `unify-service-setup-lifecycle`, design D9). A form with no pick
        // leaves this empty.
        SUBSONIC_LAYOUT_FIELD => committed.layout.clone(),
        _ => String::new(),
    }
}

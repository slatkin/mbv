//! A Services card's setup form, as the paint and the content cursor both read
//! it (PR 1091 review, 2026-12-03): the four footer buttons with their enabled
//! facts, the fields each well paints, and the dirty rules the enabled facts
//! read. One module owns both sides' answers, so the cursor's stops and the
//! paint's controls cannot disagree: the card paints the buttons and fields
//! this module lists, and the card's entries walk the same lists.
//!
//! The enabled facts are the connection page's rule: Save and Cancel answer a
//! draft that differs from the saved setup, Test and Clear answer a saved
//! setup, and Save keeps no fact of its own while an attempt runs. A footer
//! button that is not enabled is painted unavailable and refuses its
//! activation, so a disabled control never runs its command.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::services::{GuiSettingsSetup, GuiSettingsSnapcast};
use crate::bridge::settings::SnapcastSettingsCommand;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::SettingsWellField;

use super::entries::entry_id;
use super::state::{
    AudiobookshelfSetupDraft, ChoiceMenu, EmbySetupDraft, SNAPCLIENT_MIXERS, SNAPCLIENT_PLAYERS,
    SettingsForm, SettingsState, SettingsUiState, SubsonicSetupDraft,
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
}

/// One of a setup card's four footer buttons, as the paint and the cursor name
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FooterAction {
    /// Submits the draft.
    Save,
    /// Reverts the draft to the committed values.
    Cancel,
    /// Checks the typed values without saving them.
    Test,
    /// Removes the saved setup after its confirmation.
    Clear,
}

impl FooterAction {
    /// The action's wire name, as its entry id names it.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::Cancel => "cancel",
            Self::Test => "test",
            Self::Clear => "clear",
        }
    }

    /// The button's painted label. Save paints its progress label while the
    /// attempt runs, as the connection page's Save does.
    #[must_use]
    pub fn label(self, busy: bool) -> &'static str {
        match self {
            Self::Save if busy => "Checking…",
            Self::Save => "Save",
            Self::Cancel => "Cancel",
            Self::Test => "Test",
            Self::Clear => "Clear",
        }
    }

    /// The button kind the card paints.
    #[must_use]
    pub fn kind(self) -> ButtonKind {
        match self {
            Self::Save => ButtonKind::Primary,
            Self::Cancel | Self::Test => ButtonKind::Secondary,
            Self::Clear => ButtonKind::Destructive,
        }
    }
}

/// The four footer buttons a setup card paints, in paint order.
pub const FOOTER_ACTIONS: [FooterAction; 4] = [
    FooterAction::Save,
    FooterAction::Cancel,
    FooterAction::Test,
    FooterAction::Clear,
];

/// The facts a card's footer reads: whether a saved setup exists (which gates
/// Test and Clear), whether an attempt runs (which keeps Save from sending a
/// second one), and whether the draft differs from the saved setup (which
/// gates Save and Cancel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupFacts {
    pub configured: bool,
    pub busy: bool,
    pub dirty: bool,
}

impl SetupFacts {
    /// Whether one action acts on these facts.
    #[must_use]
    pub fn enables(self, action: FooterAction) -> bool {
        match action {
            FooterAction::Save => self.dirty && !self.busy,
            FooterAction::Cancel => self.dirty,
            FooterAction::Test | FooterAction::Clear => self.configured,
        }
    }
}

/// The facts one card's footer reads, off the shown frame and the window's
/// drafts.
#[must_use]
pub fn setup_facts(
    card: SetupCard,
    content: &GuiSettingsContent,
    ui: &SettingsUiState,
) -> SetupFacts {
    match card {
        SetupCard::Emby => {
            let setup = content.emby_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                busy: setup.busy,
                dirty: emby_dirty(ui, setup),
            }
        }
        SetupCard::Audiobookshelf => {
            let setup = content.audiobookshelf_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                busy: setup.busy,
                dirty: audiobookshelf_dirty(ui, setup),
            }
        }
        SetupCard::Subsonic => {
            let setup = content.subsonic_setup();
            SetupFacts {
                configured: setup.saved_setup.configured(),
                busy: setup.busy,
                dirty: subsonic_dirty(ui, setup),
            }
        }
        SetupCard::Snapcast => {
            let snapcast = content.snapcast();
            SetupFacts {
                configured: snapcast.configured(),
                busy: snapcast.setup.busy,
                dirty: snapcast_dirty(snapcast),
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
pub fn footer_acts(
    card: SetupCard,
    action: FooterAction,
    content: &GuiSettingsContent,
    ui: &SettingsUiState,
) -> bool {
    service_enabled(card, content) && setup_facts(card, content, ui).enables(action)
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
        field.cursor = cursor_id == Some(id.as_str());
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

/// Whether the Emby form's draft differs from the committed values (the
/// Emby page's dirty rule): the server URL differs, the username differs
/// from the committed one, or the password the user typed is non-empty —
/// the committed username is stored in the setup and compared, while the
/// committed secret is never in a frame, so a typed secret is the change.
#[must_use]
pub fn emby_dirty(ui: &SettingsUiState, committed: &GuiSettingsSetup) -> bool {
    match &ui.emby_setup {
        Some(draft) => {
            draft.server_url != committed.committed_server_url
                || draft.username != committed.committed_username
                || !draft.password.is_empty()
        }
        None => false,
    }
}

/// Whether the Audiobookshelf form's draft differs from the committed values,
/// as [`emby_dirty`] reads Emby's.
#[must_use]
pub fn audiobookshelf_dirty(ui: &SettingsUiState, committed: &GuiSettingsSetup) -> bool {
    match &ui.audiobookshelf_setup {
        Some(draft) => {
            draft.server_url != committed.committed_server_url || !draft.api_key.is_empty()
        }
        None => false,
    }
}

/// The Subsonic form's dirty rule, as [`emby_dirty`] reads Emby's: the form is
/// Emby's shape, a server URL, an account name, and a password.
#[must_use]
pub fn subsonic_dirty(ui: &SettingsUiState, committed: &GuiSettingsSetup) -> bool {
    match &ui.subsonic_setup {
        Some(draft) => {
            draft.server_url != committed.committed_server_url
                || draft.username != committed.committed_username
                || !draft.password.is_empty()
        }
        None => false,
    }
}

/// Whether the Snapcast form's fields differ from the committed setup (the
/// Snapcast page's dirty rule): any of the five typed fields differs from the
/// committed setup's, where no saved setup commits empty values. The Snapcast
/// form lives in the core, so its typed values and the committed ones ride
/// the frame rather than a window draft; both carry a TLS host's `wss://`
/// prefix, so a saved TLS setup is not dirty.
#[must_use]
pub fn snapcast_dirty(snapcast: &GuiSettingsSnapcast) -> bool {
    let setup = &snapcast.setup;
    [
        &setup.host,
        &setup.port,
        &setup.ca_file,
        &setup.cert_file,
        &setup.key_file,
    ]
    .into_iter()
    .ne(setup.committed.iter())
}

/// The draft a Service form starts from, with the typed username, password,
/// and API key cleared: the empty Emby form over `server_url`.
#[must_use]
pub fn emby_draft(committed: &GuiSettingsSetup) -> EmbySetupDraft {
    EmbySetupDraft {
        server_url: committed.committed_server_url.clone(),
        username: committed.committed_username.clone(),
        password: String::new(),
    }
}

/// The empty Audiobookshelf form over the committed server URL, as
/// [`emby_draft`] builds Emby's. The API key never seeds: an empty field
/// keeps the saved key (change `per-source-settings-pages`).
#[must_use]
pub fn audiobookshelf_draft(committed: &GuiSettingsSetup) -> AudiobookshelfSetupDraft {
    AudiobookshelfSetupDraft {
        server_url: committed.committed_server_url.clone(),
        api_key: String::new(),
    }
}

/// The empty Subsonic form over the committed server URL and account name, as
/// [`emby_draft`] builds Emby's (change `add-subsonic-service`, design D9). The
/// password never seeds: an empty field keeps the saved credential.
#[must_use]
pub fn subsonic_draft(committed: &GuiSettingsSetup) -> SubsonicSetupDraft {
    SubsonicSetupDraft {
        server_url: committed.committed_server_url.clone(),
        username: committed.committed_username.clone(),
        password: String::new(),
    }
}

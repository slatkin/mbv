//! A Services card's setup form, as the paint and the content cursor both read
//! it (PR 1091 review, 2026-12-03): the four footer buttons with their enabled
//! facts, the fields each well paints, and the dirty rules the enabled facts
//! read. One module owns both sides' answers, so the cursor's stops and the
//! paint's controls cannot disagree: the card paints the buttons and fields
//! this module lists, and the card's entries walk the same lists.
//!
//! The enabled facts are the Sources pane's rule: Save and Cancel answer a
//! draft that differs from the saved setup, Test and Clear answer a saved
//! setup, and Save keeps no fact of its own while an attempt runs. A footer
//! button that is not enabled is painted unavailable and refuses its
//! activation, so a disabled control never runs its command (the same refusal
//! the sidebar's disabled section slot makes).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::services::{GuiServiceEntry, GuiSettingsSnapcast};
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::SettingsWellField;

use super::entries::entry_id;
use super::state::{
    AudiobookshelfSetupDraft, EmbySetupDraft, SettingsForm, SettingsState, SettingsUiState,
};

/// The Emby setup well's fields, in paint order: the `data-settings-field`
/// name of each, which the well paints and the cursor walks. The list is the
/// one source of both, so a field cannot paint without a cursor stop.
pub const EMBY_SETUP_FIELDS: [&str; 3] = ["serverUrl", "username", "password"];

/// The Audiobookshelf setup well's fields, in paint order.
pub const AUDIOBOOKSHELF_SETUP_FIELDS: [&str; 2] = ["serverUrl", "apiKey"];

/// The Snapclient mixer control's name, as the well's pick and the content
/// cursor's fifth stop name it (change `snapclient-local-options`): the
/// preference well's one choice control, which Enter opens instead of typing
/// into.
pub const SNAPCLIENT_MIXER_FIELD: &str = "snapclientMixer";

/// The Snapcast card's Snapclient preference well's controls, in paint order:
/// the host and port overrides, then the soundcard and the local latency (the
/// per-machine options, `snapclient-local-options`), then the mixer pick. The
/// well paints only while Snapcast has a saved setup. Every control here is a
/// content entry, so the cursor visits exactly the controls the well paints;
/// the four before the mixer are text fields, which [`mark_fields`] marks.
pub const SNAPCAST_PREFERENCE_FIELDS: [&str; 5] = [
    "snapclientHost",
    "snapclientPort",
    "snapclientSoundcard",
    "snapclientLatency",
    SNAPCLIENT_MIXER_FIELD,
];

/// The Snapcast setup well's fields, in paint order.
pub const SNAPCAST_SETUP_FIELDS: [&str; 2] = ["snapcastHost", "snapcastPort"];

/// One Services card that paints the setup footer (the Sources pane's visible
/// fields): Emby, Audiobookshelf, and the Snapcast card. Feeds paints no
/// footer, so it names no setup card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupCard {
    Emby,
    Audiobookshelf,
    Snapcast,
}

impl SetupCard {
    /// The setup card a Services entry names, or `None` for a Service that
    /// paints no setup footer (Feeds).
    #[must_use]
    pub fn of(entry: GuiServiceEntry) -> Option<Self> {
        match entry {
            GuiServiceEntry::Emby => Some(Self::Emby),
            GuiServiceEntry::Audiobookshelf => Some(Self::Audiobookshelf),
            GuiServiceEntry::Feeds => None,
        }
    }

    /// The card's wire name, as its entry ids name it.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Emby => "emby",
            Self::Audiobookshelf => "audiobookshelf",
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
    /// attempt runs, as the Sources pane's Save does.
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
                configured: setup.configured,
                busy: setup.busy,
                dirty: emby_dirty(ui, &setup.committed_server_url),
            }
        }
        SetupCard::Audiobookshelf => {
            let setup = content.audiobookshelf_setup();
            SetupFacts {
                configured: setup.configured,
                busy: setup.busy,
                dirty: audiobookshelf_dirty(ui, &setup.committed_server_url),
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

/// Whether one card's footer action acts: the fact the paint reads for its
/// disabled state and the cursor's activation reads before it sends.
#[must_use]
pub fn footer_acts(
    card: SetupCard,
    action: FooterAction,
    content: &GuiSettingsContent,
    ui: &SettingsUiState,
) -> bool {
    setup_facts(card, content, ui).enables(action)
}

/// Mark each of a well's fields with the facts both sides read: the entry id
/// the content cursor names it by, whether the cursor rests on it, and whether
/// it is the field the keyboard was asked for. `fields` and `names` are one
/// well's controls in paint order, and the well builds its fields from the
/// names it passes here, so a painted field cannot miss its cursor stop. A
/// control that is not a text field — the Snapclient mixer pick, which closes
/// [`SNAPCAST_PREFERENCE_FIELDS`] — marks itself, and the pair walk stops at
/// the well's last field.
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
    names: &[&str],
    card: SetupCard,
    form: SettingsForm,
    cursor_id: Option<&str>,
) {
    let ask = settings.ui.peek().focus_request.clone();
    for (field, name) in fields.iter_mut().zip(names) {
        let id = entry_id::service_field(card, name);
        field.cursor = cursor_id == Some(id.as_str());
        field.open = Some(ask.as_ref().is_some_and(|ask| ask.focuses(form, name)));
        let ask_settings = settings.clone();
        let ask_field = String::from(*name);
        field.on_focus = Some(Callback::new(move |()| {
            ask_settings.ask_settings_field(form, &ask_field);
        }));
        field
            .input_attrs
            .push(Attribute::new("data-settings-entry", id, None, false));
    }
}

/// Whether the Emby form's draft differs from the committed values (the
/// Sources pane's dirty rule): the server URL differs, or the username or
/// password the user typed is non-empty — the committed username is not
/// stored and the committed secret is never in a frame, so a typed secret is
/// the change.
#[must_use]
pub fn emby_dirty(ui: &SettingsUiState, committed_server_url: &str) -> bool {
    match &ui.emby_setup {
        Some(draft) => {
            draft.server_url != committed_server_url
                || !draft.username.is_empty()
                || !draft.password.is_empty()
        }
        None => false,
    }
}

/// Whether the Audiobookshelf form's draft differs from the committed values,
/// as [`emby_dirty`] reads Emby's.
#[must_use]
pub fn audiobookshelf_dirty(ui: &SettingsUiState, committed_server_url: &str) -> bool {
    match &ui.audiobookshelf_setup {
        Some(draft) => draft.server_url != committed_server_url || !draft.api_key.is_empty(),
        None => false,
    }
}

/// Whether the Snapcast form's fields differ from the committed setup (the
/// Sources pane's dirty rule): the typed host or port differs from the saved
/// one, where no saved setup commits empty values. The Snapcast form lives in
/// the core, so its typed values ride the frame rather than a window draft.
#[must_use]
pub fn snapcast_dirty(snapcast: &GuiSettingsSnapcast) -> bool {
    let setup = &snapcast.setup;
    setup.host != snapcast.host.clone().unwrap_or_default()
        || setup.port
            != snapcast
                .port
                .map_or_else(String::new, |port| port.to_string())
}

/// The draft a Service form starts from, with the typed username, password,
/// and API key cleared: the empty Emby form over `server_url`.
#[must_use]
pub fn emby_draft(server_url: &str) -> EmbySetupDraft {
    EmbySetupDraft {
        server_url: server_url.to_owned(),
        username: String::new(),
        password: String::new(),
    }
}

/// The empty Audiobookshelf form over `server_url`, as [`emby_draft`] builds
/// Emby's.
#[must_use]
pub fn audiobookshelf_draft(server_url: &str) -> AudiobookshelfSetupDraft {
    AudiobookshelfSetupDraft {
        server_url: server_url.to_owned(),
        api_key: String::new(),
    }
}

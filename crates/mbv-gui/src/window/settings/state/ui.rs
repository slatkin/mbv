//! The Settings screen's interaction state and its store (the port of
//! `state.ts`'s module-level stores): the pane and the cursors, the keyboard
//! hold and the field it was asked for, each setup page's field values, the
//! feed draft, and the
//! [`SettingsState`] the root provides. The store's methods live in
//! [`super`], so a reader finds the state here and its behaviour there.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{FormFieldRule, FormRefusal, Requirement};
use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard};

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::window::channel::CoreLink;
use crate::window::settings::pick_menu::PickMenuState;
use crate::window::settings::pin::PinnedSettings;
use crate::window::settings::service_setup::{self, SetupCard};

/// The pane the keyboard is on — and the one Mini paints (`state.ts`'s
/// `SettingsPane`, design D11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPane {
    Sidebar,
    Content,
}

/// The form a focused text field belongs to (`state.ts`'s `SettingsForm`,
/// design D11, step 3): the fact the key router reads before it types into
/// the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsForm {
    EmbySetup,
    AudiobookshelfSetup,
    /// The Subsonic setup form; its Save, Cancel, Test, and Clear are the
    /// Service page's four footer actions (change `add-subsonic-service`,
    /// design D9).
    SubsonicSetup,
    Feed,
    /// The OPDS setup form (change `add-opds-ebook-reader`, design D3): its
    /// Save, Test, and Remove are the page's footer actions, and its password
    /// field holds the keyboard while the user types it.
    OpdsSetup,
    /// The Snapcast setup form, whose Enter submits it and whose Esc cancels
    /// it. The local Snapclient's fields and its two picks are fields of that
    /// form (change `unify-service-setup-lifecycle`, design D2, D10), so they
    /// hold the keyboard through this one form.
    SnapcastSetup,
    /// The Filesystem page's optional Library name override field.
    FilesystemName,
}

/// The field a form's well is asked for (`SettingsUiState::focus_request`):
/// the form, and the field within it — the `data-settings-field` name the well
/// paints. A well is always visible and mounts with no hold, so the content
/// cursor's field entry names the one field that takes the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldAsk {
    pub form: SettingsForm,
    pub field: String,
}

impl FieldAsk {
    /// The ask for one field of one form.
    #[must_use]
    pub fn new(form: SettingsForm, field: &str) -> Self {
        Self {
            form,
            field: field.to_owned(),
        }
    }

    /// Whether this ask puts the keyboard in `form`'s `field`.
    #[must_use]
    pub fn focuses(&self, form: SettingsForm, field: &str) -> bool {
        self.form == form && self.field == field
    }
}

/// One setup page's field values (change `unify-service-setup-lifecycle`,
/// design D2): the card the list belongs to, its values in that card's rule
/// order, and the `saved` count the fill last saw (design D4), so a repeated
/// frame refills nothing. A Submit sends every value and keeps the secret
/// here: no frame carries a credential back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupFields {
    pub card: SetupCard,
    pub values: Vec<String>,
    /// The frame's saved count when the fill last wrote this list.
    pub saved: u64,
}

/// The feed add or edit form's fields (`state.ts`'s `FeedFormDraft`, design
/// D9). `identity` is the subscription URL an edit addresses; `None` on an
/// add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedFormDraft {
    pub identity: Option<String>,
    pub name: String,
    pub url: String,
    pub kind: mbv_queue::FeedKind,
    /// The open kind menu's cursor, an index into [`FEED_KINDS`]; `None`
    /// while the menu is closed. the former client `<select>` drew its own options,
    /// so the port keeps the menu's one UI fact beside the draft it edits
    /// and lets it die with the form.
    pub kind_menu: Option<usize>,
    /// The submit's refusal, naming the field it paints under; `None` while
    /// the form reports none (change `per-source-settings-pages`, design D11).
    /// The draft lives in the GUI, so the refusal does too.
    pub refusal: Option<FormRefusal>,
}

impl FeedFormDraft {
    /// Keep `refusal` as the form's report: the field it names paints the
    /// message, and the form stays open (design D11).
    pub fn refuse(&mut self, refusal: FormRefusal) {
        self.refusal = Some(refusal);
    }

    /// Drop the refusal when it names `field` (design D11 *Timing*): the
    /// field's own keystroke clears it, and a keystroke in another field
    /// leaves it standing.
    pub fn clear_refusal_in(&mut self, field: &str) {
        FormRefusal::clear_in(&mut self.refusal, field);
    }
}

/// The feed form's fields, in paint order (change `per-source-settings-pages`,
/// design D11): the name, which only an add fetches and which may be empty, and
/// the URL, which an add must hold. The core holds no feed rules — the draft
/// lives in the GUI — so the form declares them here, and its paint, its
/// submit, and its refusal all read this one pair.
pub const FEED_NAME_RULE: FormFieldRule = FormFieldRule::new("name", "Name", Requirement::Optional);
pub const FEED_URL_RULE: FormFieldRule = FormFieldRule::new("url", "URL", Requirement::Required);

/// The feed form's Name rule: an add may leave the name empty because it
/// fetches the feed's title, and an edit must hold one because it renames a
/// subscription that keeps the name it shows (design D11). The field's paint
/// and the form's check both read this one answer, so the mark and the refusal
/// cannot disagree.
#[must_use]
pub const fn feed_name_rule(editing: bool) -> FormFieldRule {
    FormFieldRule::new(
        FEED_NAME_RULE.name,
        FEED_NAME_RULE.label,
        if editing {
            Requirement::Required
        } else {
            Requirement::Optional
        },
    )
}

/// The kinds the feed form offers, in the former client `<select>`'s option order.
pub const FEED_KINDS: [mbv_queue::FeedKind; 2] =
    [mbv_queue::FeedKind::Audio, mbv_queue::FeedKind::Video];

/// The mixers the Snapclient mixer pick offers, in menu order (change
/// `snapclient-local-options`, design D1): the default first — no `--mixer`
/// argument, so snapclient's own mixer applies — then the four values the
/// closed set carries, so no menu names a value `snapclient` refuses.
pub const SNAPCLIENT_MIXERS: [Option<mbv_config::Mixer>; 5] = [
    None,
    Some(mbv_config::Mixer::Software),
    Some(mbv_config::Mixer::Hardware),
    Some(mbv_config::Mixer::Script),
    Some(mbv_config::Mixer::None),
];

/// The players the Snapclient player pick offers, in menu order: the two
/// backends the closed set carries. Pulse is the default, so it is a row of
/// its own rather than a separate default entry.
pub const SNAPCLIENT_PLAYERS: [mbv_config::Player; 2] =
    [mbv_config::Player::Pulse, mbv_config::Player::Alsa];

/// One open Snapclient pick menu: the pick's `data-settings-field` name, the
/// row its cursor rests on, and how many rows it offers. The mixer and the
/// player picks share the one state, because only one menu is open at a time;
/// the entries count lets the cursor stay inside the list it opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceMenu {
    pub field: &'static str,
    pub cursor: usize,
    pub entries: usize,
}

impl ChoiceMenu {
    /// The menu a pick opens: its name, its rows' count, and the cursor on the
    /// row it shows now — the first row while it shows no saved choice.
    #[must_use]
    pub fn new<T: PartialEq>(field: &'static str, choices: &[T], current: Option<T>) -> Self {
        Self {
            field,
            cursor: snapclient_choice_index(choices, current),
            entries: choices.len(),
        }
    }
}

/// The row one choice list shows now: the saved choice's row, or the first row
/// while it shows none. A pick's menu opens there and paints its chosen entry
/// there.
#[must_use]
pub fn snapclient_choice_index<T: PartialEq>(choices: &[T], current: Option<T>) -> usize {
    current
        .and_then(|current| choices.iter().position(|choice| *choice == current))
        .unwrap_or(0)
}

/// The kind `index` names, while it is one of [`FEED_KINDS`].
#[must_use]
pub fn feed_kind_at(index: usize) -> Option<mbv_queue::FeedKind> {
    FEED_KINDS.get(index).copied()
}

/// The binding target a capture waits on (`state.ts`'s `capture`, design D6):
/// the frame's own target grammar — an action id, `prefix:<action id>`, or
/// `prefix`. `sent` marks the capture that sent its `keysCapture` and waits
/// for the next frame's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub target: String,
    pub sent: bool,
}

/// The content cursor's follow into a later frame (`output-priority` design D8):
/// the Output priority card row an act moved, by its entry id, and the ranked
/// group the act was sent over.
///
/// The frame an act brings is the one whose ranked group differs from this one,
/// so a frame that arrives first and still paints the old ranking leaves the
/// follow waiting instead of landing the cursor on the row's old place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCursor {
    /// The entry id the content cursor lands on: the row's device identity.
    pub id: String,
    /// The device ids the ranked group held when the act was sent, in rank order.
    pub ranked: Vec<OutputDeviceId>,
}

impl PendingCursor {
    /// The follow the act of `id` leaves over `card`.
    #[must_use]
    pub fn new(id: &str, card: &OutputPriorityCard) -> Self {
        Self {
            id: id.to_owned(),
            ranked: ranked_devices(card),
        }
    }

    /// Whether `card` shows the act: its ranked group is no longer the one the
    /// act was sent over. Every act that sends changes that group.
    #[must_use]
    pub fn shows_act(&self, card: &OutputPriorityCard) -> bool {
        self.ranked != ranked_devices(card)
    }
}

/// The device ids of `card`'s ranked group, in rank order.
#[must_use]
fn ranked_devices(card: &OutputPriorityCard) -> Vec<OutputDeviceId> {
    card.ranked.iter().map(|row| row.device.clone()).collect()
}

/// The Settings screen's interaction state (`state.ts`'s `SettingsUiState`).
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsUiState {
    /// The pane the keyboard is on (design D11): the sidebar or the content.
    /// In Mini it is also the pane that paints.
    pub pane: SettingsPane,
    /// The sidebar's cursor, an index into the frame's `sections`.
    pub sidebar_cursor: usize,
    /// The content pane's cursor, an index into the section's entries.
    pub content_cursor: usize,
    /// The entry id the content cursor follows into the next frame
    /// (`output-priority` design D8): an act that moves the Output priority
    /// card's row changes the row's index, so the cursor keeps the device by its
    /// id, and the frame the act brings lands the cursor on that id. `None` while
    /// no act waits for its frame.
    pub pending_cursor: Option<PendingCursor>,
    /// Whether the cursor paints: a screen key shows it and a pointer press
    /// hides it, like `:focus-visible`. A pointer user sees no row that looks
    /// picked.
    pub keyboard: bool,
    /// The section the last frame showed: a change re-anchors the sidebar
    /// cursor and drops the content cursor and every fill. `None` before the
    /// first open frame.
    pub section: Option<crate::bridge::frame::settings::GuiSettingsSection>,
    /// The binding target a capture waits on, or `None`.
    pub capture: Option<Capture>,
    /// The marked ids of each touched choice list, by the row's setting name,
    /// in mark order; a row the user has not marked yet falls back to the
    /// frame's `selected` flags. The pair list keeps the TypeScript record's
    /// insertion order, which the apply command's `selected` preserves.
    pub choice_marks: Vec<(String, Vec<String>)>,
    /// The form whose text field holds the keyboard (design D11, step 3), or
    /// `None`. A field's DOM focus events set and clear it, and so does the act
    /// that puts the keyboard in a setup form.
    pub text_field: Option<SettingsForm>,
    /// The field the keyboard was asked for: the content cursor's field entry,
    /// run by its press or by Enter. A setup well is always visible, so it does
    /// not take the keyboard on mount: the asked field takes the DOM focus
    /// while this names it, and the hold drops with it (PR 1091 review,
    /// 2026-12-03).
    pub focus_request: Option<FieldAsk>,
    /// Each setup page's field values (change
    /// `unify-service-setup-lifecycle`, design D2), one list per card, in that
    /// card's rule order. Only the fill and a field's own keystroke write them
    /// (design D4).
    pub setup_fields: Vec<SetupFields>,
    /// The secret fields that show their typed text now (design D6): the card
    /// and the field's name. A field starts hidden, its own show/hide control
    /// and its content entry flip it, and the fill drops the card's entries, so
    /// a field returns to hidden whenever its values refill (design D4).
    pub shown_secrets: Vec<(SetupCard, String)>,
    /// The feed add or edit draft; `None` while no feed form is open.
    pub feed_form: Option<FeedFormDraft>,
    /// The refusal a setup form reported and the content cursor and the DOM
    /// focus have moved to (design D11 *Timing*). The frame carries the same
    /// refusal until its field takes a keystroke, so this fact keeps the move
    /// to once per refusal; a frame that reports none clears it.
    pub focused_refusal: Option<FormRefusal>,
    /// The open pick menu, or `None` while none is open (change
    /// `snapclient-local-options`; change `unify-service-setup-lifecycle`,
    /// design D2, D9 makes every pick a field of its form): the Snapclient mixer
    /// and player picks and the Subsonic form's Library layout pick. Only one
    /// menu is open at a time, so the screen holds one, and it reads each pick's
    /// value from the form's own field: only the open fact and its cursor live
    /// here.
    pub choice_menu: Option<ChoiceMenu>,
    /// The library whose icon choices the Library section lists in place, by
    /// the `<service>:<library id>` key its row's entry names (`add-miniview-navigation-rail`
    /// design D6: the card opens them as the routes card opens a library's
    /// devices, and the open row is window state). `None` while no list is
    /// open, and one library's list is open at a time.
    pub open_library_icons: Option<String>,
    /// Draft text for the Filesystem page's Library name override field;
    /// `None` until the user edits it (falls back to the frame's saved name).
    pub filesystem_name_draft: Option<String>,
}

impl SettingsUiState {
    /// The state a freshly opened screen starts with (`state.ts`'s
    /// `initialSettingsUi`).
    #[must_use]
    pub fn initial() -> Self {
        Self {
            pane: SettingsPane::Sidebar,
            sidebar_cursor: 0,
            content_cursor: 0,
            pending_cursor: None,
            keyboard: false,
            section: None,
            capture: None,
            choice_marks: Vec::new(),
            text_field: None,
            focus_request: None,
            setup_fields: Vec::new(),
            shown_secrets: Vec::new(),
            feed_form: None,
            focused_refusal: None,
            choice_menu: None,
            open_library_icons: None,
            filesystem_name_draft: None,
        }
    }

    /// The fill record of one card's field list, or `None` while the fill has
    /// not written it (design D4).
    pub(super) fn setup_list(&self, card: SetupCard) -> Option<&SetupFields> {
        self.setup_fields.iter().find(|list| list.card == card)
    }

    /// The index of one card's field list, inserting the empty list a card the
    /// fill has not reached yet paints (design D2).
    fn setup_list_index(&mut self, card: SetupCard) -> usize {
        if let Some(index) = self.setup_fields.iter().position(|list| list.card == card) {
            return index;
        }
        self.setup_fields.push(SetupFields {
            card,
            values: service_setup::empty_values(card),
            saved: 0,
        });
        self.setup_fields.len() - 1
    }

    /// One card's field values, for the write a field's own keystroke makes
    /// (design D2).
    pub(super) fn setup_values_mut(&mut self, card: SetupCard) -> &mut Vec<String> {
        let index = self.setup_list_index(card);
        &mut self.setup_fields[index].values
    }

    /// Write one card's fill (design D4): the saved values and the saved count
    /// they came from, so a repeated frame refills nothing, and the card's
    /// secret fields return to hidden (design D6).
    pub(super) fn fill_setup_fields(&mut self, card: SetupCard, values: Vec<String>, saved: u64) {
        let index = self.setup_list_index(card);
        self.setup_fields[index].values = values;
        self.setup_fields[index].saved = saved;
        self.shown_secrets.retain(|(shown, _)| *shown != card);
    }

    /// Whether the secret field `field` of `card` shows its typed text now
    /// (change `unify-service-setup-lifecycle`, design D6).
    pub(super) fn secret_shown(&self, card: SetupCard, field: &str) -> bool {
        self.shown_secrets
            .iter()
            .any(|(shown, name)| *shown == card && name == field)
    }

    /// Flip one secret field's shown fact (design D6): the control's press and
    /// its content entry's activation both land here.
    pub(super) fn toggle_secret_shown(&mut self, card: SetupCard, field: &str) {
        if self.secret_shown(card, field) {
            self.shown_secrets
                .retain(|(shown, name)| !(*shown == card && name == field));
            return;
        }
        self.shown_secrets.push((card, field.to_owned()));
    }
}

/// The Settings screen's interaction store (D15): the port of `state.ts`'s
/// module-level stores as one context-provided struct. The root creates it
/// once and provides it as context; the key router and the painters read and
/// write it. A clone shares every field's storage, so the key router's
/// closure and the painters see one state.
#[derive(Clone)]
pub struct SettingsState {
    /// The screen's interaction state (`state.ts`'s `settingsUi`).
    pub ui: Signal<SettingsUiState>,
    /// The open pick menu (`pick-menu.ts`'s `pickMenu`), or `None` while
    /// every menu is closed.
    pub pick_menu: Signal<Option<PickMenuState>>,
    /// The core link the Settings commands go through
    /// (`lib/bridge/settings.ts`'s `sendSettingsCommand`).
    pub link: CoreLink,
    /// Whether the Filesystem page's Add already opened the desktop portal's
    /// folder chooser (change `add-filesystem-service`, task 7.5, design D9):
    /// the pick runs on a thread of its own and its dialog stays open until the
    /// user answers, so a second Add opens nothing while it is held. The fact
    /// lives beside the frame-folded state, not in it, so a screen reset leaves
    /// the open dialog known. The store's methods live in the parent module, so
    /// the field is visible to them.
    pub(super) folder_pick: FolderPick,
    /// The pinned Panel-step context (design D9). `None` leaves every Panel step
    /// on the ordinary `PanelStep` path. The store's methods live in the parent
    /// module, so the field is visible to them.
    pub(super) pinned: Option<PinnedSettings>,
}

/// The Filesystem page's Add guard (change `add-filesystem-service`, task 7.5,
/// design D9): one portal folder chooser at a time. A plain atomic flag, not a
/// signal: nothing in the tree subscribes to it, and the pick's own thread
/// releases it.
#[derive(Clone, Debug, Default)]
pub(super) struct FolderPick(Arc<AtomicBool>);

impl FolderPick {
    /// Claim the pick, answering `false` while another one already holds it.
    pub(super) fn claim(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }

    /// Release the pick: the picked folder, the cancelled pick, and the
    /// portal's refusal all end it.
    pub(super) fn release(&self) {
        self.0.store(false, Ordering::Release);
    }
}

impl std::fmt::Debug for SettingsState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsState")
            .field("ui", &self.ui.peek().clone())
            .field("pick_menu", &self.pick_menu.peek().clone())
            .finish_non_exhaustive()
    }
}

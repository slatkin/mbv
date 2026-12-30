//! The Settings screen's own state (add-gui-settings-screen design D1, ADR
//! 0037, the port of `lib/settings/state.ts`): what the window content owns
//! and the core never reads — the keyboard pane, the sidebar and content
//! cursors, the Mini pane (which is the keyboard pane), the form drafts, the
//! choice marks before apply, and the capture. The core owns the open section
//! and every section's data, so nothing here mirrors them: the screen paints
//! the frame and keeps only the facts the user's own input moves.
//!
//! One pane fact serves both jobs: in Mini only the pane that holds the
//! keyboard paints, so opening a section moves the keyboard to the content
//! and Esc's content-to-sidebar step is what shows the sidebar again.
//!
//! `state.ts`'s module-level `settingsUi` store is one [`SettingsState`] the
//! root provides as context (D15); its functions are the struct's methods.

use dioxus_native::prelude::*;

use mbv_ui_model::settings::SettingKey;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::rows::{GuiSettingChoice, GuiSettingRow, GuiSettingRowKind};
use crate::bridge::frame::settings::services::GuiServiceActionIntent;
use crate::bridge::keys::DomKey;
use crate::bridge::settings::{GuiChoicesKind, GuiSettingsCommand};
use crate::gui_core::{GuiLibraryIcon, GuiPinCommand, is_gui_panel_row};
use crate::window::channel::CoreLink;
use crate::window::components::list::viewport::ListMove;
use crate::window::library::list::move_index;
use crate::window::pin::panel_settings::PanelSettingOutcome;

use super::entries::{SettingsEntry, settings_entries, step_delta};
use super::pin::PinnedSettings;
use super::service_setup::{self, FILESYSTEM_LAYOUT_FIELD, LAYOUTS, SetupCard};

pub use ui::{
    Capture, ChoiceMenu, FEED_KINDS, FEED_URL_RULE, FeedFormDraft, FieldAsk, PendingCursor,
    SNAPCLIENT_MIXERS, SNAPCLIENT_PLAYERS, SettingsForm, SettingsPane, SettingsState,
    SettingsUiState, SetupFields, feed_kind_at, feed_name_rule, snapclient_choice_index,
};

mod ui;

/// The rows a Page Up or Page Down step spans in a Settings pane (`state.ts`'s
/// `SETTINGS_PAGE`).
const SETTINGS_PAGE: usize = 10;

/// The title the Filesystem page's Add asks the desktop portal's folder chooser
/// to show (change `add-filesystem-service`, task 7.5, design D9).
const FILESYSTEM_FOLDER_PICK_TITLE: &str = "Add a Filesystem folder";

/// The entries the section's content pane walks (`state.ts`'s
/// `currentSettingsEntries`, design D11): the flat list the cursor indexes
/// and the components paint, with the choice marks the user holds applied.
#[must_use]
pub fn current_settings_entries(
    content: &GuiSettingsContent,
    ui: &SettingsUiState,
) -> Vec<SettingsEntry> {
    // The Snapcast card's field list reads the form's own player pick, so the
    // ALSA fields reveal as soon as the pick names ALSA, before a Save writes
    // it; a card whose fill has not run holds no list and reads none.
    let form_player = ui
        .setup_list(SetupCard::Snapcast)
        .map(|list| service_setup::snapclient_player(&list.values));
    settings_entries(
        content,
        &ui.choice_marks,
        form_player,
        ui.open_library_icons.as_deref(),
    )
}

/// The entry the content cursor rests on, or `None` while the section lists
/// none (`state.ts`'s `focusedSettingsEntry`).
#[must_use]
pub fn focused_settings_entry(
    content: &GuiSettingsContent,
    ui: &SettingsUiState,
) -> Option<SettingsEntry> {
    let entries = current_settings_entries(content, ui);
    entries
        .get(ui.content_cursor.min(entries.len().wrapping_sub(1)))
        .cloned()
}

/// The id of the entry the content cursor rests on, or `None` while the
/// section lists none (`state.ts`'s `cursorEntryId`): the fact a component's
/// rows paint their cursor fill from.
#[must_use]
pub fn cursor_entry_id(entries: &[SettingsEntry], ui: &SettingsUiState) -> Option<String> {
    entries
        .get(ui.content_cursor.min(entries.len().wrapping_sub(1)))
        .map(entry_id_string)
}

/// The `id` an entry carries, for the cursor resolution the painters share
/// with the router.
#[must_use]
pub fn entry_id_string(entry: &SettingsEntry) -> String {
    match entry {
        SettingsEntry::Setting { id, .. }
        | SettingsEntry::Stepper { id, .. }
        | SettingsEntry::Choice { id, .. }
        | SettingsEntry::ChoicesApply { id, .. }
        | SettingsEntry::Route { id, .. }
        | SettingsEntry::RouteClear { id, .. }
        | SettingsEntry::RouteDevice { id, .. }
        | SettingsEntry::LibraryIcon { id, .. }
        | SettingsEntry::LibraryIconChoice { id, .. }
        | SettingsEntry::ServiceToggle { id, .. }
        | SettingsEntry::ServiceFooter { id, .. }
        | SettingsEntry::ServiceField { id, .. }
        | SettingsEntry::ServiceReveal { id, .. }
        | SettingsEntry::FilesystemFolderAdd { id }
        | SettingsEntry::FilesystemFolderRemove { id, .. }
        | SettingsEntry::FilesystemLayout { id }
        | SettingsEntry::FeedAdd { id }
        | SettingsEntry::Feed { id, .. }
        | SettingsEntry::FeedRemove { id, .. }
        | SettingsEntry::KeyTarget { id, .. }
        | SettingsEntry::KeyReset { id, .. }
        | SettingsEntry::KeyClear { id, .. }
        | SettingsEntry::OutputPriority { id, .. } => id.clone(),
    }
}

impl SettingsState {
    /// The store a window start builds: the freshly mounted interaction state
    /// over the core link the commands go through.
    #[must_use]
    pub fn new(link: CoreLink) -> Self {
        Self {
            ui: Signal::new(SettingsUiState::initial()),
            pick_menu: Signal::new(None),
            link,
            folder_pick: ui::FolderPick::default(),
            pinned: None,
        }
    }

    /// The store with the pinned Panel-step context attached (design D9). A
    /// Panel step on a pinned window then passes through the pinned helper.
    #[must_use]
    pub fn with_pin(mut self, pinned: PinnedSettings) -> Self {
        self.pinned = Some(pinned);
        self
    }

    /// A pointer press on an entry's row (`state.ts`'s `pressSettingsEntry`,
    /// design D11): the cursor moves onto it and the keyboard takes the
    /// content pane, then the row's activation runs — the one gesture a click
    /// always means. `content` is the shown section's content, which the
    /// Services footer's acts read the frame's facts from.
    pub fn press_settings_entry(
        &self,
        entries: &[SettingsEntry],
        id: &str,
        content: &GuiSettingsContent,
    ) {
        self.press_settings_entry_shifted(entries, id, content, false);
    }

    /// A pointer press on an entry with the Shift state of the press (design
    /// D9): the same cursor move and activation as [`Self::press_settings_entry`],
    /// where Shift steps a stepper by ten.
    pub fn press_settings_entry_shifted(
        &self,
        entries: &[SettingsEntry],
        id: &str,
        content: &GuiSettingsContent,
        shift: bool,
    ) {
        let Some(index) = entries
            .iter()
            .position(|candidate| entry_id_string(candidate) == id)
        else {
            return;
        };
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.pane = SettingsPane::Content;
            ui.content_cursor = index;
        });
        self.activate_settings_entry_shifted(&entries[index], content, shift);
    }

    /// Open a section (`state.ts`'s `selectSettingsSection`, design D11): the
    /// sidebar entry's activation. The command starts the section's load in
    /// the core (design D9), and the keyboard moves to the content so Mini
    /// shows it (the spec's *Narrow window* requirement).
    pub fn select_settings_section(
        &self,
        section: crate::bridge::frame::settings::GuiSettingsSection,
    ) {
        self.link
            .settings(GuiSettingsCommand::SelectSection { section });
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.pane = SettingsPane::Content);
    }

    /// Switch the keyboard between the sidebar and the content (`state.ts`'s
    /// `switchSettingsPane`, design D11): Tab and Shift+Tab's one move.
    pub fn switch_settings_pane(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.pane = if ui.pane == SettingsPane::Sidebar {
                SettingsPane::Content
            } else {
                SettingsPane::Sidebar
            };
        });
    }

    /// Show the cursor (`state.ts`'s `showSettingsCursor`): a screen key ran.
    pub fn show_settings_cursor(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.keyboard = true);
    }

    /// Hide the cursor (`state.ts`'s `hideSettingsCursor`): a pointer press
    /// on the screen.
    pub fn hide_settings_cursor(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.keyboard = false);
    }

    /// Move the focused pane's cursor one movement along (`state.ts`'s
    /// `moveSettingsCursor`, design D11): Up and Down a row, Page Up and Page
    /// Down a page of rows, Home and End the ends. The cursor stays inside the
    /// list the pane paints.
    pub fn move_settings_cursor(&self, mv: ListMove, count: usize) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if count == 0 {
                return;
            }
            if ui.pane == SettingsPane::Sidebar {
                ui.sidebar_cursor = move_index(count, ui.sidebar_cursor, mv, SETTINGS_PAGE);
            } else {
                ui.content_cursor = move_index(count, ui.content_cursor, mv, SETTINGS_PAGE);
            }
        });
    }

    /// Esc's ladder while the screen shows (`state.ts`'s `settingsEscape`,
    /// design D11, the spec's *Esc closes the screen from the sidebar*): while
    /// the content holds the keyboard, the open feed form ends first and the
    /// content then hands the keyboard back to the sidebar. No setup field
    /// changes (change `unify-service-setup-lifecycle`, design D8): Esc in a
    /// setup field only leaves the field, which the router runs before this
    /// step. The sidebar's Esc closes the screen whatever is open in the
    /// content. The capture's and the text field's own steps run before this in
    /// the router, so an Esc that reaches this point faces no capture and no
    /// field hold.
    pub fn settings_escape(&self) {
        let ui = self.ui.peek().clone();
        if ui.pane == SettingsPane::Sidebar {
            self.link.settings(GuiSettingsCommand::Close);
            return;
        }
        if ui.feed_form.is_some() {
            let mut ui = self.ui;
            ui.with_mut(|state| {
                state.feed_form = None;
            });
            return;
        }
        let mut ui = self.ui;
        ui.with_mut(|state| state.pane = SettingsPane::Sidebar);
    }

    /// Arm the capture for one binding target (`state.ts`'s
    /// `startKeysCapture`, design D6): the next key press is its candidate
    /// chord.
    pub fn start_keys_capture(&self, target: &str) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.capture = Some(Capture {
                target: target.to_owned(),
                sent: false,
            });
        });
    }

    /// End the capture without a candidate (`state.ts`'s
    /// `cancelKeysCapture`): Esc's cancel (design D6).
    pub fn cancel_keys_capture(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.capture = None);
    }

    /// Send the pressed key as the capture's candidate chord (`state.ts`'s
    /// `sendKeysCapture`, design D6): the raw DOM key rides `keysCapture`,
    /// and the capture stays painted until the next frame answers it.
    pub fn send_keys_capture(&self, target: String, key: DomKey) {
        self.link
            .settings(GuiSettingsCommand::KeysCapture { target, key });
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(capture) = &mut ui.capture {
                capture.sent = true;
            }
        });
    }

    /// The marked ids of one choice-list row (`state.ts`'s `markedChoices`):
    /// the user's marks while they hold any, else the frame's `selected`
    /// flags.
    #[must_use]
    pub fn marked_choices(&self, key: &str, choices: Option<&[GuiSettingChoice]>) -> Vec<String> {
        seeded_or_held(&self.ui.peek().choice_marks, key, choices)
    }

    /// Flip one mark of a choice list (`state.ts`'s `toggleChoiceMark`,
    /// design D11's Space).
    pub fn toggle_choice_mark(
        &self,
        setting: &str,
        id: &str,
        choices: Option<&[GuiSettingChoice]>,
    ) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            let marked = seeded_or_held(&ui.choice_marks, setting, choices);
            let next: Vec<String> = if marked.iter().any(|candidate| candidate == id) {
                marked
                    .into_iter()
                    .filter(|candidate| candidate != id)
                    .collect()
            } else {
                let mut next = marked;
                next.push(id.to_owned());
                next
            };
            match ui.choice_marks.iter_mut().find(|(name, _)| name == setting) {
                Some((_, ids)) => *ids = next,
                None => ui.choice_marks.push((setting.to_owned(), next)),
            }
        });
    }

    /// Apply a choice list's marked ids (`state.ts`'s `applyChoiceList`,
    /// design D9): the `applyChoices` command runs the TUI's multiselect
    /// commit with the kind the frame carried on the row (design D11 *Choice
    /// kind*).
    pub fn apply_choice_list(
        &self,
        kind: GuiChoicesKind,
        key: &str,
        choices: Option<&[GuiSettingChoice]>,
    ) {
        let selected = self.marked_choices(key, choices);
        self.link
            .settings(GuiSettingsCommand::ApplyChoices { kind, selected });
    }

    /// Run one Service action (`state.ts`'s `runServiceAction`): a footer
    /// button's act — the Clear buttons' confirmations, which the forms run.
    pub fn run_service_action(&self, intent: GuiServiceActionIntent) {
        self.link
            .settings(GuiSettingsCommand::ServiceAction { action: intent });
    }

    /// Turn a Service on or off (`setServiceEnabled`, change
    /// `per-source-settings-pages`, design D4): the Service page's Enable
    /// toggle. The command carries the flag the user asked for, so the core
    /// persists it and the Service's worker follows.
    pub fn set_service_enabled(&self, service: mbv_config::Service, enabled: bool) {
        self.link
            .settings(GuiSettingsCommand::SetServiceEnabled { service, enabled });
    }

    /// The Filesystem page's Add action (change `add-filesystem-service`, task
    /// 7.5, design D9): the desktop portal's folder chooser blocks until the
    /// user answers, so it runs on a thread of its own and its answer comes
    /// back as one command. A cancelled pick sends the empty answer, which
    /// changes nothing; the portal's refusal sends its reason, which the core
    /// flashes as the failure toast. One pick owns the dialog, so a second Add
    /// while one is in flight opens no second one, and every outcome — the
    /// picked folder, the cancel, and the refusal — releases it.
    fn add_filesystem_folder(&self) {
        if !self.folder_pick.claim() {
            return;
        }
        let link = self.link.clone();
        let pick = self.folder_pick.clone();
        std::thread::spawn(move || {
            match mbv_desktop::portal::pick_folder(FILESYSTEM_FOLDER_PICK_TITLE) {
                Ok(picked) => link.settings(GuiSettingsCommand::FilesystemFolderAdd { picked }),
                Err(error) => link.settings(GuiSettingsCommand::FilesystemPickFailed {
                    reason: error.to_string(),
                }),
            }
            pick.release();
        });
    }

    /// Activate one content entry (`state.ts`'s `activateSettingsEntry`,
    /// design D11's Enter, and Space on a toggle or a choice mark): the
    /// cursor row's own command, or the edit the row opens. `content` is the
    /// shown section's content: the Services footer's facts live in the frame
    /// it carries.
    pub fn activate_settings_entry(&self, entry: &SettingsEntry, content: &GuiSettingsContent) {
        self.activate_settings_entry_shifted(entry, content, false);
    }

    /// Activate one content entry with the Shift state of the key that did it.
    /// Shift changes only a stepper's step (ten, not one); every other entry
    /// activates as [`Self::activate_settings_entry`] does.
    pub fn activate_settings_entry_shifted(
        &self,
        entry: &SettingsEntry,
        content: &GuiSettingsContent,
        shift: bool,
    ) {
        match entry {
            SettingsEntry::Setting { row, .. } => self.activate_setting_row(row),
            SettingsEntry::Stepper { row, direction, .. } => {
                self.step_panel_row(&row.key, step_delta(*direction, shift));
            }
            SettingsEntry::Choice {
                row_key,
                choice,
                choices,
                ..
            } => {
                self.toggle_choice_mark(row_key, &choice.id, choices.as_deref());
            }
            SettingsEntry::ChoicesApply { setting, row, .. } => {
                self.apply_choice_list(*setting, &row.key, row.choices.as_deref());
            }
            SettingsEntry::Route { route, .. } => {
                self.link.settings(GuiSettingsCommand::RouteDevices {
                    library: route.library.clone(),
                });
            }
            SettingsEntry::RouteClear { library, .. } => {
                self.link.settings(GuiSettingsCommand::AssignRoute {
                    library: library.clone(),
                    endpoint: None,
                });
            }
            SettingsEntry::RouteDevice {
                library, device, ..
            } => {
                // A device with no endpoint is not currently routable; the
                // row paints disabled and a press on it assigns nothing, so
                // the GUI never asks the core to clear a route by accident.
                if let Some(endpoint) = &device.endpoint {
                    self.link.settings(GuiSettingsCommand::AssignRoute {
                        library: library.clone(),
                        endpoint: Some(endpoint.clone()),
                    });
                }
            }
            SettingsEntry::LibraryIcon { library, .. } => self.toggle_library_icons(library),
            SettingsEntry::LibraryIconChoice { library, icon, .. } => {
                self.set_library_icon(library, *icon);
            }
            SettingsEntry::ServiceToggle {
                service, enabled, ..
            } => {
                // The toggle shows the flag its row was painted with, so
                // activating it asks for the other value.
                self.set_service_enabled(*service, !*enabled);
            }
            SettingsEntry::ServiceFooter { card, action, .. } => {
                // A button the card paints unavailable refuses its activation:
                // the same facts the paint's disabled state reads decide here.
                if service_setup::footer_acts(*card, *action, content) {
                    self.run_service_footer(*card, *action);
                }
            }
            SettingsEntry::ServiceField { form, field, .. } => {
                self.activate_service_field(*form, field);
            }
            SettingsEntry::ServiceReveal { card, field, .. } => {
                // The control's own entry flips the field's shown fact, so the
                // keyboard reaches what the pointer's press does (design D6 of
                // `unify-service-setup-lifecycle`).
                self.toggle_secret_shown(*card, field);
            }
            SettingsEntry::FilesystemFolderAdd { .. } => self.add_filesystem_folder(),
            SettingsEntry::FilesystemFolderRemove { path, .. } => {
                self.link
                    .settings(GuiSettingsCommand::FilesystemFolderRemove {
                        path: std::path::PathBuf::from(path),
                    });
            }
            SettingsEntry::FilesystemLayout { .. } => {
                self.toggle_choice_menu(Some(ChoiceMenu {
                    field: FILESYSTEM_LAYOUT_FIELD,
                    cursor: filesystem_layout_cursor(content),
                    entries: LAYOUTS.len(),
                }));
            }
            SettingsEntry::FeedAdd { .. } => self.open_feed_form(None),
            SettingsEntry::Feed { feed, .. } => self.open_feed_form(Some(feed)),
            SettingsEntry::FeedRemove { feed, .. } => {
                self.link.settings(GuiSettingsCommand::FeedRemove {
                    url: feed.url.clone(),
                });
            }
            SettingsEntry::KeyTarget { target, .. } => self.start_keys_capture(target),
            SettingsEntry::KeyReset { action, .. } => {
                self.link.settings(GuiSettingsCommand::KeysReset {
                    action: action.clone(),
                });
            }
            SettingsEntry::KeyClear { target, .. } => {
                self.link.settings(GuiSettingsCommand::KeysClear {
                    target: target.clone(),
                });
            }
            SettingsEntry::OutputPriority { id, device } => {
                self.activate_output_priority_row(id, device, content);
            }
        }
    }

    /// Activate one control of a setup card's well (`state.ts`'s field entry):
    /// a text field takes the keyboard, while a pick — the controls that are
    /// choices, not text fields — opens its menu on the choice it shows, as a
    /// press on the pick does (change `snapclient-local-options`; change
    /// `unify-service-setup-lifecycle`, design D9 adds the Subsonic form's
    /// Library layout pick).
    fn activate_service_field(&self, form: SettingsForm, field: &str) {
        if let Some(menu) = service_field_menu(self, form, field) {
            self.toggle_choice_menu(Some(menu));
            return;
        }
        self.ask_settings_field(form, field);
    }

    /// Open one library's icon choices, or close the list it shows (the spec's
    /// Library section: a press lists them, and a second press closes the list).
    /// One list is open at a time, so a press on another library's row closes
    /// this one and opens that one's.
    fn toggle_library_icons(&self, library: &str) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.open_library_icons = match ui.open_library_icons.as_deref() {
                Some(open) if open == library => None,
                _ => Some(library.to_owned()),
            };
        });
    }

    /// Save one icon choice (`setLibraryIcon`, `add-miniview-navigation-rail`
    /// design D6): Automatic sends no icon, so the core clears the library's
    /// saved choice, and the list stays open as the routes card's device list
    /// does.
    fn set_library_icon(&self, library: &str, icon: Option<GuiLibraryIcon>) {
        self.link.settings(GuiSettingsCommand::SetLibraryIcon {
            library: library.to_owned(),
            icon: icon.map(|icon| icon.key().to_owned()),
        });
    }

    /// Activate one F2 row (`state.ts`'s `activateSettingsEntry`'s `setting`
    /// arm): the row's own command, or the edit the row opens.
    fn activate_setting_row(&self, row: &GuiSettingRow) {
        match row.kind {
            GuiSettingRowKind::Pick => {
                // A value setting opens its list (the spec's *Value settings
                // are picked from their list*): the same menu a press on its
                // button opens. The menu's own choice sends `setValue`.
                let values = row.values.clone().unwrap_or_default();
                self.toggle_pick_menu(&row.key, &row.value, &values);
            }
            GuiSettingRowKind::ChoiceList | GuiSettingRowKind::Info => {
                // A choice list's activate would raise the TUI's
                // multiselect, which the overlay drain drops; its marks edit
                // in place. An info row is read-only
                // (owner-gate-on-wire-identity design D5): its activation
                // sends nothing.
            }
            GuiSettingRowKind::Action if row.key == "resetUiState" => {
                // The core's activate of this row is a no-op (its TUI
                // activation runs through the shell's own path), so the
                // GUI's row sends the reset command (design D5).
                self.link.settings(GuiSettingsCommand::ResetUiState);
            }
            GuiSettingRowKind::Toggle | GuiSettingRowKind::Cycle if is_gui_panel_key(&row.key) => {
                self.step_panel_row(&row.key, 1);
            }
            _ => {
                self.link.settings(GuiSettingsCommand::Activate {
                    setting: row.key.clone(),
                });
            }
        }
    }

    /// Send one GUI Panel step for `key`. While the window is pinned, the step
    /// first passes through the pinned helper (design D9): an accepted step
    /// saves its candidate, an accent step also flashes the next-pin toast, and
    /// a refused step saves nothing. Otherwise the ordinary `PanelStep` is sent.
    /// A key that is not a GUI Panel row sends nothing.
    fn step_panel_row(&self, key: &str, delta: i32) {
        if !is_gui_panel_key(key) {
            return;
        }
        let outcome = self
            .pinned
            .as_ref()
            .zip(SettingKey::from_name(key))
            .and_then(|(pinned, setting)| pinned.step(setting, delta));
        match outcome {
            None => self.link.settings(GuiSettingsCommand::PanelStep {
                setting: key.to_owned(),
                delta,
            }),
            Some(PanelSettingOutcome::Accepted(config)) => self.save_panel(key, config),
            Some(PanelSettingOutcome::AccentDeferred(config)) => {
                self.save_panel(key, config);
                self.link.pin(GuiPinCommand::AccentDeferred);
            }
            Some(PanelSettingOutcome::Refused { reason }) => {
                self.link.pin(GuiPinCommand::Refused { reason });
            }
        }
    }

    /// Save one Panel row's full candidate layout (`panelSet`).
    fn save_panel(&self, key: &str, config: mbv_config::PanelConfig) {
        self.link.settings(GuiSettingsCommand::PanelSet {
            setting: key.to_owned(),
            config,
        });
    }
}

/// The pick menu the well control `field` of `form` opens, or `None` for a text
/// field: the one builder the paint and this activation both read, so a press
/// on a pick and Enter on its entry open the same menu. Every pick is a field of
/// its form (change `unify-service-setup-lifecycle`, design D2, D9), so the menu
/// reads the form's own values and carries no saved fact of its own.
#[must_use]
fn service_field_menu(
    state: &SettingsState,
    form: SettingsForm,
    field: &str,
) -> Option<ChoiceMenu> {
    let card = match form {
        SettingsForm::SnapcastSetup => SetupCard::Snapcast,
        SettingsForm::SubsonicSetup => SetupCard::Subsonic,
        SettingsForm::OpdsSetup => SetupCard::Opds,
        SettingsForm::EmbySetup => SetupCard::Emby,
        SettingsForm::AudiobookshelfSetup | SettingsForm::Feed | SettingsForm::FilesystemName => {
            return None;
        }
    };
    service_setup::pick_menu(field, &state.setup_field_values(card))
}

/// The row the Filesystem page's layout menu opens on: the layout in force as
/// [`LAYOUTS`] lists it, and the first row for a section that is no Filesystem
/// page (change `add-filesystem-service`, task 7.5).
fn filesystem_layout_cursor(content: &GuiSettingsContent) -> usize {
    match content {
        GuiSettingsContent::ServiceFilesystem { layout, .. } => {
            service_setup::layout_choice_index(layout)
        }
        _ => 0,
    }
}

/// Whether a wire row name is a GUI Panel row: the same predicate the core's
/// panel guard applies, so the window and the core agree on which rows step.
fn is_gui_panel_key(key: &str) -> bool {
    SettingKey::from_name(key).is_some_and(is_gui_panel_row)
}

/// The marks one choice-list row holds (`state.ts`'s `markedChoices` seed
/// read, shared by the reader and the toggle): the user's held marks for the
/// row's setting, else the frame's `selected` flags.
#[must_use]
fn seeded_or_held(
    marks: &[(String, Vec<String>)],
    key: &str,
    choices: Option<&[GuiSettingChoice]>,
) -> Vec<String> {
    match marks.iter().find(|(setting, _)| setting == key) {
        Some((_, ids)) => ids.clone(),
        None => choices
            .unwrap_or(&[])
            .iter()
            .filter(|choice| choice.selected)
            .map(|choice| choice.id.clone())
            .collect(),
    }
}

/// Whether Space activates the focused content entry (`state.ts`'s
/// `spaceActivates`, design D11): a toggle's flip or a choice mark's toggle.
/// Every other entry leaves Space to the core, where it plays or pauses (the
/// spec's *Global keys keep working behind the screen*).
#[must_use]
pub fn space_activates(entry: Option<&SettingsEntry>) -> bool {
    match entry {
        Some(SettingsEntry::Setting { row, .. }) => row.kind == GuiSettingRowKind::Toggle,
        Some(SettingsEntry::Choice { .. }) => true,
        _ => false,
    }
}

mod forms;
mod sync;

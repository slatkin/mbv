//! The Settings screen's key routing (add-gui-settings-screen design D11,
//! the port of `lib/settings/keys.ts`): [`crate::window::library::keys`]
//! hands every keydown here while the frame carries the Settings screen, and
//! this module is the screen's one routing site — the components press
//! through the store's functions, never a second router. The order is the
//! design's: an active capture takes every key (Esc cancels, any other key
//! is the candidate), an open form menu takes its own keys (Up and Down walk
//! its values, Enter sets the value, Esc closes it — the feed form's kind menu
//! and the Snapclient mixer field's menu), a text field that holds the
//! keyboard takes the key (Esc cancels and gives
//! the keyboard back, Enter submits, the rest types), an open pick menu takes
//! its own keys (Up and Down walk it, Enter sets the value, Esc closes it),
//! then the screen keys run — the movements in the focused pane, the Output
//! priority card's own Alt+K and Alt+J chords, Tab and Shift+Tab between the
//! panes, Enter opens or activates, Space activates a toggle or a choice mark,
//! and Esc walks the ladder — and every other key goes to the core, so the
//! playback chords keep working behind the screen. A field holds the keyboard
//! only once the user puts it there — a click into the form, or Enter on the
//! content cursor's field entry, which asks for that one field and nothing
//! else — so entering the Services section swallows no screen key.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::{GuiSettingsFrame, GuiSettingsSectionSlot};
use crate::bridge::keys::{DomKey, KeyTarget};
use crate::window::components::list::viewport::ListMove;
use crate::window::input::{KeyOutcome, bare, list_move};

use super::entries::SettingsEntry;
use super::state::{
    SettingsPane, SettingsState, SettingsUiState, current_settings_entries, focused_settings_entry,
    space_activates,
};

/// Route one keydown while the Settings screen shows (`keys.ts`'s
/// `routeSettingsKey`, design D11): the window's overlay and prefix step ran
/// first, so a key that reaches this point is the screen's or the core
/// router's. A core answer names `target`, the panel the key's pointer
/// resolved (design D2 of `gui-pointer-target-interaction`).
#[must_use]
pub fn route_settings_key(
    key: &DomKey,
    settings: &GuiSettingsFrame,
    state: &SettingsState,
    target: KeyTarget,
) -> KeyOutcome {
    let ui = state.ui.peek().clone();
    // (2) An active capture takes every key.
    if capture_key(key, &ui, state) {
        return KeyOutcome::Handled;
    }
    // (3) An open form menu takes its own keys.
    if let Some(outcome) = kind_menu_key(key, &ui, state) {
        return outcome;
    }
    if let Some(outcome) = pick_choice_menu_key(key, &ui, state) {
        return outcome;
    }
    // (4) A focused text field takes the key.
    if let Some(outcome) = text_field_key(key, &ui, settings, state) {
        return outcome;
    }
    // A screen key shows the cursor; a pointer press hides it again (the
    // `keyboard` fact in `state.rs`).
    state.show_settings_cursor();
    // (5) An open pick menu takes its own keys.
    if let Some(outcome) = pick_menu_key(key, state) {
        return outcome;
    }
    // (6) The screen keys run.
    if let Some(outcome) = navigation_key(key, &ui, settings, state) {
        return outcome;
    }
    if let Some(outcome) = output_priority_key(key, &ui, settings, state) {
        return outcome;
    }
    if let Some(outcome) = activation_key(key, &ui, settings, state) {
        return outcome;
    }
    // (7) Every other key goes to the core's keyboard router.
    KeyOutcome::Core(target)
}

/// (2) An active capture takes every key: Esc cancels, and any other key
/// is the candidate chord `keysCapture` carries. A sent capture swallows
/// the keys until the frame's answer ends it. `true` while a capture is
/// active, whatever the key did.
fn capture_key(key: &DomKey, ui: &SettingsUiState, state: &SettingsState) -> bool {
    let Some(capture) = &ui.capture else {
        return false;
    };
    if !capture.sent {
        if key.key == "Escape" && bare(key) {
            state.cancel_keys_capture();
        } else {
            state.send_keys_capture(capture.target.clone(), key.clone());
        }
    }
    true
}

/// (4) A text field that holds the keyboard takes the key: Esc leaves the field
/// and gives the keyboard back to the page without changing a value (change
/// `unify-service-setup-lifecycle`, design D8), Enter submits the form, and
/// every other key types into the field — the `text` answer lets the input's own
/// default run and sends nothing to the core.
/// Tab's default walks the form's fields and buttons. `None` while no text
/// field holds the keyboard — a setup well is always visible but holds
/// nothing until a click into it, or Enter on its field's content entry,
/// arms the hold.
fn text_field_key(
    key: &DomKey,
    ui: &SettingsUiState,
    settings: &GuiSettingsFrame,
    state: &SettingsState,
) -> Option<KeyOutcome> {
    ui.text_field.as_ref()?;
    if key.key == "Escape" && bare(key) {
        state.escape_settings_field();
        return Some(KeyOutcome::Handled);
    }
    if key.key == "Enter" && bare(key) {
        state.submit_settings_form(&settings.content);
        return Some(KeyOutcome::Handled);
    }
    Some(KeyOutcome::Text)
}

/// What a key does to an open menu: Esc closes it, Enter chooses the cursor
/// value, Up and Down move the cursor, and any other key closes it and falls
/// through.
enum MenuKey {
    Close,
    Choose,
    Move(isize),
    Other,
}

/// The menu action a key names.
fn menu_key(key: &DomKey) -> MenuKey {
    if !bare(key) {
        return MenuKey::Other;
    }
    match (key.key.as_str(), list_move(&key.key)) {
        ("Escape", _) => MenuKey::Close,
        ("Enter", _) => MenuKey::Choose,
        (_, Some(ListMove::Up)) => MenuKey::Move(-1),
        (_, Some(ListMove::Down)) => MenuKey::Move(1),
        _ => MenuKey::Other,
    }
}

/// (5) An open pick menu takes its own keys (design D13): Up and Down walk
/// its values, Enter sends `setValue` for the cursor value, and Esc closes
/// it with no change. Any other key closes it and falls through, so the
/// screen's own keys keep acting and the menu never outlives them. The
/// read binds before the branch: a scrutinee temporary would hold the
/// signal's read lock through the store calls below. `None` while no pick
/// menu is open.
fn pick_menu_key(key: &DomKey, state: &SettingsState) -> Option<KeyOutcome> {
    let menu = state.pick_menu.peek().clone()?;
    match menu_key(key) {
        MenuKey::Close => state.close_pick_menu(),
        MenuKey::Choose => state.select_pick_value(menu.cursor),
        MenuKey::Move(step) => state.move_pick_menu_cursor(step),
        MenuKey::Other => {
            state.close_pick_menu();
            return None;
        }
    }
    Some(KeyOutcome::Handled)
}

/// (6) The screen's navigation keys: Esc walks the ladder, Tab and
/// Shift+Tab switch panes, and the movements walk the focused pane. `None`
/// when the key is none of these.
fn navigation_key(
    key: &DomKey,
    ui: &SettingsUiState,
    settings: &GuiSettingsFrame,
    state: &SettingsState,
) -> Option<KeyOutcome> {
    if key.key == "Escape" && bare(key) {
        state.settings_escape();
        return Some(KeyOutcome::Handled);
    }
    if pane_tab(key) {
        state.switch_settings_pane();
        return Some(KeyOutcome::Handled);
    }
    if let Some(mv) = list_move(&key.key)
        && bare(key)
    {
        let count = pane_entry_count(ui, settings);
        state.move_settings_cursor(mv, count);
        return Some(KeyOutcome::Handled);
    }
    None
}

/// (6) The screen's activation keys: Enter opens the focused sidebar
/// section or activates the focused content entry, and Space activates a
/// focused toggle or a choice mark. `None` for Space on the sidebar and on
/// every other entry, where it is the core's play and pause (the spec's
/// *Global keys keep working behind the screen*).
fn activation_key(
    key: &DomKey,
    ui: &SettingsUiState,
    settings: &GuiSettingsFrame,
    state: &SettingsState,
) -> Option<KeyOutcome> {
    if key.key == "Enter" && bare(key) {
        if ui.pane == SettingsPane::Sidebar {
            if let Some(slot) = focused_settings_section(ui, settings) {
                state.select_settings_section(slot.section);
            }
            return Some(KeyOutcome::Handled);
        }
        if let Some(entry) = focused_settings_entry(&settings.content, ui) {
            state.activate_settings_entry(&entry, &settings.content);
        }
        return Some(KeyOutcome::Handled);
    }
    // Shift+Enter steps a focused stepper by ten. Every other Shift+Enter
    // falls through to the core, as it did before steppers.
    if key.key == "Enter"
        && shift_only(key)
        && ui.pane == SettingsPane::Content
        && let Some(entry @ SettingsEntry::Stepper { .. }) =
            focused_settings_entry(&settings.content, ui)
    {
        state.activate_settings_entry_shifted(&entry, &settings.content, true);
        return Some(KeyOutcome::Handled);
    }
    if key.key == " "
        && bare(key)
        && let Some(entry) = space_entry(ui, settings)
    {
        state.activate_settings_entry(&entry, &settings.content);
        return Some(KeyOutcome::Handled);
    }
    None
}

/// (6) The Output priority card's window-local move chords (`output-priority`
/// design D8): Alt+K and Alt+J move the card row the content cursor rests on one
/// place, with the Queue's default move chords. The chord is the card's only
/// while that row is a card row, so the core's own queue move keeps working on
/// every other row. `None` for every other key, and for a chord the row has
/// nowhere to go in — the key is still the screen's, so the card never moves the
/// queue behind the screen.
fn output_priority_key(
    key: &DomKey,
    ui: &SettingsUiState,
    settings: &GuiSettingsFrame,
    state: &SettingsState,
) -> Option<KeyOutcome> {
    let step = card_move_chord(key)?;
    if ui.pane != SettingsPane::Content {
        return None;
    }
    let SettingsEntry::OutputPriority { id, device } =
        focused_settings_entry(&settings.content, ui)?
    else {
        return None;
    };
    state.step_output_priority_row(&id, &device, &settings.content, step);
    Some(KeyOutcome::Handled)
}

/// The step Alt+K and Alt+J name: up one place, or down one.
fn card_move_chord(key: &DomKey) -> Option<isize> {
    if !key.modifiers.alt_key || key.modifiers.ctrl_key || key.meta_key || key.modifiers.shift_key {
        return None;
    }
    match key.key.as_str() {
        "k" => Some(-1),
        "j" => Some(1),
        _ => None,
    }
}

/// The sidebar section slot under the cursor, clamped to the last section.
fn focused_settings_section<'a>(
    ui: &SettingsUiState,
    settings: &'a GuiSettingsFrame,
) -> Option<&'a GuiSettingsSectionSlot> {
    settings.sections.get(
        ui.sidebar_cursor
            .min(settings.sections.len().saturating_sub(1)),
    )
}

/// The focused content entry when Space activates it; `None` on the sidebar
/// and on every entry Space does not activate.
fn space_entry(ui: &SettingsUiState, settings: &GuiSettingsFrame) -> Option<SettingsEntry> {
    if ui.pane != SettingsPane::Content {
        return None;
    }
    let entry = focused_settings_entry(&settings.content, ui)?;
    space_activates(Some(&entry)).then_some(entry)
}

/// Whether a key carries Shift and no other modifier.
fn shift_only(key: &DomKey) -> bool {
    key.modifiers.shift_key && !key.modifiers.ctrl_key && !key.meta_key && !key.modifiers.alt_key
}

/// Tab and Shift+Tab switch panes; a Tab with any modifier is not the
/// screen's.
fn pane_tab(key: &DomKey) -> bool {
    key.key == "Tab" && !key.modifiers.ctrl_key && !key.meta_key && !key.modifiers.alt_key
}

/// The number of rows a movement walks: the sidebar's sections or the
/// focused content pane's entries.
fn pane_entry_count(ui: &SettingsUiState, settings: &GuiSettingsFrame) -> usize {
    if ui.pane == SettingsPane::Sidebar {
        settings.sections.len()
    } else {
        current_settings_entries(&settings.content, ui).len()
    }
}

/// The feed form's open kind menu's step: Esc
/// closes the menu, Enter sets the draft's kind at the menu's cursor, Up and
/// Down walk the two kinds, and any other key closes the menu and hands the
/// key back to the rest of the router. `None` while no kind menu is open.
fn kind_menu_key(key: &DomKey, ui: &SettingsUiState, state: &SettingsState) -> Option<KeyOutcome> {
    let cursor = ui.feed_form.as_ref().and_then(|form| form.kind_menu)?;
    match menu_key(key) {
        MenuKey::Close => state.close_feed_kind_menu(),
        MenuKey::Choose => state.choose_feed_kind(cursor),
        MenuKey::Move(step) => state.move_feed_kind_menu_cursor(step),
        MenuKey::Other => {
            state.close_feed_kind_menu();
            return None;
        }
    }
    Some(KeyOutcome::Handled)
}

/// An open pick menu's step (change `snapclient-local-options`, spec
/// `snapcast-snapclient`; change `unify-service-setup-lifecycle`, design D9 adds
/// the Subsonic form's Library layout pick): Esc closes the menu with no
/// change, Enter chooses the row at the menu's cursor and sends what that
/// choice does, Up and Down walk the rows, and any other key closes the menu
/// and hands the key back to the rest of the router. `None` while no pick's
/// menu is open.
fn pick_choice_menu_key(
    key: &DomKey,
    ui: &SettingsUiState,
    state: &SettingsState,
) -> Option<KeyOutcome> {
    let menu = ui.choice_menu?;
    match menu_key(key) {
        MenuKey::Close => state.close_choice_menu(),
        MenuKey::Choose => state.choose_choice(menu.field, menu.cursor),
        MenuKey::Move(step) => state.move_choice_menu_cursor(step),
        MenuKey::Other => {
            state.close_choice_menu();
            return None;
        }
    }
    Some(KeyOutcome::Handled)
}

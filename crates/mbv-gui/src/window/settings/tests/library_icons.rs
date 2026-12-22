//! The Library section's icon card (`add-miniview-navigation-rail` design D6):
//! the spec's *Library icons are edited in the Library section*, whose press
//! lists a library's choices, whose second press closes them, and whose pick
//! applies and saves the choice — by pointer and by keyboard alike.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::library::GuiSettingsLibraryIcon;
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::gui_core::{GuiLibraryIcon, GuiSettingsCommand};
use crate::window::settings::state::{SettingsPane, SettingsState};

use super::{Facts, frame, press, run, settings_commands};

/// Put the keyboard on the Library content's `index` entry, as the TS
/// `cursorAt` does.
fn cursor_at(state: &SettingsState, index: usize) {
    let mut ui = state.ui;
    ui.with_mut(|ui| {
        ui.pane = SettingsPane::Content;
        ui.content_cursor = index;
        ui.section = Some(GuiSettingsSection::Library);
    });
}

/// Open `library`'s icon list, as its row's press does.
fn open_list(state: &SettingsState, library: &str) {
    let mut ui = state.ui;
    let library = library.to_owned();
    ui.with_mut(move |ui| ui.open_library_icons = Some(library));
}

/// The open fact, recorded after the scenario's keys ran.
fn record_open(state: &SettingsState, facts: &Facts) {
    let open = state.ui.peek().open_library_icons.clone();
    facts.lock().expect("facts").push(format!("open={open:?}"));
}

/// A Library-section frame over `icons`, with no choice rows and no routes.
fn icons_frame(icons: Vec<GuiSettingsLibraryIcon>) -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::Library,
        &[
            GuiSettingsSection::Services,
            GuiSettingsSection::Library,
            GuiSettingsSection::Keys,
        ],
        GuiSettingsContent::Library {
            rows: Vec::new(),
            routes: None,
            selected: None,
            devices: None,
            icons,
        },
    )
}

/// One presented library of the icon card.
fn library(
    library: &str,
    label: &str,
    icon: GuiLibraryIcon,
    saved: bool,
) -> GuiSettingsLibraryIcon {
    GuiSettingsLibraryIcon {
        library: library.to_owned(),
        label: label.to_owned(),
        icon,
        saved,
    }
}

/// One library's frame: Movies, showing its automatic choice.
fn movies_frame() -> GuiSettingsFrame {
    icons_frame(vec![library(
        "emby:1",
        "Movies",
        GuiLibraryIcon::Movies,
        false,
    )])
}

/// Contract (spec `gui-settings-screen`, *Library icons are edited in the
/// Library section*): Enter on a library's row lists its icon choices.
#[test]
fn enter_on_a_library_lists_its_icon_choices() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let frame = movies_frame();
        cursor_at(state, 0);
        press(state, facts, "enter", "Enter", &frame);
        record_open(state, facts);
    });
    assert_eq!(facts, vec!["enter=Handled", "open=Some(\"emby:1\")"]);
    assert_eq!(settings_commands(&rx), [] as [GuiSettingsCommand; 0]);
}

/// Contract (the same requirement): a second press on the open library closes
/// its choices.
#[test]
fn a_second_press_on_the_library_closes_its_icon_choices() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        let frame = movies_frame();
        cursor_at(state, 0);
        press(state, facts, "enter", "Enter", &frame);
        press(state, facts, "enter", "Enter", &frame);
        record_open(state, facts);
    });
    assert_eq!(facts, vec!["enter=Handled", "enter=Handled", "open=None"]);
}

/// Contract (the spec's *By keyboard* scenario): Enter on a choice applies and
/// saves it, as a press on it does. The list's stops are the library's row,
/// then Automatic, then `GuiLibraryIcon::ALL` in order.
#[test]
fn enter_on_an_icon_choice_saves_it() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let frame = movies_frame();
        open_list(state, "emby:1");
        cursor_at(state, 2);
        press(state, facts, "enter", "Enter", &frame);
    });
    assert_eq!(facts, vec!["enter=Handled"]);
    assert_eq!(
        settings_commands(&rx),
        vec![GuiSettingsCommand::SetLibraryIcon {
            library: "emby:1".to_owned(),
            icon: Some(GuiLibraryIcon::Movies),
        }],
    );
}

/// Contract (`add-miniview-navigation-rail`, design D6): a frame that no longer
/// lists the open library closes its list, so the key never paints a list the
/// card does not show — the Library section's *Hidden libraries* card can take
/// the library away under it.
#[test]
fn a_frame_without_the_open_library_closes_its_icon_choices() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        cursor_at(state, 0);
        open_list(state, "emby:1");
        state.sync_settings_frame(Some(&icons_frame(Vec::new())));
        record_open(state, facts);
    });
    assert_eq!(facts, vec!["open=None"]);
}

/// Contract (the same requirement): Automatic sends no icon, so the core clears
/// the library's saved choice.
#[test]
fn enter_on_automatic_clears_the_saved_icon() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let frame = movies_frame();
        open_list(state, "emby:1");
        cursor_at(state, 1);
        press(state, facts, "enter", "Enter", &frame);
    });
    assert_eq!(facts, vec!["enter=Handled"]);
    assert_eq!(
        settings_commands(&rx),
        vec![GuiSettingsCommand::SetLibraryIcon {
            library: "emby:1".to_owned(),
            icon: None,
        }],
    );
}

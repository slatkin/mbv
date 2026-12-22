//! The Settings screen's Library icon card (`add-miniview-navigation-rail`
//! design D6): a library paints its icon before its label, and its open list
//! paints Automatic first, then every icon in `GuiLibraryIcon::ALL` order, with
//! the library's current choice marked. The test builds the screen over a
//! carried frame and asserts the painted structure, as the parent module's
//! tests do; the fixtures are the parent module's.

use blitz_dom::Document as _;
use dioxus_native::prelude::*;

use crate::bridge::frame::settings::library::GuiSettingsLibraryIcon;
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::gui_core::GuiLibraryIcon;
use crate::window::arrangement::GuiArrangement;
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::state::entry_id_string;
use crate::window::test_fixture::marked_values;

use super::{Fixture, built, page_frame};

/// A frame over the Library section carrying `icons` and no choice rows.
fn icons_frame(icons: Vec<GuiSettingsLibraryIcon>) -> GuiSettingsFrame {
    page_frame(
        GuiSettingsSection::Library,
        GuiSettingsContent::Library {
            rows: Vec::new(),
            routes: None,
            selected: None,
            devices: None,
            icons,
        },
    )
}

/// The one presented library the card lists.
fn movies() -> GuiSettingsLibraryIcon {
    GuiSettingsLibraryIcon {
        library: "emby:1".to_owned(),
        label: "Movies".to_owned(),
        icon: GuiLibraryIcon::Movies,
        saved: false,
    }
}

/// Open `library`'s icon list, as its row's press does.
fn open_list(fixture: &mut Fixture, library: &str) {
    let mut ui = fixture.state.ui;
    let library = library.to_owned();
    fixture
        .doc
        .vdom
        .in_runtime(move || ui.with_mut(|ui| ui.open_library_icons = Some(library)));
    fixture.poll_until_idle();
}

/// Contract (spec `gui-settings-screen`, *Library icons are edited in the
/// Library section*): the card paints the library's row, then — while its list
/// is open — Automatic first, that library's current choice marked, and every
/// icon in `GuiLibraryIcon::ALL` order with its own glyph.
#[test]
fn the_icon_card_paints_the_library_then_its_open_choices() {
    let mut fixture = built(GuiSettingsSection::Library, GuiArrangement::Wide);
    let carried = icons_frame(vec![movies()]);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    open_list(&mut fixture, "emby:1");

    let painted = marked_values(&fixture.doc, "data-settings-entry", "data-settings-entry");
    let walked: Vec<String> = settings_entries(&carried.content, &[], None, Some("emby:1"))
        .iter()
        .map(entry_id_string)
        .collect();
    assert_eq!(
        painted, walked,
        "the painted rows are the cursor's stops, in paint order"
    );
    assert_eq!(
        painted.first().map(String::as_str),
        Some(entry_id::library_icon("emby:1").as_str()),
        "the library's own row leads the card"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-control-current", "data-settings-entry"),
        vec![entry_id::library_icon_choice("emby:1", None)],
        "Automatic is the library's current choice"
    );
    let glyph = fixture
        .doc
        .inner()
        .query_selector("[data-settings-entry=\"libraryIcon:emby:1\"] [data-control-glyph]")
        .expect("the selector is valid");
    assert!(
        glyph.is_some(),
        "the library's row leads with the glyph of its icon"
    );
}

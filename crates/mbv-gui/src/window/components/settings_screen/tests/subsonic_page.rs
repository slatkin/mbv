//! The Subsonic page's disabled view (change `unify-service-setup-lifecycle`,
//! design D9; spec `subsonic-music-library`): a disabled Subsonic page shows the
//! Library layout in force as a read-only value beside the saved connection
//! facts, so the layout a Save would carry stays readable while the Service's
//! settings are closed to edits. The fixtures are the parent module's.

use blitz_dom::Document as _;
use mbv_client_core::forms::SUBSONIC_LAYOUT_GROUPED;

use crate::bridge::frame::settings::GuiSettingsSection;
use crate::bridge::frame::settings::services::GuiSettingsSetup;
use crate::window::arrangement::GuiArrangement;

use super::{built, subsonic_frame};

/// Contract (spec `subsonic-music-library` *A disabled Subsonic page shows the
/// layout*, change `unify-service-setup-lifecycle` design D9): a disabled
/// Subsonic page paints the Library layout in force as a read-only value under
/// the caption the pick carries, with the label the pick's own row shows, and
/// paints no pick.
#[test]
fn a_disabled_subsonic_page_shows_its_layout_read_only() {
    let mut fixture = built(GuiSettingsSection::ServiceSubsonic, GuiArrangement::Wide);
    let carried = subsonic_frame(GuiSettingsSetup {
        enabled: false,
        committed_server_url: "https://music.example.com".to_owned(),
        committed_username: "alice".to_owned(),
        layout: SUBSONIC_LAYOUT_GROUPED.to_owned(),
        ..GuiSettingsSetup::default()
    });
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let dom = fixture.doc.inner();
    let readout = dom
        .query_selector("[data-settings-setup-inactive-value=\"subsonicLayout\"] span")
        .expect("the selector is valid")
        .and_then(|node| dom.get_node(node))
        .map(blitz_dom::Node::text_content);
    let painted = |selector: &str| {
        dom.query_selector_all(selector)
            .expect("the selector is valid")
            .len()
    };

    assert_eq!(
        readout.as_deref(),
        Some("Groups, then albums"),
        "the disabled page shows the layout in force, as the pick labels it"
    );
    assert_eq!(
        painted("[data-settings-setup-inactive-value]"),
        3,
        "the page's read-only values are the server URL, the account, and the layout"
    );
    assert_eq!(
        painted("[data-settings-field=\"subsonicLayout\"]"),
        0,
        "the disabled page paints no pick"
    );
}

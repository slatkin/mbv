//! The Snapcast page's card (change `per-source-settings-pages`, design D5
//! and D6; change `unify-service-setup-lifecycle`, design D10): the card
//! paints its state badge and its one setup form's fields, the Snapclient
//! fields show only while a setup is saved, and the content cursor visits
//! exactly the painted controls. The fixtures are the parent module's.

use blitz_dom::Document as _;

use crate::bridge::frame::settings::GuiSettingsSection;
use crate::bridge::frame::settings::services::{GuiServiceEntry, GuiSettingsSnapcast};
use crate::window::arrangement::GuiArrangement;
use crate::window::settings::entries::entry_id;

use super::services::painted_and_walked;
use super::{built, snapcast, snapcast_frame};

/// Contract (spec `gui-settings-screen`, the page's visible fields; change
/// `per-source-settings-pages` design D5): the Snapcast page paints the
/// Service's card with its state badge and its setup fields while it is Not
/// configured, and no play-here setting, which needs a saved setup.
#[test]
fn the_snapcast_page_paints_the_card_while_not_configured() {
    let mut fixture = built(GuiSettingsSection::ServiceSnapcast, GuiArrangement::Wide);
    let carried = snapcast_frame(snapcast("Not configured", None));
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let painted = |selector: &str| {
        fixture
            .doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .len()
    };

    assert_eq!(painted("[data-settings-card]"), 1, "one Snapcast card");
    assert_eq!(
        painted("[data-settings-card-heading]"),
        0,
        "the page head names the Service, so the card paints no title"
    );
    assert_eq!(painted("[data-settings-state-pill=\"Not configured\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastHost\"]"), 1);
    assert_eq!(painted("[data-settings-play-here]"), 0);
    assert_eq!(
        painted("[data-settings-field=\"snapclientHost\"]"),
        0,
        "the Snapclient fields paint only while a setup is saved"
    );
}

/// Contract (spec `gui-settings-screen`, the page's visible fields; change
/// `per-source-settings-pages` design D5; change `unify-service-setup-lifecycle`
/// design D10): the configured card paints the Snapclient fields — host, port,
/// the player and mixer picks, and, under the ALSA player that applies them, the
/// soundcard and the local latency — as fields of its one setup form, over its
/// saved values; the Play here toggle is the Snapcast rows' header, not the
/// card's.
#[test]
fn the_snapcast_page_paints_the_card_while_ready() {
    let mut fixture = built(GuiSettingsSection::ServiceSnapcast, GuiArrangement::Wide);
    let carried = snapcast_frame(GuiSettingsSnapcast {
        snapclient_player: mbv_config::Player::Alsa,
        ..snapcast("Ready", Some("music.local"))
    });
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let painted = |selector: &str| {
        fixture
            .doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .len()
    };

    assert_eq!(painted("[data-settings-state-pill=\"Ready\"]"), 1);
    assert_eq!(painted("[data-settings-play-here]"), 0);
    assert_eq!(painted("[data-settings-field=\"snapclientHost\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientPort\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientPlayer\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientMixer\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientSoundcard\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapclientLatency\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastHost\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastPort\"]"), 1);
}

/// Contract (PR 1091 review, the Snapcast page's keyboard path; change
/// `per-source-settings-pages` design D6): as the connection pages' cursor
/// contract in `super::services`, for the Snapcast card.
#[test]
fn the_snapcast_page_cursor_visits_exactly_the_painted_controls_in_paint_order() {
    let mut fixture = built(GuiSettingsSection::ServiceSnapcast, GuiArrangement::Wide);
    let carried = snapcast_frame(snapcast("Ready", Some("music.local")));
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    let (painted, walked) = painted_and_walked(&fixture, &carried.content);

    assert_eq!(
        painted, walked,
        "the cursor's stops are the painted controls, in paint order"
    );
    assert_eq!(
        painted.len(),
        13,
        "the Enable row, five connection fields (host, port, and the three TLS \
         paths, add-snapcast-wss), the four Snapclient fields the Pulse player \
         paints (host, port, and the two picks), and three buttons"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*, change `per-source-settings-pages` design D8): a
/// disabled Snapcast page paints its saved host and port read-only, paints no
/// Snapclient field of its setup form, and walks its Enable row and the
/// footer's three buttons, the buttons each unavailable.
#[test]
fn a_disabled_snapcast_page_paints_its_settings_inactive() {
    let mut fixture = built(GuiSettingsSection::ServiceSnapcast, GuiArrangement::Wide);
    let carried = snapcast_frame(GuiSettingsSnapcast {
        enabled: false,
        state: "Disabled".to_owned(),
        ..snapcast("Disabled", Some("music.local"))
    });
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let painted = |selector: &str| {
        fixture
            .doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .len()
    };

    assert_eq!(painted("[data-settings-setup-inactive]"), 1);
    assert_eq!(
        painted("[data-settings-setup-inactive-value]"),
        2,
        "the saved host and port read as values"
    );
    assert_eq!(
        painted("[data-settings-field]"),
        0,
        "nothing accepts an edit"
    );
    assert_eq!(
        painted("[data-settings-field=\"snapclientHost\"]"),
        0,
        "no Snapclient field accepts an edit while the Service is disabled"
    );

    let (painted_ids, walked) = painted_and_walked(&fixture, &carried.content);
    assert_eq!(
        painted_ids, walked,
        "the cursor's stops are the painted controls, in paint order"
    );
    assert_eq!(
        painted_ids.len(),
        4,
        "the Enable row and the form's three buttons, the buttons painted unavailable"
    );
    assert_eq!(
        painted_ids[0],
        entry_id::service_toggle(GuiServiceEntry::Snapcast),
        "the Enable row is the page's first stop"
    );
}

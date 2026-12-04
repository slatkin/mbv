//! The Settings screen's Service panes (change `per-source-settings-pages`,
//! design D6): the Sources overview's cards and Enable toggles, the Emby and
//! Audiobookshelf connection pages, and the Snapcast page's card. Each test
//! builds the screen over a carried frame and asserts the painted structure, as
//! `SettingsScreen`'s own tests do; the fixtures are the parent module's.

use blitz_dom::Document as _;
use rstest::rstest;

use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::{
    GuiServiceAction, GuiServiceActionIntent, GuiServiceEntry, GuiSettingsService,
    GuiSettingsSetup, GuiSettingsSnapcast,
};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::window::arrangement::GuiArrangement;
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{FooterAction, SetupCard};
use crate::window::settings::state::entry_id_string;

use super::{
    Fixture, built, emby_frame, emby_not_configured, page_frame, snapcast, snapcast_frame,
};

/// A frame over the Sources overview listing `services` (change
/// `per-source-settings-pages`, design D5): no setup form rides it.
fn overview_frame(services: Vec<GuiSettingsService>) -> GuiSettingsFrame {
    page_frame(
        GuiSettingsSection::Services,
        GuiSettingsContent::Services { services },
    )
}

/// A Feeds card: the Manage feeds action at its head's end and no well.
fn feeds_card() -> GuiSettingsService {
    GuiSettingsService {
        entry: GuiServiceEntry::Feeds,
        name: "Feeds".to_owned(),
        state: "Ready".to_owned(),
        context: "3 subscriptions".to_owned(),
        enabled: true,
        actions: vec![GuiServiceAction {
            intent: GuiServiceActionIntent::ManageFeeds,
            label: "Manage feeds".to_owned(),
        }],
    }
}

/// A disabled Audiobookshelf row: a Service the user turned off.
fn audiobookshelf_disabled() -> GuiSettingsService {
    GuiSettingsService {
        entry: GuiServiceEntry::Audiobookshelf,
        name: "Audiobookshelf".to_owned(),
        state: "Disabled".to_owned(),
        context: String::new(),
        enabled: false,
        actions: Vec::new(),
    }
}

/// A frame over one connection page, carrying that page's form's facts.
fn connection_frame(section: GuiSettingsSection) -> GuiSettingsFrame {
    let setup = GuiSettingsSetup::default();
    let content = match section {
        GuiSettingsSection::ServiceAudiobookshelf => {
            GuiSettingsContent::ServiceAudiobookshelf { setup }
        }
        _ => GuiSettingsContent::ServiceEmby { setup },
    };
    page_frame(section, content)
}

/// The `data-settings-entry` ids on every painted control, in paint order.
fn painted_entry_ids(fixture: &Fixture) -> Vec<String> {
    let dom = fixture.doc.inner();
    let Ok(nodes) = dom.query_selector_all("[data-settings-entry]") else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr("data-settings-entry".into()))
                .map(str::to_owned)
        })
        .collect()
}

/// The painted entry ids and the content cursor's stops, in paint order.
fn painted_and_walked(
    fixture: &Fixture,
    content: &GuiSettingsContent,
) -> (Vec<String>, Vec<String>) {
    let painted = painted_entry_ids(fixture);
    let walked = settings_entries(content, &[])
        .iter()
        .map(entry_id_string)
        .collect();
    (painted, walked)
}

/// Contract (PR 1091 review, the Sources overview's keyboard path; change
/// `per-source-settings-pages` design D6): the content cursor visits exactly
/// the controls the page paints, in paint order — each Service's Enable toggle,
/// and Feeds' head action before the row under it.
#[test]
fn the_overview_cursor_visits_exactly_the_painted_controls_in_paint_order() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = overview_frame(vec![emby_not_configured(), feeds_card()]);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    let (painted, walked) = painted_and_walked(&fixture, &carried.content);

    assert_eq!(
        painted, walked,
        "the cursor's stops are the painted controls, in paint order"
    );
    assert_eq!(
        painted,
        [
            entry_id::service_toggle(GuiServiceEntry::Emby),
            entry_id::service_action(GuiServiceEntry::Feeds, GuiServiceActionIntent::ManageFeeds),
            entry_id::service_toggle(GuiServiceEntry::Feeds),
        ],
        "each Service paints its Enable toggle, and Feeds its one head action"
    );
}

/// Contract (spec `gui-settings-screen` *The Sources overview toggles enable the
/// Services*, change `per-source-settings-pages` design D6): the overview paints
/// one Enable toggle per Service — the flag each row carries — and no setup form,
/// so a Service's connection settings live only on its own page.
#[test]
fn the_overview_paints_one_enable_toggle_per_service_and_no_form() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = overview_frame(vec![
        emby_not_configured(),
        feeds_card(),
        audiobookshelf_disabled(),
    ]);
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

    assert_eq!(painted("[data-settings-switch]"), 3, "one toggle per row");
    assert_eq!(
        painted("[data-settings-entry=\"service:emby:enabled\"]"),
        1,
        "the Emby row's toggle is a content entry"
    );
    assert_eq!(
        painted("[data-settings-state-pill]"),
        3,
        "each row paints its state, Disabled included"
    );
    assert_eq!(
        painted("[data-settings-state-pill=\"Disabled\"]"),
        1,
        "a disabled Service's row shows Disabled"
    );
    assert_eq!(
        painted("[data-settings-setup]"),
        0,
        "no form on the overview"
    );
    assert_eq!(
        painted("[data-settings-field]"),
        0,
        "no field on the overview"
    );
}

/// Contract (spec `service-enablement` *The Enable toggle changes the Service's
/// runtime state at once*, change `per-source-settings-pages` design D4): a
/// press on a row's Enable toggle sends the flag the row does not show, for the
/// Service that row names.
#[test]
fn an_overview_toggle_press_sends_the_other_flag() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = overview_frame(vec![emby_not_configured()]);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let state = fixture.state.clone();
    let content = carried.content.clone();
    fixture.doc.vdom.in_runtime(move || {
        state.press_settings_entry(
            &settings_entries(&content, &[]),
            &entry_id::service_toggle(GuiServiceEntry::Emby),
            &content,
        );
    });
    fixture.poll_until_idle();

    assert_eq!(
        fixture.settings_commands(),
        [crate::gui_core::GuiSettingsCommand::SetServiceEnabled {
            service: mbv_config::Service::Emby,
            enabled: false,
        }],
        "an enabled row's toggle asks for the Service to be turned off"
    );
}

/// Contract (spec `gui-settings-screen` *Each Service has its own page under
/// Sources*, change `per-source-settings-pages` design D6): each connection page
/// paints its own Service's form — the server URL field, the credential field,
/// and the four actions — and the other Service's form not at all.
#[rstest]
#[case::emby(GuiSettingsSection::ServiceEmby, "emby", "username", "audiobookshelf")]
#[case::audiobookshelf(
    GuiSettingsSection::ServiceAudiobookshelf,
    "audiobookshelf",
    "apiKey",
    "emby"
)]
fn a_connection_page_paints_its_own_form(
    #[case] section: GuiSettingsSection,
    #[case] card: &str,
    #[case] credential: &str,
    #[case] other: &str,
) {
    let mut fixture = built(section, GuiArrangement::Wide);
    let carried = connection_frame(section);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let painted = |selector: String| {
        fixture
            .doc
            .inner()
            .query_selector_all(&selector)
            .expect("the selector is valid")
            .len()
    };

    assert_eq!(painted(format!("[data-settings-setup=\"{card}\"]")), 1);
    assert_eq!(painted(format!("[data-settings-setup=\"{other}\"]")), 0);
    assert_eq!(painted("[data-settings-field=\"serverUrl\"]".to_owned()), 1);
    assert_eq!(
        painted(format!("[data-settings-field=\"{credential}\"]")),
        1
    );
    assert_eq!(
        painted("[data-settings-entry=\"service:".to_owned() + card + ":save\"]"),
        1,
        "the page paints its form's four actions"
    );
    assert_eq!(
        painted("[data-settings-switch]".to_owned()),
        0,
        "the overview's toggle stays on the overview"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*, change `per-source-settings-pages` design D8): a
/// disabled Service's page paints its connection settings inactive — read-only
/// values, no editable field — and its actions send nothing.
#[test]
fn a_disabled_service_page_paints_its_settings_inactive() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let disabled = GuiSettingsSetup {
        enabled: false,
        ..GuiSettingsSetup::default()
    };
    let carried = emby_frame(disabled);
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

    assert_eq!(
        painted("[data-settings-setup-inactive]"),
        1,
        "the page says why"
    );
    assert_eq!(
        painted("[data-settings-field]"),
        0,
        "nothing accepts an edit"
    );
    assert_eq!(
        painted("[data-settings-entry=\"service:emby:save\"]"),
        1,
        "the form's actions paint, greyed"
    );

    let state = fixture.state.clone();
    let content = carried.content.clone();
    fixture.doc.vdom.in_runtime(move || {
        state.press_settings_entry(
            &settings_entries(&content, &[]),
            &entry_id::service_footer(SetupCard::Emby, FooterAction::Save),
            &content,
        );
    });
    fixture.poll_until_idle();

    assert!(
        fixture.settings_commands().is_empty(),
        "a disabled Service's Save sends nothing"
    );
}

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
    assert_eq!(painted("[data-settings-state-pill=\"Not configured\"]"), 1);
    assert_eq!(painted("[data-settings-field=\"snapcastHost\"]"), 1);
    assert_eq!(painted("[data-settings-play-here]"), 0);
    assert_eq!(painted("[data-settings-snapcast-preferences]"), 0);
}

/// Contract (spec `gui-settings-screen`, the page's visible fields; change
/// `per-source-settings-pages` design D5): the configured card paints the
/// Snapclient preference fields — host, port, the player and mixer picks, and,
/// under the ALSA player that applies them, the soundcard and the local
/// latency — over its saved values; the Play here toggle is the Snapcast
/// rows' header, not the card's.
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
/// `per-source-settings-pages` design D6): as
/// [`the_overview_cursor_visits_exactly_the_painted_controls_in_paint_order`],
/// for the Snapcast card.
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
        "the four Snapclient controls under the Pulse player, five setup fields \
         (host, port, and the three TLS paths, add-snapcast-wss), and four buttons"
    );
}

/// A frame over the Feeds page: `subscriptions` over the Service's flag.
fn feeds_frame(enabled: bool) -> GuiSettingsFrame {
    page_frame(
        GuiSettingsSection::ServiceFeeds,
        GuiSettingsContent::ServiceFeeds {
            subscriptions: vec![GuiSettingsFeed {
                name: "Sub One".to_owned(),
                url: "https://sub.one/feed".to_owned(),
                kind: mbv_queue::FeedKind::Audio,
            }],
            adding: false,
            enabled,
        },
    )
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*, change `per-source-settings-pages` design D8): a
/// disabled Feeds page paints its subscriptions read-only over the line that
/// names where the Service turns back on, and no add control, row action, or
/// form — so nothing on the page sends a command.
#[test]
fn a_disabled_feeds_page_paints_its_subscriptions_read_only() {
    let mut fixture = built(GuiSettingsSection::ServiceFeeds, GuiArrangement::Wide);
    let carried = feeds_frame(false);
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

    assert_eq!(
        painted("[data-settings-setup-inactive]"),
        1,
        "the page says where Feeds turns back on"
    );
    assert_eq!(
        painted("[data-settings-setup-inactive-value]"),
        1,
        "the saved subscription reads as a value"
    );
    assert_eq!(
        painted("[data-settings-field]"),
        0,
        "no field accepts an edit"
    );
    assert_eq!(
        painted("[data-settings-entry]"),
        0,
        "nothing on the page is a content entry to act on"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*, change `per-source-settings-pages` design D8): a
/// disabled Snapcast page paints its saved host and port read-only, paints no
/// Snapclient preference field — a keystroke in one writes the configuration —
/// and walks only the footer's four buttons, each of them unavailable.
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
        painted("[data-settings-snapcast-preferences]"),
        0,
        "no preference field writes the configuration while the Service is disabled"
    );

    let (painted_ids, walked) = painted_and_walked(&fixture, &carried.content);
    assert_eq!(
        painted_ids, walked,
        "the cursor's stops are the painted controls, in paint order"
    );
    assert_eq!(
        painted_ids.len(),
        4,
        "the form's four buttons alone, each painted unavailable"
    );
}

/// Contract (spec `gui-settings-screen` *The Sources overview toggles enable the
/// Services*, change `per-source-settings-pages` design D8): a disabled Service's
/// overview row offers its Enable toggle alone, as Emby and Audiobookshelf offer
/// no action while Disabled, so a disabled Feeds offers no Manage feeds either.
#[test]
fn the_overview_offers_no_action_for_a_disabled_feeds() {
    let mut fixture = built(GuiSettingsSection::Services, GuiArrangement::Wide);
    let carried = overview_frame(vec![GuiSettingsService {
        enabled: false,
        state: "Disabled".to_owned(),
        ..feeds_card()
    }]);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    let (painted, walked) = painted_and_walked(&fixture, &carried.content);

    assert_eq!(
        painted, walked,
        "the cursor's stops are the painted controls, in paint order"
    );
    assert_eq!(
        painted,
        [entry_id::service_toggle(GuiServiceEntry::Feeds)],
        "the disabled row paints its Enable toggle alone"
    );
}

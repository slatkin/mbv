//! The Settings screen's Service pages (change `per-source-settings-pages`,
//! design D6): the Emby and Audiobookshelf connection pages, the Feeds page,
//! and the Snapcast page's card. Each test builds the screen over a carried
//! frame and asserts the painted structure, as `SettingsScreen`'s own tests
//! do; the fixtures are the parent module's.

use blitz_dom::Document as _;
use mbv_client_core::forms::FormRefusal;
use rstest::rstest;

use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::{
    GuiServiceEntry, GuiSettingsSetup, GuiSettingsSnapcast, SavedSetup,
};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::window::arrangement::GuiArrangement;
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{FOOTER_ACTIONS, FooterAction, SetupCard};
use crate::window::settings::state::entry_id_string;

use super::{Fixture, built, emby_frame, page_frame, snapcast, snapcast_frame};

/// A frame over one connection page, carrying that page's form's facts.
fn connection_frame(section: GuiSettingsSection, setup: GuiSettingsSetup) -> GuiSettingsFrame {
    let content = match section {
        GuiSettingsSection::ServiceAudiobookshelf => GuiSettingsContent::ServiceAudiobookshelf {
            state: "Not configured".to_owned(),
            setup,
        },
        GuiSettingsSection::ServiceSubsonic => GuiSettingsContent::ServiceSubsonic {
            state: "Not configured".to_owned(),
            setup,
        },
        _ => GuiSettingsContent::ServiceEmby {
            state: "Not configured".to_owned(),
            setup,
        },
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

/// The nearest node at or above `id` that carries `attr`.
fn ancestor_with(
    dom: &blitz_dom::BaseDocument,
    id: blitz_dom::NodeId,
    attr: &str,
) -> Option<blitz_dom::NodeId> {
    let mut current = Some(id);
    while let Some(node_id) = current {
        let node = dom.get_node(node_id)?;
        if node.attr(attr.into()).is_some() {
            return Some(node_id);
        }
        current = node.parent;
    }
    None
}

/// The `data-settings-field` name of the input inside the frame `id`.
fn field_name_in(dom: &blitz_dom::BaseDocument, id: blitz_dom::NodeId) -> Option<String> {
    let mut stack = dom.get_node(id)?.children.to_vec();
    while let Some(node_id) = stack.pop() {
        let node = dom.get_node(node_id)?;
        if let Some(name) = node.attr("data-settings-field".into()) {
            return Some(name.to_owned());
        }
        stack.extend(node.children.iter().copied());
    }
    None
}

/// The fields that paint `marker`, in paint order: each mark sits inside the
/// frame of the field it belongs to, so the field's own input names it.
fn marked_fields(fixture: &Fixture, marker: &str) -> Vec<String> {
    let dom = fixture.doc.inner();
    dom.query_selector_all(&format!("[{marker}]"))
        .expect("the selector is valid")
        .into_iter()
        .filter_map(|mark| ancestor_with(&dom, mark, "data-field"))
        .filter_map(|frame| field_name_in(&dom, frame))
        .collect()
}

/// Contract (PR 1091 review, the page's keyboard path; change
/// `per-source-settings-pages` design D6): the content cursor visits exactly
/// the controls the page paints, in paint order — the Enable row first, then
/// the form's fields and its footer buttons.
#[rstest]
#[case::emby(GuiSettingsSection::ServiceEmby, GuiServiceEntry::Emby, SetupCard::Emby, &["serverUrl", "username", "password"][..])]
#[case::audiobookshelf(
    GuiSettingsSection::ServiceAudiobookshelf,
    GuiServiceEntry::Audiobookshelf,
    SetupCard::Audiobookshelf,
    &["serverUrl", "apiKey"][..]
)]
#[case::subsonic(
    GuiSettingsSection::ServiceSubsonic,
    GuiServiceEntry::Subsonic,
    SetupCard::Subsonic,
    &["serverUrl", "username", "password"][..]
)]
fn the_connection_page_cursor_visits_exactly_the_painted_controls_in_paint_order(
    #[case] section: GuiSettingsSection,
    #[case] entry: GuiServiceEntry,
    #[case] card: SetupCard,
    #[case] fields: &[&str],
) {
    let mut fixture = built(section, GuiArrangement::Wide);
    let carried = connection_frame(section, GuiSettingsSetup::default());
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    let (painted, walked) = painted_and_walked(&fixture, &carried.content);

    assert_eq!(
        painted, walked,
        "the cursor's stops are the painted controls, in paint order"
    );
    let mut expected = vec![entry_id::service_toggle(entry)];
    expected.extend(
        fields
            .iter()
            .map(|field| entry_id::service_field(card, field)),
    );
    for action in FOOTER_ACTIONS {
        expected.push(entry_id::service_footer(card, action));
    }
    assert_eq!(painted, expected, "the page paints its controls in order");
}

/// Contract (spec `gui-settings-screen` *Each Service's page toggles its
/// enablement*, change `per-source-settings-pages` design D6): each connection
/// page paints its own Service's form — the Enable row, the server URL field,
/// the credential field, and the three actions — and the other Service's form
/// not at all.
#[rstest]
#[case::emby(GuiSettingsSection::ServiceEmby, "emby", "username", "audiobookshelf")]
#[case::audiobookshelf(
    GuiSettingsSection::ServiceAudiobookshelf,
    "audiobookshelf",
    "apiKey",
    "emby"
)]
#[case::subsonic(GuiSettingsSection::ServiceSubsonic, "subsonic", "password", "emby")]
fn a_connection_page_paints_its_own_form(
    #[case] section: GuiSettingsSection,
    #[case] card: &str,
    #[case] credential: &str,
    #[case] other: &str,
) {
    let mut fixture = built(section, GuiArrangement::Wide);
    let carried = connection_frame(section, GuiSettingsSetup::default());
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
        "the page paints its form's three actions"
    );
    assert_eq!(
        painted("[data-settings-switch]".to_owned()),
        1,
        "the page paints its Enable row"
    );
}

/// Contract (spec `service-enablement` *The Enable toggle changes the Service's
/// runtime state at once*, change `per-source-settings-pages` design D4): a
/// press on a page's Enable toggle sends the flag the row does not show, for
/// the Service the page names.
#[test]
fn a_page_toggle_press_sends_the_other_flag() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = connection_frame(GuiSettingsSection::ServiceEmby, GuiSettingsSetup::default());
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
        "an enabled page's toggle asks for the Service to be turned off"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*, change `per-source-settings-pages` design D8): a
/// disabled Service's page paints its connection settings inactive — read-only
/// values, no editable field — and its actions send nothing, while its Enable
/// row stays live.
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
    assert_eq!(
        painted("[data-settings-entry=\"service:emby:enabled\"]"),
        1,
        "the Enable row stays a live entry"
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
    assert_eq!(
        painted("[data-settings-card-heading]"),
        0,
        "the page head names the Service, so the card paints no title"
    );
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
/// [`the_connection_page_cursor_visits_exactly_the_painted_controls_in_paint_order`],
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
        "the Enable row, the four Snapclient controls under the Pulse player, \
         five setup fields (host, port, and the three TLS paths, \
         add-snapcast-wss), and three buttons"
    );
}

/// A frame over the Feeds page: `subscriptions` over the Service's flag.
fn feeds_frame(enabled: bool) -> GuiSettingsFrame {
    page_frame(
        GuiSettingsSection::ServiceFeeds,
        GuiSettingsContent::ServiceFeeds {
            state: "Ready".to_owned(),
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

/// Contract (change `per-source-settings-pages` design D10; invariant 38 rule
/// 5): the Feeds page paints its one Service card — the Enable row, the add
/// control, and the subscription rows — whose head carries the subscription
/// count and no title, so the Enable row no longer heads a subscription card of
/// its own.
#[test]
fn the_feeds_page_paints_one_service_card_under_its_count() {
    let mut fixture = built(GuiSettingsSection::ServiceFeeds, GuiArrangement::Wide);
    let carried = feeds_frame(true);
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
        painted("[data-settings-card]"),
        1,
        "the page paints its one Service card"
    );
    assert_eq!(
        painted("[data-settings-card-heading]"),
        0,
        "the page head names the Service, so the card paints no title"
    );
    assert_eq!(
        painted(r#"[data-settings-card] [data-settings-entry="service:feeds:enabled"]"#),
        1,
        "the Enable row is the Service card's own row"
    );
    let dom = fixture.doc.inner();
    let head: Vec<String> = dom
        .query_selector_all("[data-settings-card-head]")
        .expect("the selector is valid")
        .into_iter()
        .filter_map(|id| {
            dom.get_node(id)
                .map(|node| node.text_content().trim().to_owned())
        })
        .collect();
    assert_eq!(
        head,
        vec!["1 subscription".to_owned()],
        "the card head carries the count"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*, change `per-source-settings-pages` design D8): a
/// disabled Feeds page paints its subscriptions read-only over the line that
/// names the Enable row where the Service turns back on, and no add control,
/// row action, or form — the Enable row is the page's one live entry.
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
        1,
        "the Enable row alone is a live entry"
    );
    assert_eq!(
        painted("[data-settings-entry=\"service:feeds:enabled\"]"),
        1,
        "the Enable row is Feeds' toggle"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*, change `per-source-settings-pages` design D8): a
/// disabled Snapcast page paints its saved host and port read-only, paints no
/// Snapclient preference field — a keystroke in one writes the configuration —
/// and walks its Enable row and the footer's three buttons, the buttons each
/// unavailable.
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
        "the Enable row and the form's three buttons, the buttons painted unavailable"
    );
    assert_eq!(
        painted_ids[0],
        entry_id::service_toggle(GuiServiceEntry::Snapcast),
        "the Enable row is the page's first stop"
    );
}

/// Contract (change `per-source-settings-pages`, spec `gui-settings-screen`
/// *The setup fields show the saved values*): a saved credential's field
/// holds a value while nothing is typed, and an unsaved one holds none.
#[test]
fn a_saved_credential_field_holds_a_value() {
    use crate::bridge::frame::settings::services::{GuiSettingsSetup, SavedSetup};

    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let saved = GuiSettingsSetup {
        saved_setup: SavedSetup::WithCredential,
        committed_server_url: "https://emby.example.test".to_owned(),
        committed_username: "Ada".to_owned(),
        ..GuiSettingsSetup::default()
    };
    let carried = emby_frame(saved);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    let value = |fixture: &Fixture| {
        let dom = fixture.doc.inner();
        dom.query_selector("[data-settings-field=\"password\"]")
            .expect("the selector is valid")
            .and_then(|node| dom.get_node(node))
            .and_then(|node| node.attr("value".into()).map(str::to_owned))
            .unwrap_or_default()
    };
    assert!(
        !value(&fixture).is_empty(),
        "a saved credential's field holds a value"
    );

    let unsaved = GuiSettingsSetup {
        saved_setup: SavedSetup::None,
        committed_server_url: "https://emby.example.test".to_owned(),
        ..GuiSettingsSetup::default()
    };
    let carried = emby_frame(unsaved);
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    assert!(value(&fixture).is_empty(), "no saved credential, no value");
}

/// Contract (spec `gui-settings-screen` *Required fields are marked*, change
/// `per-source-settings-pages` design D11): each connection page marks the
/// fields its Service's rules require, and a credential field that a saved
/// credential covers paints no mark.
#[rstest]
#[case::emby_unsaved(GuiSettingsSection::ServiceEmby, SavedSetup::None, &["serverUrl", "username", "password"][..])]
#[case::emby_saved(
    GuiSettingsSection::ServiceEmby,
    SavedSetup::WithCredential,
    &["serverUrl", "username"][..]
)]
#[case::audiobookshelf_unsaved(
    GuiSettingsSection::ServiceAudiobookshelf,
    SavedSetup::None,
    &["serverUrl", "apiKey"][..]
)]
#[case::audiobookshelf_saved(
    GuiSettingsSection::ServiceAudiobookshelf,
    SavedSetup::WithCredential,
    &["serverUrl"][..]
)]
fn a_connection_page_marks_the_fields_its_rules_require(
    #[case] section: GuiSettingsSection,
    #[case] saved: SavedSetup,
    #[case] marked: &[&str],
) {
    let mut fixture = built(section, GuiArrangement::Wide);
    let carried = connection_frame(
        section,
        GuiSettingsSetup {
            saved_setup: saved,
            ..GuiSettingsSetup::default()
        },
    );
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    assert_eq!(
        marked_fields(&fixture, "data-field-required"),
        marked,
        "the marks are the rules' required fields, in paint order"
    );
}

/// Contract (spec `gui-settings-screen` *Required fields are marked*, change
/// `per-source-settings-pages` design D11; PR review 2026-12-05): a saved
/// credential covers the password field only while the draft still names the
/// committed connection — the fact the core's check reads. A draft that
/// changes the server URL paints the mark again, so the mark and the refusal
/// cannot disagree.
#[rstest]
#[case::saved_connection("https://emby.example.test", &["serverUrl", "username"][..])]
#[case::changed_connection(
    "https://emby.example.test:8920",
    &["serverUrl", "username", "password"][..]
)]
fn the_credential_mark_follows_the_connection_the_draft_names(
    #[case] typed_server_url: &str,
    #[case] marked: &[&str],
) {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = connection_frame(
        GuiSettingsSection::ServiceEmby,
        GuiSettingsSetup {
            saved_setup: SavedSetup::WithCredential,
            committed_server_url: "https://emby.example.test".to_owned(),
            committed_username: "Ada".to_owned(),
            ..GuiSettingsSetup::default()
        },
    );
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    let state = fixture.state.clone();
    let typed = typed_server_url.to_owned();
    fixture.doc.vdom.in_runtime(move || {
        state.edit_setup_field(SetupCard::Emby, "serverUrl", None, typed);
    });
    fixture.poll_until_idle();

    assert_eq!(
        marked_fields(&fixture, "data-field-required"),
        marked,
        "the password keeps no mark over the connection the credential was saved for"
    );
}

/// Contract (spec `gui-settings-screen` *Required fields are marked*, change
/// `per-source-settings-pages` design D11): the Snapcast setup form marks its
/// required host and port and none of the three optional certificate paths.
#[test]
fn the_snapcast_page_marks_the_host_and_its_port() {
    let mut fixture = built(GuiSettingsSection::ServiceSnapcast, GuiArrangement::Wide);
    let carried = snapcast_frame(snapcast("Not configured", None));
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    assert_eq!(
        marked_fields(&fixture, "data-field-required"),
        ["snapcastHost", "snapcastPort"],
        "the required setup fields are the host and the port"
    );
}

/// Contract (spec `gui-settings-screen` *A submit checks the required fields*,
/// change `per-source-settings-pages` design D11): a refused submit's message
/// paints under the field its refusal names, and no other field paints it.
#[test]
fn a_refusal_paints_under_the_field_it_names() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = connection_frame(
        GuiSettingsSection::ServiceEmby,
        GuiSettingsSetup {
            refusal: Some(FormRefusal::at("username", "Username is required")),
            ..GuiSettingsSetup::default()
        },
    );
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);

    assert_eq!(
        marked_fields(&fixture, "data-field-error"),
        ["username"],
        "the refused field alone paints the message"
    );
    let dom = fixture.doc.inner();
    let line = dom
        .query_selector("[data-field-error]")
        .expect("the selector is valid")
        .and_then(|node| dom.get_node(node))
        .map(blitz_dom::Node::text_content);
    assert_eq!(
        line.as_deref(),
        Some("Username is required"),
        "the refused field paints the refusal's message"
    );
}

/// The painted value of the one input named `name`.
fn field_value(fixture: &Fixture, name: &str) -> String {
    let dom = fixture.doc.inner();
    let inputs = dom
        .query_selector_all(&format!("[data-settings-field=\"{name}\"]"))
        .expect("the selector is valid");
    assert_eq!(inputs.len(), 1, "the page paints the field once");
    dom.get_node(inputs[0])
        .and_then(|node| node.attr("value".into()))
        .map(str::to_owned)
        .unwrap_or_default()
}

/// Contract (change `per-source-settings-pages`, design D11): the credential
/// field paints the saved-credential mask only while that credential covers the
/// connection the draft names, so a changed connection paints an empty field
/// beside the required mark the same fact drives.
#[rstest]
#[case::the_saved_connection("https://emby.example", "ada", "********")]
#[case::a_changed_server("https://emby.example:8920", "ada", "")]
#[case::a_changed_account("https://emby.example", "grace", "")]
fn the_credential_mask_follows_the_covering_fact(
    #[case] typed_url: &'static str,
    #[case] typed_name: &'static str,
    #[case] shown: &'static str,
) {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = emby_frame(GuiSettingsSetup {
        saved_setup: SavedSetup::WithCredential,
        committed_server_url: "https://emby.example".to_owned(),
        committed_username: "ada".to_owned(),
        ..GuiSettingsSetup::default()
    });
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || {
        state.edit_setup_field(SetupCard::Emby, "serverUrl", None, typed_url.to_owned());
        state.edit_setup_field(SetupCard::Emby, "username", None, typed_name.to_owned());
    });
    fixture.poll_until_idle();

    assert_eq!(field_value(&fixture, "password"), shown);
}

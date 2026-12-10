//! The Settings screen's Service pages (change `per-source-settings-pages`,
//! design D6): the Emby and Audiobookshelf connection pages, the Feeds page,
//! and the setup fields' shared marks, refusals, progress, and footer facts.
//! Each test builds the screen over a carried frame and asserts the painted
//! structure, as `SettingsScreen`'s own tests do; the fixtures are the parent
//! module's.

use blitz_dom::Document as _;
use mbv_client_core::forms::FormRefusal;
use rstest::rstest;

use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::{GuiServiceEntry, GuiSettingsSetup, SavedSetup};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::window::arrangement::GuiArrangement;
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{
    FOOTER_ACTIONS, FooterAction, SetupCard, snapclient_player,
};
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

/// The painted entry ids and the content cursor's stops, in paint order. The
/// walked stops resolve the Snapcast form's player from the window's own field
/// list, as the production entries builder does, so a pick the user has made
/// but not saved still reveals the ALSA fields in both.
pub(super) fn painted_and_walked(
    fixture: &Fixture,
    content: &GuiSettingsContent,
) -> (Vec<String>, Vec<String>) {
    let painted = painted_entry_ids(fixture);
    let form_player = snapclient_player(&fixture.state.setup_field_values(SetupCard::Snapcast));
    let walked = settings_entries(content, &[], Some(form_player))
        .iter()
        .map(entry_id_string)
        .collect();
    (painted, walked)
}

/// The nearest node at or above `id` that carries `attr`.
pub(super) fn ancestor_with(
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
pub(super) fn field_name_in(
    dom: &blitz_dom::BaseDocument,
    id: blitz_dom::NodeId,
) -> Option<String> {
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
pub(super) fn marked_fields(fixture: &Fixture, marker: &str) -> Vec<String> {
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
#[case::emby(GuiSettingsSection::ServiceEmby, GuiServiceEntry::Emby, SetupCard::Emby, &["serverUrl", "username", "password"][..], &["password"][..])]
#[case::audiobookshelf(
    GuiSettingsSection::ServiceAudiobookshelf,
    GuiServiceEntry::Audiobookshelf,
    SetupCard::Audiobookshelf,
    &["serverUrl", "apiKey"][..],
    &["apiKey"][..]
)]
#[case::subsonic(
    GuiSettingsSection::ServiceSubsonic,
    GuiServiceEntry::Subsonic,
    SetupCard::Subsonic,
    // The Library layout pick is a field of the form: one stop of its own,
    // after the connection fields it sits under (change
    // `unify-service-setup-lifecycle`, design D9).
    &["serverUrl", "username", "password", "subsonicLayout"][..],
    &["password"][..]
)]
fn the_connection_page_cursor_visits_exactly_the_painted_controls_in_paint_order(
    #[case] section: GuiSettingsSection,
    #[case] entry: GuiServiceEntry,
    #[case] card: SetupCard,
    #[case] fields: &[&str],
    #[case] secrets: &[&str],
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
    for field in fields {
        expected.push(entry_id::service_field(card, field));
        // A secret field's show/hide control is the stop after its field.
        if secrets.contains(field) {
            expected.push(entry_id::service_reveal(card, field));
        }
    }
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
            &settings_entries(&content, &[], None),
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
            &settings_entries(&content, &[], None),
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

/// Contract (spec `gui-settings-screen` *A Save in progress* — "the form shows
/// a neutral progress status and no error", change
/// `unify-service-setup-lifecycle` design D5): a Save that runs paints its
/// progress under the form's fields in the muted ink, and the form paints no
/// alert row.
#[test]
fn a_running_save_paints_a_neutral_status_and_no_alert() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = emby_frame(GuiSettingsSetup {
        busy: true,
        running: Some("Validating…".to_owned()),
        ..GuiSettingsSetup::default()
    });
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let dom = fixture.doc.inner();

    assert_eq!(
        dom.query_selector_all("[data-settings-alert]")
            .expect("the selector is valid")
            .len(),
        0,
        "a running Save paints no alert"
    );
    let progress = dom
        .query_selector("[data-settings-setup=\"emby\"] [data-settings-setup-running]")
        .expect("the selector is valid")
        .and_then(|node| dom.get_node(node));
    let progress = progress.expect("the well paints the attempt's progress");
    assert_eq!(
        progress.text_content(),
        "Validating…",
        "the well paints the attempt's own progress text"
    );
    let style = progress.attr("style".into()).unwrap_or_default();
    assert!(
        style.contains("--canvas-muted"),
        "the progress paints in the muted ink"
    );
    assert!(
        !style.contains("--canvas-destructive"),
        "the progress paints no destructive ink"
    );
}

/// Contract (spec `gui-settings-screen`, change `unify-service-setup-lifecycle`
/// design D7): the setup footer paints Remove at the leading edge, apart from
/// Test and Save at the trailing edge, and no Cancel — Remove's label names the
/// setup it removes.
#[test]
fn the_setup_footer_paints_remove_leading_apart_from_test_and_save() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = emby_frame(GuiSettingsSetup {
        saved_setup: SavedSetup::WithCredential,
        ..GuiSettingsSetup::default()
    });
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let dom = fixture.doc.inner();

    let footer = dom
        .query_selector("[data-settings-card-footer]")
        .expect("the selector is valid")
        .and_then(|node| dom.get_node(node))
        .expect("the card paints its footer");
    let labels: Vec<String> = footer
        .children
        .iter()
        .filter_map(|child| dom.get_node(*child))
        .map(blitz_dom::Node::text_content)
        .collect();

    assert_eq!(
        labels,
        ["Remove server…", "Test", "Save"],
        "Remove leads, and Test and Save follow at the trailing edge"
    );
}

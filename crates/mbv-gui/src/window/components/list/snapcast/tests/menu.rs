//! SNAPCAST LIST's painted row menus (`add-snapcast-service` task 7.7): a
//! connected Snapclient's menu paints its latency slider and the groups it can
//! move to, and a stream's menu paints only the play controls its properties
//! allow. The last test drives the shell's right press through the document, so
//! the row menu's opening point is the pointer's.

use rstest::rstest;

use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::window::test_fixture::poll_until_idle;

use super::{
    attribute_values, built_full, built_with_menu, context_press, frame, marked_attribute,
    marked_texts, name_cell_point, presents, streams_frame,
};

/// Contract (spec `gui-snapcast-screen` *Latency is set with a slider while
/// audio plays*, *Snapclients move between groups*, *A connected Snapclient
/// offers no Delete*; task 7.7): a connected Snapclient's menu paints the
/// latency row and one move entry per other group plus a group of its own, and
/// no Delete.
#[test]
fn a_connected_clients_menu_has_latency_and_moves() {
    let doc = built_with_menu(frame(), "client:kitchen", None);
    assert_eq!(attribute_values(&doc, "data-menu-range"), vec!["Latency"]);
    assert!(presents(&doc, "[data-menu-range-slider]"));
    assert_eq!(
        marked_attribute(&doc, "data-menu-range-slider", "aria-valuemin"),
        Some("0".to_owned())
    );
    assert_eq!(
        marked_texts(&doc, "data-menu-label-text"),
        vec!["Downstairs", "Office", "A group of its own"]
    );
    assert_eq!(
        attribute_values(&doc, "data-menu-entry-tone"),
        Vec::<String>::new()
    );
}

/// Contract (task 7.7): a typed latency past the slider's end paints the slider
/// at its end while the value field keeps the typed text.
#[test]
fn a_latency_past_the_end_paints_the_slider_at_its_end() {
    let doc = built_with_menu(frame(), "client:kitchen", Some("900"));
    assert_eq!(
        marked_attribute(&doc, "data-menu-range-slider", "aria-valuenow"),
        Some("500".to_owned())
    );
    assert!(
        marked_attribute(&doc, "data-menu-range-fill", "style")
            .is_some_and(|style| style.contains("width: 100%"))
    );
}

/// Contract (task 7.7; the row paint's dash): a Snapclient whose latency the
/// Snapserver never reported paints the dash in the menu's value field — not
/// "0 ms", a value the server never sent.
#[test]
fn an_unreported_latency_paints_the_dash() {
    let mut fixture = frame();
    fixture.groups[0].clients[0].latency_ms = None;
    let doc = built_with_menu(fixture, "client:kitchen", None);
    assert_eq!(
        attribute_values(&doc, "data-menu-range-value"),
        vec!["\u{2014}"]
    );
}

/// Contract (task 7.7): a stream row's menu paints only the play controls its
/// properties allow, and no latency row.
#[test]
fn a_stream_rows_menu_holds_only_its_controls() {
    let doc = built_with_menu(streams_frame(), "stream:default", None);
    assert_eq!(
        marked_texts(&doc, "data-menu-label-text"),
        vec!["previous", "pause", "next"]
    );
    assert_eq!(
        attribute_values(&doc, "data-menu-range"),
        Vec::<String>::new()
    );
}

/// Contract (task 7.7): a stream that allows no control and a group row open
/// no menu.
#[test]
fn a_row_without_a_menu_paints_none() {
    let doc = built_with_menu(frame(), "stream:radio", None);
    assert!(!presents(&doc, "[data-menu]"));
    let doc = built_with_menu(frame(), "group:downstairs", None);
    assert!(!presents(&doc, "[data-menu]"));
}

/// Contract (spec `gui-snapcast-screen` *Latency is set with a slider while
/// audio plays*, *Snapclients move between groups*): a right press on a row
/// with a menu — a connected Snapclient or a controllable stream — opens that
/// row's menu at the pointer's point.
#[rstest]
#[case::a_connected_client(frame(), "[data-snapcast-id=\"kitchen\"]")]
#[case::a_stream(streams_frame(), "[data-snapcast-stream-id=\"default\"]")]
fn a_right_press_opens_a_rows_menu_at_the_pointer(
    #[case] frame: GuiSnapcastFrame,
    #[case] row: &str,
) {
    let mut doc = built_full(frame, None, None, Vec::new(), None, None);
    // A headless document resolves no layout until asked, so the press has a
    // laid-out row to land on.
    doc.inner.borrow_mut().resolve(0.0);
    let (x, y) = name_cell_point(&doc, row);
    context_press(&mut doc, x, y);
    poll_until_idle(&mut doc);
    let style = marked_attribute(&doc, "data-row-menu", "style").expect("the row menu paints");
    assert!(style.contains(&format!("--popup-left: {x}px;")), "{style}");
    assert!(style.contains(&format!("--popup-top: {y}px;")), "{style}");
}

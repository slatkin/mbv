//! The Queue chooser's dropdown contracts (gui-named-queues task 8.3, restyled
//! by design D8 of `gui-queue-panel-redesign`, spec `gui-queue-chooser` "The
//! chooser lists local queues and connected peers"): the local queues in queue
//! order then the peer, each entry its own act under the identity it paints;
//! the shown, current, and peer marks; every entry's slot count; and the
//! inline rename entry's draft text with its caret.

use blitz_dom::LocalName;

use super::harness::*;
use crate::bridge::frame::overlay::GuiQueueChooserRename;

/// Contract (spec `gui-queue-chooser` "The chooser lists local queues and
/// connected peers"): the dropdown paints the local Owner's queues in queue
/// order and then the connected peer — the decision of `Default` and `Kids`
/// lands on the queue the entry painted, and the peer entry names the peer
/// rather than a queue.
#[test]
fn the_chooser_lists_the_local_queues_then_the_peer() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        chooser_summary(),
        Some(queue_chooser(None)),
    );

    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"1\"] [data-menu-label-text]"),
        "Default"
    );
    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"2\"] [data-menu-label-text]"),
        "Kids"
    );
    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"peer\"] [data-menu-label-text]"),
        "living-room"
    );
}

/// Contract (user request on PR 1019, spec `gui-queue-chooser`): while the
/// local Owner plays its current queue, that entry carries the playing mark in
/// place of the current dot, and no other entry carries it.
#[test]
fn the_chooser_marks_the_queue_that_plays_in_place_of_the_current_dot() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        chooser_summary(),
        Some(queue_chooser_playing()),
    );

    assert!(
        fixture.presents("[data-chooser-entry=\"1\"] [data-menu-trail=\"playing\"]"),
        "the playing queue carries the playing mark"
    );
    assert!(
        !fixture.presents("[data-chooser-entry=\"1\"] [data-menu-trail=\"current\"]"),
        "the playing mark replaces the current dot"
    );
    assert!(
        !fixture.presents("[data-chooser-entry=\"2\"] [data-menu-trail=\"playing\"]"),
        "a resting queue is not marked as playing"
    );
}

/// Contract (spec `gui-queue-chooser` "A row's own controls close and rename its
/// queue"): each local row paints its own rename and close controls at its
/// trailing end, and the peer row paints none, because it owns no Named queue.
#[test]
fn a_local_row_paints_its_own_controls_and_the_peer_paints_none() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        chooser_summary(),
        Some(queue_chooser(None)),
    );

    for key in ["1", "2"] {
        assert!(
            fixture.presents(&format!(
                "[data-menu-row-host=\"{key}\"] [data-chooser-rename]"
            )),
            "the {key} row paints its rename"
        );
        assert!(
            fixture.presents(&format!(
                "[data-menu-row-host=\"{key}\"] [data-chooser-close]"
            )),
            "the {key} row paints its close"
        );
    }
    assert!(
        !fixture.presents("[data-menu-row-host=\"peer\"] [data-chooser-rename]"),
        "the peer row paints no rename"
    );
    assert!(
        !fixture.presents("[data-menu-row-host=\"peer\"] [data-chooser-close]"),
        "the peer row paints no close"
    );
}

/// Contract (spec `gui-queue-chooser` "The chooser lists local queues and
/// connected peers"): the list marks the shown entry, marks the current queue,
/// and marks the peer entry as a peer.
#[test]
fn the_chooser_marks_the_shown_and_current_queues_and_the_peer() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        chooser_summary(),
        Some(queue_chooser(None)),
    );

    assert_eq!(
        fixture.attr_of(
            "[data-chooser-entry=\"2\"] [data-chooser-shown]",
            LocalName::from("data-chooser-shown"),
        ),
        Some("true".to_owned()),
        "the shown queue carries the check"
    );
    assert!(
        fixture.presents("[data-chooser-entry=\"1\"] [data-menu-trail=\"current\"]"),
        "the queue that holds the playhead carries the current mark"
    );
    assert!(
        !fixture.presents("[data-chooser-entry=\"2\"] [data-menu-trail=\"current\"]"),
        "the shown resting queue is not current"
    );
    assert!(
        fixture.presents("[data-chooser-entry=\"peer\"] [data-brand=\"mbvd\"]"),
        "the peer entry carries its own mark"
    );
}

/// Contract (spec `gui-queue-chooser` "Each entry shows its slot count",
/// design D8 of `gui-queue-panel-redesign`): every entry paints its queue's
/// slot count at its trailing end, after the marks — the current queue's 26,
/// the resting queue's 4, and the peer's 9.
#[test]
fn the_chooser_paints_each_entrys_slot_count_after_its_mark() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        chooser_summary(),
        Some(queue_chooser(None)),
    );

    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"1\"] [data-menu-shortcut]"),
        "26"
    );
    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"2\"] [data-menu-shortcut]"),
        "4"
    );
    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"peer\"] [data-menu-shortcut]"),
        "9"
    );
    assert!(
        fixture.presents(
            "[data-chooser-entry=\"1\"] [data-menu-trail=\"current\"] + [data-menu-shortcut]"
        ),
        "the count follows the current queue's mark"
    );
}

/// Contract (spec `gui-queue-chooser` "The new-queue control makes and shows a
/// queue"): the entry whose name is open for edit paints the core-held draft
/// text with the Queue filter's block caret, and the peer entry opens no draft.
#[test]
fn the_chooser_paints_the_rename_draft_with_a_caret() {
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        chooser_summary(),
        Some(queue_chooser(Some(GuiQueueChooserRename {
            queue: 2,
            text: "Kid".to_owned(),
            selected: false,
        }))),
    );

    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"2\"] [data-menu-label-text]"),
        "Kid"
    );
    assert!(
        fixture.presents("[data-chooser-entry=\"2\"] [data-menu-caret]"),
        "the draft carries the block caret"
    );
    assert!(!fixture.presents("[data-chooser-entry=\"peer\"] [data-menu-caret]"));
}

/// Contract (user request 2026-11-17): a draft whose whole name is selected
/// paints the name highlighted and no caret, and a long draft is never cut to
/// an ellipsis as it is typed.
#[test]
fn a_selected_draft_paints_highlighted_and_is_never_cut() {
    let name = "A long queue name typed in";
    let fixture = built_with_frame(
        queue_panel_app,
        queue(Vec::new()),
        chooser_summary(),
        Some(queue_chooser(Some(GuiQueueChooserRename {
            queue: 2,
            text: name.to_owned(),
            selected: true,
        }))),
    );

    assert_eq!(
        fixture.text_of("[data-chooser-entry=\"2\"] [data-menu-label-text]"),
        name
    );
    assert!(
        fixture.presents("[data-chooser-entry=\"2\"] [data-menu-draft]"),
        "the selected name paints the draft's highlight"
    );
    assert!(!fixture.presents("[data-chooser-entry=\"2\"] [data-menu-caret]"));
}

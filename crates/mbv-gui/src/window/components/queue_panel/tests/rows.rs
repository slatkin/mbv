//! The Queue panel's row-paint contracts (`QueuePanel.test.ts`): the frame's
//! viewport rows, the empty-queue state, the watched, active, and
//! partial-progress states, the progress ring, the right column's duration, the
//! canvas one-liner, the four row looks, and the hovered row's chrome.

use crate::bridge::frame::queue::GuiMediaKind;
use blitz_dom::local_name;

use super::harness::*;
use crate::bridge::frame::queue::{GuiQueueRow, GuiSemanticState};
use crate::window::theme::{EfToken, ef_var};

/// Contract (`QueuePanel.test.ts`): a frame with slots renders its rows — the
/// item rows' titles and the structural heading among them, and one
/// `[data-pointer-row]` button per item row.
#[test]
fn a_frame_with_slots_renders_its_rows() {
    let rows = vec![
        renamed(item(1), "First track"),
        GuiQueueRow::Heading {
            text: "album".to_owned(),
        },
        renamed(item(2), "Second track"),
    ];
    let fixture = built_with_frame(queue_panel_app, queue(rows), summary(), None);

    let text = fixture.text();
    assert!(text.contains("First track"), "{text}");
    assert!(text.contains("album"), "{text}");
    assert!(text.contains("Second track"), "{text}");
    assert_eq!(fixture.all("[data-pointer-row]").len(), 2);
    // The Queue zone (`gui-pointer-target-interaction` 3.3): the recessed box
    // that holds the header, the filter, and these rows names the Queue.
    assert!(
        fixture.presents("[data-pointer-zone=\"queue\"]"),
        "the list box carries the Queue zone marker"
    );
}

/// Contract (`QueuePanel.test.ts`): an empty frame renders the empty-queue
/// state — the shrug placeholder, and no row buttons.
#[test]
fn an_empty_frame_renders_the_empty_queue_state() {
    let fixture = built_with_frame(queue_panel_app, queue(Vec::new()), summary(), None);

    assert!(fixture.text().contains("¯\\_(ツ)_/¯"));
    assert_eq!(fixture.all("[data-pointer-row]").len(), 0);
}

/// Contract (spec `gui-client` "The right column is switched", design D3 of
/// `gui-delineated-rows`): every row state paints the item's duration in its
/// right column, and no row carries a state glyph before its title.
#[test]
fn every_row_paints_its_duration_and_no_row_paints_a_start_mark() {
    let rows = vec![
        renamed(item(1), "New"),
        in_state(
            renamed(item(2), "Partial"),
            GuiSemanticState::Active { progress: Some(42) },
        ),
        in_state(renamed(item(3), "Watched"), GuiSemanticState::Played),
        in_state(
            renamed(item(4), "Playing"),
            GuiSemanticState::NowPlaying {
                tracks_progress: true,
            },
        ),
    ];
    let fixture = built_with_frame(queue_panel_app, queue(rows), summary(), None);

    assert_eq!(durations(&fixture), vec![Some("3:12".to_owned()); 4]);
}

/// The right column's text of each of the four fixture rows, `None` where the
/// row paints no duration.
fn durations(fixture: &Fixture) -> Vec<Option<String>> {
    (1..=4_u64)
        .map(|slot| {
            fixture
                .presents(&format!("[data-pointer-row=\"{slot}\"] [data-duration]"))
                .then(|| fixture.text_of(&format!("[data-pointer-row=\"{slot}\"] [data-duration]")))
        })
        .collect()
}

/// Contract (spec `gui-client` "Rows show their state", design D3, user
/// request 2026-11-26): the row's progress ring paints in the right column,
/// directly before the duration — on a partial row and on the now-playing row,
/// which follows the playhead — and a new or watched row carries none. The
/// `data-progress` value is the percent the ring fills to. The partial row's
/// ring is its in-progress fact, so the row paints the empty mark slot.
#[test]
fn only_a_row_with_progress_paints_the_ring() {
    let rows = vec![
        renamed(item(1), "New"),
        in_state(
            renamed(item(2), "Partial"),
            GuiSemanticState::Active { progress: Some(42) },
        ),
        in_state(renamed(item(3), "Watched"), GuiSemanticState::Played),
        in_state(
            renamed(item(4), "Playing"),
            GuiSemanticState::NowPlaying {
                tracks_progress: true,
            },
        ),
    ];
    let fixture = built_with_anchor(queue_panel_app, queue(rows), summary(), 4);

    assert_eq!(
        ring_percents(&fixture),
        vec![None, Some("42".to_owned()), None, Some("30".to_owned())]
    );

    // The ring carries the partial row's in-progress fact, so the row paints no
    // play mark; the new and watched rows keep theirs.
    assert_eq!(
        mark_values(&fixture),
        vec![
            Some("unplayed".to_owned()),
            Some("none".to_owned()),
            Some("played".to_owned()),
            Some("none".to_owned())
        ]
    );

    // The ring and the duration paint as one cluster in the right column
    // (user request 2026-11-23): the ring's parent carries the column's fixed
    // width, and the ring paints before the duration in it.
    let dom = fixture.doc.inner.borrow();
    let ring_id = *fixture
        .all("[data-pointer-row=\"2\"] [data-progress]")
        .first()
        .expect("the partial row paints its ring");
    let ring = dom.get_node(ring_id).expect("the ring node paints");
    let column = dom
        .get_node(ring.parent.expect("the ring paints in the column"))
        .expect("the column paints");
    assert!(
        column
            .attr(local_name!("style"))
            .unwrap_or_default()
            .contains("width: var(--queue-right-col)"),
        "{}",
        column.attr(local_name!("style")).unwrap_or_default()
    );
    assert_eq!(
        column.children.first(),
        Some(&ring_id),
        "the ring leads the duration's cluster"
    );
}

/// Contract (spec `gui-client` "A music row shows no played mark", "A playing
/// music row shows the progress ring"): music is exempt from played state, so
/// an idle music row paints no ring and an empty mark slot whatever its state,
/// and the playing music row paints the ring that follows the playhead.
#[test]
fn a_music_row_paints_no_mark_and_only_the_playing_one_paints_the_ring() {
    let music = |row| match row {
        GuiQueueRow::Item {
            slot,
            ordinal,
            primary,
            secondary,
            trailing,
            duration,
            state,
            ..
        } => GuiQueueRow::Item {
            slot,
            ordinal,
            primary,
            secondary,
            trailing,
            duration,
            kind: GuiMediaKind::Music,
            state,
        },
        other => other,
    };
    let rows = vec![
        music(item(1)),
        music(in_state(item(2), GuiSemanticState::Played)),
        music(in_state(
            item(3),
            GuiSemanticState::NowPlaying {
                tracks_progress: false,
            },
        )),
        item(4),
    ];
    let fixture = built_with_anchor(queue_panel_app, queue(rows), summary(), 3);

    assert_eq!(
        ring_percents(&fixture),
        vec![None, None, Some("30".to_owned()), None]
    );
    assert_eq!(
        mark_values(&fixture),
        vec![
            Some("none".to_owned()),
            Some("none".to_owned()),
            Some("none".to_owned()),
            Some("unplayed".to_owned())
        ]
    );
}

/// The `data-play-mark` value of each of the four fixture rows, `None` where
/// the row paints no slot.
fn mark_values(fixture: &Fixture) -> Vec<Option<String>> {
    (1..=4_u64)
        .map(|slot| {
            fixture.attr_of(
                &format!("[data-pointer-row=\"{slot}\"] [data-play-mark]"),
                blitz_dom::LocalName::from("data-play-mark"),
            )
        })
        .collect()
}

/// The `data-progress` value of each of the four fixture rows' ring, `None`
/// where the row paints no ring.
fn ring_percents(fixture: &Fixture) -> Vec<Option<String>> {
    (1..=4_u64)
        .map(|slot| {
            fixture.attr_of(
                &format!("[data-pointer-row=\"{slot}\"] [data-progress]"),
                blitz_dom::LocalName::from("data-progress"),
            )
        })
        .collect()
}

/// Contract (spec `gui-client` "Rows show their state", design D4 of
/// `gui-played-row-marks`): the rows paint the watched and now-playing states
/// — the watched row paints its title grey at weight 400 with no line-through
/// and carries the played mark, an ordinary row paints the primary text at
/// weight 600 with the unplayed mark, and the now-playing row fills green,
/// paints its title green at weight 600, and carries the empty mark slot.
#[test]
fn the_rows_paint_the_watched_and_now_playing_states() {
    let rows = vec![
        in_state(renamed(item(1), "Watched"), GuiSemanticState::Played),
        renamed(item(2), "New"),
        in_state(
            renamed(item(3), "Playing"),
            GuiSemanticState::NowPlaying {
                tracks_progress: true,
            },
        ),
    ];
    let fixture = built_with_frame(queue_panel_app, queue(rows), summary(), None);

    let watched = fixture.attr_of("[data-pointer-row=\"1\"] .truncate", local_name!("class"));
    assert!(
        !watched
            .as_deref()
            .is_some_and(|class| class.contains("line-through")),
        "the watched row's title carries no strike: {watched:?}"
    );
    let watched_tone = fixture.style_of("[data-pointer-row=\"1\"] .row-hover-host");
    assert!(
        watched_tone.contains(&format!("--queue-title-tone: {}", ef_var(EfToken::Grey1))),
        "{watched_tone}"
    );
    let watched_style = fixture.style_of("[data-pointer-row=\"1\"] .truncate");
    assert!(
        watched_style.contains("font-weight: 400"),
        "{watched_style}"
    );
    assert_eq!(
        fixture.attr_of(
            "[data-pointer-row=\"1\"] [data-play-mark]",
            blitz_dom::LocalName::from("data-play-mark")
        ),
        Some("played".to_owned())
    );

    let ordinary_tone = fixture.style_of("[data-pointer-row=\"2\"] .row-hover-host");
    assert!(
        ordinary_tone.contains(&format!("--queue-title-tone: {}", ef_var(EfToken::Fg))),
        "{ordinary_tone}"
    );
    let ordinary_style = fixture.style_of("[data-pointer-row=\"2\"] .truncate");
    assert!(
        ordinary_style.contains("font-weight: 600"),
        "{ordinary_style}"
    );
    assert_eq!(
        fixture.attr_of(
            "[data-pointer-row=\"2\"] [data-play-mark]",
            blitz_dom::LocalName::from("data-play-mark")
        ),
        Some("unplayed".to_owned())
    );

    // The now-playing row is the base's `ActiveRow` fact: the level names the
    // active fill on the row host, and the base paints it on the row's button.
    let playing_row = fixture.style_of("[data-pointer-row=\"3\"] .row-hover-host");
    assert!(
        playing_row.contains("--row-fill: var(--list-row-fill-active)"),
        "{playing_row}"
    );
    let playing_title = fixture.style_of("[data-pointer-row=\"3\"] .truncate");
    assert!(
        playing_title.contains("font-weight: 600"),
        "{playing_title}"
    );
    assert!(
        playing_row.contains(&format!("--queue-title-tone: {}", ef_var(EfToken::Green))),
        "{playing_row}"
    );
    assert_eq!(
        fixture.attr_of(
            "[data-pointer-row=\"3\"] [data-play-mark]",
            blitz_dom::LocalName::from("data-play-mark")
        ),
        Some("none".to_owned())
    );
}

/// Contract (`QueuePanel.test.ts`): the row paints the canvas one-liner —
/// its padded ordinal, one title line, and the right column's duration; no
/// second line, no date gutter, and no state glyph.
#[test]
fn the_row_paints_the_canvas_one_liner() {
    let row = with_details(renamed(item(1), "Nether Zone"), "Peep Show", "mon 08");
    let fixture = built_with_frame(queue_panel_app, queue(vec![row]), summary(), None);

    assert!(fixture.presents("[data-pointer-row=\"1\"] button"));
    assert_eq!(
        fixture.text_of("[data-pointer-row=\"1\"] [data-ordinal]"),
        "01"
    );
    assert_eq!(
        fixture.text_of("[data-pointer-row=\"1\"] [data-duration]"),
        "3:12"
    );
    let text = fixture.text();
    assert!(text.contains("Nether Zone"), "{text}");
    assert!(!text.contains("Peep Show"), "{text}");
    assert!(!text.contains("mon 08"), "{text}");
}

/// Contract (`gui-client` "The Queue is a ledger"): a marked row paints the
/// raised fill with no focus fact — the window holds none — and the cursor row
/// paints no selection fill, because only a multi-selection shows as selected.
#[test]
fn only_a_marked_row_paints_the_raised_fill() {
    let mut rows_frame = queue(vec![item(1), item(2)]);
    rows_frame.cursor = Some(1);
    rows_frame.marks = vec![2];
    let fixture = built_with_frame(queue_panel_app, rows_frame, summary(), None);

    let raised = "--row-fill: var(--list-row-fill-selected)";
    assert!(
        fixture
            .style_of("[data-pointer-row=\"2\"] .row-hover-host")
            .contains(raised)
    );
    assert!(
        !fixture
            .style_of("[data-pointer-row=\"1\"] .row-hover-host")
            .contains("--row-fill")
    );
    assert!(!fixture.presents("[data-active-edge]"));
}

/// Contract (user report 2026-11-19, after `gui-queue-panel-redesign`): the
/// queue header and the first queue row both paint. The size of the gap
/// between them is design presentation, not a contract: no test asserts
/// geometry (user decision 2026-11-19).
#[test]
fn the_queue_header_and_the_first_row_paint() {
    let fixture = built_with_frame(queue_panel_app, queue(vec![item(1)]), summary(), None);

    assert!(fixture.presents("[data-queue-header]"));
    assert!(fixture.presents("[data-pointer-row]"));
}

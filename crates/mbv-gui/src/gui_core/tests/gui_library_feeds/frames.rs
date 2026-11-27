//! Tests of the Feeds destination's neutral frames
//! (`gui-component-architecture` design D6 and D5, task 2.9): the selection's
//! entry list becomes one `GuiListFrame` with a row per role it emits and its A
//! to Z rail, and the selected entry becomes one `GuiHeroFrame` whose body is
//! its subscription's entries Workspace. The tests read the frames the
//! projection mints from `App` data, so they guard the mapping and not a
//! hand-built frame.

use super::*;
use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::library::{
    GuiDestinationList, GuiFeedsDetail, GuiFeedsList, GuiLibraryDetail,
};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListHeadingFrame, GuiListRowFrame, GuiMetaKindFrame,
    GuiMetaSegmentFrame, GuiRowActionId, GuiRowKey, GuiRowRole,
};

/// The entry list's neutral frame and the selected entry's Hero over `app`'s
/// projection, as the neutral section carries them: the Hero's body narrows the
/// list's rows to the selected entry's own subscription, so both come from one
/// projection.
fn frames(app: &App) -> (GuiListFrame, GuiHeroFrame) {
    let projection = gui_feeds_projection_seeded(app);
    let list = GuiFeedsList::from_projection(&projection);
    let hero = GuiFeedsDetail::from_projection(&projection)
        .hero_frame(&list)
        .expect("the first entry has a Hero");
    (list.list_frame(), hero)
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// The body list of `hero`, which the entry Hero always carries.
fn workspace_body(hero: &GuiHeroFrame) -> &GuiListFrame {
    let GuiHeroBodyFrame::Workspace(body) = &hero.body else {
        panic!("the entry Hero paints a Workspace body");
    };
    body
}

/// A letter heading above the first entry of its letter (design D6): a
/// `Heading` row that paints no press, and the rail's anchor for that letter.
/// The list paints the rail under a name sort alone.
#[test]
fn the_entry_list_heads_each_letter_with_a_heading_row() {
    let mut app = fetched_feeds_app();
    set_gui_list_sort(&mut app, GuiSortTarget::Feeds, GuiListSort::Title);

    let (list, _) = frames(&app);

    let heading = row(&list, "feeds-letter:A");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "A");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
    let first_a = entry_id(FEED_A, "a-new");
    let first_b = entry_id(FEED_B, "b-mid");
    let letters = list.letters.as_ref().expect("a name sort paints a rail");
    let anchored: Vec<(char, Option<&str>)> = letters
        .letters
        .iter()
        .filter(|letter| letter.letter == 'A' || letter.letter == 'B')
        .map(|letter| (letter.letter, letter.first.as_ref().map(GuiRowKey::as_str)))
        .collect();
    assert_eq!(
        anchored,
        [('A', Some(first_a.as_str())), ('B', Some(first_b.as_str())),]
    );
}

/// An entry row (design D6): a flat `Leaf` at depth zero, whose subscription
/// paints the subtitle, whose publish date paints the trailing cell as a date,
/// and whose carried play state rides the row. Its hover offers play and
/// enqueue.
#[test]
fn the_entry_list_leaves_each_entry() {
    let app = fetched_feeds_app();

    let (list, _) = frames(&app);

    let entry = row(&list, &entry_id(FEED_A, "a-new"));
    assert_eq!(entry.role, GuiRowRole::Leaf);
    assert_eq!(entry.depth, 0);
    assert_eq!(entry.cells.title, "a-new");
    assert_eq!(entry.cells.subtitle.as_deref(), Some("Feed A"));
    assert_eq!(
        entry.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: mbv_ui_model::ui_util::fmt_publish_date_short(300),
            kind: GuiMetaKindFrame::Date,
        })
    );
    assert_eq!(
        entry.play,
        Some(GuiHomeRowStateFrame::Ordinary),
        "an entry with no progress is ordinary"
    );
    assert!(!entry.playing);
    assert_eq!(entry.span, None);
    assert!(!entry.expandable);
    assert_eq!(
        entry.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
}

/// The entry Hero's body (design D5): the selected entry's own subscription's
/// entries as one Workspace list, numbered by their place in it, whose header
/// names the table and whose rows carry their play state.
#[test]
fn the_entry_hero_body_is_its_subscriptions_entries() {
    let app = fetched_feeds_app();

    let (_, hero) = frames(&app);

    assert_eq!(
        hero.header.title, "Feed A",
        "the subscription titles the Hero"
    );
    let body = workspace_body(&hero);
    assert_eq!(
        body.header.heading,
        GuiListHeadingFrame::Title("Entries".to_owned())
    );
    let rows: Vec<(Option<&str>, &str)> = body
        .rows
        .iter()
        .map(|row| (row.cells.number.as_deref(), row.cells.title.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (Some("1"), "a-new"),
            (Some("2"), "a-old"),
            (Some("3"), "a-undated"),
        ],
        "the subscription's entries, numbered by their place"
    );
    let first = row(body, &entry_id(FEED_A, "a-new"));
    assert_eq!(first.role, GuiRowRole::Leaf);
    assert_eq!(
        first.art, None,
        "the Workspace band paints no thumb, so its rows carry no art"
    );
    assert_eq!(first.play, Some(GuiHomeRowStateFrame::Ordinary));
    assert!(!first.playing);
    assert_eq!(
        first.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: mbv_ui_model::ui_util::fmt_publish_date_short(300),
            kind: GuiMetaKindFrame::Date,
        })
    );
    assert_eq!(
        first.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
}

/// Switching to Feeds sends its list and Hero frames (task 2.12): the neutral
/// Library section carries the entry list and the selected entry's Hero, whose
/// body narrows the same list value.
#[test]
fn switching_to_feeds_sends_its_list_and_hero_frames() {
    let mut app = fetched_feeds_app();

    let (neutral, GuiDestinationList::Feeds(list), GuiLibraryDetail::Feeds(detail)) =
        neutral_library_pass(&mut app)
    else {
        panic!("the active destination is Feeds");
    };

    assert_eq!(neutral.list, list.list_frame());
    assert_eq!(neutral.hero, detail.hero_frame(&list));
}

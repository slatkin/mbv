//! Tests of the plain Emby library's neutral frames
//! (`gui-component-architecture` design D6 and D5, task 2.6): the plain mode's
//! lettered list and the feed-group mode's date-ordered list become one
//! `GuiListFrame` each, with a row per role they emit, and the selected row
//! becomes one `GuiHeroFrame` with no body band. The tests read the frames the
//! projection mints from `App` data, so they guard the mapping and not a
//! hand-built frame.

use super::*;
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::{
    GuiDestinationList, GuiEmbyDetail, GuiEmbyList, GuiLibraryDetail,
};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListHeadingFrame, GuiListRowFrame, GuiMetaKindFrame,
    GuiRowActionId, GuiRowKey, GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame, GuiServiceMarkFrame,
};
use mbv_client_core::config::TestStateDirGuard;

/// A movie row of the library, with its production year.
fn movie(id: &str, name: &str, year: u32) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.production_year = year;
    item
}

/// A stub `App` whose plain Movies library is active, with the root-list store
/// holding `items`: the state a landed fetch leaves.
fn plain_movies_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = "lib-movies".into();
    library.collection_type = "movies".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
    stub_gui_state(|gui| {
        gui.emby_roots.insert(
            0,
            crate::gui_core::gui_library::GuiEmbyRootItems::Loaded(items),
        );
    });
    app
}

/// A stub `App` whose plain Movies library is active, its view Favourites, and
/// whose favourites store holds `items`: the state a press on the view
/// dropdown leaves.
fn movies_favourites_app(items: Vec<EmbyItem>) -> App {
    let app = plain_movies_app(Vec::new());
    stub_gui_state(|gui| {
        gui.favourites.insert(
            "lib-movies".to_string(),
            crate::gui_core::gui_library::GuiSectionRequest::landed(items),
        );
        gui.library_views.insert(0, GuiLibraryView::Favourites);
    });
    app
}

/// The plain list's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn emby_list_frame(app: &mut App) -> GuiListFrame {
    GuiEmbyList::from_projection(0, &gui_emby_projection(app, 0))
        .list_frame()
        .expect("the All view mints a list frame")
}

/// The plain Emby Hero's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn emby_hero_frame(app: &mut App) -> crate::bridge::frame::hero::GuiHeroFrame {
    GuiEmbyDetail::from_projection(&gui_emby_projection(app, 0))
        .hero_frame()
        .expect("the selected row has a Hero")
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// A letter heading of the plain list (design D6): a `Heading` row that paints
/// no press, above the first row of its letter, and the rail's anchor for that
/// letter. The header names the library by its Service mark and marks the All
/// view.
#[test]
fn the_emby_list_heads_each_letter_with_a_heading_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = plain_movies_app(vec![
        movie("m-1", "A Movie", 1999),
        movie("m-2", "B Movie", 2001),
    ]);

    let frame = emby_list_frame(&mut app);

    let heading = row(&frame, "emby-letter:M");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "M");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
    let letters = frame.letters.as_ref().expect("a name sort paints a rail");
    let anchored: Vec<(char, Option<&str>)> = letters
        .letters
        .iter()
        .filter(|letter| letter.letter == 'B' || letter.letter == 'M')
        .map(|letter| (letter.letter, letter.first.as_ref().map(GuiRowKey::as_str)))
        .collect();
    assert_eq!(
        anchored,
        [('B', Some("m-2")), ('M', Some("m-1"))],
        "each rail letter anchors on the first row under it"
    );
    assert_eq!(
        frame.header.heading,
        GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Emby)
    );
    assert!(frame.header.sort.is_some(), "the All view carries its sort");
}

/// A plain-mode item row (design D6): a flat leaf keyed by its stable Service
/// id, carrying the shared Emby play state, the plain mode's subtitle, its art
/// thumb, and the hover controls a media row offers.
#[test]
fn the_emby_plain_rows_carry_their_facts_and_play_state() {
    let _guard = TestStateDirGuard::new();
    let mut played = movie("m-1", "A Movie", 1999);
    played.played = true;
    let mut app = plain_movies_app(vec![played]);

    let frame = emby_list_frame(&mut app);

    let leaf = row(&frame, "m-1");
    assert_eq!(leaf.role, GuiRowRole::Leaf);
    assert_eq!(leaf.depth, 0);
    assert_eq!(leaf.cells.title, "A Movie");
    assert_eq!(leaf.cells.subtitle.as_deref(), Some("1999"));
    assert_eq!(leaf.cells.trailing, None, "the plain row paints no gutter");
    assert_eq!(leaf.play, Some(GuiHomeRowStateFrame::Played));
    assert!(!leaf.playing, "the plain list paints no playing row");
    let Some(GuiRowThumbFrame::NoSource(GuiRowMediaKind::Video)) = &leaf.art else {
        panic!("an item with no image paints its media kind");
    };
    assert_eq!(
        leaf.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
}

/// A feed-group-mode item row (design D6): the same row mapping over the same
/// shared play state, with the mode's own facts — the year in the typed date
/// gutter and the programme as the subtitle — and no rail, because the merged
/// list is date-ordered.
#[test]
fn the_emby_feed_rows_carry_their_date_and_play_state() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = "lib-youtube".into();
    library.collection_type = "homevideos".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    let mut clip = make_item("Old Clip", "Video");
    clip.id = "vid-1".into();
    clip.production_year = 2020;
    clip.parent_id = "folder-1".into();
    clip.date_added = "2020-01-01T10:00:00.0000000Z".into();
    clip.playback_position_ticks = 60 * mbv_emby_model::TICKS_PER_SECOND;
    clip.runtime_ticks = 600 * mbv_emby_model::TICKS_PER_SECOND;
    app.edit_library_for_test(0, |library| {
        library.nav_stack.push(level(
            "lib-youtube",
            "YouTube",
            vec![folder_item("folder-1", "Channel 1")],
        ));
        library.feed_home_video = Some(FeedHomeVideoState {
            folder_counts: [("folder-1".to_string(), 1_usize)].into_iter().collect(),
            items: [(FeedHomeVideoSelection::All, vec![clip])]
                .into_iter()
                .collect(),
            ..FeedHomeVideoState::default()
        });
    });

    let frame = emby_list_frame(&mut app);

    let leaf = row(&frame, "vid-1");
    assert_eq!(leaf.role, GuiRowRole::Leaf);
    assert_eq!(leaf.cells.title, "Old Clip");
    assert_eq!(leaf.cells.subtitle.as_deref(), Some("Channel 1"));
    assert_eq!(
        leaf.cells.trailing,
        Some(crate::bridge::frame::list::GuiMetaSegmentFrame {
            text: "2020".to_owned(),
            kind: GuiMetaKindFrame::Date,
        })
    );
    assert_eq!(
        leaf.play,
        Some(GuiHomeRowStateFrame::Active { progress: Some(10) }),
        "the feed row carries the shared Emby play state"
    );
    assert!(frame.letters.is_none(), "the date-ordered list has no rail");
}

/// The plain Emby Hero (design D5): the selected row's Hero with its facts,
/// its art, its cast, and the Play and Enqueue actions, and no body band — a
/// plain library carries no Workspace.
#[test]
fn the_emby_hero_paints_no_body_band() {
    let _guard = TestStateDirGuard::new();
    let mut app = plain_movies_app(vec![movie("m-1", "A Movie", 1999)]);

    let hero = emby_hero_frame(&mut app);

    assert_eq!(hero.body, GuiHeroBodyFrame::None);
    assert_eq!(hero.header.title, "A Movie");
    assert_eq!(hero.detail.label, "A Movie");
    assert_eq!(hero.detail.name, None, "the item is its own largest unit");
    let actions: Vec<&str> = hero.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(actions, ["play", "enqueue"]);
    assert_eq!(
        hero.favourite.map(|heart| heart.item.as_str().to_owned()),
        Some("m-1".to_owned()),
        "a movie supports favourites"
    );
}

/// Switching to a plain Emby library sends its list and Hero frames (task
/// 2.12): the neutral Library section carries the lettered list and the
/// selected row's Hero.
#[test]
fn switching_to_an_emby_library_sends_its_list_and_hero_frames() {
    let _guard = TestStateDirGuard::new();
    let mut app = plain_movies_app(vec![movie("m-1", "A Movie", 1999)]);

    let (neutral, GuiDestinationList::Emby(list), GuiLibraryDetail::Emby(detail)) =
        neutral_library_pass(&mut app)
    else {
        panic!("the active destination is a plain Emby library");
    };

    assert_eq!(
        neutral.list,
        list.list_frame().expect("the All view mints a list frame")
    );
    assert_eq!(neutral.hero, detail.hero_frame());
}

/// Switching to an Emby Favourites view sends the favourites frames (task
/// 2.12): the plain list part mints no frame on the view, so the neutral
/// section carries the favourites list and its picked row's Hero.
#[test]
fn switching_to_an_emby_favourites_view_sends_the_favourites_frames() {
    let _guard = TestStateDirGuard::new();
    let mut app = movies_favourites_app(vec![movie("m-1", "A Movie", 1999)]);

    let (neutral, GuiDestinationList::Emby(list), _) = neutral_library_pass(&mut app) else {
        panic!("the active destination is a plain Emby library");
    };
    let favourites = list
        .favourites
        .as_ref()
        .expect("the favourites view carries the list");

    assert_eq!(
        neutral.list,
        favourites.list_frame(0, GuiDestinationKind::Library { lib_idx: 0 })
    );
    assert_eq!(neutral.hero, favourites.hero_frame());
}

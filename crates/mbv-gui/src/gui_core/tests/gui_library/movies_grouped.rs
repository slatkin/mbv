//! Tests of the Movies grouped tree and its summary panel (change
//! `movies-grouped-tree-view` design D2, D4, D6; change `library-summary-panel`
//! design D4): a Movies library paints its non-empty three-letter groups, the
//! summary panel above them holds Recent and the non-empty Favourites tab in
//! both modes, each movie row keeps its flat Fact columns, the header offers the
//! Grouped / Flat switch instead of the `All / Favourites` view dropdown, and a
//! mode switch keeps the picked movie. The root store is seeded directly, so no
//! fetch leaves the process.

use super::*;

use crate::bridge::frame::list::{
    GuiChoiceId, GuiChoiceKey, GuiFactColumn, GuiListFrame, GuiListId, GuiRowKey, GuiRowRole,
};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::bridge::intent::GuiListAct;
use crate::gui_core::GuiMoviesViewMode;
use mbv_client_core::dispatch::library::stores::ClientLibraryEffect;
use rstest::rstest;

/// A stub `App` whose one Movies library is the active destination.
fn movies_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = "lib-movies".to_string();
    library.collection_type = "movies".to_string();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.seed_gui_emby_roots_for_test(0, items);
    app
}

/// The stub's Movies destination identity: the summary panel's stores key by
/// it.
fn movies_identity() -> mbv_config::TabIdentity {
    mbv_config::TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: "lib-movies".to_string(),
    }
}

/// The section the active destination paints.
fn section_of(app: &mut App) -> crate::bridge::frame::library::GuiLibrarySection {
    with_stub_gui(app, GuiCore::gui_library_section).expect("the Movies library paints its section")
}

/// The summary frame the active destination paints.
fn summary_of(app: &mut App) -> GuiSummaryFrame {
    section_of(app)
        .summary
        .expect("the Movies destination paints its summary panel")
}

/// The tabs `summary` offers, in paint order: the category and the count its
/// label trails.
fn tabs_of(summary: &GuiSummaryFrame) -> Vec<(GuiSummaryTab, usize)> {
    summary
        .tabs
        .iter()
        .map(|tab| (tab.tab, tab.count))
        .collect()
}

/// One movie, dated by `date_added` (empty for an undated one).
fn dated(id: &str, name: &str, date_added: &str) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.date_added = date_added.to_string();
    item
}

/// One undated movie.
fn undated(id: &str, name: &str) -> EmbyItem {
    dated(id, name, "")
}

/// `count` movies, one added each day of January 2026 in id order, so the last
/// id is the newest.
fn january_movies(count: u32) -> Vec<EmbyItem> {
    (1..=count)
        .map(|day| {
            dated(
                &format!("m-{day}"),
                &format!("Movie {day}"),
                &format!("2026-01-{day:02}T10:00:00.0000000Z"),
            )
        })
        .collect()
}

/// The list frame the active destination paints.
fn list_of(app: &mut App) -> GuiListFrame {
    section_of(app).list
}

/// The keys of the frame's rows at `depth`, in paint order.
fn keys_at(list: &GuiListFrame, depth: usize) -> Vec<String> {
    list.rows
        .iter()
        .filter(|row| row.depth == depth)
        .map(|row| row.key.as_str().to_owned())
        .collect()
}

/// Switch `app`'s Movies library to `mode`.
fn set_mode(app: &mut App, mode: GuiMoviesViewMode) {
    apply_gui_library_command(
        app,
        GuiLibraryCommand::MoviesSetViewMode { lib_idx: 0, mode },
    );
}

/// Contract (change `library-summary-panel` design D4): the grouped tree paints
/// one band for each three-letter group that holds a movie, in `A-C` through
/// `Y-Z` order with `#` last, and holds no Recent band, no Favourites band, and
/// no spacer of its own — a favourite paints under its letter and in the summary
/// panel alone.
#[test]
fn the_grouped_tree_paints_only_its_letter_bands() {
    let mut favourite = undated("m-a", "Alpha");
    favourite.is_favorite = true;
    let mut app = movies_app(vec![
        undated("m-9", "9 Lives"),
        favourite,
        undated("m-d", "Delta"),
        undated("m-z", "Zed"),
    ]);

    let list = list_of(&mut app);

    assert_eq!(
        keys_at(&list, 0),
        [
            "movies-section:group-a-c",
            "movies-section:group-d-f",
            "movies-section:group-y-z",
            "movies-section:group-other",
        ]
    );
}

/// Contract (change `library-summary-panel` design D4): the summary panel paints
/// in both the grouped tree and the flat list, over the same Recent tab, so the
/// view switch keeps the panel.
#[test]
fn the_summary_panel_paints_in_both_modes() {
    let mut app = movies_app(january_movies(2));

    let grouped = summary_of(&mut app);
    assert_eq!(grouped.id, GuiListId::new("summary:movies:0"));
    assert_eq!(grouped.rows.len(), 2);

    set_mode(&mut app, GuiMoviesViewMode::Flat);

    let flat = summary_of(&mut app);
    assert_eq!(flat.id, GuiListId::new("summary:movies:0"));
    assert_eq!(flat.rows.len(), 2);
}

/// Contract (change `library-summary-panel` design D4): the Recent tab holds the
/// twenty newest dated movies, newest first, and no undated movie.
#[test]
fn the_recent_tab_holds_the_twenty_newest_dated_movies() {
    let mut items = january_movies(21);
    items.push(undated("m-none", "Aardvark"));
    let mut app = movies_app(items);

    let summary = summary_of(&mut app);

    let recent: Vec<&str> = summary.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(recent.len(), 20, "Recent caps at twenty movies");
    assert_eq!(recent.first().copied(), Some("movies-recent:m-21"));
    assert_eq!(
        recent.last().copied(),
        Some("movies-recent:m-2"),
        "the twenty-first dated movie and the undated one stay out"
    );
}

/// Contract (change `library-summary-panel` design D4): the recent movies paint
/// as portrait cards, and the Favourites tab is absent until the library holds a
/// favourite: the panel offers Recent alone with its own count.
#[test]
fn the_panel_offers_portrait_recent_and_omits_an_empty_favourites() {
    let mut app = movies_app(january_movies(2));

    let summary = summary_of(&mut app);

    assert_eq!(summary.art_shape, GuiSummaryArtShape::Portrait);
    assert_eq!(
        tabs_of(&summary),
        [(GuiSummaryTab::Recent, 2)],
        "an empty Favourites tab paints no tab"
    );
}

/// Contract (design D4): a favourite write that lands adds the Favourites tab at
/// once, with no refetch, and its row there is branch-scoped.
#[test]
fn a_favourite_change_adds_the_favourites_tab_at_once() {
    let mut app = movies_app(vec![dated("m-a", "Alpha", "2026-01-01T10:00:00.0000000Z")]);
    assert_eq!(tabs_of(&summary_of(&mut app)), [(GuiSummaryTab::Recent, 1)]);

    with_stub_gui(&mut app, |core| {
        core.gui.apply_library_effect(
            &mut core.app,
            ClientLibraryEffect::FavouriteChanged {
                item_id: "m-a".to_string(),
                favourite: true,
            },
        );
    });
    stub_gui_state(|gui| gui.set_summary_tab(movies_identity(), GuiSummaryTab::Favourites));

    let summary = summary_of(&mut app);
    assert_eq!(
        tabs_of(&summary),
        [(GuiSummaryTab::Recent, 1), (GuiSummaryTab::Favourites, 1)]
    );
    assert_eq!(
        summary
            .rows
            .iter()
            .map(|row| row.key.as_str())
            .collect::<Vec<&str>>(),
        ["movies-fav:m-a"]
    );
}

/// Contract (design D4, D5): a grouped movie row keeps the flat list's Year,
/// Runtime, and Genre columns, in that order.
#[test]
fn a_grouped_movie_row_keeps_the_flat_fact_columns() {
    let mut item = undated("m-a", "Alpha");
    item.production_year = 1999;
    let mut app = movies_app(vec![item]);

    let list = list_of(&mut app);

    assert_eq!(
        list.header.columns,
        [
            GuiFactColumn::Year,
            GuiFactColumn::Runtime,
            GuiFactColumn::Genre
        ]
    );
    let row = list
        .rows
        .iter()
        .find(|row| row.key.as_str() == "movies-letter:m-a")
        .expect("the movie paints under its letter group");
    assert_eq!(row.role, GuiRowRole::Root);
    assert_eq!(
        row.columns[0].as_ref().map(|cell| cell.text.as_str()),
        Some("1999")
    );
}

/// Contract (design D6): a Movies library offers no `All / Favourites` view
/// dropdown in either mode, and its header carries the view switch with the
/// mode's own option active.
#[rstest]
#[case::grouped(GuiMoviesViewMode::Grouped, "grouped")]
#[case::flat(GuiMoviesViewMode::Flat, "flat")]
fn a_movies_header_offers_the_switch_and_no_view_dropdown(
    #[case] mode: GuiMoviesViewMode,
    #[case] active: &str,
) {
    let mut app = movies_app(vec![undated("m-a", "Alpha")]);
    set_mode(&mut app, mode);

    let header = list_of(&mut app).header;

    assert!(header.choices.is_empty(), "the header kept a dropdown");
    let switch = header.view_switch.expect("the header paints the switch");
    let active_keys: Vec<&str> = switch
        .options
        .iter()
        .filter(|option| option.active)
        .map(|option| option.key.as_str())
        .collect();
    assert_eq!(active_keys, [active]);
}

/// Contract (design D3, D6): the switch's `Choose` resolves to the set-mode
/// command in both modes, and the Flat mode keeps the flat list.
#[rstest]
#[case::grouped_to_flat(GuiMoviesViewMode::Grouped, "flat", GuiMoviesViewMode::Flat)]
#[case::flat_to_grouped(GuiMoviesViewMode::Flat, "grouped", GuiMoviesViewMode::Grouped)]
fn the_view_switch_resolves_to_the_set_mode_command(
    #[case] from: GuiMoviesViewMode,
    #[case] key: &str,
    #[case] to: GuiMoviesViewMode,
) {
    let mut app = movies_app(vec![undated("m-a", "Alpha")]);
    set_mode(&mut app, from);
    let act = GuiListAct::Choose(GuiChoiceId::new("view-mode"), GuiChoiceKey::new(key));

    let command = with_stub_gui(&mut app, |core| core.resolve_library_list(&act));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::MoviesSetViewMode {
            lib_idx: 0,
            mode: to
        })
    );
}

/// Press the movie row `key` of the active Movies library.
fn pick(app: &mut App, key: &str) {
    let command = with_stub_gui(app, |core| {
        core.resolve_library_list(&GuiListAct::Press(GuiRowKey::new(key)))
    })
    .expect("a movie row press resolves a select");
    apply_gui_library_command(app, command);
}

/// The selected row key and whether the Hero paints, for the active section.
fn selection(app: &mut App) -> (Option<String>, bool) {
    let section = with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the Movies library paints its section");
    (
        section.list.selected.map(|key| key.as_str().to_owned()),
        section.hero.is_some(),
    )
}

/// Contract (design D6): the picked movie and its Hero survive a Grouped ->
/// Flat -> Grouped round trip: the flat list highlights the movie by its bare
/// id, and the tree returns to the same branch row.
#[test]
fn the_pick_and_hero_survive_a_grouped_flat_round_trip() {
    let mut app = movies_app(vec![undated("m-a", "Alpha"), undated("m-b", "Beta")]);
    pick(&mut app, "movies-letter:m-b");
    assert_eq!(
        selection(&mut app),
        (Some("movies-letter:m-b".to_owned()), true)
    );

    set_mode(&mut app, GuiMoviesViewMode::Flat);
    assert_eq!(selection(&mut app), (Some("m-b".to_owned()), true));

    set_mode(&mut app, GuiMoviesViewMode::Grouped);
    assert_eq!(
        selection(&mut app),
        (Some("movies-letter:m-b".to_owned()), true)
    );
}

/// Contract (change `library-summary-panel` design D4, D7): a Recent card's
/// press in the Flat mode keeps the movie's Hero and leaves the flat list dark —
/// the card's key names no flat row, so only the panel highlights it, and the
/// press resolved nothing at all before.
#[test]
fn a_flat_press_on_a_recent_card_keeps_the_hero_and_leaves_the_list_dark() {
    let mut app = movies_app(january_movies(2));
    set_mode(&mut app, GuiMoviesViewMode::Flat);

    pick(&mut app, "movies-recent:m-2");

    let section = section_of(&mut app);
    let pick = section
        .list
        .selected
        .expect("the list's frame carries the destination's pick");
    assert_eq!(
        pick.as_str(),
        "movies-recent:m-2",
        "the list's frame carries the pressed card's key"
    );
    assert!(
        section.list.rows.iter().all(|row| row.key != pick),
        "no flat row names the card, so the list paints no highlight"
    );
    assert_eq!(
        section.hero.map(|hero| hero.title),
        Some("Movie 2".to_owned()),
        "the Hero still describes the card's movie"
    );
}

/// Contract (change `library-summary-panel` design D7): a Recent card's press in
/// the Grouped mode highlights the card alone — the tree's frame carries the
/// pick, and it paints no highlight, because no tree row names that key.
#[test]
fn a_grouped_press_on_a_recent_card_leaves_the_tree_unhighlighted() {
    let mut app = movies_app(january_movies(2));

    pick(&mut app, "movies-recent:m-2");

    assert_eq!(
        summary_of(&mut app).selected,
        Some(GuiRowKey::new("movies-recent:m-2")),
        "the pressed card holds the highlight"
    );
    let section = section_of(&mut app);
    let pick = section
        .list
        .selected
        .expect("the tree's frame carries the destination's pick");
    assert_eq!(
        pick.as_str(),
        "movies-recent:m-2",
        "the tree's frame carries the pressed card's key"
    );
    assert!(
        section.list.rows.iter().all(|row| row.key != pick),
        "no tree row names the card, so the tree highlights nothing"
    );
    assert!(section.hero.is_some(), "the card's press keeps the Hero");
}

/// Contract (design D6, change `library-summary-panel` design D7): a movie
/// picked on the Favourites tab keeps its pick and Hero once it is unfavourited:
/// the tab disappears, and neither surface holds a highlight, because the stored
/// band names the panel's vanished card rather than a tree row.
#[test]
fn an_unfavourited_panel_pick_keeps_its_hero_and_clears_the_highlight() {
    let mut favourite = dated("m-a", "Alpha", "2026-01-01T10:00:00.0000000Z");
    favourite.is_favorite = true;
    let mut app = movies_app(vec![favourite]);
    stub_gui_state(|gui| gui.set_summary_tab(movies_identity(), GuiSummaryTab::Favourites));
    pick(&mut app, "movies-fav:m-a");
    assert_eq!(
        summary_of(&mut app).selected,
        Some(GuiRowKey::new("movies-fav:m-a")),
        "the Favourites tab highlights the picked movie"
    );

    with_stub_gui(&mut app, |core| {
        core.gui.apply_library_effect(
            &mut core.app,
            ClientLibraryEffect::FavouriteChanged {
                item_id: "m-a".to_string(),
                favourite: false,
            },
        );
    });

    let section = section_of(&mut app);
    assert_eq!(
        tabs_of(section.summary.as_ref().expect("the panel paints")),
        [(GuiSummaryTab::Recent, 1)],
        "the Favourites tab hides once its last favourite is removed"
    );
    assert_eq!(
        (
            section.list.selected.map(|key| key.as_str().to_owned()),
            section.hero.is_some()
        ),
        (None, true),
        "no surface paints the vanished card, and the pick keeps its Hero"
    );
}

/// Contract (design D2): a library with no stored mode opens Grouped, and its
/// Flat list keeps the `emby:{lib}` identity the flat window state keys by.
#[test]
fn a_library_opens_grouped_and_its_flat_list_keeps_its_own_identity() {
    let mut app = movies_app(vec![undated("m-a", "Alpha")]);
    assert_eq!(list_of(&mut app).id, GuiListId::new("emby:0:movies-tree"));

    set_mode(&mut app, GuiMoviesViewMode::Flat);

    assert_eq!(list_of(&mut app).id, GuiListId::new("emby:0"));
}

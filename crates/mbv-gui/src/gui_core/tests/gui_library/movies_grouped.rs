//! Tests of the Movies grouped tree (change `movies-grouped-tree-view` design
//! D2, D4, D6): a Movies library paints Recent, Favourites, and its non-empty
//! three-letter groups, keeps each movie row's flat Fact columns, offers the
//! Grouped / Flat switch instead of the `All / Favourites` view dropdown, and
//! keeps the picked movie across a mode switch. The root store is seeded
//! directly, so no fetch leaves the process.

use super::*;

use crate::bridge::frame::list::{
    GuiChoiceId, GuiChoiceKey, GuiFactColumn, GuiListFrame, GuiListId, GuiRowKey, GuiRowRole,
};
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

/// The list frame the active destination paints.
fn list_of(app: &mut App) -> GuiListFrame {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the Movies library paints its section")
        .list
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

/// Contract (design D4): the tree paints Recent, then Favourites when non-empty,
/// then the spacer, then one band for each three-letter group that holds a
/// movie, in `A-C` through `Y-Z` order with `#` last; empty groups (including
/// an empty Favourites group) paint no band.
#[test]
fn the_grouped_tree_paints_its_bands_in_order_and_omits_empty_groups() {
    let mut app = movies_app(vec![
        undated("m-9", "9 Lives"),
        undated("m-a", "Alpha"),
        undated("m-d", "Delta"),
        undated("m-z", "Zed"),
    ]);

    let list = list_of(&mut app);

    assert_eq!(
        keys_at(&list, 0),
        [
            "movies-section:recent",
            "movies-spacer:letters",
            "movies-section:group-a-c",
            "movies-section:group-d-f",
            "movies-section:group-y-z",
            "movies-section:group-other",
        ]
    );
}

/// Contract (design D4): Recent holds the six newest dated movies, newest
/// first, and no undated movie.
#[test]
fn recent_holds_the_six_newest_dated_movies_newest_first() {
    let mut app = movies_app(vec![
        undated("m-none", "Aardvark"),
        dated("m-1", "One", "2026-01-01T10:00:00.0000000Z"),
        dated("m-2", "Two", "2026-01-02T10:00:00.0000000Z"),
        dated("m-3", "Three", "2026-01-03T10:00:00.0000000Z"),
        dated("m-4", "Four", "2026-01-04T10:00:00.0000000Z"),
        dated("m-5", "Five", "2026-01-05T10:00:00.0000000Z"),
        dated("m-6", "Six", "2026-01-06T10:00:00.0000000Z"),
        dated("m-7", "Seven", "2026-01-07T10:00:00.0000000Z"),
    ]);

    let list = list_of(&mut app);

    let recent: Vec<String> = keys_at(&list, 1)
        .into_iter()
        .filter(|key| key.starts_with("movies-recent:"))
        .collect();
    assert_eq!(
        recent,
        [
            "movies-recent:m-7",
            "movies-recent:m-6",
            "movies-recent:m-5",
            "movies-recent:m-4",
            "movies-recent:m-3",
            "movies-recent:m-2",
        ]
    );
}

/// Contract (design D4): a favourite write that lands shows the Favourites band
/// and moves the movie into it at once, with no refetch, and its row there is
/// branch-scoped.
#[test]
fn a_favourite_change_fills_the_favourites_band_at_once() {
    let mut app = movies_app(vec![undated("m-a", "Alpha")]);
    let before = list_of(&mut app);
    assert!(
        !keys_at(&before, 0).contains(&"movies-section:favourites".to_owned()),
        "an empty Favourites group paints no band"
    );
    assert!(
        !keys_at(&before, 1).contains(&"movies-fav:m-a".to_owned()),
        "the movie started outside Favourites"
    );

    with_stub_gui(&mut app, |core| {
        core.gui.apply_library_effect(
            &mut core.app,
            ClientLibraryEffect::FavouriteChanged {
                item_id: "m-a".to_string(),
                favourite: true,
            },
        );
    });

    let after = list_of(&mut app);
    assert!(
        keys_at(&after, 0).contains(&"movies-section:favourites".to_owned()),
        "the Favourites band appears once populated"
    );
    assert!(keys_at(&after, 1).contains(&"movies-fav:m-a".to_owned()));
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

/// Contract (design D6): a movie picked under Favourites that is then
/// unfavourited keeps its pick and Hero on its letter row.
#[test]
fn an_unfavourited_pick_falls_back_to_its_letter_row() {
    let mut favourite = undated("m-a", "Alpha");
    favourite.is_favorite = true;
    let mut app = movies_app(vec![favourite]);
    pick(&mut app, "movies-fav:m-a");
    assert_eq!(
        selection(&mut app),
        (Some("movies-fav:m-a".to_owned()), true)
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

    assert_eq!(
        selection(&mut app),
        (Some("movies-letter:m-a".to_owned()), true)
    );
    assert!(
        !keys_at(&list_of(&mut app), 0).contains(&"movies-section:favourites".to_owned()),
        "the Favourites band hides once its last favourite is removed"
    );
}

/// Contract (design D2): a library with no stored mode opens Grouped, and its
/// Flat list keeps the `emby:{lib}:all` identity the flat window state keys by.
#[test]
fn a_library_opens_grouped_and_its_flat_list_keeps_its_own_identity() {
    let mut app = movies_app(vec![undated("m-a", "Alpha")]);
    assert_eq!(list_of(&mut app).id, GuiListId::new("emby:0:movies-tree"));

    set_mode(&mut app, GuiMoviesViewMode::Flat);

    assert_eq!(list_of(&mut app).id, GuiListId::new("emby:0:all"));
}

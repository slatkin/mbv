//! Tests of a non-Music aggregate destination's union list (change
//! `aggregate-libraries` design D3, D4; the spec's "Other collection types
//! combine member libraries"): the checked members' loaded root items form
//! one list in the destination's sort, checking a member narrows it, a member
//! that has not landed contributes no row, and a selected row resolves in the
//! member that owns it. The root stores are seeded directly, so no fetch
//! leaves the process.

use super::*;

/// A stub `App` whose catalog holds two Movies libraries, with the first as
/// the active destination's lead: the members the aggregate destination
/// presents.
fn app_with_movie_members() -> App {
    app_with_members("movies")
}

/// A stub `App` whose catalog holds two libraries of `collection_type`, with the
/// first as the active destination's lead.
fn app_with_members(collection_type: &str) -> App {
    let mut app = make_app_stub();
    for (id, name) in [("lib-a", "First"), ("lib-b", "Second")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.to_string();
        library.collection_type = collection_type.to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// One movie row of a member's root list.
fn movie(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item
}

/// The rows' stable ids, in paint order.
fn row_ids(projection: &crate::gui_core::GuiEmbyProjection) -> Vec<&str> {
    projection.rows.iter().map(|row| row.id.as_str()).collect()
}

/// Under All, the union is both members' root rows in one list ordered by the
/// destination's Title sort, and the header carries the member selector.
#[test]
fn two_movie_members_aggregate_into_one_sorted_union() {
    let mut app = app_with_movie_members();
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta"), movie("m-d", "Delta")]);
    app.seed_gui_emby_roots_for_test(1, vec![movie("m-a", "Alpha"), movie("m-c", "Charlie")]);

    let projection = gui_emby_projection(&mut app, 0);

    assert_eq!(
        row_ids(&projection),
        ["m-a", "m-b", "m-c", "m-d"],
        "the union is one list in title order"
    );
    assert!(!projection.loading && !projection.failed);
    let collections = projection
        .collections
        .expect("the aggregate destination carries the member selector");
    assert_eq!(collections.target, GuiCollectionTarget::EmbyLibraries(0));
    assert!(collections.all, "the aggregate starts on All");
}

/// Checking one member narrows the union to that member's rows.
#[test]
fn checking_one_member_narrows_the_union() {
    let mut app = app_with_movie_members();
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta")]);
    app.seed_gui_emby_roots_for_test(1, vec![movie("m-a", "Alpha")]);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-b".to_string(),
        },
    );
    let projection = gui_emby_projection(&mut app, 0);

    assert_eq!(
        row_ids(&projection),
        ["m-a"],
        "only the checked member's rows remain"
    );
}

/// A checked member whose list has not landed contributes no fabricated row
/// and keeps the union loading.
#[test]
fn a_not_yet_loaded_member_contributes_no_rows() {
    let mut app = app_with_movie_members();
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta")]);

    let projection = gui_emby_projection(&mut app, 0);

    assert_eq!(
        row_ids(&projection),
        ["m-b"],
        "the landed member's rows are the whole union"
    );
    assert!(
        projection.loading,
        "the landing member keeps the union loading"
    );
}

/// A stub `App` whose feed-view library is active with one folder and the All
/// group's items, as a landed feed fetch leaves it.
fn app_with_feed_group() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = "lib-feed".to_string();
    library.collection_type = "homevideos".to_string();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    let mut folder = make_item("Channel 1", "Folder");
    folder.id = "folder-1".to_string();
    folder.is_folder = true;
    app.edit_library_for_test(0, |library| {
        library
            .nav_stack
            .push(super::level("lib-feed", "YouTube", vec![folder]));
        library.feed_home_video = Some(FeedHomeVideoState {
            folder_counts: [("folder-1".to_string(), 1)].into_iter().collect(),
            items: [(FeedHomeVideoSelection::All, vec![movie("vid-1", "Clip")])]
                .into_iter()
                .collect(),
            ..FeedHomeVideoState::default()
        });
    });
    app
}

/// A non-Movies aggregate destination's header paints the ordinary view dropdown
/// and, beside it, the member selector without the feed-group Favourites entry.
#[test]
fn an_aggregate_header_paints_the_view_and_member_selectors() {
    let mut app = app_with_members("musicvideos");
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta")]);
    app.seed_gui_emby_roots_for_test(1, vec![movie("m-a", "Alpha")]);

    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the aggregate paints its section");
    let choices = &section.list.header.choices;

    assert_eq!(
        choices
            .iter()
            .map(|choice| choice.id.as_str())
            .collect::<Vec<_>>(),
        ["view", "collections"],
        "the aggregate paints the view dropdown and its member selector"
    );
    let members = &choices[1];
    assert_eq!(
        members
            .entries
            .iter()
            .map(|entry| entry.key.as_str())
            .collect::<Vec<_>>(),
        [ALL_KEY, "lib-a", "lib-b"],
        "the selector lists the All row then the member libraries"
    );
    assert!(
        members
            .entries
            .iter()
            .all(|entry| entry.key.as_str() != GuiLibraryView::Favourites.key()),
        "the member selector carries no Favourites row"
    );
    assert!(
        section.list.header.view_switch.is_none(),
        "a non-Movies library paints no view switch"
    );
}

/// Contract (change `movies-grouped-tree-view` design D4, D6): an aggregate
/// Movies destination's grouped header paints the member selector and the
/// view switch, and never the `All / Favourites` view dropdown.
#[test]
fn an_aggregate_movies_header_paints_the_member_selector_and_the_view_switch() {
    let mut app = app_with_movie_members();
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta")]);
    app.seed_gui_emby_roots_for_test(1, vec![movie("m-a", "Alpha")]);

    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the aggregate paints its section");
    let header = &section.list.header;

    assert_eq!(
        header
            .choices
            .iter()
            .map(|choice| choice.id.as_str())
            .collect::<Vec<_>>(),
        ["collections"],
        "the Movies header paints its member selector alone"
    );
    let switch = header
        .view_switch
        .as_ref()
        .expect("the Movies header paints the view switch");
    assert_eq!(
        switch
            .options
            .iter()
            .map(|option| (option.key.as_str(), option.active))
            .collect::<Vec<_>>(),
        [("grouped", true), ("flat", false)]
    );
}

/// Contract (change `movies-grouped-tree-view` design D4): an aggregate Movies
/// destination's grouped tree holds the checked members' movies alone, in every
/// section, so unchecking a member removes its movies from the tree.
#[test]
fn the_grouped_tree_holds_the_checked_members_movies_alone() {
    let mut app = app_with_movie_members();
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta")]);
    app.seed_gui_emby_roots_for_test(1, vec![movie("m-a", "Alpha")]);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-b".to_string(),
        },
    );

    let list = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the aggregate paints its section")
        .list;

    let movies: Vec<&str> = list
        .rows
        .iter()
        .filter(|row| row.depth == 1)
        .map(|row| row.key.as_str())
        .collect();
    assert_eq!(movies, ["movies-letter:m-a"]);
}

/// A feed-view library paints its own folder tree, not a flat feed-group list
/// (change `homevideos-grouped-tree-view` design D1, D2; change
/// `library-summary-panel` design D4): its header carries no collection
/// dropdown — the bands are the folders — and its rows are the folder bands and
/// their videos, the recent and favourite categories having moved into the
/// summary panel above it.
#[test]
fn a_feed_view_library_paints_its_group_tree_without_a_selector() {
    let mut app = app_with_feed_group();

    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the feed group paints its section");
    let header = &section.list.header;

    assert!(
        header.choices.is_empty(),
        "the tree's groups are its bands, not a dropdown"
    );
    assert_eq!(
        section.list.shape,
        crate::bridge::frame::list::GuiListShape::Tree,
        "the feed-view library paints a tree"
    );
    assert!(
        section
            .list
            .rows
            .iter()
            .any(|row| row.key.as_str() == "emby-feed-group:folder:folder-1"),
        "the tree paints its folder bands"
    );
}

/// A selected row from a non-lead member is kept and resolves its Hero in the
/// member that owns it.
#[test]
fn a_selected_row_resolves_in_its_owning_member() {
    let mut app = app_with_movie_members();
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta")]);
    app.seed_gui_emby_roots_for_test(1, vec![movie("m-a", "Alpha")]);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Select,
            id: "m-a".to_string(),
        },
    );
    let projection = gui_emby_projection(&mut app, 0);

    assert_eq!(projection.selected.as_deref(), Some("m-a"));
    assert_eq!(
        projection.hero.map(|hero| hero.title),
        Some("Alpha".to_string()),
        "the Hero comes from the member that owns the row"
    );
}

/// A union row resolves in the member that holds it, so the play and add
/// paths pass that member as the route origin rather than the destination's
/// lead (change `aggregate-libraries` "Playback routes follow the item's own
/// library").
#[test]
fn a_union_row_resolves_in_its_own_member_library() {
    let mut app = app_with_movie_members();
    app.seed_gui_emby_roots_for_test(0, vec![movie("m-b", "Beta")]);
    app.seed_gui_emby_roots_for_test(1, vec![movie("m-a", "Alpha")]);

    let resolved = crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::emby_projection::emby_item_member(&app, gui, 0, "m-a")
    });

    assert_eq!(
        resolved.map(|(member, item)| (member, item.id)),
        Some((1, "m-a".to_string())),
        "the second member's row resolves that member, not the lead"
    );
}

/// A core navigation that lands on the second member of a non-Music aggregate
/// checks only that member in the destination's selector (change
/// `aggregate-libraries` design D6, task 4.2).
#[test]
fn navigation_to_the_second_member_checks_only_that_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_movie_members();
    app.land_navigation_for_test(1);

    with_stub_gui(&mut app, GuiCore::ensure_gui_active_destination);

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .emby_library_sets
                .get(&0)
                .map(|stored| stored.set.clone())
        }),
        Some(GuiCollectionSet::Checked(vec!["lib-b".to_string()])),
        "the navigated member is the aggregate's stored selection"
    );
}

/// The section the active destination paints.
fn section_of(app: &mut App) -> crate::bridge::frame::library::GuiLibrarySection {
    with_stub_gui(app, GuiCore::gui_library_section).expect("the aggregate paints its section")
}

/// One movie added `secs_ago` seconds before the assertion: a smaller value is
/// the newer item.
fn dated(id: &str, name: &str, secs_ago: u64) -> EmbyItem {
    let mut item = movie(id, name);
    item.date_added = crate::gui_core::test_support::date_added_secs_ago(secs_ago);
    item
}

/// Contract (change `library-summary-panel` design D4): the aggregate's summary
/// panel orders the checked members' union, so its `Recent` tab lists every
/// member's items newest first.
#[test]
fn the_aggregate_panel_holds_the_unions_newest_dated_items() {
    let mut app = app_with_members("mixed");
    app.seed_gui_emby_roots_for_test(
        0,
        vec![dated("a-new", "Alpha", 0), dated("a-old", "Aged", 120)],
    );
    app.seed_gui_emby_roots_for_test(1, vec![dated("b-mid", "Beta", 60)]);

    let panel = section_of(&mut app)
        .summary
        .expect("the aggregate paints its summary panel");

    assert_eq!(
        panel
            .rows
            .iter()
            .map(|row| row.key.as_str())
            .collect::<Vec<&str>>(),
        [
            "emby-recent:a-new",
            "emby-recent:b-mid",
            "emby-recent:a-old"
        ],
        "the union's items newest first"
    );
}

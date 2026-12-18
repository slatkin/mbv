//! The GUI Library panel's multi-selection row menu (spec
//! `media-list-multi-select`, "Context menu acts on the whole multi-selection"):
//! a right press on a marked row carries one menu over every marked row, and its
//! entries act on all of them. The fixture is the seeded root store alone, so no
//! Service, worker, or transport runs.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use mbv_client_core::config::TestStateDirGuard;
use mbv_queue::ServiceKind;

/// A stub `App` whose movie library is the active destination and whose
/// root-list store holds two movies.
fn two_movie_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = "lib-movies".into();
    library.collection_type = "musicvideos".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    let mut alpha = make_item("Alpha", "Movie");
    alpha.id = "movie-a".into();
    let mut beta = make_item("Beta", "Movie");
    beta.id = "movie-b".into();
    app.seed_gui_emby_roots_for_test(0, vec![alpha, beta]);
    app.set_panel_focus(PanelFocus::Library);
    app
}

/// Contract (spec `media-list-multi-select`, "Context menu acts on the whole
/// multi-selection"): a right press on a row the list's marks hold resolves
/// every marked row, and the menu's actions name all of them in display order.
#[test]
fn a_right_press_inside_the_multi_selection_opens_one_menu_over_every_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = two_movie_app();
    let covered = with_stub_gui(&mut app, |core| {
        let section = core.gui_library_section()?;
        let list = section.list.id.clone();
        let order: Vec<GuiRowKey> = section
            .list
            .rows
            .iter()
            .map(|row| row.key.clone())
            .collect();
        core.gui.list_marks.set(&list, &order, &order);
        let targets = core.gui_library_menu_selection(&list, &GuiRowKey::new("movie-a"))?;
        let covered = targets.rows.len();
        core.apply_gui_library_command(GuiLibraryCommand::RowMenu {
            pressed: targets.pressed,
            rows: targets.rows,
        });
        Some(covered)
    });
    assert_eq!(covered, Some(2), "the menu covers both marked rows");

    let menu = gui_library_row_menu(&mut app).expect("the selection has a menu");
    let labels: Vec<&str> = menu
        .entries
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec!["Play", "Shuffle", "Enqueue", "Mark played", "Mark unplayed"]
    );
}

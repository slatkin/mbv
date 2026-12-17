//! Tests of the GUI Library's own played-state copies (the favourites design
//! D4 model): the mark-write landing flips them by id, so a row the mark just
//! changed repaints without waiting for the destination's next refetch. The
//! row's painted state rides the section mint, which derives it from the
//! store's item.

use super::*;

use crate::bridge::frame::list::GuiHomeRowStateFrame;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::dispatch::library::stores::ClientLibraryEffect;
use mbv_queue::ServiceKind;

/// A movie row whose resume position is past the one-percent gate, so the
/// derivation paints `Active` before the mark lands.
fn resumable_movie(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.playback_position_ticks = 30 * mbv_emby_model::TICKS_PER_SECOND;
    item
}

/// A stub `App` whose movie library is the active destination and whose
/// root-list store holds one resumable row and one ordinary control row.
fn played_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = "lib-movies".into();
    library.collection_type = "musicvideos".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    let mut control = make_item("Beta", "Movie");
    control.id = "movie-b".into();
    app.seed_gui_emby_roots_for_test(0, vec![resumable_movie("movie-a", "Alpha"), control]);
    app
}

/// The painted play state of the row `id` names in the minted section.
fn painted_play_state(app: &mut App, id: &str) -> Option<GuiHomeRowStateFrame> {
    crate::gui_core::test_support::with_stub_gui(app, |core| {
        let section = core.gui_library_section()?;
        section
            .list
            .rows
            .iter()
            .find(|row| row.key.as_str() == id)
            .and_then(|row| row.play.clone())
    })
}

/// Contract (the favourites design D4 model, applied to the played mark):
/// the accepted mark's store effect flips the GUI's own root-list copy by
/// id, and the painted row follows it in the next mint — no refetch in
/// between. The server clears the resume position on either mark, so the
/// flipped row paints `Played`, never a stale `Active` resume state.
#[test]
fn a_played_mark_landing_flips_the_root_store_row_without_a_refetch() {
    let _guard = TestStateDirGuard::new();
    let mut app = played_app();
    assert!(
        matches!(
            painted_play_state(&mut app, "movie-a"),
            Some(GuiHomeRowStateFrame::Active { .. })
        ),
        "the resumable row paints Active before the mark lands"
    );

    crate::gui_core::test_support::with_stub_gui(&mut app, |core| {
        core.gui.apply_library_effect(
            &mut core.app,
            ClientLibraryEffect::PlayedChanged {
                item_id: "movie-a".into(),
                played: true,
            },
        );
    });

    assert_eq!(
        painted_play_state(&mut app, "movie-a"),
        Some(GuiHomeRowStateFrame::Played),
        "the flipped row paints Played with no refetch"
    );
    assert_eq!(
        painted_play_state(&mut app, "movie-b"),
        Some(GuiHomeRowStateFrame::Ordinary),
        "the flip is by id: another row's state is untouched"
    );
}

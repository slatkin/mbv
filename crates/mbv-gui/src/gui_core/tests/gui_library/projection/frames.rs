//! Tests of the Music destination's neutral list frame
//! (`gui-component-architecture` design D6, task 2.1): the union's artist tree
//! becomes one `GuiListFrame` with a row per role it emits and its A to Z rail.
//! The tests read the frame the projection mints from `App` data, so they guard
//! the mapping and not a hand-built frame.

use super::*;
use crate::bridge::frame::library::GuiMusicList;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListRowFrame, GuiRowActionId, GuiRowKey, GuiRowRole,
};

/// The Music list's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn music_list_frame(app: &mut App) -> GuiListFrame {
    GuiMusicList::from_projection(0, &gui_music_projection(app, 0)).list_frame()
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// Two Beastie Boys albums, the fixture every Music frame test reads.
fn two_albums() -> App {
    app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    )
}

/// A letter heading above the first artist of its letter (design D6): a
/// `Heading` row that paints no press and holds no child.
#[test]
fn the_music_tree_heads_each_letter_with_a_heading_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let heading = row(&frame, "letter:B");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "B");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
}

/// The tree's top-level artist row (design D6): a `Root` that opens, carries
/// its art, and offers the open control alone while the Service names no
/// artist item.
#[test]
fn the_music_tree_roots_each_artist() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let artist = row(&frame, "artist:fallback:Beastie Boys");
    assert_eq!(artist.role, GuiRowRole::Root);
    assert_eq!(artist.depth, 0);
    assert_eq!(artist.cells.title, "Beastie Boys");
    assert!(artist.expandable);
    assert!(artist.hover_actions.toggle);
    assert_eq!(
        artist.hover_actions.actions,
        Vec::new(),
        "an artist the Service does not resolve names no item to play"
    );
}

/// An album row under its artist (design D6): a `Branch` at depth one, whose
/// year paints the trailing cell and whose hover offers play, enqueue, and
/// shuffle beside the open control.
#[test]
fn the_music_tree_branches_each_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let album = row(&frame, "album:alb-ill");
    assert_eq!(album.role, GuiRowRole::Branch);
    assert_eq!(album.depth, 1);
    assert_eq!(album.cells.title, "Licensed to Ill");
    assert_eq!(album.cells.trailing.as_deref(), Some("1986"));
    assert!(album.expandable);
    assert!(album.hover_actions.toggle);
    assert_eq!(
        album.hover_actions.actions,
        vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ]
    );
}

/// A track row under its album (design D6): a `Leaf` at depth two, whose
/// number and duration paint the number and trailing cells and whose hover
/// offers play and enqueue alone.
#[test]
fn the_music_tree_leaves_each_track() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![
            cached_track("trk-1", "Rhymin & Stealin", 1, 248),
            cached_track("trk-2", "The New Style", 2, 275),
        ],
    );

    let frame = music_list_frame(&mut app);

    let track = row(&frame, "track:trk-1");
    assert_eq!(track.role, GuiRowRole::Leaf);
    assert_eq!(track.depth, 2);
    assert_eq!(track.cells.number.as_deref(), Some("1"));
    assert_eq!(track.cells.title, "Rhymin & Stealin");
    assert_eq!(track.cells.trailing.as_deref(), Some("4:08"));
    assert!(!track.expandable);
    assert_eq!(
        track.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
}

/// The rail spans A to Z and anchors each letter on the first artist row under
/// it (design D6): a letter no artist carries paints disabled.
#[test]
fn the_music_rail_anchors_the_first_artist_of_each_letter() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let letters = frame.letters.as_ref().expect("Music paints a rail");
    assert_eq!(letters.letters.len(), 26);
    let anchored: Vec<(char, Option<&str>)> = letters
        .letters
        .iter()
        .filter(|letter| letter.letter == 'A' || letter.letter == 'B')
        .map(|letter| (letter.letter, letter.first.as_ref().map(GuiRowKey::as_str)))
        .collect();
    assert_eq!(
        anchored,
        [('A', None), ('B', Some("artist:fallback:Beastie Boys")),]
    );
}

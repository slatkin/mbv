//! The strip's layout with the real font (`gui-library-tab-bar`, *Acceptance*):
//! the names are measured as the strip measures them, so these tests read the
//! same widths the window paints.

use super::layout::{ICON_TAB, NAMED_TAB_CHROME, NameWidth, TabNames, row_width, tab_layout};
use super::name_widths;

/// The eight libraries of the acceptance checks, in library order.
const EIGHT: [&str; 8] = [
    "Movies",
    "TV",
    "YouTube",
    "Podcasts",
    "Audiobooks",
    "Music",
    "Books",
    "Feeds",
];

/// The twelve libraries of the acceptance checks, in library order: `EIGHT`, then
/// four more. `YouTube`, the third, is current in the twelve-library checks.
const TWELVE: [&str; 12] = [
    "Movies",
    "TV",
    "YouTube",
    "Podcasts",
    "Audiobooks",
    "Music",
    "Books",
    "Feeds",
    "Kids",
    "Concerts",
    "Anime",
    "Photos",
];

/// The index of `YouTube` in [`TWELVE`].
const YOUTUBE: usize = 2;

/// The room the libraries get in a 604 px bar, with no Close button.
const ROOM_AT_604: f32 = 374.0;

/// Contract (`gui-library-tab-bar`, *Acceptance* check 1): eight libraries fit in
/// the room at 604 px, and each one of them can be the current library.
#[test]
fn eight_libraries_fit_the_room_whichever_is_current() {
    let names = name_widths(&EIGHT);
    assert!(
        (0..EIGHT.len()).all(|current| tab_layout(ROOM_AT_604, &names, Some(current))
            .hidden
            .is_empty()),
        "a library of the eight is in the \"+N\" menu at 604 px"
    );
}

/// Contract (`gui-library-tab-bar`, *Acceptance* check 2): with twelve libraries
/// and `YouTube` current, the room shows seven and moves five to the "+N" menu.
#[test]
fn twelve_libraries_show_seven_with_youtube_current_at_604_px() {
    let names = name_widths(&TWELVE);
    let layout = tab_layout(ROOM_AT_604, &names, Some(YOUTUBE));
    assert_eq!(layout.visible.len(), 7);
    assert_eq!(layout.hidden.len(), 5);
}

/// The width one tab paints, at the layout's own chosen names.
fn tab_width(name: NameWidth, current: bool, names: TabNames) -> f32 {
    match (names, current) {
        (TabNames::All, _) => NAMED_TAB_CHROME + name.rest.ceil(),
        (TabNames::Current, true) => NAMED_TAB_CHROME + name.current.ceil(),
        (TabNames::CurrentCut(room), true) => NAMED_TAB_CHROME + room,
        _ => ICON_TAB,
    }
}

/// Whether the layout at `avail` keeps the current library in the row and paints
/// a row that fits `avail`.
fn row_fits_room(avail: f32, names: &[NameWidth], current: usize) -> bool {
    let layout = tab_layout(avail, names, Some(current));
    let row: Vec<f32> = layout
        .visible
        .iter()
        .map(|&index| tab_width(names[index], index == current, layout.names))
        .collect();
    layout.visible.contains(&current) && row_width(&row, !layout.hidden.is_empty()) <= avail
}

/// Contract (`gui-library-tab-bar`, *The current library is always in the row*,
/// and the row never runs past the room): at every width from 134 to 900 px, with
/// twelve libraries and `YouTube` current, both hold.
#[test]
fn every_width_keeps_the_current_library_and_fits_the_room() {
    let names = name_widths(&TWELVE);
    assert!(
        (134_u16..=900)
            .map(f32::from)
            .all(|avail| row_fits_room(avail, &names, YOUTUBE)),
        "a width kept no current library in the row, or painted past the room"
    );
}

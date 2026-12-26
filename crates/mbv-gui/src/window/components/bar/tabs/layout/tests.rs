//! Unit tests of the tab layout (`gui-library-tab-bar` design, *Layout
//! calculation*). The names are fixed widths, so no font is read. Each case
//! sits at the width where its step just fits, or 1 px below it.

use rstest::rstest;

use super::{NameWidth, TabNames, tab_layout};

/// `count` destinations, each name 60 px wide at both weights. A named tab then
/// takes 98 px, and an icon tab 32 px.
fn libraries(count: usize) -> Vec<NameWidth> {
    vec![
        NameWidth {
            rest: 60.0,
            current: 60.0,
        };
        count
    ]
}

/// Contract (the three layouts, and the first that fits the width): every
/// name at 798 px, only the current name at 797 px, and the "+N" layouts below
/// that, each at its edge. The current tab is the first, so it is never moved.
/// Twelve destinations are needed for the "+N" layouts to show seven tabs:
/// with eight, the current name alone always fits first.
#[rstest]
#[case::every_name_fits(8, 798.0, 8, TabNames::All)]
#[case::only_current_named(8, 797.0, 8, TabNames::Current)]
#[case::seven_tabs_and_more(12, 352.0, 7, TabNames::Current)]
#[case::one_tab_less_below(12, 351.0, 6, TabNames::Current)]
#[case::current_name_cut(8, 120.0, 1, TabNames::CurrentCut(32.0))]
#[case::too_little_room_for_a_name(8, 111.0, 1, TabNames::None)]
#[case::bar_not_measured(8, 0.0, 8, TabNames::None)]
fn each_layout_gives_way_at_its_edge(
    #[case] count: usize,
    #[case] avail: f32,
    #[case] visible: usize,
    #[case] names: TabNames,
) {
    let layout = tab_layout(avail, &libraries(count), Some(0));

    assert_eq!(layout.visible.len(), visible);
    assert_eq!(layout.names, names);
}

/// Contract (the current destination is always in the row): at 318 px only six
/// tabs fit with the "+N" button. The current tab, the eighth, takes the last
/// place, and the tab it displaces moves to the menu in library order.
#[test]
fn the_current_library_takes_the_last_slot() {
    let layout = tab_layout(318.0, &libraries(8), Some(7));

    assert_eq!(layout.visible, vec![0, 1, 2, 3, 4, 7]);
    assert_eq!(layout.hidden, vec![5, 6]);
}

/// Contract (no "+N" menu for a lone destination): with one destination, the
/// menu has nothing to hold, so it does not show. The name is too long to fit,
/// so the icon alone paints.
#[test]
fn a_lone_library_shows_no_menu() {
    let layout = tab_layout(60.0, &libraries(8)[..1], Some(0));

    assert_eq!(layout.visible, vec![0]);
    assert_eq!(layout.hidden, Vec::<usize>::new());
    assert_eq!(layout.names, TabNames::None);
}

/// Contract (a bar with no current destination, such as Home): every tab is
/// an icon, so all of them show before any tab moves to the menu.
#[test]
fn without_a_current_library_every_tab_fits_as_an_icon() {
    let layout = tab_layout(336.0, &libraries(8), None);

    assert_eq!(layout.visible.len(), 8);
    assert_eq!(layout.hidden, Vec::<usize>::new());
}

//! Headless tests of the rail's overflow arithmetic
//! (`add-miniview-navigation-rail` design D4; spec *Overflow stays inside the
//! rail*): the slots a height holds, the window a section, slot and pin count
//! give, and the row one set paints. The functions are pure, so no test opens a
//! window or waits.

use rstest::rstest;

use super::{RailMark, RailRow, RailSection, RailWindow, rail_row, slots, window};

/// The rail's nine sections keyed 0 to 8, with `current` marked on the section
/// of that key.
fn sections(current: Option<usize>) -> Vec<RailSection<usize>> {
    (0..9)
        .map(|key| RailSection {
            key,
            current: current.is_some_and(|shown| shown == key),
        })
        .collect()
}

/// Six pins in the order the user pinned them. The five-pin run of
/// [`window`]`(9, 7, 6)` shows 7, 5, 3, 1 and 0, so the pin marked 2 leads the
/// rotating sections, and 4, 6 and 8 follow it in section order.
fn pins() -> [usize; 6] {
    [7, 5, 3, 1, 0, 2]
}

/// Contract (design D4; spec *Overflow stays inside the rail*): the whole slots
/// of a third of the rail's height, held between 28 and 46 px, fit the rail,
/// and never fewer than two do.
#[rstest]
#[case::a_tall_rail(300.0, 6)]
#[case::a_short_rail(60.0, 2)]
#[case::no_measured_height(0.0, 2)]
fn the_slots_a_height_holds(#[case] height: f32, #[case] expected: usize) {
    assert_eq!(slots(height), expected);
}

/// Contract (design D4; spec *Overflow stays inside the rail*): the pinned
/// sections that fit show, each set holds `N - 1 - P` of the rest, and the rest
/// takes as many sets as that number divides it into, rounded up.
#[rstest]
#[case::everything_fits(9, 9, 3, RailWindow { pinned: 3, per_set: 6, sets: 1 })]
#[case::three_pins_and_seven_slots(9, 7, 3, RailWindow { pinned: 3, per_set: 3, sets: 2 })]
#[case::more_pins_than_room(9, 7, 6, RailWindow { pinned: 5, per_set: 1, sets: 4 })]
#[case::one_other_per_set(9, 5, 3, RailWindow { pinned: 3, per_set: 1, sets: 6 })]
#[case::a_long_rail(20, 7, 3, RailWindow { pinned: 3, per_set: 3, sets: 6 })]
fn the_window_shows_the_pins_that_fit_and_sets_for_the_rest(
    #[case] sections: usize,
    #[case] slots: usize,
    #[case] pins: usize,
    #[case] expected: RailWindow,
) {
    assert_eq!(window(sections, slots, pins), expected);
}

/// Contract (design D4; spec *The rail always has at least two slots*): two
/// slots hold no fixed pin and one section per set, so every section stays
/// reachable through the overflow button.
#[test]
fn two_slots_fix_no_pin_and_rotate_one_section_per_set() {
    assert_eq!(
        window(9, 2, 3),
        RailWindow {
            pinned: 0,
            per_set: 1,
            sets: 9,
        }
    );
}

/// Contract (design D4; spec *Overflow stays inside the rail*): the pins that
/// the shown run has no room for stay pinned and lead the rotating sections, so
/// the first set paints the leftover pin after the run, before the sections.
#[test]
fn pins_that_do_not_fit_lead_the_rotating_sections() {
    let row = rail_row(&sections(None), &pins(), window(9, 7, 6), 0);

    assert_eq!(row.shown, vec![7, 5, 3, 1, 0, 2]);
}

/// Contract (spec *The rail marks the shown section*): when the shown section is
/// in a set that is out of view, the overflow button carries the mark and no
/// section does.
#[test]
fn the_mark_moves_to_the_overflow_button() {
    let row = rail_row(&sections(Some(8)), &pins(), window(9, 7, 6), 0);

    assert_eq!(row.mark, RailMark::Overflow);
}

/// Contract (spec *The window grows*): a set index past the sets that exist
/// paints the last set, so a rail that lost sets after a shrink never shows a
/// set it no longer has.
#[test]
fn an_index_past_the_last_set_shows_the_last_set() {
    assert_eq!(
        rail_row(&sections(None), &pins(), window(9, 7, 6), 99),
        RailRow {
            shown: vec![7, 5, 3, 1, 0, 8],
            pinned: 5,
            set: 3,
            overflow: true,
            mark: RailMark::None,
        }
    );
}

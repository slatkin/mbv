//! Headless tests of the rail's overflow arithmetic
//! (`add-miniview-navigation-rail` design D4; spec *Overflow stays inside the
//! rail*): the slots a height holds, and the window a section, slot and pin
//! count give. The functions are pure, so no test opens a window or waits.

use rstest::rstest;

use super::{RailWindow, slots, window};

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

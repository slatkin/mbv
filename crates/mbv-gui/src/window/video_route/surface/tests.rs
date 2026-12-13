//! The video surface's step (`add-gui-inline-video` design D9, D11): one case
//! per outcome, and each case turns one fact, so a fact that stopped deciding
//! its outcome fails its own case.

use rstest::rstest;

use super::{Facts, Placement, Step, step};

#[rstest]
#[case::unmounted_with_no_subsurface(false, true, Placement::Unmapped, false, Step::Nothing)]
#[case::panel_only_part_shown(true, false, Placement::Current, false, Step::Unmap)]
#[case::mounted_on_no_surface(true, true, Placement::Unmapped, false, Step::Map)]
#[case::new_window_surface(true, true, Placement::Replaced, false, Step::Reparent)]
#[case::unchanged_box(true, true, Placement::Current, false, Step::Desync)]
#[case::resized_box(true, true, Placement::Current, true, Step::Sync)]
fn the_step_is_the_fact_that_names_it(
    #[case] mounted: bool,
    #[case] panel_shown: bool,
    #[case] placement: Placement,
    #[case] resized: bool,
    #[case] expected: Step,
) {
    let facts = Facts {
        mounted,
        panel_shown,
        placement,
        resized,
    };
    assert_eq!(step(facts), expected);
}

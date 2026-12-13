//! The render thread's layout (`add-gui-inline-video` design D9): one case per
//! outcome, because a shown and a hidden surface pace differently and that
//! difference is what keeps an unmapped surface's swaps from waiting for a
//! frame callback it never gets.

use rstest::rstest;

use super::{Extent, Layout, pacing};

#[rstest]
#[case::shown(
    Some(Extent { width: 1280, height: 720 }),
    Layout { buffer: Extent { width: 1280, height: 720 }, interval: 1 }
)]
#[case::hidden(
    None,
    Layout { buffer: Extent { width: 2, height: 2 }, interval: 0 }
)]
fn the_layout_is_what_the_surface_paces_on(
    #[case] shown: Option<Extent>,
    #[case] expected: Layout,
) {
    assert_eq!(pacing(shown), expected);
}

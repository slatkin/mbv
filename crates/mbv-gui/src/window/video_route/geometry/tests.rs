//! The stage box's change (`add-gui-inline-video` design D11): one case per
//! outcome, and each case moves one fact, so a fact that stopped deciding its
//! outcome fails its own case.

use rstest::rstest;

use super::{Change, change};
use crate::window::video_route::{Extent, StageBox};

/// A box at `position` and `size`, with the buffer the scale gives it.
fn stage_at(position: (i32, i32), size: i32) -> StageBox {
    StageBox {
        position,
        logical: Extent {
            width: size,
            height: size,
        },
        buffer: Extent {
            width: size * 2,
            height: size * 2,
        },
    }
}

#[rstest]
#[case::first_box(None, (3, 4), 100, Change::Both)]
#[case::unchanged(Some(((3, 4), 100)), (3, 4), 100, Change::Nothing)]
#[case::moved(Some(((3, 4), 100)), (5, 4), 100, Change::Move)]
#[case::resized(Some(((3, 4), 100)), (3, 4), 120, Change::Resize)]
fn the_change_is_the_fact_that_names_it(
    #[case] last: Option<((i32, i32), i32)>,
    #[case] position: (i32, i32),
    #[case] size: i32,
    #[case] expected: Change,
) {
    let last = last.map(|(position, size)| stage_at(position, size));
    assert_eq!(change(last, stage_at(position, size)), expected);
}

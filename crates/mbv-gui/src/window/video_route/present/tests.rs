//! The batch fold (`add-gui-inline-video` design D11, commit 1e183de70, live
//! test 2026-12-13): a drag sends a size on every redraw, so a batch decides
//! only the size it ends at, and an `End` in it wins over everything in it.

use super::{Command, settle};
use crate::window::video_route::Extent;

/// The `Show` a redraw sends for a square box of `size` pixels.
fn show(size: i32) -> Command {
    Command::Show {
        buffer: Extent {
            width: size,
            height: size,
        },
    }
}

#[test]
fn a_batch_draws_the_last_size_and_end_wins() {
    let shows = settle(show(100), [show(200)].into_iter());
    assert_eq!(
        shows.buffer,
        Some(Extent {
            width: 200,
            height: 200,
        })
    );
    assert!(!shows.wake);
    assert!(!shows.end);

    let ending = settle(Command::Wake, [show(200), Command::End].into_iter());
    assert!(ending.end);
    assert_eq!(ending.buffer, None);
    assert!(!ending.wake);
}

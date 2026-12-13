//! The stage box against the last redraw (`add-gui-inline-video` design D11):
//! whether the box the window just read moved, changed size, or did both, so
//! the redraw moves the subsurface and asks the render thread for a new size
//! exactly when it has to.
//!
//! The decision is [`change`], a pure function of the box each redraw read, so
//! every outcome is testable without a window, a document, or a display.

use super::StageBox;

/// What a redraw does about the box it read (design D11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// The box is where the last redraw found it: the subsurface stays put and
    /// keeps its mode.
    Nothing,
    /// The box moved: the subsurface takes the new position, which is window
    /// surface state and lands with this redraw's present.
    Move,
    /// The box changed size: the render thread takes the new buffer and the
    /// viewport the new destination.
    Resize,
    /// The box is new, or moved and changed size at once: both of the above.
    Both,
}

/// The change from the box the last redraw read to the one this redraw read
/// (design D11). A first box is [`Change::Both`]: the subsurface has to be put
/// at the box and the render thread told its size.
#[must_use]
pub(crate) fn change(last: Option<StageBox>, now: StageBox) -> Change {
    let Some(last) = last else {
        return Change::Both;
    };
    match (last.position != now.position, last.size() != now.size()) {
        (false, false) => Change::Nothing,
        (true, false) => Change::Move,
        (false, true) => Change::Resize,
        (true, true) => Change::Both,
    }
}

#[cfg(test)]
mod tests;

//! SNAPCAST LIST's row heights (design D3 of `gui-component-architecture`): one
//! constant per role the level paints. A group row holds its name line, its
//! stream button, its mute, and its volume slider; a Snapclient row holds one
//! line of the same controls under its group. The screen paints no heading,
//! spacer, or draft field today, so those three keep the Library list's values.

use crate::window::components::list::viewport::RowHeights;

/// A group row's height, in logical pixels: the mockup's group head band.
const GROUP_ROW_HEIGHT: f32 = 56.0;

/// A Snapclient row's height, in logical pixels: one line of controls.
const CLIENT_ROW_HEIGHT: f32 = 44.0;

/// The heights the screen's rows paint at.
pub(super) fn snapcast_heights() -> RowHeights {
    RowHeights {
        root: GROUP_ROW_HEIGHT,
        branch: GROUP_ROW_HEIGHT,
        leaf: CLIENT_ROW_HEIGHT,
        heading: 32.0,
        spacer: 20.0,
        field: 46.0,
    }
}

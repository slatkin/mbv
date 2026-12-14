//! SNAPCAST LIST's row heights (design D3 of `gui-component-architecture`,
//! Snapcast fidelity pass 2026-12-02): one constant per role the level paints.
//! A group head holds its name line, its stream button, its mute, and its
//! volume slider in the mockup's 10/14 band; a speaker row holds one line of
//! the same controls; a section label holds its mono line; and a spacer holds
//! the 14 px gap the mockup puts between two cards and under a section label.
//! A stream row is its group head plus one art line taller.

use crate::window::components::list::viewport::RowHeights;

/// A group head's height, in logical pixels: its 32 px mute button inside the
/// mockup's 10 px vertical padding.
const GROUP_ROW_HEIGHT: f32 = 52.0;

/// A speaker row's height, in logical pixels: one line of controls.
const CLIENT_ROW_HEIGHT: f32 = 44.0;

/// A section label's height, in logical pixels: the mockup's mono line.
const HEADING_ROW_HEIGHT: f32 = 16.0;

/// The gap between two cards, and under a section label, in logical pixels: the
/// mockup's 14 px column gap.
const CARD_GAP: f32 = 14.0;

/// The heights the screen's rows paint at.
pub(super) fn snapcast_heights() -> RowHeights {
    RowHeights {
        root: GROUP_ROW_HEIGHT,
        // The screen paints no collection band; a band heads a group of
        // top-level rows at the height the group's own rows paint.
        collection: GROUP_ROW_HEIGHT,
        branch: GROUP_ROW_HEIGHT,
        leaf: CLIENT_ROW_HEIGHT,
        heading: HEADING_ROW_HEIGHT,
        spacer: CARD_GAP,
        field: 46.0,
    }
}

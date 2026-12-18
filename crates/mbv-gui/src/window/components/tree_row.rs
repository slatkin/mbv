//! The tree row text looks (user request 2026-11-21, 2026-11-24): every tree
//! row in the window — a Playlists playlist or item, a Music album or track, a
//! Shows season or episode, and a top-level tree parent row — paints one of
//! them, and every one of their `Truncate` boxes measures at that look.
//!
//! The look itself is the one type scale (D1 of `gui-ui-refresh`): a row title
//! is a name, so it paints the sans body role and never the mono face. A row box
//! carries the role its title paints, and a leaf row's label sits in a wrapper
//! that carries [`leaf_label_css`], which paints the role its `Truncate` box
//! measures with, so a cut lands where the paint shows it.

use crate::window::tokens::TypeRole;

/// The Library row-title size, in CSS pixels: the size the summary panel's card
/// band still paints at, which its own role moves in task 5.4.
pub const TREE_ROW_FONT_PX: f32 = 14.0;

/// The library leaf row box's font size, in CSS pixels: the size the Queue
/// column's row box still carries, which its own role moves in task 2.4.
pub const LEAF_ROW_FONT_PX: f32 = 13.0;

/// The leaf label's inset, as its `padding` shorthand (user request
/// 2026-11-24): it sits on the label's wrapper, so the row box keeps the tree's
/// indent and the measured box keeps its whole width.
const LEAF_LABEL_PADDING: &str = "2px 6px";

/// The leaf label wrapper's inline style: the label inset and the body role the
/// `Truncate` box inside it inherits and measures with. The inset sits on the
/// wrapper, never on the measuring box: that box's width is the room its text
/// paints in, so padding on it would cut the text 12 px too long and clip the
/// ellipsis. A leaf painter appends its own colour to the box's own style.
#[must_use]
pub fn leaf_label_css() -> String {
    format!(
        "padding: {LEAF_LABEL_PADDING}; {}",
        TypeRole::BodyMedium.css()
    )
}

//! SNAPCAST LIST's card composition (Snapcast fidelity pass 2026-12-02): a
//! group and all its speaker rows are one card, and every stream row shares one
//! card, so the painter builds each card from its rows. A row states its place
//! in its card ([`CardPlace`]) and the painter gives the card's fill, the
//! rounded top on the card's first row, the rounded bottom on its last, and the
//! hairline above every row but the first.
//!
//! The card is painted, never nested: the rows stay LIST BASE rows, so the pick,
//! the marks, the hover, the row menu, and the drag keep working over them. The
//! 14 px gap between two cards is the base's own spacer row
//! (`SnapcastRowData::Gap`), never a margin.

/// The card's corner radius, in logical pixels, as the mockup's `.grp` rounds.
pub(super) const CARD_RADIUS_PX: f32 = 8.0;

/// The card fill's token: the mockup's `#2d353b`.
pub(super) const CARD_FILL: &str = "var(--canvas-library-panel)";

/// The selected group head's fill and rail: the mockup raises the card's head
/// while the pick rests anywhere in its group.
pub(super) const PICKED_HEAD_FILL: &str = "var(--canvas-library-raise)";
pub(super) const PICKED_HEAD_RAIL: &str = "var(--canvas-accent)";

/// The resting group head's rail, and the picked speaker row's fill.
pub(super) const RESTING_HEAD_RAIL: &str = "var(--canvas-tree-rail-muted)";
pub(super) const PICKED_ROW_FILL: &str = "var(--canvas-selected)";

/// A row's place in the card it shares with its neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardPlace {
    /// The card's first row of several: its top corners round.
    Top,
    /// A row between the card's two ends.
    Middle,
    /// The card's last row of several: its bottom corners round.
    Bottom,
    /// The card's only row: both ends round, and the row paints alone.
    Only,
}

impl CardPlace {
    /// The place of the row at `index` in a card of `len` rows.
    pub(super) fn of(index: usize, len: usize) -> Self {
        if len <= 1 {
            Self::Only
        } else if index == 0 {
            Self::Top
        } else if index + 1 == len {
            Self::Bottom
        } else {
            Self::Middle
        }
    }

    /// Whether the row rounds the card's top corners.
    fn rounds_top(self) -> bool {
        matches!(self, Self::Top | Self::Only)
    }

    /// Whether the row rounds the card's bottom corners.
    fn rounds_bottom(self) -> bool {
        matches!(self, Self::Bottom | Self::Only)
    }

    /// The painted structure's word for this place.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Middle => "middle",
            Self::Bottom => "bottom",
            Self::Only => "only",
        }
    }

    /// One card row's box: the card's fill, the corners the place rounds, and
    /// the hairline above every row but the card's first. The caller adds the
    /// row's own layout, which is why this is a fragment.
    pub(super) fn box_style(self, fill: &str) -> String {
        let radius = CARD_RADIUS_PX;
        let corners = match (self.rounds_top(), self.rounds_bottom()) {
            (true, true) => format!("{radius}px"),
            (true, false) => format!("{radius}px {radius}px 0 0"),
            (false, true) => format!("0 0 {radius}px {radius}px"),
            (false, false) => "0".to_owned(),
        };
        let edge = if self.rounds_top() {
            String::new()
        } else {
            "border-top: 1px solid var(--canvas-list-hairline);".to_owned()
        };
        format!("border-radius: {corners}; background: {fill}; {edge}")
    }
}

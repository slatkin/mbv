//! The list drag's resolution (design D5, D6): the plain facts a drag resolves
//! its pointer against — a target's visible box and the boxes of every row it
//! paints — and the pure functions that turn a pointer into the position a drop
//! would land at and into whether that position changes the order.
//!
//! Nothing here reads a signal, holds a drag, or paints. The session owns that,
//! and every rule over a point lives in this file so a test can state it once.
//! The row table covers every row of a list, not only the mounted ones, so the
//! position never depends on which rows a scroll has mounted.

use std::sync::Arc;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiRowAnchor;
use crate::window::components::gesture::DragPoint;
use crate::window::components::list::ListRow;
use crate::window::components::list::ListSink;
use crate::window::components::list::viewport::heights::RowHeights;

/// The distance, in logical pixels, by which a candidate position must be
/// nearer the pointer than the shown one before the position moves (design D5).
/// A pointer that rests on or near a boundary keeps one steady position.
const DROP_HYSTERESIS_PX: f32 = 6.0;

/// The drop a target takes (design D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropKind {
    /// The pointer names a position between two rows: the Queue's list.
    Between,
    /// The pointer names one row, and the group it stands for: the Snapcast
    /// screen's rows.
    Onto,
}

/// Which drags a target takes (design D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAccepts {
    /// A row's `Enqueue` drag from another list, and the list's own `Reorder`
    /// drag: the Queue.
    EnqueueAndSelf,
    /// Only the list's own drag: the Snapcast screen.
    SelfOnly,
}

/// One row's box in a list's painted content (design D3, D4): its key, its top
/// edge, and its height, so a pointer's content y resolves to a row without
/// reading the DOM again, and the key a drop on the row names.
#[derive(Debug, Clone)]
pub struct RowBox {
    /// The row's stable key: the key a position between rows lands beside.
    pub key: GuiRowKey,
    /// The row's top edge, in the list content's y.
    pub top: f32,
    /// The row's painted height, in logical pixels.
    pub height: f32,
    /// The key a drop on this row names (design D4): the row's own key on a
    /// `Between` target, the key of the group the row belongs to on an `Onto`
    /// target, and `None` on a row that takes no drop — a stream, a heading.
    pub drop_key: Option<GuiRowKey>,
}

impl RowBox {
    /// One row's box, its top edge at `top` and `height` tall, naming
    /// `drop_key` for a drop on the row.
    #[must_use]
    pub fn new(key: GuiRowKey, top: f32, height: f32, drop_key: Option<GuiRowKey>) -> Self {
        Self {
            key,
            top,
            height,
            drop_key,
        }
    }

    /// The row's bottom edge, in the list content's y.
    #[must_use]
    fn bottom(&self) -> f32 {
        self.top + self.height
    }

    /// Whether a content y lies on this row: from its top edge up to but not
    /// including its bottom edge.
    #[must_use]
    fn holds(&self, content_y: f32) -> bool {
        content_y >= self.top && content_y < self.bottom()
    }
}

/// Every row's box, in paint order: the table one drag resolves its pointer
/// against. A list builds it once per paint and every row's press shares it.
pub type RowBoxes = Arc<[RowBox]>;

/// A list's painted content height (design D9): the last row's bottom edge, and
/// `0` while the list paints no row. An autoscroll clamps its offset to this
/// height less the viewport's.
#[must_use]
pub(in crate::window::components) fn content_height(boxes: &[RowBox]) -> f32 {
    boxes.last().map_or(0.0, RowBox::bottom)
}

/// Every row's box, in paint order, for a list whose rows drag (design D3, D4):
/// the level's keys through its sink, and the level's heights, laid out from the
/// list's first row. Every row names its own key as its drop key, which is the
/// table a `Between` target resolves against; an `Onto` target's table names
/// the group each row stands for.
#[must_use]
pub fn row_boxes<Key: Clone + 'static, Extra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    sink: &ListSink<Key>,
) -> RowBoxes {
    let mut top = 0.0;
    let mut boxes = Vec::with_capacity(rows.len());
    for row in rows {
        let height = heights.of(row);
        let key = sink.row_key(row.key.clone());
        boxes.push(RowBox::new(key.clone(), top, height, Some(key)));
        top += height;
    }
    boxes.into()
}

/// The list's visible box in the window's client pixels (design D4): the
/// scroller's left, top, width, and height, measured by the shell. A motion
/// outside it names no target, and a drag that leaves every target's box shows
/// no position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListBox {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl ListBox {
    /// The box the shell measured for the scroller.
    #[must_use]
    pub fn new(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Whether `at` lies inside the box. A box the shell has not measured yet
    /// holds no point: an unmeasured list is no target, so a drag before the
    /// first measure shows no position and a release there cancels, and no
    /// list can claim a pointer over another panel.
    #[must_use]
    pub fn contains(&self, at: DragPoint) -> bool {
        if self.width <= 0.0 || self.height <= 0.0 {
            return false;
        }
        at.x >= self.left
            && at.x <= self.left + self.width
            && at.y >= self.top
            && at.y <= self.top + self.height
    }

    /// The content y a window point names, from the list's scroll offset.
    #[must_use]
    pub fn content_y(&self, at: DragPoint, scroll_top: f32) -> f32 {
        at.y - self.top + scroll_top
    }

    /// The point a press at `at` grabs the row whose top edge is `row_top` in
    /// the list's content (design D3, D8): the press relative to that row's
    /// top-left corner, so the preview keeps the offset the user grabbed the row
    /// at. The box and the offset name the row's place; no DOM read is needed.
    #[must_use]
    pub fn grab_of(&self, at: DragPoint, row_top: f32, scroll_top: f32) -> DragPoint {
        DragPoint {
            x: at.x - self.left,
            y: at.y - (self.top + row_top - scroll_top),
        }
    }

    /// The box's left edge, in the window's client pixels: the list content's
    /// own x starts here, so an overlay the list paints converts a pointer's x
    /// from it.
    #[must_use]
    pub fn left(&self) -> f32 {
        self.left
    }

    /// The box's top edge, in the window's client pixels: where the list's
    /// visible rows start (design D9).
    #[must_use]
    pub(super) fn top(&self) -> f32 {
        self.top
    }

    /// The box's height, in the window's client pixels: the viewport an
    /// autoscroll's edge band and its range read (design D9).
    #[must_use]
    pub(super) fn height(&self) -> f32 {
        self.height
    }
}

impl Default for ListBox {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }
}

/// The position a pointer at `content_y` names on a `Between` target (design
/// D5), as the anchor a drop there sends: the nearest row edge, held at
/// `current` until another edge is nearer by more than `DROP_HYSTERESIS_PX`.
///
/// The edges are the row tops `b0..b(n-1)` and the last row's bottom `bn`. An
/// empty list has one position, `GuiRowAnchor::End`. A point below the last row
/// resolves to `bn`, which is the last row's `After`.
#[must_use]
pub(super) fn between(
    boxes: &[RowBox],
    current: Option<&GuiRowAnchor>,
    content_y: f32,
) -> GuiRowAnchor {
    let candidate = nearest_edge(boxes, content_y);
    let held = current
        .and_then(|anchor| edge_of(boxes, anchor))
        .filter(|held| !moved_past(boxes, *held, candidate, content_y));
    edge_anchor(boxes, held.unwrap_or(candidate))
}

/// The key a drop on the row under `content_y` names (design D5): the row's
/// drop key, and nothing for a point past the rows or on a row that takes no
/// drop. Rows are discrete, so no hysteresis applies.
#[must_use]
pub(super) fn onto(boxes: &[RowBox], content_y: f32) -> Option<GuiRowKey> {
    boxes
        .iter()
        .find(|row| row.holds(content_y))
        .and_then(|row| row.drop_key.clone())
}

/// Whether a reorder that carries `carried` leaves this table's order unchanged
/// at `anchor` (design D6). The carried rows' positions either form one
/// contiguous run `[s, e]` — and then every position from `bs` to `b(e+1)`
/// gathers them back where they were, so it changes nothing — or they do not,
/// and then no position is a no-op, because every drop gathers them.
#[must_use]
pub(super) fn is_no_op(boxes: &[RowBox], carried: &[GuiRowKey], anchor: &GuiRowAnchor) -> bool {
    let Some(edge) = edge_of(boxes, anchor) else {
        return false;
    };
    carried_run(boxes, carried).is_some_and(|(first, last)| edge >= first && edge <= last + 1)
}

/// The edge nearest `content_y` (design D5), as an index into the edges
/// `b0..bn`: the lower edge of two the point is equally near, and the table's
/// length below its last row. An empty table has the one edge `b0`.
fn nearest_edge(boxes: &[RowBox], content_y: f32) -> usize {
    let mut nearest = boxes.len();
    let mut nearest_gap = edge_gap(boxes, nearest, content_y);
    for edge in 0..boxes.len() {
        let gap = edge_gap(boxes, edge, content_y);
        if gap < nearest_gap {
            nearest = edge;
            nearest_gap = gap;
        }
    }
    nearest
}

/// The distance from `content_y` to one edge.
fn edge_gap(boxes: &[RowBox], edge: usize, content_y: f32) -> f32 {
    let top = match boxes.get(edge) {
        Some(row) => row.top,
        None => boxes.last().map_or(content_y, RowBox::bottom),
    };
    (content_y - top).abs()
}

/// The edge an anchor names in this table (design D5): the top of the row it
/// lands before, the edge below the row it lands after, and the table's length
/// for the list's end. An `Onto` anchor names no edge of a `Between` table.
fn edge_of(boxes: &[RowBox], anchor: &GuiRowAnchor) -> Option<usize> {
    match anchor {
        GuiRowAnchor::Before(key) => boxes.iter().position(|row| &row.key == key),
        GuiRowAnchor::After(key) => boxes
            .iter()
            .position(|row| &row.key == key)
            .map(|index| index + 1),
        GuiRowAnchor::End => Some(boxes.len()),
        GuiRowAnchor::Onto(..) => None,
    }
}

/// The anchor an edge names in this table (design D5): the row it sits above,
/// the last row's end for `bn`, and the end of an empty list.
fn edge_anchor(boxes: &[RowBox], edge: usize) -> GuiRowAnchor {
    let Some(row) = boxes.get(edge) else {
        return match boxes.last() {
            Some(last) => GuiRowAnchor::After(last.key.clone()),
            None => GuiRowAnchor::End,
        };
    };
    GuiRowAnchor::Before(row.key.clone())
}

/// Whether a candidate edge has come near enough to the pointer to replace the
/// held one (design D5): it must gain more than `DROP_HYSTERESIS_PX` on it.
fn moved_past(boxes: &[RowBox], held: usize, candidate: usize, content_y: f32) -> bool {
    edge_gap(boxes, held, content_y) - edge_gap(boxes, candidate, content_y) > DROP_HYSTERESIS_PX
}

/// The first and last index the carried rows occupy, `None` unless they are one
/// contiguous run of the table (design D6).
fn carried_run(boxes: &[RowBox], carried: &[GuiRowKey]) -> Option<(usize, usize)> {
    let mut run: Option<(usize, usize)> = None;
    for (index, row) in boxes.iter().enumerate() {
        if !carried.contains(&row.key) {
            continue;
        }
        run = match run {
            None => Some((index, index)),
            Some((first, last)) if last + 1 == index => Some((first, index)),
            Some(_) => return None,
        };
    }
    run
}

#[cfg(test)]
mod tests;

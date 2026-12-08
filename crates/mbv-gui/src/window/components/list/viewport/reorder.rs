//! LIST BASE's drag reorder (design D3, D9): the one drag gesture over a list's
//! row boxes. A row press arms the gesture at the press's
//! point; the first motion past the threshold starts the drag; every motion
//! after that resolves the pointer against the list's row boxes and paints the
//! insertion line and the ghost card the drop would leave; the release sends the
//! drop as `GuiListAct::Reorder` with the dragged row's key and the row the drop
//! lands before or after; a cancel leaves the drag with no effect.
//!
//! The base owns the mechanic (design D3): the row boxes come from the level's
//! heights and row keys, the ghost paints through the base's row host, and the
//! look is the level's `--list-row-insertion`, `--list-row-ghost`, and
//! `--list-row-ghost-shadow` token values (design D10). The QUEUE level turns
//! the drop into the move request it sends today.
//!
//! The pointer's y resolves against the list's content: the scroller's box the
//! shell measures and the offset the level's scroll store holds at that motion
//! turn the window point into a content point, and the row boxes turn that into
//! the anchor row and its side. A point past either end of the rows anchors on
//! the end row, so a drop inside the list but past its rows still lands
//! somewhere sensible. A motion outside the scroller's box keeps the insertion
//! point the drag last showed (design D4), so a release outside the window
//! drops there.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::{GuiListAct, GuiRowAnchor};
use crate::window::components::gesture::{DragGesture, DragHandlers, DragPoint};
use crate::window::components::list::host::{RowHost, SubtreeFacts};
use crate::window::components::list::private::RowPainter;
use crate::window::components::list::sink::RowSender;
use crate::window::components::list::viewport::heights::RowHeights;
use crate::window::components::list::viewport::scroll::ListScroll;
use crate::window::components::list::{ListRow, ListSink, RowState, role_takes_press};

/// The ghost card's corner radius, in logical pixels: the Queue's drag ghost.
const GHOST_RADIUS_PX: f32 = 6.0;

/// The ghost card's rotation, which the Queue's drag ghost paints today.
const GHOST_ROTATION: &str = "-1deg";

/// The insertion line's height, in logical pixels.
const INSERTION_HEIGHT_PX: f32 = 2.0;

/// The insertion line's corner radius, in logical pixels.
const INSERTION_RADIUS_PX: f32 = 1.0;

/// The insertion line's inset from the row's edges, in logical pixels.
const INSERTION_INSET_PX: f32 = 8.0;

/// One row's box in the list's painted content (design D3): its key, its top
/// edge, and its height, so a pointer's content y resolves to a row without
/// reading the DOM again.
#[derive(Debug, Clone)]
pub(super) struct RowBox {
    key: GuiRowKey,
    top: f32,
    height: f32,
}

/// Every row's box, in paint order: the table one drag resolves its drop
/// against. The list builds it once per paint and every row's press shares it.
pub(super) type RowBoxes = Arc<[RowBox]>;

/// The list's visible box in the window's client pixels (design D4): the
/// scroller's left, top, width, and height, measured by the shell. A motion
/// outside it keeps the insertion point the drag last showed, and a release
/// outside it drops at that point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ListBox {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl ListBox {
    /// The box the shell measured for the scroller.
    pub(super) fn new(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Whether `at` lies inside the box. A box the shell has not measured yet
    /// holds every point, so a drag before the first measure resolves as it
    /// did without the box.
    fn contains(&self, at: DragPoint) -> bool {
        if self.width <= 0.0 || self.height <= 0.0 {
            return true;
        }
        at.x >= self.left
            && at.x <= self.left + self.width
            && at.y >= self.top
            && at.y <= self.top + self.height
    }

    /// The content y a window point names, from the list's scroll offset.
    fn content_y(&self, at: DragPoint, scroll_top: f32) -> f32 {
        at.y - self.top + scroll_top
    }
}

impl Default for ListBox {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }
}

/// Which side of the anchor row the drop lands on (design D9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowSide {
    /// The dragged row lands above the anchor row.
    Before,
    /// The dragged row lands below the anchor row.
    After,
}

/// Where one drag's drop lands (design D9): the anchor row and its side.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RowDrop {
    key: GuiRowKey,
    side: RowSide,
}

impl RowDrop {
    /// The drop as the neutral intent's anchor.
    fn anchor(&self) -> GuiRowAnchor {
        match self.side {
            RowSide::Before => GuiRowAnchor::Before(self.key.clone()),
            RowSide::After => GuiRowAnchor::After(self.key.clone()),
        }
    }

    /// The act a drop of `dragged` sends (design D9): the dragged row alone and
    /// this drop's anchor, so a reorder names rows and never positions.
    fn act(&self, dragged: &GuiRowKey) -> GuiListAct {
        GuiListAct::Reorder(vec![dragged.clone()], self.anchor())
    }
}

/// The drag a reorderable list paints (design D9): the row the drag carries and
/// the drop it would make, `None` while the pointer names no row.
#[derive(Debug, Clone)]
pub(super) struct ReorderMarker<Extra> {
    /// The dragged row, which the ghost card paints.
    row: ListRow<GuiRowKey, Extra>,
    /// The drop the pointer's last position resolved, `None` before the first
    /// motion past the threshold.
    drop: Option<RowDrop>,
}

/// Every row's box, in paint order, for a list that reorders (design D3, D9):
/// the level's keys through its sink, and the level's heights, laid out from
/// the list's first row. Building these is the one declaration of a
/// reordering list — the row build passes its sink to `use_list_rows`.
pub(super) fn row_boxes<Key: Clone + 'static, Extra>(
    rows: &[ListRow<Key, Extra>],
    heights: RowHeights,
    sink: &ListSink<Key>,
) -> RowBoxes {
    let mut top = 0.0;
    let mut boxes = Vec::with_capacity(rows.len());
    for row in rows {
        let height = heights.of(row);
        boxes.push(RowBox {
            key: sink.row_key(row.key.clone()),
            top,
            height,
        });
        top += height;
    }
    boxes.into()
}

/// The drop a pointer at `content_y` makes against the row boxes (design D9):
/// the row under the point, split at its middle, and the first and last rows for
/// a point past either end of the list.
fn drop_at(boxes: &[RowBox], content_y: f32) -> Option<RowDrop> {
    let first = boxes.first()?;
    if content_y < first.top {
        return Some(RowDrop {
            key: first.key.clone(),
            side: RowSide::Before,
        });
    }
    let row = boxes
        .iter()
        .rev()
        .find(|row| row.top <= content_y)
        .unwrap_or(first);
    let side = if content_y < row.top + row.height / 2.0 {
        RowSide::Before
    } else {
        RowSide::After
    };
    Some(RowDrop {
        key: row.key.clone(),
        side,
    })
}

/// One row's reorder press (design D9): the list's drag table, the row the press
/// carries, and the facts the pointer's y resolves against. The shell builds one
/// per painted row of a reorderable list, and the row's press arms the window's
/// one gesture with it.
#[derive(Clone)]
pub(super) struct ReorderPress<Extra> {
    /// The window's one drag gesture.
    gesture: DragGesture,
    /// The drag the list paints, which every motion, the drop, and a cancel
    /// write.
    marker: Signal<Option<ReorderMarker<Extra>>>,
    /// Every row's box, shared by every row's press.
    boxes: RowBoxes,
    /// The scroller's box in the window's client pixels, measured with the
    /// viewport height: a motion outside it keeps the last insertion point.
    viewport: Signal<ListBox>,
    /// The list's scroll store, read at every motion and at the drop so a wheel
    /// during the drag moves the content under the pointer.
    store: Signal<ListScroll>,
    /// Where the drop goes.
    sender: RowSender,
    /// The row this press carries: the key the drop names and the row the ghost
    /// paints.
    row: ListRow<GuiRowKey, Extra>,
}

impl<Extra: Clone + 'static> ReorderPress<Extra> {
    /// Arm the window's drag for this row at the press (design D9). Only the
    /// primary button drags, as the panel divider's press rules; motion past the
    /// threshold starts the drag, so a press that does not move stays a click and
    /// the row's own press act runs.
    pub(super) fn arm(&self, press: &PointerEvent) {
        if !matches!(
            press.data.trigger_button(),
            Some(dioxus_html::input_data::MouseButton::Primary)
        ) {
            return;
        }
        let point = press.data.client_coordinates();
        let origin = DragPoint::from_client(point.x, point.y);
        let mut gesture = self.gesture;
        gesture.arm(origin, self.handlers());
    }

    /// The handlers the armed drag reports to (design D9): the motion that
    /// paints the drop, the release that sends it, and the cancel that clears it.
    /// Each holds owned copies of the facts, so the drag outlives this paint.
    fn handlers(&self) -> DragHandlers {
        let boxes = Arc::clone(&self.boxes);
        let viewport = self.viewport;
        let store = self.store;
        let dragged = self.row.clone();
        let mut moved = self.marker;
        let on_move = Callback::new(move |at: DragPoint| {
            // A motion outside the list keeps the insertion point the drag last
            // showed (design D4): a release outside the window drops there.
            if !viewport.peek().contains(at) {
                return;
            }
            let drop = resolve(&boxes, viewport, store, at);
            moved.set(Some(ReorderMarker {
                row: dragged.clone(),
                drop,
            }));
        });
        let boxes = Arc::clone(&self.boxes);
        let viewport = self.viewport;
        let dragged = self.row.key.clone();
        let sender = self.sender.clone();
        let mut dropped = self.marker;
        let on_drop = Callback::new(move |at: DragPoint| {
            let shown = dropped
                .peek()
                .as_ref()
                .and_then(|marker| marker.drop.clone());
            dropped.set(None);
            // A release outside the list drops at the last insertion point the
            // drag showed; a release inside it resolves at the release.
            let drop = if viewport.peek().contains(at) {
                resolve(&boxes, viewport, store, at)
            } else {
                shown
            };
            if let Some(drop) = drop {
                sender.send(drop.act(&dragged));
            }
        });
        let mut cancelled = self.marker;
        let on_cancel = Callback::new(move |()| cancelled.set(None));
        DragHandlers::new(on_move, on_drop, on_cancel)
    }
}

/// One list paint's drag reorder (design D3, D9): the window's one drag
/// gesture, the drag the list paints in its marker, and the scroller's top
/// edge. The shell holds one and asks it for each painted row's parts.
#[derive(Clone, Copy)]
pub(super) struct ReorderCapability<Extra> {
    /// The window's one drag gesture, `None` in a tree without the root that
    /// provides it (a headless test paints no drag).
    gesture: Option<DragGesture>,
    /// The drag the list paints, which every motion, the drop, and a cancel
    /// write.
    marker: Signal<Option<ReorderMarker<Extra>>>,
    /// The scroller's box in the window's client pixels, measured with the
    /// viewport height.
    viewport: Signal<ListBox>,
    /// The list's scroll store, which the drag reads live: a wheel during the
    /// drag moves the offset the pointer's window point resolves against.
    store: Signal<ListScroll>,
}

/// One painted row's drag parts (design D9): the press that arms the window's
/// drag for the row, and the insertion line and ghost card the drop anchors on
/// it. Both are absent while no drag names the row.
pub(super) struct RowDrag<Extra> {
    /// The press the row arms the window's drag with.
    pub(super) press: Option<ReorderPress<Extra>>,
    /// The parts the drop paints when it anchors on the row.
    pub(super) art: Option<Element>,
}

impl<Extra: RowPainter> ReorderCapability<Extra> {
    /// The capability of one list paint: its marker, its measured top edge, the
    /// scroll store the drag resolves the pointer against, and the window's drag
    /// gesture when the tree provides one.
    pub(super) fn new(
        marker: Signal<Option<ReorderMarker<Extra>>>,
        viewport: Signal<ListBox>,
        store: Signal<ListScroll>,
    ) -> Self {
        Self {
            gesture: try_consume_context::<DragGesture>(),
            marker,
            viewport,
            store,
        }
    }

    /// The drag the list paints now, for the rows to anchor their parts on.
    pub(super) fn drag(&self) -> Option<ReorderMarker<Extra>> {
        self.marker.read().clone()
    }

    /// One painted row's drag parts (design D9): the press the row arms the
    /// window's drag with, and the parts the drop paints when it anchors here.
    /// A list whose row build left its sink out holds no row boxes, so every
    /// row paints nothing.
    pub(super) fn row(
        &self,
        boxes: Option<&RowBoxes>,
        drag: Option<&ReorderMarker<Extra>>,
        sender: &RowSender,
        row: &ListRow<GuiRowKey, Extra>,
        height: f32,
    ) -> RowDrag<Extra> {
        let (Some(boxes), Some(gesture)) = (boxes, self.gesture) else {
            return RowDrag {
                press: None,
                art: None,
            };
        };
        let press = role_takes_press(row.role).then(|| ReorderPress {
            gesture,
            marker: self.marker,
            boxes: Arc::clone(boxes),
            viewport: self.viewport,
            store: self.store,
            sender: sender.clone(),
            row: row.clone(),
        });
        RowDrag {
            press,
            art: reorder_art(drag, &row.key, height, sender),
        }
    }
}

/// Resolve a window point against every row's box (design D9): the scroller's
/// box and the offset the list's scroll store holds right now make the
/// pointer's content y.
fn resolve(
    boxes: &[RowBox],
    viewport: Signal<ListBox>,
    store: Signal<ListScroll>,
    at: DragPoint,
) -> Option<RowDrop> {
    let scroll_top = store.peek().scroll_top;
    drop_at(boxes, viewport.peek().content_y(at, scroll_top))
}

/// The drag's painted parts, inside the anchored row's box (design D9): the
/// insertion line at the row's top or bottom edge, and the ghost card at the
/// line. `None` while no drag runs or the drop anchors on another row.
pub(super) fn reorder_art<Extra: RowPainter>(
    marker: Option<&ReorderMarker<Extra>>,
    anchor: &GuiRowKey,
    height: f32,
    sender: &RowSender,
) -> Option<Element> {
    let marker = marker?;
    let drop = marker.drop.as_ref().filter(|drop| &drop.key == anchor)?;
    let (line_top, side) = match drop.side {
        RowSide::Before => (0.0, "before"),
        RowSide::After => (height, "after"),
    };
    let line_style = format!(
        "height: {INSERTION_HEIGHT_PX}px; top: {line_top}px; margin: 0 {INSERTION_INSET_PX}px; border-radius: {INSERTION_RADIUS_PX}px; background: var(--list-row-insertion);"
    );
    let ghost_style = format!(
        "height: {height}px; top: {line_top}px; background: var(--list-row-ghost); border-radius: {GHOST_RADIUS_PX}px; box-shadow: var(--list-row-ghost-shadow); transform: rotate({GHOST_ROTATION});"
    );
    let row = marker.row.clone();
    let ghost_sender = sender.clone();
    Some(rsx! {
        span {
            class: "pointer-events-none absolute right-0 left-0 z-10",
            style: "{line_style}",
            "data-insertion": "{side}",
        }
        div {
            class: "pointer-events-none absolute right-0 left-0 z-20 overflow-hidden",
            style: "{ghost_style}",
            "data-ghost": "",
            RowHost::<Extra> {
                row,
                state: RowState::default(),
                subtree: SubtreeFacts { tail: true, shows_children: false },
                height,
                sender: ghost_sender,
                ghost: true,
            }
        }
    })
}

#[cfg(test)]
mod tests;

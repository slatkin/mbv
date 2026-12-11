//! LIST BASE's drag box: the third standard multi-select gesture.
//!
//! A drag anywhere in the list draws a box — from a row, from the empty space
//! below the last row, or from the padding around it — except where the press is
//! a row move's: a press on a row the list already holds in its selection (its
//! pick, or one of the core's marks) moves that row, so the box leaves it alone
//! and a list with a picked row still drags it to the Queue. Every row the box
//! crosses becomes one of the list's marks when the pointer is released
//! ([`GuiListAct::SetMarks`](crate::bridge::intent::GuiListAct)), and the marks
//! are the core's, so the rows paint the marked fill from the section the core
//! sends.
//!
//! The box's two points are the window's client pixels, the unit every pointer
//! event carries. The row table ([`RowBox`]) is the list's content, where row
//! tops start at the first row and grow with the scroll offset, so the two
//! conversions below are the only ones this module owns — and they are the same
//! two a row press and a drop already make.
//!
//! The gesture itself is the window's one [`DragGesture`]: a press arms it, the
//! motion that crosses the threshold starts it, and the release ends it. So the
//! box shares the threshold, the Esc cancel, the lost-capture cancel, and the
//! click hold-back a row drag has — a box drag's release never reaches a row as
//! a press.
//!
//! The press captures nothing: a press on a row is still that row's own click,
//! which is where its pick, its Ctrl toggle, and its Shift range come from, and
//! a capture retargets the click to the scroller, so the row would never send
//! it. The box captures the pointer at the motion that crosses the threshold
//! instead, as the root's list drag does, and the box's two stores are the list
//! scope's own ([`use_box_state`]): a store built in the render would be a fresh
//! signal every paint, and the press's write would be gone by the motion that
//! reads it.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;
use crate::window::components::gesture::{DragGesture, DragHandlers, DragPoint};
use crate::window::components::list::RowSender;
use crate::window::components::list_drag::resolve::{ListBox, RowBox, RowBoxes};
use crate::window::input::primary_pointer;

use super::scroll::ListScroll;

/// One drag box under way: the press point and the pointer's point, in the
/// window's client pixels, and whether the press landed on a row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BoxDrag {
    /// The point the press landed on.
    origin: DragPoint,
    /// The pointer's point now.
    current: DragPoint,
    /// Whether the press landed on a row rather than on the list's empty space.
    /// A press that never moves is a click: on the empty space it clears the
    /// marks, and on a row it is the row's own press, which sends itself — a
    /// Shift press's range — and must not find its anchor cleared first.
    on_row: bool,
}

impl BoxDrag {
    /// A box that starts at `origin`, on a row when `on_row`, and has not moved
    /// yet.
    pub(super) fn new(origin: DragPoint, on_row: bool) -> Self {
        Self {
            origin,
            current: origin,
            on_row,
        }
    }

    /// The box with the pointer at `at`.
    pub(super) fn moved_to(self, at: DragPoint) -> Self {
        Self {
            current: at,
            ..self
        }
    }

    /// The box's painted rectangle, in the list content's own coordinates: the
    /// two corners converted from the window's client pixels, so the box scrolls
    /// and clips with the rows it crosses.
    pub(super) fn rect(self, viewport: &ListBox, scroll_top: f32) -> BoxRect {
        let left = self.origin.x.min(self.current.x) - viewport.left();
        let right = self.origin.x.max(self.current.x) - viewport.left();
        let top = viewport
            .content_y(self.origin, scroll_top)
            .min(viewport.content_y(self.current, scroll_top));
        let bottom = viewport
            .content_y(self.origin, scroll_top)
            .max(viewport.content_y(self.current, scroll_top));
        BoxRect {
            left,
            top,
            width: right - left,
            height: bottom - top,
        }
    }

    /// The rows the box crosses, in paint order: every row whose box the box
    /// touches. A list's rows are one screen column wide, so the box's vertical
    /// span decides; a Thumbnails grid's tiles are rows too, so a box over one
    /// grid row takes that row's tiles.
    pub(super) fn rows(
        self,
        viewport: &ListBox,
        scroll_top: f32,
        boxes: &[RowBox],
    ) -> Vec<GuiRowKey> {
        let rect = self.rect(viewport, scroll_top);
        boxes
            .iter()
            .filter(|row| row.top < rect.top + rect.height && row.top + row.height > rect.top)
            .map(|row| row.key.clone())
            .collect()
    }
}

/// The box's painted rectangle, in the list content's coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BoxRect {
    /// The box's left edge.
    left: f32,
    /// The box's top edge.
    top: f32,
    /// The box's width.
    width: f32,
    /// The box's height.
    height: f32,
}

impl BoxRect {
    /// The box's inline style: the one absolutely positioned element the list
    /// paints for it, in the content's own coordinates. The stylesheet's
    /// `[data-list-box]` rule owns the edge and the tint; this carries geometry
    /// only.
    pub(super) fn style(self) -> String {
        format!(
            "position: absolute; left: {:.1}px; top: {:.1}px; width: {:.1}px; height: {:.1}px; z-index: 1;",
            self.left, self.top, self.width, self.height
        )
    }
}

/// The row whose box holds `at`, if any: the row a press names, whose place in
/// the list's selection decides whether that press moves it or draws the box.
pub(super) fn row_at<'a>(
    at: DragPoint,
    viewport: &ListBox,
    scroll_top: f32,
    boxes: &'a [RowBox],
) -> Option<&'a RowBox> {
    if !viewport.contains(at) {
        return None;
    }
    let content_y = viewport.content_y(at, scroll_top);
    boxes
        .iter()
        .find(|row| content_y >= row.top && content_y < row.top + row.height)
}

/// What one list viewport's box drag reads: the rows it hit-tests, the list's
/// measured box and scroll offset, the rows the list already holds in its
/// selection, the window's one gesture, the scroller's mounted handle the
/// crossing motion captures, and where the rows go.
#[derive(Clone)]
pub(super) struct BoxFacts {
    /// Every row's box, the table the box hit-tests; `None` on a list whose row
    /// build passed no sink, and such a list arms no box.
    pub(super) boxes: Option<RowBoxes>,
    /// The rows a press moves instead of boxing: the list's pick and the core's
    /// marks. A press on one of them is that row's move, and draws no box.
    pub(super) movable: Arc<[GuiRowKey]>,
    /// The list's measured box, in the window's client pixels.
    pub(super) viewport: Signal<ListBox>,
    /// The list's scroll store, which a press and a release read live.
    pub(super) store: Signal<ListScroll>,
    /// The window's one drag, `None` in a tree that provides none.
    pub(super) gesture: Option<DragGesture>,
    /// The scroller's mounted handle, which the crossing motion captures.
    pub(super) mounted: Signal<Option<Event<MountedData>>>,
    /// Where the rows a box crossed go: the list's own sender, which stamps the
    /// list into the `SetMarks` act.
    pub(super) sender: RowSender,
}

/// The box's handlers for one list viewport, and the signal its painted
/// rectangle comes from.
pub(super) struct BoxGesture {
    /// The press that arms the box: on the list's empty space, or on a row with
    /// Shift held.
    pub(super) down: Callback<PointerEvent>,
    /// The motion that grows the armed box.
    pub(super) motion: Callback<PointerEvent>,
    /// The release that sends the rows the box crossed.
    pub(super) up: Callback<PointerEvent>,
    /// The lost capture, or a cancelled pointer, that drops the box with no act.
    pub(super) lost: Callback<()>,
    /// The box under way, `None` while none is.
    pub(super) open: Signal<Option<BoxDrag>>,
}

/// The box's stores for one list's scope: the box under way, and whether a press
/// armed it. A render reads the first to paint the rectangle, so both are the
/// scope's own hooks ([`use_box_state`]) — a store a render makes would be a
/// fresh signal at every paint.
#[derive(Clone, Copy)]
pub(super) struct BoxState {
    /// The box under way, `None` while none is.
    open: Signal<Option<BoxDrag>>,
    /// Whether a press armed a box, which the motion and the release read.
    armed: Signal<bool>,
}

/// The box's two stores, created once for the list's scope.
pub(super) fn use_box_state() -> BoxState {
    let open: Signal<Option<BoxDrag>> = use_signal(|| None);
    let armed: Signal<bool> = use_signal(|| false);
    BoxState { open, armed }
}

/// The box's handlers over one list viewport's facts.
///
/// The gesture is the window's one drag, so the box shares the start threshold,
/// the Esc cancel, the lost-capture cancel, and the click hold-back a row drag
/// has: the release that ended a started box never reaches a row as a press, and
/// the rows it crossed are the selection.
pub(super) fn box_handlers(facts: &BoxFacts, state: BoxState) -> BoxGesture {
    let down = Callback::new({
        let facts = (*facts).clone();
        move |event: PointerEvent| arm(&facts, state, &event)
    });
    let motion = Callback::new({
        let facts = (*facts).clone();
        move |event: PointerEvent| grow(&facts, state, &event)
    });
    let up = Callback::new({
        let facts = (*facts).clone();
        move |event: PointerEvent| release(&facts, state, &event)
    });
    let lost = Callback::new({
        let facts = (*facts).clone();
        move |()| {
            if let Some(mut armed_gesture) = facts.gesture {
                armed_gesture.cancel();
            }
            set(state.open, None);
            set(state.armed, false);
        }
    });
    BoxGesture {
        down,
        motion,
        up,
        lost,
        open: state.open,
    }
}

/// One list viewport's box: its handlers over the window's drag, the row table,
/// the list's measured box and scroll store, the scroller's mounted handle, and
/// the list's own sender — plus the rectangle it paints now.
pub(super) fn viewport_box(facts: &BoxFacts, state: BoxState) -> (BoxGesture, Option<BoxRect>) {
    let view = *facts.viewport.peek();
    let scroll_top = facts.store.peek().scroll_top;
    let handlers = box_handlers(facts, state);
    let rect = (*handlers.open.read()).map(|open| open.rect(&view, scroll_top));
    (handlers, rect)
}

/// The motion: grow the armed box, and capture the pointer at the one that
/// crosses the threshold — on the scroller, the element that saw the press, as
/// the root's list drag captures on the root. A motion under the threshold is
/// still the press's click, so it captures nothing and reports nothing.
fn grow(facts: &BoxFacts, state: BoxState, event: &PointerEvent) {
    if !*state.armed.peek() {
        return;
    }
    let Some(mut gesture) = facts.gesture else {
        return;
    };
    let at = DragPoint::from_event(event);
    let starts = gesture.starts_at(at);
    gesture.pointer_move(at);
    if starts && let Some(handle) = facts.mounted.cloned() {
        gesture.capture(handle, event.pointer_id());
    }
}

/// The press: arm the box where it starts — the list's empty space, or a row the
/// press holds Shift over.
fn arm(facts: &BoxFacts, state: BoxState, event: &PointerEvent) {
    if !primary_pointer(event) {
        return;
    }
    let Some(mut gesture) = facts.gesture else {
        return;
    };
    let Some(boxes) = facts.boxes.as_ref() else {
        return;
    };
    let at = DragPoint::from_event(event);
    let view = *facts.viewport.peek();
    let scroll_top = facts.store.peek().scroll_top;
    let pressed = row_at(at, &view, scroll_top, boxes);
    // A press on a row the list already holds in its selection moves that row:
    // the row's own press armed the move, and the box stays out of its way.
    // Every other press — a row outside the selection, or the empty space —
    // draws the box, so a drag over the rows selects them.
    if pressed.is_some_and(|row| facts.movable.contains(&row.key)) {
        return;
    }
    let on_row = pressed.is_some();
    // A press interrupts a drag already under way, and this press arms the next
    // one.
    if gesture.captured() {
        gesture.cancel();
    }
    let handlers = DragHandlers::new(
        Callback::new(move |at: DragPoint| {
            if let Some(under_way) = state.open.cloned() {
                set(state.open, Some(under_way.moved_to(at)));
            }
        }),
        Callback::new({
            let facts = facts.clone();
            move |at: DragPoint| drop_box(&facts, state, at)
        }),
        Callback::new(move |()| {
            set(state.open, None);
            set(state.armed, false);
        }),
    );
    // The arm comes first: arming cancels the drag already armed, and that
    // cancel clears the stores this press is about to write.
    gesture.arm(at, handlers);
    set(state.open, Some(BoxDrag::new(at, on_row)));
    set(state.armed, true);
}

/// The release that ended a started box: the rows it crossed are the list's
/// marks, and the core resolves them.
fn drop_box(facts: &BoxFacts, state: BoxState, at: DragPoint) {
    let under_way = (*state.open.peek()).map(|boxed| boxed.moved_to(at));
    set(state.open, None);
    set(state.armed, false);
    let Some(under_way) = under_way else {
        return;
    };
    let view = *facts.viewport.peek();
    let scroll_top = facts.store.peek().scroll_top;
    let rows = facts
        .boxes
        .as_ref()
        .map_or_else(Vec::new, |boxes| under_way.rows(&view, scroll_top, boxes));
    facts.sender.send(GuiListAct::SetMarks(rows));
}

/// The release: end the gesture. A press that never moved is a click, and a
/// click on the list's empty space clears the marks. A click on a row is the
/// row's own press, which the click that follows sends as it is — a Shift
/// press's range, which must still find the anchor it extends from.
fn release(facts: &BoxFacts, state: BoxState, event: &PointerEvent) {
    if !*state.armed.peek() {
        return;
    }
    let on_row = (*state.open.peek()).is_some_and(|open| open.on_row);
    let started = facts.gesture.is_some_and(|gesture| gesture.started());
    if let Some(mut gesture) = facts.gesture {
        gesture.pointer_up(DragPoint::from_event(event));
    }
    set(state.open, None);
    set(state.armed, false);
    if !started && !on_row {
        facts.sender.send(GuiListAct::SetMarks(Vec::new()));
    }
}

/// Write a signal only when the value moved: a box's motion writes on the
/// pointer's every step, and a repeated write re-renders the list for nothing.
fn set<T: PartialEq + 'static>(mut signal: Signal<T>, value: T) {
    if *signal.peek() != value {
        signal.set(value);
    }
}

#[cfg(test)]
mod tests {
    use super::BoxDrag;
    use crate::bridge::frame::list::GuiRowKey;
    use crate::window::components::gesture::DragPoint;
    use crate::window::components::list_drag::resolve::{ListBox, RowBox};

    /// The list's box, 200 px tall, starting at the window's point (40, 100).
    fn viewport() -> ListBox {
        ListBox::new(40.0, 100.0, 300.0, 200.0)
    }

    /// Three rows of 20 px, in the content's own y.
    fn rows() -> Vec<RowBox> {
        [("row-0", 0.0), ("row-1", 20.0), ("row-2", 40.0)]
            .map(|(name, top)| {
                let key = GuiRowKey::new(name);
                RowBox::new(key.clone(), top, 20.0, Some(key))
            })
            .to_vec()
    }

    /// A point in the window's client pixels.
    fn point(x: f32, y: f32) -> DragPoint {
        DragPoint { x, y }
    }

    /// Contract: the box's rows are the rows its content span crosses, with the
    /// list's scroll offset converting the pointer's point — 20 px scrolled moves
    /// the same press from the first rows to the later ones.
    #[test]
    fn the_box_takes_the_rows_its_span_crosses() {
        let drag = BoxDrag::new(point(60.0, 110.0), true);
        let rows = drag
            .moved_to(point(60.0, 125.0))
            .rows(&viewport(), 20.0, &rows());
        assert_eq!(rows, vec![GuiRowKey::new("row-1"), GuiRowKey::new("row-2")]);
    }
}

//! LIST BASE's drag box: the third standard multi-select gesture.
//!
//! A press on the list's empty space — below its last row, or in the padding
//! around it — draws a box, and a press with Shift held does the same on a row,
//! because a Shift press is already the range's own gesture. Every row the box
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

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;
use crate::window::components::gesture::{DragGesture, DragHandlers, DragPoint};
use crate::window::components::list::RowSender;
use crate::window::components::list_drag::resolve::{ListBox, RowBox, RowBoxes};
use crate::window::input::{capture_pointer, primary_pointer};

use super::scroll::ListScroll;

/// One drag box under way: the press point and the pointer's point, in the
/// window's client pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BoxDrag {
    /// The point the press landed on.
    origin: DragPoint,
    /// The pointer's point now.
    current: DragPoint,
}

impl BoxDrag {
    /// A box that starts at `origin` and has not moved yet.
    pub(super) fn new(origin: DragPoint) -> Self {
        Self {
            origin,
            current: origin,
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

/// Whether `at` rests on the list's empty space: no row's box holds it. A press
/// there starts a box, and a press on a row does not — that press is the row's
/// own, which picks it or starts its drag.
pub(super) fn on_background(
    at: DragPoint,
    viewport: &ListBox,
    scroll_top: f32,
    boxes: &[RowBox],
) -> bool {
    if !viewport.contains(at) {
        return false;
    }
    let content_y = viewport.content_y(at, scroll_top);
    !boxes
        .iter()
        .any(|row| content_y >= row.top && content_y < row.top + row.height)
}

/// What one list viewport's box drag reads: the rows it hit-tests, the list's
/// measured box and scroll offset, the window's one gesture, the scroller's
/// mounted handle the press captures, and where the rows go.
#[derive(Clone)]
pub(super) struct BoxFacts {
    /// Every row's box, the table the box hit-tests; `None` on a list whose row
    /// build passed no sink, and such a list arms no box.
    pub(super) boxes: Option<RowBoxes>,
    /// The list's measured box, in the window's client pixels.
    pub(super) viewport: Signal<ListBox>,
    /// The list's scroll store, which a press and a release read live.
    pub(super) store: Signal<ListScroll>,
    /// The window's one drag, `None` in a tree that provides none.
    pub(super) gesture: Option<DragGesture>,
    /// The scroller's mounted handle, which the press captures the pointer on.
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

/// The box's handlers over one list viewport's facts.
///
/// The gesture is the window's one drag, so the box shares the start threshold,
/// the Esc cancel, the lost-capture cancel, and the click hold-back a row drag
/// has: the release that ended a started box never reaches a row as a press, and
/// the rows it crossed are the selection.
pub(super) fn box_handlers(facts: BoxFacts) -> BoxGesture {
    let BoxFacts {
        boxes,
        viewport,
        store,
        gesture,
        mounted,
        sender,
    } = facts;
    let open: Signal<Option<BoxDrag>> = Signal::new(None);
    let armed: Signal<bool> = Signal::new(false);
    let down_sender = sender.clone();
    let down = Callback::new(move |event: PointerEvent| {
        // One press at a time, so the facts are rebuilt for the one press that
        // armed the box: the row table's handle is the only clone this costs.
        let facts = BoxFacts {
            boxes: boxes.clone(),
            viewport,
            store,
            gesture,
            mounted,
            sender: down_sender.clone(),
        };
        arm(&facts, open, armed, &event);
    });
    let motion = Callback::new(move |event: PointerEvent| {
        if !*armed.peek() {
            return;
        }
        if let Some(mut armed_gesture) = gesture {
            armed_gesture.pointer_move(DragPoint::from_event(&event));
        }
    });
    let up = Callback::new(move |event: PointerEvent| {
        release(gesture, &sender, open, armed, &event);
    });
    let lost = Callback::new(move |()| {
        if let Some(mut armed_gesture) = gesture {
            armed_gesture.cancel();
        }
        set(open, None);
        set(armed, false);
    });
    BoxGesture {
        down,
        motion,
        up,
        lost,
        open,
    }
}

/// One list viewport's box: its handlers over the window's drag, the row table,
/// the list's measured box and scroll store, the scroller's mounted handle, and
/// the list's own sender — plus the rectangle it paints now.
pub(super) fn viewport_box(
    boxes: Option<RowBoxes>,
    viewport: Signal<ListBox>,
    store: Signal<ListScroll>,
    mounted: Signal<Option<Event<MountedData>>>,
    sender: RowSender,
) -> (BoxGesture, Option<BoxRect>) {
    let handlers = box_handlers(BoxFacts {
        boxes,
        viewport,
        store,
        gesture: try_consume_context::<DragGesture>(),
        mounted,
        sender,
    });
    let view = *viewport.peek();
    let scroll_top = store.peek().scroll_top;
    let rect = (*handlers.open.read()).map(|open| open.rect(&view, scroll_top));
    (handlers, rect)
}

/// The press: arm the box where it starts, and capture the pointer on the
/// scroller so every motion and the release reach it wherever the pointer goes.
fn arm(facts: &BoxFacts, open: Signal<Option<BoxDrag>>, armed: Signal<bool>, event: &PointerEvent) {
    if !primary_pointer(event) {
        return;
    }
    let Some(mut gesture) = facts.gesture else {
        return;
    };
    let at = DragPoint::from_event(event);
    let view = *facts.viewport.peek();
    let scroll_top = facts.store.peek().scroll_top;
    let shift = event.data.modifiers().contains(Modifiers::SHIFT);
    let starts = facts
        .boxes
        .as_ref()
        .is_some_and(|boxes| shift || on_background(at, &view, scroll_top, boxes.as_ref()));
    if !starts {
        return;
    }
    // A press interrupts a drag already under way, and this press arms the next
    // one.
    if gesture.captured() {
        gesture.cancel();
    }
    set(open, Some(BoxDrag::new(at)));
    set(armed, true);
    let handlers = DragHandlers::new(
        Callback::new(move |at: DragPoint| {
            if let Some(under_way) = open.cloned() {
                set(open, Some(under_way.moved_to(at)));
            }
        }),
        Callback::new({
            let facts = facts.clone();
            move |at: DragPoint| drop_box(&facts, open, armed, at)
        }),
        Callback::new(move |()| {
            set(open, None);
            set(armed, false);
        }),
    );
    gesture.arm(at, handlers);
    capture_pointer(facts.mounted, event.pointer_id());
}

/// The release that ended a started box: the rows it crossed are the list's
/// marks, and the core resolves them.
fn drop_box(facts: &BoxFacts, open: Signal<Option<BoxDrag>>, armed: Signal<bool>, at: DragPoint) {
    let under_way = (*open.peek()).map(|boxed| boxed.moved_to(at));
    set(open, None);
    set(armed, false);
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

/// The release: end the gesture, and a press that never moved marks nothing
/// where the list's empty space was pressed.
fn release(
    gesture: Option<DragGesture>,
    sender: &RowSender,
    open: Signal<Option<BoxDrag>>,
    armed: Signal<bool>,
    event: &PointerEvent,
) {
    if !*armed.peek() {
        return;
    }
    let started = gesture.is_some_and(|armed_gesture| armed_gesture.started());
    if let Some(mut armed_gesture) = gesture {
        armed_gesture.pointer_up(DragPoint::from_event(event));
    }
    set(armed, false);
    set(open, None);
    if !started {
        sender.send(GuiListAct::SetMarks(Vec::new()));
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
    use super::{BoxDrag, on_background};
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

    /// Contract: a press on a row starts the row's own gesture, so the box arms
    /// only where no row's box holds the point — the empty space below the last
    /// row.
    #[test]
    fn the_space_below_the_last_row_is_background() {
        assert!(!on_background(
            point(60.0, 110.0),
            &viewport(),
            0.0,
            &rows()
        ));
        assert!(on_background(point(60.0, 190.0), &viewport(), 0.0, &rows()));
    }

    /// Contract: the box's rows are the rows its content span crosses, with the
    /// list's scroll offset converting the pointer's point — 20 px scrolled moves
    /// the same press from the first rows to the later ones.
    #[test]
    fn the_box_takes_the_rows_its_span_crosses() {
        let drag = BoxDrag::new(point(60.0, 110.0));
        let rows = drag
            .moved_to(point(60.0, 125.0))
            .rows(&viewport(), 20.0, &rows());
        assert_eq!(rows, vec![GuiRowKey::new("row-1"), GuiRowKey::new("row-2")]);
    }
}

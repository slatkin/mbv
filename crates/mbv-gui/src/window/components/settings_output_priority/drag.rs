//! The Output priority card's pointer drag (`output-priority` design D8): the
//! card's rows as the source of the window's one list drag, and the card's two
//! groups as one drop target of it.
//!
//! Nothing here is a second drag engine. A row press arms `ListDragSession` with
//! a `DragSource` that carries that one row, and the card registers one
//! `DropTargetSpec` whose row table holds both groups, so the shared preview, the
//! position with its hysteresis, the Esc that leaves the drag with no effect, and
//! the new press that cancels it all come from the window's drag
//! (`gui-drag-and-drop`). What the card adds is only what a release there means
//! ([`super::drop`]), where its rows are, and the drop line it paints: the card's
//! rows are one stack of equal rows, so the row a press lands on measures the
//! whole table from its own box.
//!
//! The line is the LIST base's (`list::viewport::drop_line`): the card reads the
//! same content y for the hovered position over its own table and paints the same
//! element, moved from the rows area's top edge into the card's own frame. Only a
//! drag of the card under way with a position that changes the ranking paints it,
//! so Esc, a drop, and a no-op position paint none.

use std::rc::Rc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::intent::{GuiListDrop, GuiRowAnchor};
use crate::window::channel::CoreLink;
use crate::window::components::gesture::DragPoint;
use crate::window::components::list::viewport::drop_line::{insertion_line_style, insertion_y};
use crate::window::components::list::viewport::initial_list_scroll;
use crate::window::components::list_drag::resolve::{
    DropAccepts, DropKind, ListBox, RowBox, RowBoxes,
};
use crate::window::components::list_drag::{
    DragKind, DragPreview, DragSource, DropTargetSpec, ListDragSession, plain_primary,
    use_drop_target,
};
use crate::window::components::settings_output_priority::drop;
use crate::window::components::settings_output_priority::rows::CardRow;
use crate::window::components::settings_row::SettingsRowPress;
use crate::window::input::f32_from_f64;
use crate::window::settings::state::SettingsState;

/// The card's list identity: the drag's source and its one drop target. The
/// window names it, as the Snapcast screen names its list.
const LIST: &str = "settings.output-priority";

/// The card's drag (`output-priority` design D8): the window's session, the one
/// drop target the card registers for its two groups, the signals that target
/// resolves against, and the link the drop's act goes through.
#[derive(Clone)]
pub(super) struct CardDrag {
    /// The window's drag session, `None` in a tree that provides none.
    session: Option<ListDragSession>,
    /// The card's list identity.
    list: GuiListId,
    /// The card's rows area in the window's client pixels, as the press that
    /// started the drag measured it.
    viewport: Signal<ListBox>,
    /// Every row's box, in paint order, as that press measured it.
    boxes: Signal<RowBoxes>,
    /// The distance from the card's own top edge to its rows area's top edge, in
    /// logical pixels, as that press measured both: the drop line's y counts from
    /// the rows area, and the line paints in the card's frame.
    head: Signal<f32>,
    /// The card's own box, which the card's component mounts onto its frame: the
    /// press reads it beside the row it lands on, so the line lands in the card
    /// wherever the settings pane is scrolled.
    frame: Signal<Option<Event<MountedData>>>,
    /// The core link the drop's act goes through.
    link: CoreLink,
}

impl CardDrag {
    /// The card's drag over the window's session (design D8): its signals, its
    /// own no-op rule, and its one drop target for the two groups. Called once
    /// from the card's component, so every hook runs in the card's own scope and
    /// a card that leaves the screen registers no target.
    pub(super) fn use_drag(rows: &Rc<[CardRow]>) -> Self {
        let viewport: Signal<ListBox> = use_signal(ListBox::default);
        let boxes: Signal<RowBoxes> = use_signal(RowBoxes::default);
        let head: Signal<f32> = use_signal(|| 0.0);
        let frame: Signal<Option<Event<MountedData>>> = use_signal(|| None);
        let scroll = use_signal(initial_list_scroll);
        let first_paint = Rc::clone(rows);
        let mut current: Signal<Rc<[CardRow]>> = use_signal(|| first_paint);
        use_effect(use_reactive(rows, move |rows| current.set(rows)));
        // The level's own no-op rule: a position whose release would leave the
        // ranking as it is shows no line and sends no act (design D8).
        let noop = use_callback(move |(carried, anchor): (Vec<GuiRowKey>, GuiRowAnchor)| {
            let Some(pressed) = carried.first() else {
                return true;
            };
            let rows: Rc<[CardRow]> = current.peek().clone();
            drop::act(&rows, pressed, &anchor).is_none()
        });
        use_drop_target(DropTargetSpec {
            list: GuiListId::new(LIST),
            kind: DropKind::Between,
            accepts: DropAccepts::SelfOnly,
            viewport,
            scroll,
            boxes,
            noop: Some(noop),
        });
        Self {
            session: try_consume_context::<ListDragSession>(),
            list: GuiListId::new(LIST),
            viewport,
            boxes,
            head,
            frame,
            link: consume_context::<SettingsState>().link.clone(),
        }
    }

    /// The card's own box, which the card's component mounts onto its frame
    /// (design D8): the press reads it to place the drop line in the card.
    pub(super) fn frame(&self) -> Signal<Option<Event<MountedData>>> {
        self.frame
    }

    /// The drop line the card paints (design D8), `None` while it paints none:
    /// the shared line's style at the hovered position's content y, counted from
    /// the card's own top edge. The position is `None` on another list's drag, on
    /// a position that changes nothing, and after Esc or a drop, so no line
    /// paints then — the Queue's rule.
    pub(super) fn insertion_style(&self) -> Option<String> {
        let y = insertion_y(self.session.as_ref(), &self.list, Some(&self.boxes.read()))?;
        Some(insertion_line_style(*self.head.read() + y))
    }

    /// The press of the card's row at `index` (design D8), `None` on a row that
    /// names no device: the "Not ranked" heading takes no press.
    pub(super) fn press(&self, rows: &Rc<[CardRow]>, index: usize) -> Option<SettingsRowPress> {
        rows.get(index)?.device.as_ref()?;
        let drag = self.clone();
        let rows = Rc::clone(rows);
        Some(Callback::new(
            move |(event, mounted): (PointerEvent, Event<MountedData>)| {
                drag.arm(&rows, index, &event, mounted);
            },
        ))
    }

    /// Arm the window's drag with the row at `index` (design D8): the carried
    /// row, the card it shows, and the offset the press grabbed it at. The rows
    /// area is measured after the arm, so the press starts the drag and the drop
    /// positions land once the box is read.
    fn arm(
        &self,
        rows: &Rc<[CardRow]>,
        index: usize,
        event: &PointerEvent,
        mounted: Event<MountedData>,
    ) {
        let (Some(mut session), Some(row)) = (self.session.clone(), rows.get(index)) else {
            return;
        };
        if !plain_primary(event) {
            return;
        }
        let pressed = row.key.clone();
        let preview = DragPreview::of(None, row.label.clone(), None, 1);
        let sender: Rc<dyn Fn(GuiListDrop)> = {
            let drag = self.clone();
            let carried_rows = Rc::clone(rows);
            let carried = pressed.clone();
            Rc::new(move |drop: GuiListDrop| drag.send(&carried_rows, &carried, &drop))
        };
        session.arm(
            DragPoint::from_event(event),
            DragSource::new(
                self.list.clone(),
                vec![pressed],
                DragKind::Reorder,
                preview,
                grab_of(event),
                sender,
            ),
        );
        self.measure(Rc::clone(rows), index, mounted);
    }

    /// The rows area and every row's box, from the pressed row's own box (design
    /// D8): the rows are equal, so one measured row names the top of every other
    /// and the table follows from it. The card's own box is read beside it, so the
    /// drop line lands in the card's frame and not in the pane's; a card whose
    /// frame reports no box still drags, and paints no line.
    fn measure(&self, rows: Rc<[CardRow]>, index: usize, mounted: Event<MountedData>) {
        let mut boxes = self.boxes;
        let mut viewport = self.viewport;
        let mut head = self.head;
        let frame = self.frame.cloned();
        spawn(async move {
            let Ok(rect) = mounted.get_client_rect().await else {
                return;
            };
            let height = f32_from_f64(rect.size.height);
            let width = f32_from_f64(rect.size.width);
            if height <= 0.0 || width <= 0.0 {
                return;
            }
            let card = match frame {
                Some(frame) => frame.get_client_rect().await.ok(),
                None => None,
            };
            let first = f32_from_f64(rect.origin.y) - span(index) * height;
            if let Some(card) = card {
                head.set(first - f32_from_f64(card.origin.y));
            }
            boxes.set(table(&rows, height));
            viewport.set(ListBox::new(
                f32_from_f64(rect.origin.x),
                first,
                width,
                span(rows.len()) * height,
            ));
        });
    }

    /// Send the act a release at `drop`'s position means (design D8). A position
    /// that changes nothing sends nothing, so no save and no apply run.
    fn send(&self, rows: &[CardRow], pressed: &GuiRowKey, drop: &GuiListDrop) {
        if let Some(command) = drop::act(rows, pressed, &drop.anchor) {
            self.link.settings(command);
        }
    }
}

/// Every row's box in one stack of `rows`, the card's first row at content y
/// `0` (design D8): the position a release lands at is one edge of this table,
/// and the target's box turns a pointer into that content y.
pub(super) fn table(rows: &[CardRow], height: f32) -> RowBoxes {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            RowBox::new(
                row.key.clone(),
                span(index) * height,
                height,
                Some(row.key.clone()),
            )
        })
        .collect::<Vec<_>>()
        .into()
}

/// A count of rows as the pixels those rows step (design D8): one settings card
/// holds far fewer rows than an `f32` states exactly, and a count past `u16`
/// names no row of a card.
fn span(count: usize) -> f32 {
    u16::try_from(count).map_or(0.0, f32::from)
}

/// The offset the press grabbed the row at (design D8): the pointer's place
/// inside the row it pressed, so the preview keeps that offset while the drag
/// runs.
fn grab_of(press: &PointerEvent) -> DragPoint {
    let point = press.data.element_coordinates();
    DragPoint::from_client(point.x, point.y)
}

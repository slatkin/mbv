//! QUEUE's view (design D1, D2, D4, D9, D10, D11): the level's one entry, over
//! one queue frame.
//!
//! The view builds the list's data — its rows, its heights, its sink — and
//! paints the base's viewport with it, so the Queue gets the base's native
//! scroll, virtual window, hover controls, pointer markers, and play marks. The
//! scroll position comes from the window's list map (design D11,
//! keyed by the list instance's own [`GuiListId`], which the consumer names),
//! and the two DOM reports go back into it: the measured viewport and the native
//! offset. The level reports its rows in view, which the core uses for the
//! Queue's page keys and its wheel-follow rule (design D11).
//!
//! The level's look is a value at this root (design D10): the queue's resting
//! fill is none, its marked, now-playing, and hovered fills are the
//! `[data-queue-list]` stylesheet's values, its heading tokens paint the
//! canvas's group heading, and its hover controls sit at the row's own inset.
//! The row painter names no colour of its own. An empty queue paints the canvas's placeholder
//! instead of a list (design D15's missing-visual rule); a filter that keeps no row of a
//! populated queue paints no row and no placeholder.

use std::borrow::Cow;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::frame::queue::GuiQueue;
use crate::bridge::frame::theme::GuiRole;
use crate::bridge::intent::{GuiListDrop, GuiListIntent};
use crate::window::components::list::queue::heights::queue_heights;
use crate::window::components::list::queue::row::{
    HOVERED_TRAILING_PAD_PX, RIGHT_COL_PX, ROW_INSET_PX,
};
use crate::window::components::list::queue::rows::painted_rows;
use crate::window::components::list::queue::source::{
    QueueCells, QueueSource, carried_rows, queue_row_key, send_drop,
};
use crate::window::components::list::viewport::{
    Collapse, ViewportWiring, list_viewport, use_list_rows,
};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::list_drag::resolve::{
    DropAccepts, DropKind, ListBox, RowBoxes, row_boxes,
};
use crate::window::components::list_drag::{
    DragKind, DragSourceSpec, DropTargetSpec, ListDragSession, use_drop_target,
};
use crate::window::input::f32_from_f64;
use crate::window::layout::length_moved;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;
use crate::window::theme::role_var;
use crate::window::tokens::TypeRole;
use mbv_queue::QueueSlotId;

/// The level's look tokens (design D10): no frame rule over the list's first
/// row, the Queue's transparent resting fill, the canvas's group-heading look
/// for a structural heading, the shared hover controls at the row's own inset,
/// and the row's own insets — the resting trailing pad and the wider one the
/// stylesheet's hover takes for the Play control (`assets/app.css`).
#[must_use]
fn tokens() -> String {
    format!(
        "--list-frame-divider: 0; --list-scrollbar-inset: calc(var(--mbv-cell-col) * -2 + 8px); --list-row-fill: transparent; --list-heading-padding: 0 calc(var(--mbv-cell-col) * 2); --list-heading-family: inherit; --list-heading-size: inherit; --list-heading-weight: inherit; --list-heading-spacing: normal; --list-heading-transform: uppercase; --list-heading-tone: var(--mbv-groupHeadingFg); --list-row-hover-inset: {ROW_INSET_PX}px; --queue-row-pad-end: {ROW_INSET_PX}px; --queue-row-hover-pad-end: {HOVERED_TRAILING_PAD_PX}px; --queue-right-col: {RIGHT_COL_PX}px; --row-fill: var(--list-row-fill);"
    )
}

/// The scroller's padding: the queue column's inline inset. The gap the list
/// keeps under its header is the panel's own top margin, outside the box the
/// core's capacity measures.
const PADDING: &str = "0 8px";

/// The empty-queue text, as the TUI's local queue shows it. The frame carries
/// no queue link, so the remote-queue text cannot be selected; the first slice
/// attaches only to a local Owner (design D9).
const EMPTY_QUEUE_TEXT: &str = "¯\\_(ツ)_/¯";

/// One Queue list (design D1, D4): the queue's rows over the base's viewport, or
/// the empty-queue placeholder while the whole queue carries no row — the
/// summary's filter can empty the rows of a populated queue, which paints no
/// placeholder. The frame
/// travels as its section's one handle (`share-gui-sections-by-rc` design D1),
/// so a render clones the handle, never the rows.
///
/// A row press arms the window's one drag (design D3): the level is a `Reorder`
/// source, so the press carries every marked row in queue order and the drop
/// moves them. The window root captures the pointer and drives the drag
/// (`gui-native-drag-and-drop` design D2), so this root paints no pointer
/// handler of its own.
#[component]
pub fn QueueView(
    queue: SectionRef<GuiQueue>,
    id: GuiListId,
    send: Callback<GuiListIntent>,
) -> Element {
    let states = consume_context::<ListStates>();
    let heights = queue_heights();
    let tokens = tokens();
    // The list's acts (design D7): the sink stamps the list instance into every
    // act and names the core's row by the slot's raw number. Every callback here
    // is the scope's one (`use_callback`): a plain `Callback::new` registers a new
    // entry with the scope owner per render and frees it only when the scope
    // drops, so a re-rendering view would leak one per render.
    let key_row = use_callback(queue_row_key);
    let sink = ListSink::new(id.clone(), send, key_row);

    // The painted rows and the source over them (design D4, D11). The rows are a
    // function of the frame alone, so a scroll — which re-renders this view —
    // paints the rows the frame's revision already built.
    let cached = use_list_rows(SectionRef::clone(&queue), heights, Some(&sink), || {
        painted_rows(&queue)
    });
    let rows: Arc<[ListRow<QueueSlotId, QueueCells>]> = Arc::clone(&cached.rows);

    // The drop target the list registers with the window's session
    // (gui-native-drag-and-drop design D4): positions between the rows, taking
    // an `Enqueue` drag from another list and the list's own `Reorder` drags.
    // The spec holds the list's signals, so the session reads the box, the
    // offset, and the row table the current paint holds.
    let session = try_consume_context::<ListDragSession>();
    let viewport: Signal<ListBox> = use_signal(ListBox::default);
    let boxes: Signal<RowBoxes> = use_signal(RowBoxes::default);
    // The empty Queue paints no scroller, so its placeholder is the whole list
    // box and measures itself into the same viewport signal a drag resolves
    // against (design D4, D7): an unmeasured box holds no point, so the ring
    // and the drop would otherwise never reach the empty list. The hooks are
    // unconditional because a scope's hook order cannot depend on the branch
    // that paints.
    let mut empty_mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let mut empty_size: Signal<Option<(f32, f32)>> = use_signal(|| None);
    let empty_mount = move |event: Event<MountedData>| {
        empty_mounted.set(Some(event.clone()));
        let mut viewport = viewport;
        spawn(async move {
            if let Ok(rect) = event.get_client_rect().await {
                viewport.set(ListBox::new(
                    f32_from_f64(rect.origin.x),
                    f32_from_f64(rect.origin.y),
                    f32_from_f64(rect.size.width),
                    f32_from_f64(rect.size.height),
                ));
            }
        });
    };
    let empty_resize = move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let width = f32_from_f64(border.width);
        let height = f32_from_f64(border.height);
        let moved = empty_size.cloned().is_none_or(|(held_width, held_height)| {
            length_moved(Some(held_width), width) || length_moved(Some(held_height), height)
        });
        if !moved {
            return;
        }
        empty_size.set(Some((width, height)));
        let mounted = empty_mounted.cloned();
        let mut viewport = viewport;
        spawn(async move {
            let Some(event) = mounted else {
                return;
            };
            let Ok(rect) = event.get_client_rect().await else {
                return;
            };
            viewport.set(ListBox::new(
                f32_from_f64(rect.origin.x),
                f32_from_f64(rect.origin.y),
                width,
                height,
            ));
        });
    };
    {
        let box_rows = Arc::clone(&rows);
        let box_sink = sink.clone();
        let mut boxes = boxes;
        use_effect(use_reactive(&box_rows, move |rows| {
            boxes.set(row_boxes(&rows, heights, &box_sink));
        }));
    };
    use_drop_target(DropTargetSpec {
        list: id.clone(),
        kind: DropKind::Between,
        accepts: DropAccepts::EnqueueAndSelf,
        viewport,
        scroll: states.store(&id),
        boxes,
        noop: None,
    });

    // The level's drag source (design D3): the rows a press carries — every
    // marked row in queue order — and the drop that moves them. The rows rule
    // is the scope's one callback, rebuilt with this render's rows and marks;
    // the drop sender is a plain closure over the sink, so a drag that keeps
    // the sender after this list unmounts still reaches it (design D2).
    let carried_from = Arc::clone(&rows);
    let carried_marks = queue.marks.clone();
    let carries = use_callback(move |pressed: GuiRowKey| {
        carried_rows(&carried_from, &carried_marks, &pressed)
    });
    let drop_sink = sink.clone();
    let on_drop = move |carried: Vec<GuiRowKey>, drop: GuiListDrop| {
        send_drop(&drop_sink, carried, drop);
    };
    let drag = DragSourceSpec::new(DragKind::Reorder, carries, on_drop);

    // The rows the armed drag carries (gui-native-drag-and-drop design D7),
    // which the rows paint as carried while the drag runs. The read subscribes
    // this view, so the arm repaints the carried rows.
    let carried = session.as_ref().and_then(ListDragSession::carried);
    let source = QueueSource::new(id.clone(), Arc::clone(&rows), sink, &queue, drag, carried);
    let cursor = queue.cursor.map(QueueSlotId::from_raw);

    // The two DOM reports (design D11): the measured viewport — which scrolls
    // the cursor row back into view when the measurement moved it — and the
    // native offset.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let on_measure = use_callback(move |(width, height): (f32, f32)| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            cursor.as_ref(),
            width,
            height,
        );
    });
    let scroll_states = states.clone();
    let scroll_id = id.clone();
    let total = cached.layout.total();
    let on_scroll = use_callback(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, total, top);
    });
    let wiring = ViewportWiring {
        collapse: Collapse::default(),
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport,
        padding: Cow::Borrowed(PADDING),
        on_measure,
        on_scroll,
        report_rows_in_view: true,
    };

    // An empty queue paints no scroller, so the drop ring shows on its
    // placeholder's box while a drag hovers the list (design D7).
    let ring = session
        .as_ref()
        .and_then(ListDragSession::hover)
        .is_some_and(|hover| hover.target == id);

    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            style: "{tokens}",
            "data-queue-list": "",
            if queue.empty {
                {empty_queue(ring, empty_mount, empty_resize)}
            } else {
                {list_viewport(&wiring)}
            }
        }
    }
}

/// The empty queue's placeholder (design D15's missing-visual rule): the TUI's
/// shrug set in the scale's largest role, `Title` (D1 of `gui-ui-refresh`), in
/// the `emptyQueueFg` role, centred in the list box. While a drag
/// hovers the empty list, the box paints the drop ring through
/// `--list-drop-target` (gui-native-drag-and-drop design D7). Its `onmounted`
/// and `onresize` handlers measure it into the drag's viewport, because it is
/// the whole list box while the queue paints no scroller.
fn empty_queue(
    ring: bool,
    on_mounted: impl FnMut(Event<MountedData>) + 'static,
    on_resize: impl FnMut(Event<ResizeData>) + 'static,
) -> Element {
    let ring_style = if ring {
        "box-shadow: 0 0 0 2px var(--list-drop-target); border-radius: 6px;"
    } else {
        ""
    };
    let shrug_style = format!(
        "{} color: {};",
        TypeRole::Title.css(),
        role_var(GuiRole::EmptyQueueFg)
    );
    rsx! {
        div {
            class: "flex min-h-0 flex-1 items-center justify-center",
            style: "{ring_style}",
            onmounted: on_mounted,
            onresize: on_resize,
            "data-queue-empty": "",
            "data-list-drop-ring": "{ring}",
            span {
                style: "{shrug_style}",
                "{EMPTY_QUEUE_TEXT}"
            }
        }
    }
}

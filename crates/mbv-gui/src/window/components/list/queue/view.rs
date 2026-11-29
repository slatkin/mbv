//! QUEUE's view (design D1, D2, D4, D9, D10, D11): the level's one entry, over
//! one queue frame.
//!
//! The view builds the list's data — its rows, its heights, its sink — and
//! paints the base's viewport with it, so the Queue gets the base's native
//! scroll, virtual window, hover controls, pointer markers, play marks, and drag
//! reorder. The scroll position comes from the window's list map (design D11,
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

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiListId;
use crate::bridge::frame::queue::GuiQueue;
use crate::bridge::frame::theme::GuiRole;
use crate::bridge::intent::GuiListIntent;
use crate::window::channel::CoreLink;
use crate::window::components::gesture::{DragGesture, DragPoint};
use crate::window::components::list::queue::heights::queue_heights;
use crate::window::components::list::queue::row::{
    HOVERED_TRAILING_PAD_PX, RIGHT_COL_PX, ROW_INSET_PX,
};
use crate::window::components::list::queue::rows::painted_rows;
use crate::window::components::list::queue::source::{QueueCells, QueueSource, queue_row_key};
use crate::window::components::list::viewport::{ViewportWiring, list_viewport, use_list_rows};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;
use crate::window::theme::role_var;
use mbv_queue::QueueSlotId;

/// The level's look tokens (design D10): no frame rule over the list's first
/// row, the Queue's transparent resting fill, the canvas's group-heading look
/// for a structural heading, the shared hover controls at the row's own inset,
/// and the row's own insets — the resting trailing pad and the wider one the
/// stylesheet's hover takes for the Play control (`assets/app.css`).
#[must_use]
fn tokens() -> String {
    format!(
        "--list-frame-divider: 0; --list-row-fill: transparent; --list-heading-padding: 0 calc(var(--mbv-cell-col) * 2); --list-heading-family: inherit; --list-heading-size: inherit; --list-heading-weight: inherit; --list-heading-spacing: normal; --list-heading-transform: uppercase; --list-heading-tone: var(--mbv-groupHeadingFg); --list-row-hover-inset: {ROW_INSET_PX}px; --queue-row-pad-end: {ROW_INSET_PX}px; --queue-row-hover-pad-end: {HOVERED_TRAILING_PAD_PX}px; --queue-right-col: {RIGHT_COL_PX}px; --row-fill: var(--list-row-fill);"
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

/// The window point a pointer event carries, in the window's logical pixels.
fn point(event: &PointerEvent) -> DragPoint {
    let point = event.data.client_coordinates();
    DragPoint::from_client(point.x, point.y)
}

/// One Queue list (design D1, D4): the queue's rows over the base's viewport, or
/// the empty-queue placeholder while the whole queue carries no row — the
/// summary's filter can empty the rows of a populated queue, which paints no
/// placeholder. The frame
/// travels as its section's one handle (`share-gui-sections-by-rc` design D1),
/// so a render clones the handle, never the rows.
///
/// The level's root is also the element a row drag captures (design D4): a
/// press arms the window's drag and captures nothing, the motion that crosses
/// the threshold captures the pointer here, and the release or a lost capture
/// ends the drag. This root drives its own drag's motion and release, and stops
/// the motion there.
#[component]
pub fn QueueView(
    queue: SectionRef<GuiQueue>,
    id: GuiListId,
    send: Callback<GuiListIntent>,
) -> Element {
    let states = consume_context::<ListStates>();
    let heights = queue_heights();
    let tokens = tokens();
    // The window's one drag, `None` in a tree that provides none (a headless
    // test of the list alone paints no drag).
    let gesture = try_consume_context::<DragGesture>();
    // The window's link to the core, `None` in a tree that provides none (a
    // headless test of the list alone reaches no core): the list reports the
    // pointer activity the root reports for every motion it forwards.
    let link = try_consume_context::<CoreLink>();
    // The element the drag captures the pointer on (design D4).
    let mut mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    // Whether the press under way armed this list's drag: a press that lands on
    // a row arms it, a press on the padding, a heading, or the placeholder
    // arms nothing. Only this list's own drag captures, ends, and drives.
    let mut drag_here: Signal<bool> = use_signal(|| false);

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
    let source = QueueSource::new(id.clone(), Arc::clone(&rows), sink, &queue);
    let cursor = queue.cursor.map(QueueSlotId::from_raw);

    // The two DOM reports (design D11): the measured viewport — which scrolls
    // the cursor row back into view when the measurement moved it — and the
    // native offset.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let on_measure = use_callback(move |height: f32| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            cursor.as_ref(),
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
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        padding: PADDING,
        on_measure,
        on_scroll,
        report_rows_in_view: true,
    };

    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            style: "{tokens}",
            "data-queue-list": "",
            onmounted: move |event: Event<MountedData>| mounted.set(Some(event)),
            onpointerdown: move |_event: PointerEvent| {
                // A new press cancels a drag already under way (design D4): the
                // capture sends the press here, where no row arms a new drag.
                if let Some(mut gesture) = gesture
                    && gesture.captured()
                {
                    gesture.cancel();
                }
                // The row's own press ran first and armed the window's drag; a
                // press that armed nothing leaves the drag to the window.
                let armed = gesture.is_some_and(|gesture| gesture.armed());
                drag_here.set(armed);
            },
            onpointermove: move |event: PointerEvent| {
                if !*drag_here.peek() {
                    return;
                }
                // A motion with no primary button held means the release never
                // reached this list (a fast flick out of it before the drag
                // threshold, or a release before the capture): the arm is
                // stale, so the list ends it and leaves the motion to the
                // window. Without this, the next ordinary hover motion would
                // start a drag with no button held.
                if !event
                    .data
                    .held_buttons()
                    .contains(dioxus_html::input_data::MouseButton::Primary)
                {
                    drag_here.set(false);
                    if let Some(mut gesture) = gesture {
                        gesture.cancel();
                    }
                    return;
                }
                let Some(mut gesture) = gesture else {
                    return;
                };
                if !gesture.armed() {
                    // The drag was cancelled while this list still claimed it:
                    // there is none left to drive.
                    drag_here.set(false);
                    return;
                }
                let at = point(&event);
                let starts = gesture.starts_at(at);
                gesture.pointer_move(at);
                // This list's drag is driven here, once (design D4). The
                // activity report the root makes for every motion it forwards
                // is this list's to make for the motion it keeps.
                if let Some(link) = &link {
                    link.pointer_activity();
                }
                event.stop_propagation();
                if starts && let Some(mounted) = mounted.cloned() {
                    gesture.capture(mounted, event.pointer_id());
                }
            },
            onpointerup: move |event: PointerEvent| {
                if !*drag_here.peek() {
                    return;
                }
                drag_here.set(false);
                let Some(mut gesture) = gesture else {
                    return;
                };
                gesture.pointer_up(point(&event));
            },
            onlostpointercapture: move |_event: PointerEvent| {
                drag_here.set(false);
                if let Some(mut gesture) = gesture {
                    gesture.cancel();
                }
            },
            onclick: move |event: MouseEvent| {
                // The release that ended a drag raises its click on this list
                // element, the capture's target: the drag's click is not the
                // list's, so the list ignores it (design D4).
                if gesture.is_some_and(|gesture| gesture.took_release()) {
                    event.stop_propagation();
                }
            },
            if queue.empty {
                {empty_queue()}
            } else {
                {list_viewport(&wiring)}
            }
        }
    }
}

/// The empty queue's placeholder (design D15's missing-visual rule): the TUI's
/// shrug set as the canvas's display type — display-sized, medium weight, wide
/// tracking — in the `emptyQueueFg` role, centred in the list box.
fn empty_queue() -> Element {
    rsx! {
        div {
            class: "flex min-h-0 flex-1 items-center justify-center",
            span {
                class: "text-2xl font-medium tracking-widest",
                style: "color: {role_var(GuiRole::EmptyQueueFg)};",
                "{EMPTY_QUEUE_TEXT}"
            }
        }
    }
}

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
//! fill is none, its marked and now-playing fills are the `[data-queue-list]`
//! stylesheet's values, its heading tokens paint the canvas's group heading, and
//! the shared hover veil takes the Queue's own hovered fill. The row painter
//! names no colour of its own. An empty queue paints the canvas's placeholder
//! instead of a list (design D15's missing-visual rule).

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiListId;
use crate::bridge::frame::queue::GuiQueue;
use crate::bridge::frame::theme::GuiRole;
use crate::bridge::intent::GuiListIntent;
use crate::window::components::list::queue::heights::queue_heights;
use crate::window::components::list::queue::rows::painted_rows;
use crate::window::components::list::queue::source::{QueueCells, QueueSource, queue_row_key};
use crate::window::components::list::viewport::{ViewportWiring, list_viewport};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::list_states::ListStates;
use crate::window::theme::role_var;
use mbv_queue::QueueSlotId;

/// The level's look tokens (design D10): no frame rule over the list's first
/// row, the Queue's transparent resting fill, the canvas's group-heading look
/// for a structural heading, and the shared hover veil at the Queue's own
/// hovered fill.
const TOKENS: &str = "--list-frame-divider: 0; --list-row-fill: transparent; --list-heading-padding: 0 calc(var(--mbv-cell-col) * 2); --list-heading-family: inherit; --list-heading-size: inherit; --list-heading-weight: inherit; --list-heading-spacing: normal; --list-heading-transform: uppercase; --list-heading-tone: var(--mbv-groupHeadingFg); --hover-veil: var(--list-row-fill-hover);";

/// The scroller's padding: the queue column's inline inset, and the gap the
/// list keeps under its header.
const PADDING: &str = "8px 8px 0";

/// The empty-queue text, as the TUI's local queue shows it. The frame carries
/// no queue link, so the remote-queue text cannot be selected; the first slice
/// attaches only to a local Owner (design D9).
const EMPTY_QUEUE_TEXT: &str = "¯\\_(ツ)_/¯";

/// One Queue list (design D1, D4): the queue's rows over the base's viewport, or
/// the empty-queue placeholder while the frame carries no row.
#[component]
pub fn QueueView(queue: GuiQueue, id: GuiListId, send: Callback<GuiListIntent>) -> Element {
    let states = consume_context::<ListStates>();
    let heights = queue_heights();

    // The list's acts (design D7): the sink stamps the list instance into every
    // act and names the core's row by the slot's raw number.
    let sink = ListSink::new(id.clone(), send, Callback::new(queue_row_key));

    // The painted rows and the source over them (design D4, D11).
    let rows: Arc<[ListRow<QueueSlotId, QueueCells>]> = painted_rows(&queue).into();
    let source = QueueSource::new(id.clone(), Arc::clone(&rows), sink, &queue);
    let cursor = queue.cursor.map(QueueSlotId::from_raw);

    // The two DOM reports (design D11): the measured viewport — which scrolls
    // the cursor row back into view when the measurement moved it — and the
    // native offset.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let on_measure = Callback::new(move |height: f32| {
        measure_states.measure(&measure_id, &measure_rows, heights, cursor.as_ref(), height);
    });
    let scroll_states = states.clone();
    let scroll_id = id.clone();
    let scroll_rows = Arc::clone(&rows);
    let on_scroll = Callback::new(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, &scroll_rows, heights, top);
    });
    let wiring = ViewportWiring {
        source: &source,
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
            style: "{TOKENS}",
            "data-queue-list": "",
            if queue.rows.is_empty() {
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

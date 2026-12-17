//! The summary panel's List mode body (design D3 of `library-summary-panel`):
//! five `44 px` rows inside the panel's fixed `220 px` body, over the panel's
//! own scroll.
//!
//! The body is a LIST BASE level like any other list: it builds its rows from
//! the frame's own [`GuiListRowFrame`](crate::bridge::frame::list::GuiListRowFrame)s
//! at the tree root row's height and paints them through the base's viewport, so
//! the panel's rows keep the one hover Play/Enqueue controls, the one marks and
//! fills, the one right-press menu, and the one `Enqueue` drag every other list
//! row has (`gui-native-drag-and-drop` design D3, invariant 38). The base paints
//! `data-pointer-list` on the scroller and `data-pointer-row` on each row, and
//! that is what the window's keys read.
//!
//! The panel's list identity is the frame's own, minted by the core beside the
//! main list's: the window's scroll and width state for the panel is its own, so
//! scrolling the summary moves the main list nowhere. Every act goes back as a
//! [`GuiListIntent`] on that identity, which the core admits beside the main
//! list's.
//!
//! The rows carry no Fact columns, no List layout and no tree depth: the panel
//! paints the compact row its destinations already paint, and its own scroller
//! takes no vertical padding, so exactly five rows fill the body.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiListNoticeFrame, GuiRowKey};
use crate::bridge::frame::summary::GuiSummaryFrame;
use crate::bridge::intent::GuiListIntent;
use crate::window::channel::CoreLink;
use crate::window::components::list::enqueue_source::use_enqueue_source;
use crate::window::components::list::library::view::LIST_TOKENS;
use crate::window::components::list::viewport::{
    Collapse, RowHeights, ViewportWiring, list_viewport, use_list_rows,
};
use crate::window::components::list::{ListCaps, ListRow, ListSink, ListSource, RowFill, RowState};
use crate::window::components::list_drag::DragSourceSpec;
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;

use super::SUMMARY_ROW_HEIGHT_PX;

/// The scroller's padding, as CSS spells it (design D3): the panel's content
/// line at the right, where the list's own scrollbar paints, and no vertical
/// padding at all, so five `44 px` rows fill the `220 px` body exactly.
const SUMMARY_PADDING: &str = "0 8px 0 0";

/// One summary panel's rows: the panel's list identity, the rows the frame
/// carries, the pick the frame names, and the drag its rows arm.
struct SummaryListSource {
    /// The panel's own list instance, minted by the core.
    id: GuiListId,
    /// The frame's rows, in paint order.
    rows: Arc<[ListRow<GuiRowKey, ()>]>,
    /// Where the panel's acts go.
    sink: ListSink<GuiRowKey>,
    /// The one notice the body paints above its rows.
    notice: Option<GuiListNoticeFrame>,
    /// The item the destination's pick names, while it is one of the rows.
    selected: Option<GuiRowKey>,
    /// The drag the rows arm, `None` on a panel mounted without one.
    drag: Option<DragSourceSpec>,
}

impl super::super::private::Sealed for SummaryListSource {}

impl ListSource for SummaryListSource {
    type Key = GuiRowKey;
    type Extra = ();

    fn id(&self) -> &GuiListId {
        &self.id
    }

    fn rows(&self) -> &[ListRow<GuiRowKey, ()>] {
        &self.rows
    }

    /// The panel's rows take no list mechanic (design D3): no header band, no
    /// letter rail, no active row, and no Thumbnails grid.
    fn caps(&self) -> ListCaps {
        ListCaps::default()
    }

    fn sink(&self) -> ListSink<GuiRowKey> {
        self.sink.clone()
    }

    /// The pick the frame carries, so the base reveals it when it moves outside
    /// the five rows the body shows (design D3).
    fn pick(&self) -> Option<&GuiRowKey> {
        self.selected.as_ref()
    }

    fn row_state(&self, row: &ListRow<GuiRowKey, ()>) -> RowState {
        RowState {
            fill: if self.selected.as_ref() == Some(&row.key) {
                RowFill::Selected
            } else {
                RowFill::Rest
            },
            ..RowState::default()
        }
    }

    fn notice(&self) -> Option<&GuiListNoticeFrame> {
        self.notice.as_ref()
    }

    fn drag_source(&self) -> Option<DragSourceSpec> {
        self.drag.clone()
    }
}

/// The List mode body (design D3): the frame's rows at the tree root row's
/// height, over the panel's own scroll and pick.
pub(super) fn summary_list(section: &SectionRef<GuiSummaryFrame>, drag: bool) -> Element {
    let states = consume_context::<ListStates>();
    let link = consume_context::<CoreLink>();
    let frame = &**section;
    let id = frame.id.clone();
    let heights = RowHeights::uniform(SUMMARY_ROW_HEIGHT_PX);

    // The panel's acts (design D1 of `library-summary-panel`): every row act
    // names the panel's own list, so the core resolves it beside the main
    // list's and no painter names a destination.
    let send = use_callback({
        let link = CoreLink::clone(&link);
        move |intent: GuiListIntent| link.list(intent)
    });
    let key_row = use_callback(|key: GuiRowKey| key);
    let sink = ListSink::new(id.clone(), send, key_row);

    // The rows the body paints: the frame's own, rebuilt only when the frame's
    // section handle changes.
    let cached = use_list_rows(SectionRef::clone(section), heights, Some(&sink), || {
        frame
            .rows
            .iter()
            .cloned()
            .map(|row| ListRow::from_frame(row, ()))
            .collect()
    });
    let rows: Arc<[ListRow<GuiRowKey, ()>]> = Arc::clone(&cached.rows);
    let selected = frame.selected.clone();
    let drag_source = use_enqueue_source(drag, Arc::clone(&rows), &sink);
    let source = SummaryListSource {
        id: id.clone(),
        rows: Arc::clone(&rows),
        sink: sink.clone(),
        notice: frame.notice.clone(),
        selected: selected.clone(),
        drag: drag_source,
    };

    // The two DOM reports the scroller owes its own scroll store (design D11):
    // the measured box, which the five-row window follows, and the native
    // offset.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let on_measure = use_callback(move |(width, height): (f32, f32)| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            selected.as_ref(),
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

    // The body reports the rows it paints for their art, so the panel's own
    // thumbnails load beside the main list's rather than through it.
    let reports_art = frame.rows.iter().any(|row| row.art.is_some());
    let wiring = ViewportWiring {
        collapse: Collapse::default(),
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport: use_signal(ListBox::default),
        padding: SUMMARY_PADDING.to_owned(),
        on_measure,
        on_scroll,
        report_rows_in_view: reports_art,
    };

    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-col",
            "data-summary-list": "",
            // The row fills are the Library list's own (design D3): the panel's
            // rows are that list's rows, painted at the same heights, so a
            // selected or marked row reads the same on both.
            style: "{LIST_TOKENS} height: 100%;",
            {list_viewport(&wiring)}
        }
    }
}

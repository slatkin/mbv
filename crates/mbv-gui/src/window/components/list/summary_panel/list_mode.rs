//! The summary panel's List mode body (design D6 of `gui-ui-refresh`): three
//! `48 px` rows inside the panel's fixed `152 px` body, over the panel's own
//! scroll.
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
//! `GuiListIntent` on that identity, which the core admits beside the main
//! list's.
//!
//! The rows carry no Fact columns, no List layout and no tree depth: the panel
//! paints the compact row its destinations already paint, and its own scroller
//! takes no vertical padding of its own, so the rows the body's `4 px` inset
//! leaves fill the viewport exactly.

use std::borrow::Cow;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiListNoticeFrame, GuiListRowFrame, GuiRowKey};
use crate::bridge::frame::summary::GuiSummaryFrame;
use crate::window::components::list::enqueue_source::use_enqueue_source;
use crate::window::components::list::row::LIST_TOKENS;
use crate::window::components::list::viewport::{
    Collapse, RowHeights, ViewportWiring, list_viewport, use_list_rows,
};
use crate::window::components::list::{ListCaps, ListRow, ListSink, ListSource, RowFill, RowState};
use crate::window::components::list_drag::DragSourceSpec;
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;

use super::{SUMMARY_LIST_PAD_PX, SUMMARY_ROW_HEIGHT_PX, summary_sink};

/// The scroller's padding, as CSS spells it (design D6): the panel's content
/// line at the right, where the list's own scrollbar paints, and no vertical
/// padding at all, because the body's own inset leaves the viewport its three
/// rows exactly.
const SUMMARY_PADDING: &str = "0 8px 0 0";

/// One frame's rows, as the row cache keys them (design D3): the allocation the
/// frame hands out, so a pick, a notice, or a mode repaint mints a new frame over
/// the same rows and re-clones none, and a changed row list is a new allocation.
/// The handle stays held, so no later row list can be taken for this one.
#[derive(Debug, Clone)]
struct RowsRef(Arc<[GuiListRowFrame]>);

impl PartialEq for RowsRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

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
    /// the three rows the body shows (design D6).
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

/// The props of the summary panel's List mode body.
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct SummaryListProps {
    /// The frame whose rows the body paints.
    pub section: SectionRef<GuiSummaryFrame>,
    /// Whether the body's rows arm the window's one `Enqueue` drag, as the
    /// Library panel's main list does (`gui-native-drag-and-drop` design D3).
    #[props(default)]
    pub drag: bool,
}

/// The List mode body (design D3): the frame's rows at the tree root row's
/// height, over the panel's own scroll and pick.
#[component]
pub(super) fn SummaryList(props: SummaryListProps) -> Element {
    let section = props.section;
    let drag = props.drag;
    let frame = &*section;
    let states = consume_context::<ListStates>();
    let id = frame.id.clone();
    let heights = RowHeights::uniform(SUMMARY_ROW_HEIGHT_PX);

    // The panel's acts (design D1 of `library-summary-panel`): every row act
    // names the panel's own list, so the core resolves it beside the main
    // list's and no painter names a destination.
    let sink = summary_sink(frame);
    let selected = frame.selected.clone();

    // The rows the body paints: the frame's own, rebuilt only when the frame
    // hands out another row list. The art report follows that build, so a paint
    // that reuses the rows scans nothing.
    let mut reports_art = use_hook(|| CopyValue::new(false));
    let cached = use_list_rows(
        RowsRef(Arc::clone(&frame.rows)),
        heights,
        Some(&sink),
        || {
            let rows: Vec<ListRow<GuiRowKey, ()>> = frame
                .rows
                .iter()
                .cloned()
                .map(|row| ListRow::from_frame(row, ()))
                .collect();
            reports_art.set(rows.iter().any(|row| row.art.is_some()));
            rows
        },
    );
    let reports_art = *reports_art.peek();
    let rows: Arc<[ListRow<GuiRowKey, ()>]> = Arc::clone(&cached.rows);
    let drag_source = use_enqueue_source(drag, Arc::clone(&rows), &sink);
    let source = SummaryListSource {
        id: id.clone(),
        rows: Arc::clone(&rows),
        sink,
        notice: frame.notice.clone(),
        selected: selected.clone(),
        drag: drag_source,
    };

    // The two DOM reports the scroller owes its own scroll store (design D11):
    // the measured box, which the three-row window follows, and the native
    // offset.
    let on_measure = use_callback({
        let states = states.clone();
        let id = id.clone();
        let rows = Arc::clone(&rows);
        let layout = cached.layout.clone();
        move |(width, height): (f32, f32)| {
            states.measure(&id, &rows, &layout, selected.as_ref(), width, height);
        }
    });
    let total = cached.layout.total();
    let on_scroll = use_callback({
        let states = states.clone();
        let id = id.clone();
        move |top: f32| states.set_scroll(&id, total, top)
    });

    // The body reports the rows it paints for their art, so the panel's own
    // thumbnails load beside the main list's rather than through it.
    let wiring = ViewportWiring {
        collapse: Collapse::default(),
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport: use_signal(ListBox::default),
        padding: Cow::Borrowed(SUMMARY_PADDING),
        on_measure,
        on_scroll,
        report_rows_in_view: reports_art,
    };

    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-col",
            "data-summary-list": "",
            // The row fills are the Library list's own (design D6): the panel's
            // rows are that list's rows, painted at the same heights, so a
            // selected or marked row reads the same on both. The body's inset
            // leaves the viewport exactly the three rows it shows.
            style: "{LIST_TOKENS} height: 100%; box-sizing: border-box; padding: {SUMMARY_LIST_PAD_PX}px 0;",
            {list_viewport(&wiring)}
        }
    }
}

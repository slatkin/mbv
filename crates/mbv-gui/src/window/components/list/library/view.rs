//! LIBRARY LIST's view (design D1, D2, D4, D6, D7, D10, D11): the level's one
//! entry, over one neutral frame.
//!
//! The view builds the list's data — its filtered rows, its heights, its rail,
//! its notice, its sink, and the drag the panel's flag makes its rows arm — and
//! paints the base's viewport with it, the rail beside the scroller, and the
//! header band above both. The scroll position, the filter text, the pick, and
//! the open nodes come from the window's list map, and the three DOM reports go
//! back into it: the measured viewport, the native offset, and the rows in view
//! (which the base sends to the core as the row art scope's report, design D6).
//!
//! The level's look is a value at this root (design D10): a lettered list keeps
//! the base's letter-heading tokens, and a list whose headings are section names
//! paints the section tokens, which is the look Home's headings paint today. The
//! rail's tokens are the level's own. No colour, size, or radius is named
//! outside a token.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListFrame, GuiListId, GuiListNoticeKind, GuiRowKey};
use crate::bridge::frame::summary::GuiSummaryFrame;
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct, GuiListIntent};
use crate::gui_core::GuiListLayout;
use crate::window::channel::CoreLink;
use crate::window::components::list::enqueue_source::use_enqueue_source;
use crate::window::components::list::library::grid::library_rows;
use crate::window::components::list::library::header::library_list_header;
use crate::window::components::list::library::heights::library_heights;
use crate::window::components::list::library::rail::LibraryLetterRail;
use crate::window::components::list::library::rows::rail_entries;
use crate::window::components::list::library::source::{LibraryListSource, painted_pick};
use crate::window::components::list::summary_panel::LibrarySummaryPanel;
use crate::window::components::list::viewport::{
    Collapse, RowLayout, ViewportWiring, layout_change_scroll_top, list_viewport, remap_scroll_top,
    reset_scroll_top, use_list_rows,
};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::layout::length_moved;
use crate::window::list_states::{ListStates, PaintedLayout, SelectionSeed};
use crate::window::sections::SectionRef;

#[cfg(test)]
mod tests;

/// The shell's padding, in logical pixels, at each of its sides: the value the
/// scroller's padding spells in CSS, in the one place a reader can add it up.
pub(super) const SHELL_PADDING_PX: f32 = 8.0;

/// The scroller's horizontal padding, in logical pixels, at each side: the left
/// edge every row's fill starts from and the right edge it ends before. The left
/// side is the list's own edge (user request 2026-12-11), so a row's fill and its
/// stripe run to the panel's edge while its text keeps the row's own inset. The
/// right side is the gutter the list's scrollbar paints in, so no row text sits
/// under the thumb, with a letter rail beside the list or without one. The
/// scroller's own padding, the row width its rows are fitted to, and the pinned
/// band over its top all read this one fact, so a pinned row cannot drift from
/// the row it stands in for.
#[must_use]
pub(super) fn scroller_inset_px() -> (f32, f32) {
    (0.0, SHELL_PADDING_PX)
}

/// The scroller's padding as CSS spells it, from [`scroller_inset_px`]: the
/// shell's padding above the rows and its right inset, and none at the list's
/// left and bottom edges (user request 2026-12-11), so a row's fill runs to
/// them while its text keeps the row's own inset.
#[must_use]
pub(super) fn scroller_padding() -> String {
    let (left, right) = scroller_inset_px();
    format!("{SHELL_PADDING_PX}px {right}px 0 {left}px")
}

/// The row width a list's scroller leaves, in logical pixels, from the width
/// the shell measured: the scroller's own horizontal padding comes off, because
/// the row inside it spends no padding of its own for the fit to reserve
/// (gui-library-first-layout design D8).
#[must_use]
pub(super) fn row_width(measured: f32) -> f32 {
    let (left, right) = scroller_inset_px();
    (measured - left - right).max(0.0)
}

/// The section-heading look a list whose frame carries no rail paints: the
/// heading cells' type values, which the base's heading reads (design D10).
pub(super) const SECTION_HEADING_TOKENS: &str = "--list-heading-padding: 0 8px 4px; --list-heading-family: inherit; --list-heading-weight: 600; --list-heading-spacing: 0.06em; --list-heading-transform: uppercase; --list-heading-tone: var(--canvas-muted);";

/// The Library list's own tokens, which the flat list and the tree list both set
/// at their root: the list draws no rule over its first row (user request
/// 2026-12-11), so the heading line with the filter and the rows meet without a
/// line between them; and its fills (tree-list-visual-hierarchy design D3; user
/// request 2026-12-14): a top-level row rests on the level-1 fill, a row inside
/// a well rests on the well's darker fill, and every Library row, flat or tree,
/// selects on the same raised fill. A row paints through `row_fill` alone. The
/// summary panel sets them too, because its rows are the same rows
/// (`library-summary-panel` design D3).
pub(in crate::window::components::list) const LIST_TOKENS: &str = "--list-frame-divider: 0; --list-row-fill: var(--ef-bg0); --list-row-fill-nested: var(--ef-bg-dim); --list-row-fill-selected: var(--ef-bg2);";

/// The height a list's painted content takes when nothing caps it (task 6.4c):
/// its one notice line, its rows at the level's heights, and the shell's
/// padding. A consumer that shows a list in a card sizes the card to this
/// height, so the card holds the rows it painted and the list's own scroller
/// holds the rest — the Search results dropdown's rule, which paints a list in
/// the dropdown instead of a scroller of its own. A Thumbnails list's heights
/// come from its measured width ([`grid`](super::grid)), which this rule holds
/// none of, so it sizes no Thumbnails list; the lists it sizes offer no List
/// layout.
#[must_use]
pub fn library_list_content_height(frame: &GuiListFrame) -> f32 {
    let heights = library_heights(frame);
    let rows: f32 = frame.rows.iter().map(|row| heights.height(row.role)).sum();
    // A load's spinner sits over the rows, so it adds height only to a list
    // with no row to sit over.
    let notice = frame
        .notice
        .as_ref()
        .filter(|notice| notice.kind != GuiListNoticeKind::Loading || frame.rows.is_empty())
        .map_or(0.0, |_| super::super::notice::NOTICE_HEIGHT_PX);
    notice + rows + SHELL_PADDING_PX
}

/// One Library destination's list (design D1, D4): the header band, the
/// destination's summary panel where it has one, the rows over native scroll,
/// and the letter rail where the frame carries one.
///
/// `drag` makes the level an `Enqueue` drag source (`gui-native-drag-and-drop`
/// design D3): the Library panel passes it to the list it paints, and the Search
/// results list passes nothing, so its rows arm no drag.
///
/// `summary` is the destination's summary panel frame (`library-summary-panel`
/// design D2): the panel paints fixed between the header and the scroller, so
/// the `/` filter and the scroll below it leave it alone. The Search results and
/// the Playlists screen pass none and paint the list alone.
#[component]
pub fn LibraryListView(
    section: SectionRef<GuiListFrame>,
    #[props(default)] drag: bool,
    #[props(default)] summary: Option<SectionRef<GuiSummaryFrame>>,
) -> Element {
    let states = consume_context::<ListStates>();
    let link = consume_context::<CoreLink>();
    let frame = &*section;
    let id = frame.id.clone();
    if states.peek_state(&id).selection_seed == SelectionSeed::Pending
        && let Some(selected) = frame.selected.as_ref()
        && frame.rows.iter().any(|row| &row.key == selected)
    {
        states.apply_selection_seed(&id, selected, &[], None);
    }
    let state = states.state(&id);
    let heights = library_heights(frame);
    let lettered = frame.letters.is_some();

    // The list's acts (design D7): every row and control sends one act for this
    // list, so no painter names a destination. A sort reorders the whole list,
    // so the list returns to its first row as the old painters did
    // (gui-flat-list-sort design D7): the offset is the window's own (design
    // D11), and the rows are the core's.
    // Every callback here is the scope's one (`use_callback`): a plain
    // `Callback::new` registers a new entry with the scope owner per render and
    // frees it only when the scope drops, so a re-rendering view would leak one
    // per render.
    let send = use_callback({
        let link = CoreLink::clone(&link);
        let id = id.clone();
        let sort_states = states.clone();
        let sort_id = id.clone();
        move |act: GuiListAct| {
            if matches!(act, GuiListAct::Header(GuiListHeaderAct::Sort(_))) {
                reset_scroll_top(sort_states.store(&sort_id));
            }
            link.list(GuiListIntent::new(id.clone(), act));
        }
    });
    // The window writes the row its own press picked (design D11): the measure
    // scrolls the pressed row into view. The fill itself is the core's pick,
    // which the frame carries (design D6), so the act still goes to the core
    // and the next frame moves the fill with the Hero.
    let on_intent = use_callback({
        let link = CoreLink::clone(&link);
        let pick_states = states.clone();
        let pick_id = id.clone();
        move |intent: GuiListIntent| {
            if let GuiListAct::Press(key) = &intent.act {
                pick_states.select(&pick_id, Some(key.clone()));
            }
            link.list(intent);
        }
    });
    let key_row = use_callback(|key: GuiRowKey| key);
    let sink = ListSink::new(id.clone(), on_intent, key_row);

    // The painted rows and the rail over them (design D6, D11): the frame's
    // rows, narrowed by the list's filter text. Both are a function of the
    // frame's revision and the filter, so a scroll — which re-renders this view
    // through the list map — paints the rows that revision already built.
    // The row width the columns fit into (design D8): the scroller's measured
    // border box less its horizontal padding, so a width change rebuilds the
    // row model in the next frame. A Thumbnails list reads the same width for
    // its grid (design D9): its rows are display rows, and a display row states
    // its own height from that width.
    let rows_width = row_width(states.scroll(&id).viewport_width);
    let cached = use_list_rows(
        (
            SectionRef::clone(&section),
            state.filter.clone(),
            rows_width,
        ),
        heights,
        Some(&sink),
        || library_rows(frame, &state.filter, rows_width),
    );
    let rows: Arc<[ListRow<GuiRowKey, ()>]> = Arc::clone(&cached.rows);
    states.settle_reveal(&id, &rows, &cached.layout, 0.0);
    // The row this list paints as its pick (design D6): the core's pick where
    // the frame carries one, else the row the window's press picked — unless the
    // summary panel above it holds a pick of its own (design D7 of
    // `library-summary-panel`), which then highlights alone.
    let summary_pick = summary
        .as_ref()
        .and_then(|summary| summary.selected.as_ref());
    let picked = painted_pick(frame, &state, summary_pick);
    // A width or a List layout change rebuilds the grid (design D9): the display
    // row that holds a row moves, so a layout change follows the frame's pick
    // and a width change remaps the offset by row key before the viewport below
    // windows the rows and reports them.
    use_grid_remap(
        &states,
        &id,
        PaintedModel {
            kind: frame.header.layout,
            row_width: rows_width,
            rows: Arc::clone(&rows),
            layout: cached.layout.clone(),
        },
        frame.selected.as_ref(),
    );
    // The painted facts the window's movement keys measure against (design D3):
    // a flat list has no open facts, so the key step reads the layout alone.
    states.publish_painted(
        &id,
        PaintedLayout {
            layout: cached.layout.clone(),
            keys: None,
            open: None,
            parents: None,
        },
    );
    // The drag the level's rows arm (`gui-native-drag-and-drop` design D3): the
    // panel's flag decides whether this list is a source at all, so the Search
    // results list paints the same level and arms none.
    let drag_source = use_enqueue_source(drag, Arc::clone(&rows), &sink);
    let source = LibraryListSource::new(
        id.clone(),
        Arc::clone(&rows),
        frame.notice.clone(),
        picked.clone(),
        state.clone(),
        lettered,
        sink,
        drag_source,
    );

    // The three DOM reports (design D11): the measured viewport, the native
    // offset, and the rows in view.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    // The resize keeps the picked row in view (design D2, D9): the layout's span
    // is the display row that holds it, so a Thumbnails tile is revealed with
    // its whole tile row.
    let selected = picked;
    let on_measure = use_callback(move |(width, height): (f32, f32)| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            selected.as_ref(),
            width,
            height,
        );
        measure_states.settle_reveal(&measure_id, &measure_rows, &measure_layout, 0.0);
    });
    let scroll_states = states.clone();
    let scroll_id = id.clone();
    let total = cached.layout.total();
    let on_scroll = use_callback(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, total, top);
    });
    // Whether the rows report their art set (gui-delineated-rows design D7): a
    // list whose rows paint a thumb fetches it, and a list whose rows paint none
    // — the Search results — reports nothing, so the core is asked for no art
    // it would never paint.
    let reports_art = frame.rows.iter().any(|row| row.art.is_some());
    let wiring = ViewportWiring {
        collapse: Collapse::default(),
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport: use_signal(ListBox::default),
        padding: scroller_padding(),
        on_measure,
        on_scroll,
        report_rows_in_view: reports_art,
    };

    // The rail (design D6): a name-sorted list's letters, each anchored on its
    // first painted row; a press scrolls that row into view. The jump is the
    // scope's callback whether or not the frame carries letters, so the hook
    // order stays fixed across a list that gains them.
    let jump_states = states.clone();
    let jump_id = id.clone();
    let jump_rows = Arc::clone(&rows);
    let jump_layout = cached.layout.clone();
    let jump = use_callback(move |key: GuiRowKey| {
        // A flat list pins no band above its rows.
        jump_states.reveal(&jump_id, &jump_rows, &jump_layout, &key, 0.0);
    });
    let rail = frame.letters.as_ref().map(|letters| {
        let entries = rail_entries(&rows, letters, frame.header.layout.unwrap_or_default());
        (!entries.is_empty()).then(|| {
            rsx! {
                LibraryLetterRail {
                    letters: entries,
                    jump,
                }
            }
        })
    });
    let rail = rail.flatten();

    // The base or the rail, inside the row that holds both.
    let shell = rsx! {
        div {
            class: "flex min-h-0 flex-1",
            style: "overflow: hidden;",
            {list_viewport(&wiring)}
            {rail}
        }
    };

    let tokens = if lettered { "" } else { SECTION_HEADING_TOKENS };
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            style: "{LIST_TOKENS}{tokens}",
            "data-library-list": "",
            {library_list_header(frame, &state, &states, send)}
            if let Some(summary) = summary {
                LibrarySummaryPanel { section: summary, drag }
            }
            {shell}
        }
    }
}

/// The row model one render painted (gui-library-first-layout design D9): the
/// List layout, the row width its rows were built from, and the rows and their
/// layout. A Thumbnails list's display rows come from the measured width, so a
/// width change moves every row after the first tile row and the offset the user
/// held then points at a different row; the view keeps the previous model to map
/// the row it showed onto the row model this render built.
#[derive(Clone)]
struct PaintedModel {
    /// The List layout the rows were built for, `None` on a list that offers
    /// none.
    kind: Option<GuiListLayout>,
    /// The row width the grid and the Fact columns were built at, in logical
    /// pixels.
    row_width: f32,
    /// The rows this render paints, in paint order.
    rows: Arc<[ListRow<GuiRowKey, ()>]>,
    /// Their display rows' top edges and heights.
    layout: RowLayout,
}

/// What a render changed about the list's grid (gui-library-first-layout design
/// D9): the List layout itself, the row width its display rows were built at, or
/// nothing at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridChange {
    /// Neither moved: every row paints in the display row it did.
    None,
    /// The List layout is not the one the render before painted (design D9): the
    /// display rows, their widths, and their heights are all new, so the offset
    /// follows the frame's pick.
    Layout,
    /// The List layout is the same and its Thumbnails row width moved (design
    /// D9): every row after the first tile row paints in another display row, so
    /// the first in-view row anchors the offset.
    Width,
}

/// What `after` is against `before` (gui-library-first-layout design D9): a List
/// layout change into, out of, or between layouts; a row width change while the
/// layout is the Thumbnails grid's; or no change. A filter and a frame refresh
/// rebuild the rows without moving them between display rows, and the Compact
/// and Large layouts' rows share one row model, so neither moves the offset.
fn grid_change(before: &PaintedModel, after: &PaintedModel) -> GridChange {
    if before.kind != after.kind {
        return GridChange::Layout;
    }
    let thumbnails = after.kind == Some(GuiListLayout::Thumbnails);
    if thumbnails && length_moved(Some(before.row_width), after.row_width) {
        return GridChange::Width;
    }
    GridChange::None
}

/// Keep the list on the row the user was looking at across a change of the grid
/// (gui-library-first-layout design D9). A List layout change rebuilds every
/// row, so the offset follows `picked` — the display row that holds it, scrolled
/// fully into view, else the list's top ([`layout_change_scroll_top`]). A width
/// change keeps the row order, so the first in-view row anchors the offset by
/// its key ([`remap_scroll_top`]). Either write goes through the list's own
/// scroll path, which holds it inside the new range, and lands before the
/// viewport built below reads the offset, so the base windows the corrected grid
/// — and reports its rows in view — in the same render; a width change whose new
/// model holds no anchor leaves the clamped offset alone.
fn use_grid_remap(
    states: &ListStates,
    id: &GuiListId,
    model: PaintedModel,
    picked: Option<&GuiRowKey>,
) {
    let mut previous: CopyValue<Option<PaintedModel>> = use_hook(|| CopyValue::new(None));
    let before = previous.peek().as_ref().cloned();
    if let Some(before) = before {
        let scroll = states.scroll(id);
        let total = model.layout.total();
        match grid_change(&before, &model) {
            GridChange::None => {}
            GridChange::Layout => {
                let scroll_top = layout_change_scroll_top(
                    &model.rows,
                    &model.layout,
                    picked,
                    scroll.scroll_top,
                    scroll.viewport_height,
                );
                states.set_scroll(id, total, scroll_top);
            }
            GridChange::Width => {
                if let Some(scroll_top) = remap_scroll_top(
                    &before.rows,
                    &before.layout,
                    &model.rows,
                    &model.layout,
                    scroll.scroll_top,
                    scroll.viewport_height,
                ) {
                    states.set_scroll(id, total, scroll_top);
                }
            }
        }
    }
    previous.set(Some(model));
}

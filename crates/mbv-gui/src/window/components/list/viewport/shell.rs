//! LIST BASE's scroll shell (design D3, D11): the virtual window over the rows,
//! the spacers that hold the scroll range of the rows outside it, and the
//! reports only the DOM can make — the measured viewport height, the scroll
//! content's height (the two `onresize` events the cursor reveal follows, D5),
//! the native scroll offset, and the rows in view.
//!
//! The shell is a plain render function, not a component, for the reason its
//! predecessor (`library_virtual_list`) is: its hooks attach to the calling
//! list's own scope, and a Dioxus component boundary would skip the repaint the
//! rows' own state reads need.
//!
//! The viewport is the Library list's algorithm, made the base's (design D3):
//! only the rows that intersect the measured viewport paint, and the two
//! spacers hold the range of the rest. The row heights are the level's own
//! ([`RowHeights`], keyed by role), so the shell paints each row's box at the
//! height the window measured it at.
//!
//! Every row paints through the base's [`RowHost`], which owns the row's shape,
//! its cells, its fills, its play mark, and its hover actions. A
//! row's `li` box, its height, and its pointer marker are the viewport's own, so
//! the marker and the window always agree, and the host paints no second height.
//!
//! The row press arms the window's one drag (design D3, `press`): a plain
//! primary press on a row of a source list hands the window's session the rows
//! the level's rule carries, the card the row paints, and the offset the user
//! grabbed it at. The window root captures the pointer and drives the drag
//! (`gui-native-drag-and-drop` design D2), so the shell paints no drag of its
//! own; a list that turns `ActiveRow` on paints the row the playhead is on with
//! the active fill.

use std::borrow::Cow;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::frame::list::{GuiListNoticeFrame, GuiListNoticeKind};
use crate::bridge::intent::GuiListAct;
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::host::RowHost;
use crate::window::components::list::notice::{list_notice, loading_overlay};
use crate::window::components::list::private::RowPainter;
use crate::window::components::list::viewport::cached::ListRows;
use crate::window::components::list::viewport::drop_line::{insertion_line_style, insertion_y};
use crate::window::components::list::viewport::heights::RowHeights;
use crate::window::components::list::viewport::press::{PressFacts, RowPress};
use crate::window::components::list::viewport::scroll::{ListScroll, clamp_scroll_top_to};
use crate::window::components::list::viewport::scrollbar::list_scrollbar;
use crate::window::components::list::viewport::window::{ListWindow, RowLayout, rows_in_view_keys};
use crate::window::components::list::{
    ListRow, ListSink, ListSource, RowFill, TileBox, marked_state, painted_state, role_takes_press,
};
use crate::window::components::list_drag::ListDragSession;
use crate::window::components::list_drag::resolve::{ListBox, RowBoxes};
use crate::window::input::f32_from_f64;
use crate::window::pointer_target::{LIST_ATTRIBUTE, ROW_ATTRIBUTE};
use crate::window::sections::Sections;

use super::box_drag::{BoxFacts, BoxGesture, BoxRect, BoxState, use_box_state, viewport_box};

mod reveal;

use reveal::{use_measure_unmeasured, use_reveal_on_resize, use_scroll_clamp, use_scroll_mirror};

/// The slide of a list's content while rows above an opened row shrink out.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Collapse {
    /// The height the content slides down by, `0` on a list with no such rows.
    pub shift: f32,
    /// Which of the stylesheet's two identical animations runs.
    pub alternate: bool,
}

/// The viewport's inputs (design D3, D11): the list it scrolls, the level's
/// heights, the scroll position the list's state holds, the store that position
/// lives in, its padding, and the two DOM facts it reports back.
#[derive(Debug, Clone)]
pub struct ViewportWiring<'a, S: ListSource> {
    /// The list the viewport paints: its identity, its capabilities, its sink,
    /// and its row facts.
    pub source: &'a S,
    /// The level's rows and their layout, from the level's cache of them.
    pub cached: &'a ListRows<S::Key, S::Extra>,
    /// The level's heights, keyed by row role.
    pub heights: RowHeights,
    /// The list's scroll position, from the state that owns it.
    pub scroll: ListScroll,
    /// The list's scroll store, which a drag reads live: a wheel while a row
    /// drags moves the offset the pointer resolves against.
    pub store: Signal<ListScroll>,
    /// The list's measured box in the window's client pixels, which the shell
    /// writes on every measure and a drop target registers with the window's
    /// drag session (gui-native-drag-and-drop design D4).
    pub viewport: Signal<ListBox>,
    /// The scroller's padding, as CSS spells it: a level's own constant stays
    /// its static string, so a repaint allocates none.
    pub padding: Cow<'static, str>,
    /// The measured viewport, reported to the list's scroll store: the
    /// scroller's border box as its width and height in pixels, which the
    /// rows in view, a flat list's Fact columns, and its Large row all read.
    pub on_measure: Callback<(f32, f32)>,
    /// The native scroll offset, reported to the list's scroll store.
    pub on_scroll: Callback<f32>,
    /// Whether the list reports its rows in view to the core, through its sink.
    pub report_rows_in_view: bool,
    /// Whether the list's pick is kept in the viewport rather than rested at its
    /// top edge: the pick is a navigation's row on a Library destination, and
    /// the window's own highlight on the Search results.
    pub keep_pick_in_view: bool,
    /// The content's slide while rows above shrink out.
    pub collapse: Collapse,
}

/// The list's scroll shell over its rows (design D3): the list's notice line,
/// the window, the spacers, the measured height, the native offset, and the
/// rows-in-view report. Every row paints through the base's [`RowHost`], and the
/// rows of a list that is a drag source arm the window's drag on a plain primary
/// press (design D3, `press`).
pub fn list_viewport<S>(wiring: &ViewportWiring<'_, S>) -> Element
where
    S: ListSource,
    S::Extra: RowPainter,
{
    let mut mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let rows: &[ListRow<S::Key, S::Extra>] = &wiring.cached.rows;
    let layout = &wiring.cached.layout;
    // A load paints over the rows; every other notice is a line above them.
    let (loading, notice) = notice_parts(wiring.source.notice().cloned());
    // The list's whole painted height, and the scroll position held inside the
    // range it leaves now: Blitz clamps the scroller's own offset when the
    // content shrinks and sends no `scroll`, so the shell clamps the store.
    let total = layout.total();
    let view = held_in_range(wiring.scroll, total, !rows.is_empty());
    use_scroll_clamp(wiring.store, wiring.scroll.scroll_top, view.scroll_top);
    let padding = &wiring.padding;
    let sink = wiring.source.sink();
    // The core's marks for this list, from the section the ledger builds over
    // the mark store: a row the set names paints the marked fill. The Queue
    // carries its own marks in its own frame, so it reads an empty set here and
    // its level's row state paints them.
    let marked = marked_rows(sink.list());

    // The list's measured box, which the rows in view, a flat list's Fact
    // columns, and a row press read, and which a drop target registers with the
    // window's drag session, and the row a pointer last pressed in this
    // list: a press moves the core's pick to the row under the pointer, and that
    // pick change is no navigation, so the pick reveal leaves the row where the
    // user sees it.
    let viewport = wiring.viewport;
    let pressed: Signal<Option<S::Key>> = use_signal(|| None);
    // The row press's facts (design D3): the level's source, the window's
    // session, the list's box, and the row table a press names its row's place
    // in. The table is the level's row build's — it built one because it passed
    // its sink.
    let boxes = wiring.cached.boxes().cloned();
    let press = PressFacts {
        session: try_consume_context::<ListDragSession>(),
        source: wiring.source.drag_source(),
        list: sink.list().clone(),
        viewport,
        boxes: boxes.clone(),
        scroll_top: view.scroll_top,
    };
    // The drop line this list paints (gui-native-drag-and-drop design D7): one
    // absolutely positioned element in the scroll content at the hovered
    // position's content y, so it scrolls with the rows and does not depend on
    // which rows are mounted. A position on another list, or no position —
    // including a no-op one — paints no line.
    let insertion_y = insertion_y(press.session.as_ref(), sink.list(), boxes.as_ref());

    // The rows in view: only these paint, so a long list stays fast. The
    // window's keys and the open parents in view are the one report, sent once
    // when it changes.
    let scrolled = painted_window(rows, layout, view, wiring.heights, wiring.collapse.shift);
    let painted = &rows[scrolled.start..scrolled.end];
    report_rows_in_view(rows, painted, scrolled, wiring, &sink);

    // The spacers that hold the list's scroll range while only the rows in view
    // paint.
    let above = layout.top(scrolled.start);
    let below = total - layout.top(scrolled.end);

    // The layout trigger: the scroller's and the scroll content's `onresize`
    // bump it (design D5). The cursor reveal and the scroll mirror follow it.
    let laid_out: Signal<u64> = use_signal(|| 0);
    let (measured_resize, content_resize) = use_reveal_on_resize(
        wiring, mounted, viewport, rows, layout, total, pressed, laid_out,
    );
    use_scroll_mirror(mounted, view.scroll_top, laid_out());
    use_measure_unmeasured(mounted, sink.list().to_string(), view, wiring.on_measure);

    // The scroller's own hooks: the neutral viewport hook the stylesheet and the
    // structure tests read, and the list marker, whose token is the list
    // instance's id (design D8).
    let list_attrs = scroller_attrs(sink.list());
    let on_scroll = wiring.on_scroll;
    let shift = wiring.collapse.shift;
    let content_attrs = collapse_attrs(wiring.collapse);

    // The drag box: a press that is no row's move arms it, and the release sends
    // the rows it crossed.
    let box_state = use_box_state();
    let (box_handlers, box_rect) = box_gesture(wiring, mounted, boxes.clone(), &marked, box_state);

    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            if let Some(notice) = notice {
                {list_notice(&notice)}
            }
            div {
                class: "min-h-0 flex-1",
                // The scroller's box is the containing block of the list's own
                // scrollbar, which paints over its right edge (design D3).
                style: "position: relative; display: flex; flex-direction: column;",
                div {
                    class: "min-h-0 flex-1",
                    // The scroller is the window's own scroll box, and the list
                    // paints the one scrollbar over its right edge (design D3):
                    // Blitz's overlay scrollbar is hidden because it fades out
                    // after its last scroll and refuses the pointer while
                    // hidden, so the list could not be grabbed. Its border box
                    // is the viewport the shell measures (design D5).
                    style: "overflow-y: auto; scrollbar-width: none; box-sizing: border-box; border-top: var(--list-frame-divider); padding: {padding};",
                    onmounted: move |event: Event<MountedData>| mounted.set(Some(event)),
                    onresize: measured_resize,
                    onscroll: move |event: ScrollEvent| on_scroll.call(f32_from_f64(event.scroll_top())),
                    onpointerdown: move |event: PointerEvent| box_handlers.down.call(event),
                    onpointermove: move |event: PointerEvent| box_handlers.motion.call(event),
                    onpointerup: move |event: PointerEvent| box_handlers.up.call(event),
                    onlostpointercapture: move |_: PointerEvent| box_handlers.lost.call(()),
                    ..list_attrs,
                    // The scroll content: the spacers and the rows, whose height is
                    // the list's whole painted height. Its own `onresize` re-runs
                    // the cursor reveal when the content changes height under a
                    // viewport that did not resize (design D5).
                    ol {
                        style: "position: relative; list-style: none; margin: 0; padding: 0; --list-collapse-shift: {shift}px;",
                        onresize: content_resize,
                        ..content_attrs,
                        li {
                            style: "height: {above}px;",
                            "aria-hidden": "true",
                        }
                        for run in display_runs(painted) {
                            {painted_row(wiring, &run, &press, pressed, &marked)}
                        }
                        li {
                            style: "height: {below}px;",
                            "aria-hidden": "true",
                        }
                        if let Some(rect) = box_rect {
                            div {
                                style: rect.style(),
                                "data-list-box": "",
                            }
                        }
                        if let Some(y) = insertion_y {
                            div {
                                style: insertion_line_style(y),
                                "data-list-insertion": "",
                            }
                        }
                    }
                }
                {list_scrollbar(total, view, wiring.store, &sink.list().to_string())}
                if let Some(loading) = loading {
                    {loading_overlay(&loading)}
                }
            }
        }
    }
}

/// The list's drag box: its handlers over the list's own facts, and the
/// rectangle it paints now.
fn box_gesture<S: ListSource>(
    wiring: &ViewportWiring<'_, S>,
    mounted: Signal<Option<Event<MountedData>>>,
    boxes: Option<RowBoxes>,
    marked: &[GuiRowKey],
    state: BoxState,
) -> (BoxGesture, Option<BoxRect>) {
    let facts = BoxFacts {
        // A list that paints no box — the Snapcast screen, whose own marks and
        // own press rule are its own — arms none.
        boxes: wiring.source.drag_box().then_some(boxes).flatten(),
        movable: movable_rows(wiring, marked),
        viewport: wiring.viewport,
        store: wiring.store,
        gesture: try_consume_context::<DragGesture>(),
        mounted,
        sender: wiring.source.sink().sender(),
    };
    viewport_box(&facts, state)
}

/// The rows a press starts a row move from: every row the list holds in its
/// selection — the row it paints as picked, the row the core selected, a row its
/// own state marks, and one of the core's marks — that the level's rule carries
/// anyway. A press on any other row, or on the list's empty space, draws the drag
/// box.
fn movable_rows<S: ListSource>(
    wiring: &ViewportWiring<'_, S>,
    marked: &[GuiRowKey],
) -> Arc<[GuiRowKey]> {
    let Some(source) = wiring.source.drag_source() else {
        return Arc::from(Vec::new());
    };
    let sink = wiring.source.sink();
    let picked = wiring.source.pick().map(|pick| sink.row_key(pick.clone()));
    let mut keys: Vec<GuiRowKey> = wiring
        .cached
        .rows
        .iter()
        .filter(|row| {
            held_by_list(wiring.source.row_state(row).fill)
                || picked.as_ref() == Some(&sink.row_key(row.key.clone()))
        })
        .map(|row| sink.row_key(row.key.clone()))
        .collect();
    keys.extend(marked.iter().cloned());
    keys.retain(|key| !source.rows(key.clone()).is_empty());
    keys.into()
}

/// Whether a row's fill names it as part of the list's selection: its pick, or
/// one of its marks.
fn held_by_list(fill: RowFill) -> bool {
    matches!(fill, RowFill::Selected | RowFill::Marked)
}

/// The list's two notice slots: a load paints over the rows, and every other
/// notice is a line above them.
fn notice_parts(
    notice: Option<GuiListNoticeFrame>,
) -> (Option<GuiListNoticeFrame>, Option<GuiListNoticeFrame>) {
    match notice {
        Some(notice) if notice.kind == GuiListNoticeKind::Loading => (Some(notice), None),
        notice => (None, notice),
    }
}

/// Report the rows in view, the list's keys, and its open parents, once the
/// report changes: the core's row-art scope and its page keys read it.
fn report_rows_in_view<S: ListSource>(
    rows: &[ListRow<S::Key, S::Extra>],
    painted: &[ListRow<S::Key, S::Extra>],
    scrolled: ListWindow,
    wiring: &ViewportWiring<'_, S>,
    sink: &ListSink<S::Key>,
) {
    let (report, keys, open_parents) = in_view_report(rows, painted, scrolled, wiring, sink);
    let report_sink = report.then(|| sink.clone());
    use_rows_in_view_report(report_sink, keys, open_parents);
}

/// This list's marks, from the section the ledger builds over the mark store: a
/// row the set names paints the marked fill. The Queue carries its own marks in
/// its own frame, so it reads an empty set here and its level's row state paints
/// them.
fn marked_rows(list: &GuiListId) -> Vec<GuiRowKey> {
    try_consume_context::<Sections>()
        .map(|sections| sections.marks.read().marks_of(list).to_vec())
        .unwrap_or_default()
}

/// The scroller's attributes: the neutral viewport hook the stylesheet and the
/// structure tests read, and the list marker, whose token is the list instance's
/// id (design D8).
fn scroller_attrs(list: &GuiListId) -> Vec<Attribute> {
    vec![
        Attribute::new("data-list-viewport", "", None, false),
        Attribute::new(LIST_ATTRIBUTE, list.to_string(), None, false),
    ]
}

/// The list's scroll position with its offset held inside the range of the
/// rows it paints now (change `tree-accordion-animated-toggles`): a close that
/// shrinks the list below its offset leaves the store past the end, and the
/// window would paint the rows below a top spacer the scroller no longer
/// scrolls past. A list that holds no rows keeps its offset, so a list that
/// loads again returns to it.
fn held_in_range(view: ListScroll, total: f32, holds_rows: bool) -> ListScroll {
    if !holds_rows {
        return view;
    }
    ListScroll {
        scroll_top: clamp_scroll_top_to(total, view.scroll_top, view.viewport_height),
        ..view
    }
}

/// The content's mark for a collapse above the opened row: the content starts
/// `shift` up and slides down while the rows shrink (`list-collapse-shift`).
fn collapse_attrs(collapse: Collapse) -> Vec<Attribute> {
    let name = if collapse.alternate { "b" } else { "a" };
    (collapse.shift > 0.0)
        .then(|| Attribute::new("data-list-collapse", name, None, false))
        .into_iter()
        .collect()
}

/// The rows the shell paints (design D3; change
/// `tree-accordion-animated-toggles`): the window over the list, pushed on by the
/// rows a running animation slides below it. A row that moves grows from the top
/// edge the layout gave it, so the rows below it slide down by a height the
/// layout has already given away — painting the next rows covers the strip that
/// would otherwise show at the window's bottom, and the spacers below give back
/// exactly those rows' heights, so the list's scroll range does not move.
///
/// The push is capped at one viewport: no row that slides below it can paint, so
/// a long run of moving rows never mounts the rows below it.
fn painted_window<Key, Extra>(
    rows: &[ListRow<Key, Extra>],
    layout: &RowLayout,
    view: ListScroll,
    heights: RowHeights,
    shift: f32,
) -> ListWindow {
    // The content a collapse above slides into view is painted too.
    let window = layout.window(
        view.scroll_top - shift,
        if view.viewport_height > 0.0 {
            view.viewport_height + shift
        } else {
            0.0
        },
    );
    let moving = rows[window.start..window.end]
        .iter()
        .filter(|row| row.motion.moves())
        .map(|row| heights.of(row))
        .sum::<f32>();
    layout.extended_below(window, moving.min(view.viewport_height.max(0.0)))
}

/// One display row of the window (design D3; gui-library-first-layout design
/// D9): the row that opens it, and the tiles that paint inside that row's box —
/// empty on every row that paints a display row of its own.
struct DisplayRun<'a, Key, Extra> {
    /// The row that opens the display row, and carries its height.
    head: &'a ListRow<Key, Extra>,
    /// The Thumbnails tiles that paint beside the head inside its box.
    tiles: &'a [ListRow<Key, Extra>],
}

/// The painted rows as the display rows they paint (design D9): a Thumbnails
/// tile row as the tile that opens it with the tiles that follow it, and every
/// other row as itself with no tile beside it.
fn display_runs<Key, Extra>(painted: &[ListRow<Key, Extra>]) -> Vec<DisplayRun<'_, Key, Extra>> {
    let mut runs = Vec::new();
    let mut offset = 0;
    while let Some(head) = painted.get(offset) {
        let tiles = painted[offset + 1..]
            .iter()
            .take_while(|row| row.tile.is_some_and(|tile| !tile.head))
            .count();
        runs.push(DisplayRun {
            head,
            tiles: &painted[offset + 1..offset + 1 + tiles],
        });
        offset += 1 + tiles;
    }
    runs
}

/// Paint one display row of the window: its box, its pointer marker and height,
/// the press that arms the window's drag on a row of a source list, which also
/// records the row a pointer pressed (so the pick reveal can tell a press's pick
/// from a navigation's), and the row's host. A Thumbnails tile row paints
/// through [`painted_tiles`] instead (design D9). A row that moves paints
/// `data-row-motion`, which the stylesheet's keyframes animate (change
/// `tree-accordion-animated-toggles`).
fn painted_row<S>(
    wiring: &ViewportWiring<'_, S>,
    run: &DisplayRun<'_, S::Key, S::Extra>,
    facts: &PressFacts,
    mut pressed: Signal<Option<S::Key>>,
    marked: &[GuiRowKey],
) -> Element
where
    S: ListSource,
    S::Extra: RowPainter,
{
    if run.head.tile.is_some() {
        return painted_tiles(wiring, run, pressed, marked);
    }
    let row = run.head;
    let caps = wiring.source.caps();
    let heights = wiring.heights;
    let sink = wiring.source.sink();
    let key = sink.row_key(row.key.clone());
    let state = painted_state(
        row,
        marked_state(wiring.source.row_state(row), marked.contains(&key)),
        caps,
    );
    let selected = !wiring.source.drag_box()
        || held_by_list(state.fill)
        || wiring
            .source
            .pick()
            .is_some_and(|pick| sink.row_key(pick.clone()) == key);
    let height = heights.of(row);
    let mut row_attrs: Vec<Attribute> = if role_takes_press(row.role) {
        vec![Attribute::new(ROW_ATTRIBUTE, key.to_string(), None, false)]
    } else {
        Vec::new()
    };
    if let Some(motion) = row.motion.attribute() {
        row_attrs.push(Attribute::new("data-row-motion", motion, None, false));
    }
    let id = key.to_string();
    let press = RowPress::of(facts, row, key.clone(), selected);
    let host_row = row.clone().into_key(key);
    let pressed_key = row.key.clone();
    let sender = sink.sender();
    rsx! {
        li {
            key: "{id}",
            style: "position: relative; height: {height}px;",
            onpointerdown: move |event: PointerEvent| {
                pressed.set(Some(pressed_key.clone()));
                if let Some(press) = press.as_ref() {
                    press.arm(&event);
                }
            },
            ..row_attrs,
            RowHost::<S::Extra> {
                row: host_row,
                state,
                height,
                sender,
            }
        }
    }
}

/// Paint one Thumbnails tile row (gui-library-first-layout design D9): the one
/// box the tile row's height spans, and the run's tiles top-aligned inside it,
/// each at its own width with its own gap after it, so the row's bottom gap
/// stays empty. A tile carries its own pointer marker and records its own press:
/// the tile row's box carries neither, because the pointer over the gap between
/// two tiles resolves to no tile rather than to whichever tile opened the row.
///
/// A tile starts no drag: a Thumbnails grid is the Library's layout, not its
/// drag source, so the tile records its press and paints no arm.
fn painted_tiles<S>(
    wiring: &ViewportWiring<'_, S>,
    run: &DisplayRun<'_, S::Key, S::Extra>,
    pressed: Signal<Option<S::Key>>,
    marked: &[GuiRowKey],
) -> Element
where
    S: ListSource,
    S::Extra: RowPainter,
{
    let heights = wiring.heights;
    let sink = wiring.source.sink();
    let height = heights.of(run.head);
    let id = sink.row_key(run.head.key.clone()).to_string();
    rsx! {
        li {
            key: "{id}",
            class: "flex items-start",
            style: "position: relative; height: {height}px;",
            for (tile, tile_box) in tiles_of(run) {
                {painted_tile(wiring, tile, tile_box, pressed, marked)}
            }
        }
    }
}

/// The tiles of one display row with the boxes they paint in, in row-major
/// order: the row that opens the display row, then the run's later tiles.
fn tiles_of<'a, Key, Extra>(
    run: &'a DisplayRun<'a, Key, Extra>,
) -> impl Iterator<Item = (&'a ListRow<Key, Extra>, TileBox)> {
    std::iter::once(run.head)
        .chain(run.tiles.iter())
        .filter_map(|row| Some((row, row.tile?)))
}

/// One tile of a Thumbnails tile row (design D9): the box the level's grid gave
/// it, its own pointer marker, the press it records, and its own row host. Every
/// tile is a row of the level's model, so its fill, its play look, its hover
/// controls, and its three acts are its own.
fn painted_tile<S>(
    wiring: &ViewportWiring<'_, S>,
    row: &ListRow<S::Key, S::Extra>,
    tile: TileBox,
    mut pressed: Signal<Option<S::Key>>,
    marked: &[GuiRowKey],
) -> Element
where
    S: ListSource,
    S::Extra: RowPainter,
{
    let caps = wiring.source.caps();
    let sink = wiring.source.sink();
    let key = sink.row_key(row.key.clone());
    let state = painted_state(
        row,
        marked_state(wiring.source.row_state(row), marked.contains(&key)),
        caps,
    );
    let id = key.to_string();
    let pressed_key = row.key.clone();
    let sender = sink.sender();
    let (width, height, gap) = (tile.width, tile.height, tile.gap);
    let tile_style = format!(
        "position: relative; flex: none; width: {width}px; height: {height}px; margin-right: {gap}px;"
    );
    let host_row = row.clone().into_key(key);
    rsx! {
        div {
            key: "{id}",
            style: "{tile_style}",
            "data-pointer-row": "{id}",
            onpointerdown: move |_event: PointerEvent| pressed.set(Some(pressed_key.clone())),
            RowHost::<S::Extra> {
                row: host_row,
                state,
                height,
                sender,
            }
        }
    }
}

/// The rows-in-view report's parts (design D7, widened by
/// `gui-component-architecture`): whether the list reports at all, the window's
/// row keys, and the open parent keys beside them. The row art set the core
/// fetches is the window plus the overscan either side; the open parents are
/// the painted window's expandable rows the source holds open. A list reports
/// while it paints row art or any expandable row, so a tree whose rows carry
/// no art still reports its open parents.
fn in_view_report<S: ListSource>(
    rows: &[ListRow<S::Key, S::Extra>],
    painted: &[ListRow<S::Key, S::Extra>],
    scrolled: ListWindow,
    wiring: &ViewportWiring<'_, S>,
    sink: &ListSink<S::Key>,
) -> (bool, Vec<GuiRowKey>, Vec<GuiRowKey>) {
    let report = wiring.report_rows_in_view || rows.iter().any(|row| row.expandable);
    let keys = if report {
        let source = wiring.source;
        rows_in_view_keys(rows, scrolled, move |row| source.reports_row(row), sink)
    } else {
        Vec::new()
    };
    let open_parents = if report {
        open_parent_keys(painted, wiring.source, sink)
    } else {
        Vec::new()
    };
    (report, keys, open_parents)
}

/// The keys of the window's open parent rows (`gui-component-architecture`):
/// the expandable rows the window paints, whose painted open fact the source
/// holds — a tree's open nodes in view, whose children the core keeps loaded
/// and whose children a refresh reloads. A flat list's rows name none.
fn open_parent_keys<S: ListSource>(
    painted: &[ListRow<S::Key, S::Extra>],
    source: &S,
    sink: &ListSink<S::Key>,
) -> Vec<GuiRowKey> {
    painted
        .iter()
        .filter(|row| row.expandable && source.row_state(row).open == Some(true))
        .map(|row| sink.row_key(row.key.clone()))
        .collect()
}

/// Report the rows in view (design D7) once their set changes, through the
/// list's sink: the row art the core fetches, and for the Queue the rows its
/// page keys and wheel follow act on; beside it the open parent rows in view
/// (`gui-component-architecture`), whose children the core keeps loaded. Two
/// acts, because each resolves to one command of its own.
fn use_rows_in_view_report<Key: 'static>(
    sink: Option<ListSink<Key>>,
    keys: Vec<GuiRowKey>,
    open_parents: Vec<GuiRowKey>,
) {
    use_effect(use_reactive(
        &(keys, open_parents),
        move |(keys, open_parents)| {
            let Some(sink) = sink.clone() else {
                return;
            };
            sink.send(GuiListAct::RowsInView(keys));
            sink.send(GuiListAct::OpenRowsInView(open_parents));
        },
    ));
}

#[cfg(test)]
mod tests;

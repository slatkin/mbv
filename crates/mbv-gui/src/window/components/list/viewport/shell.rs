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
//! its cells, its fills, its play mark, its rails, and its hover actions. A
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

use dioxus_html::geometry::PixelsVector2D;
use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiListNoticeKind;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;
use crate::window::components::list::host::{RowHost, subtree_facts};
use crate::window::components::list::notice::{list_notice, loading_overlay};
use crate::window::components::list::private::RowPainter;
use crate::window::components::list::viewport::cached::ListRows;
use crate::window::components::list::viewport::drop_line::{
    anchor_content_y, insertion_line_style,
};
use crate::window::components::list::viewport::heights::RowHeights;
use crate::window::components::list::viewport::press::{PressFacts, RowPress};
use crate::window::components::list::viewport::scroll::{
    ListScroll, reveal_span, scroll_span_to_top,
};
use crate::window::components::list::viewport::scrollbar::list_scrollbar;
use crate::window::components::list::viewport::window::{ListWindow, RowLayout, rows_in_view_keys};
use crate::window::components::list::{
    ListRow, ListSink, ListSource, TileBox, painted_state, role_takes_press,
};
use crate::window::components::list_drag::ListDragSession;
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::input::f32_from_f64;
use crate::window::layout::length_moved;
use crate::window::pointer_target::{LIST_ATTRIBUTE, ROW_ATTRIBUTE};

/// The viewport's inputs (design D3, D11): the list it scrolls, the level's
/// heights, the scroll position the list's state holds, the store that position
/// lives in, its padding, and the two DOM facts it reports back.
#[derive(Debug, Clone, Copy)]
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
    /// The scroller's padding.
    pub padding: &'static str,
    /// The measured viewport, reported to the list's scroll store: the
    /// scroller's border box as its width and height in pixels, which the
    /// rows in view, a flat list's Fact columns, and its Large row all read.
    pub on_measure: Callback<(f32, f32)>,
    /// The native scroll offset, reported to the list's scroll store.
    pub on_scroll: Callback<f32>,
    /// Whether the list reports its rows in view to the core, through its sink.
    pub report_rows_in_view: bool,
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
    let (loading, notice) = match wiring.source.notice().cloned() {
        Some(notice) if notice.kind == GuiListNoticeKind::Loading => (Some(notice), None),
        notice => (None, notice),
    };
    let view = wiring.scroll;
    let padding = wiring.padding;
    let sink = wiring.source.sink();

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
    let insertion_y = press
        .session
        .as_ref()
        .and_then(ListDragSession::hover)
        .filter(|hover| hover.target == *sink.list())
        .and_then(|hover| {
            boxes
                .as_ref()
                .and_then(|boxes| anchor_content_y(boxes, &hover.anchor))
        });

    // The rows in view: only these paint, so a long list stays fast. The
    // window's keys and the open parents in view are the one report, sent once
    // when it changes.
    let scrolled = layout.window(view.scroll_top, view.viewport_height);
    let painted = &rows[scrolled.start..scrolled.end];
    let (report, keys, open_parents) = in_view_report(rows, painted, scrolled, wiring, &sink);
    let report_sink = report.then(|| sink.clone());
    use_rows_in_view_report(report_sink, keys, open_parents);

    // The list's whole painted height, and the spacers that hold its scroll
    // range while only the rows in view paint.
    let total = layout.total();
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
    let list_attrs = vec![
        Attribute::new("data-list-viewport", "", None, false),
        Attribute::new(LIST_ATTRIBUTE, sink.list().to_string(), None, false),
    ];
    let on_scroll = wiring.on_scroll;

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
                    ..list_attrs,
                    // The scroll content: the spacers and the rows, whose height is
                    // the list's whole painted height. Its own `onresize` re-runs
                    // the cursor reveal when the content changes height under a
                    // viewport that did not resize (design D5).
                    ol {
                        style: "position: relative; list-style: none; margin: 0; padding: 0;",
                        onresize: content_resize,
                        li {
                            style: "height: {above}px;",
                            "aria-hidden": "true",
                        }
                        for run in display_runs(painted) {
                            {painted_row(wiring, &run, scrolled.start, &press, pressed)}
                        }
                        li {
                            style: "height: {below}px;",
                            "aria-hidden": "true",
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

/// One display row of the window (design D3; gui-library-first-layout design
/// D9): the row that opens it, and the tiles that paint inside that row's box —
/// empty on every row that paints a display row of its own.
struct DisplayRun<'a, Key, Extra> {
    /// The run's first row's index in the painted rows.
    offset: usize,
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
            offset,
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
/// through [`painted_tiles`] instead (design D9).
fn painted_row<S>(
    wiring: &ViewportWiring<'_, S>,
    run: &DisplayRun<'_, S::Key, S::Extra>,
    window_start: usize,
    facts: &PressFacts,
    mut pressed: Signal<Option<S::Key>>,
) -> Element
where
    S: ListSource,
    S::Extra: RowPainter,
{
    let index = window_start + run.offset;
    if run.head.tile.is_some() {
        return painted_tiles(wiring, run, index, pressed);
    }
    let row = run.head;
    let rows = &wiring.cached.rows;
    let caps = wiring.source.caps();
    let heights = wiring.heights;
    let sink = wiring.source.sink();
    let state = painted_state(row, wiring.source.row_state(row), caps);
    let subtree = subtree_facts(rows, index, state.open);
    let height = heights.of(row);
    let key = sink.row_key(row.key.clone());
    let row_attrs: Vec<Attribute> = if role_takes_press(row.role) {
        vec![Attribute::new(ROW_ATTRIBUTE, key.to_string(), None, false)]
    } else {
        Vec::new()
    };
    let id = key.to_string();
    let press = RowPress::of(facts, row, key.clone());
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
                subtree,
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
    index: usize,
    pressed: Signal<Option<S::Key>>,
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
            for (offset, (tile, tile_box)) in tiles_of(run).enumerate() {
                {painted_tile(wiring, tile, tile_box, index + offset, pressed)}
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
    index: usize,
    mut pressed: Signal<Option<S::Key>>,
) -> Element
where
    S: ListSource,
    S::Extra: RowPainter,
{
    let rows = &wiring.cached.rows;
    let caps = wiring.source.caps();
    let sink = wiring.source.sink();
    let state = painted_state(row, wiring.source.row_state(row), caps);
    let subtree = subtree_facts(rows, index, state.open);
    let key = sink.row_key(row.key.clone());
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
                subtree,
                height,
                sender,
            }
        }
    }
}

/// Report the list's measured box (design D3, D4, D5): the rows in view follow
/// the height, and a drag resolves its drop against the box and keeps the last
/// insertion point outside it. This is the scroller's `onresize` handler: the
/// border box the event names is the viewport's size, and the box's origin —
/// the one fact a resize event does not carry — comes from the mounted
/// handle's client rect, re-read on the same event. The box the drag resolves
/// against is that size at that origin on every resize — a width-only resize
/// from a divider drag moves the box too — while the size reaches the list's
/// scroll store, and the cursor reveal re-runs (D5) only when the height moves
/// by more than half a pixel (D5). The width reaches the store beside the
/// height because a flat list fits its row and its Fact columns to it
/// (gui-library-first-layout design D8).
fn measured_height_resize(
    mounted: Signal<Option<Event<MountedData>>>,
    viewport: Signal<ListBox>,
    on_measure: Callback<(f32, f32)>,
    mut reveal: Signal<u64>,
) -> impl FnMut(Event<ResizeData>) + 'static {
    let mut last_width: Signal<Option<f32>> = use_signal(|| None);
    let mut last_height: Signal<Option<f32>> = use_signal(|| None);
    move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let width = f32_from_f64(border.width);
        let height = f32_from_f64(border.height);
        let width_moved = length_moved(last_width.cloned(), width);
        let height_moved = length_moved(last_height.cloned(), height);
        if !width_moved && !height_moved {
            return;
        }
        if width_moved {
            last_width.set(Some(width));
        }
        if height_moved {
            last_height.set(Some(height));
        }
        on_measure.call((width, height));
        if height_moved {
            *reveal.write() += 1;
        }
        let mounted = mounted.cloned();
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
    }
}

/// Measure a list whose store holds no viewport height (the Audiobooks and
/// Feeds opens that showed no row until a refresh): the scroller's `onresize`
/// fires only when its box changes, so a list that opens into the box the
/// previous list left never reports its height and its window stays empty.
/// The effect follows the list instance and its unmeasured fact, and reads
/// the mounted box once for an unmeasured list; a flat list's Fact columns and
/// its Large row need the width, so the one read reports both sides.
fn use_measure_unmeasured(
    mounted: Signal<Option<Event<MountedData>>>,
    list: String,
    view: ListScroll,
    on_measure: Callback<(f32, f32)>,
) {
    let unmeasured = view.viewport_height <= 0.0;
    use_effect(use_reactive(
        &(list, unmeasured),
        move |(_list, unmeasured)| {
            if !unmeasured {
                return;
            }
            let Some(event) = mounted.cloned() else {
                return;
            };
            spawn(async move {
                if let Ok(rect) = event.get_client_rect().await {
                    let height = f32_from_f64(rect.size.height);
                    if height > 0.0 {
                        on_measure.call((f32_from_f64(rect.size.width), height));
                    }
                }
            });
        },
    ));
}

/// The cursor reveal's two re-run events (design D5): a layout change moves the
/// cursor row out of view only when the viewport resizes or the scroll content
/// changes height, so the reveal follows the two `onresize` handlers beside the
/// cursor row. The handlers are the shell's scroller and scroll-content
/// handlers, returned for it to attach.
fn use_reveal_on_resize<S: ListSource>(
    wiring: &ViewportWiring<'_, S>,
    mounted: Signal<Option<Event<MountedData>>>,
    viewport: Signal<ListBox>,
    rows: &[ListRow<S::Key, S::Extra>],
    layout: &RowLayout,
    total: f32,
    pressed: Signal<Option<S::Key>>,
    trigger: Signal<u64>,
) -> (
    impl FnMut(Event<ResizeData>) + 'static,
    impl FnMut(Event<ResizeData>) + 'static,
) {
    let measured = measured_height_resize(mounted, viewport, wiring.on_measure, trigger);
    let content = content_height_resize(trigger);
    use_cursor_reveal(
        wiring.store,
        total,
        cursor_span(rows, layout, wiring.source),
        trigger(),
    );
    use_pick_reveal(
        wiring.store,
        (wiring.source.id().to_string(), total),
        pick_span(rows, layout, wiring.source),
        wiring.scroll.viewport_height > 0.0,
        pressed,
    );
    (measured, content)
}

/// The scroll content's `onresize` handler (design D5): the spacers and rows
/// grow or shrink when a row is inserted or removed, so the cursor row can
/// leave the viewport under a viewport that never resized. The event re-runs
/// the cursor reveal, and a height that moves by half a pixel or less bumps
/// nothing (D5). The handler reads the border box for the dedupe only; the
/// reveal reads the rows' own heights.
fn content_height_resize(mut reveal: Signal<u64>) -> impl FnMut(Event<ResizeData>) + 'static {
    let mut last_height: Signal<Option<f32>> = use_signal(|| None);
    move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let height = f32_from_f64(border.height);
        if !length_moved(last_height.cloned(), height) {
            return;
        }
        last_height.set(Some(height));
        *reveal.write() += 1;
    }
}

/// The list's keyboard cursor row and its span (task 10 correction): the row the
/// source marks as the cursor, with its top edge and its height, so the base
/// reveals it from the heights whether or not the window paints it. No list but
/// the Queue marks a cursor row, and a list that marks none names no row.
fn cursor_span<S: ListSource>(
    rows: &[ListRow<S::Key, S::Extra>],
    layout: &RowLayout,
    source: &S,
) -> Option<(S::Key, (f32, f32))> {
    let cursor = source.cursor()?;
    let index = rows.iter().position(|row| &row.key == cursor)?;
    let span = layout.span(index)?;
    Some((cursor.clone(), span))
}

/// The picked row and its span, as [`cursor_span`] reads the cursor's.
fn pick_span<S: ListSource>(
    rows: &[ListRow<S::Key, S::Extra>],
    layout: &RowLayout,
    source: &S,
) -> Option<(S::Key, (f32, f32))> {
    let pick = source.pick()?;
    let index = rows.iter().position(|row| &row.key == pick)?;
    Some((pick.clone(), layout.span(index)?))
}

/// Scroll a list to its picked row when a navigation moves the pick: a pick a
/// navigation moved (a Search result or a Home Hero opened in its library) can
/// sit far below the window, and nothing else scrolls to it. A pick the user's
/// own press on the row moved is no navigation — the row the press found stays
/// where it is — so the shell passes the row a pointer last pressed, and the
/// reveal writes nothing while the pick names it. The reveal waits for the
/// viewport's measurement and for the row to exist. While the user has not
/// scrolled, a change of the row's place — rows landing above it as pages load —
/// scrolls to it again; once the offset differs from the one this hook wrote,
/// the user owns the scroll and the hook leaves it alone. `place` is the list's
/// identity and painted height, which the effect needs fresh because its
/// closure is not renewed.
fn use_pick_reveal<Key: Clone + PartialEq + 'static>(
    store: Signal<ListScroll>,
    place: (String, f32),
    pick: Option<(Key, (f32, f32))>,
    measured: bool,
    pressed: Signal<Option<Key>>,
) {
    let mut shown: Signal<Option<(String, Key, f32)>> = use_signal(|| None);
    use_effect(use_reactive(
        &(place, pick, measured),
        move |((list, total), pick, measured)| {
            let Some((key, span)) = pick else {
                shown.set(None);
                return;
            };
            if !measured {
                return;
            }
            // A pick the user's own press on the row moved is no navigation:
            // the row stays where the press found it, and the reveal writes
            // nothing.
            if pressed.peek().as_ref() == Some(&key) {
                shown.set(None);
                return;
            }
            if let Some((held_list, held_key, written)) = shown.peek().as_ref()
                && *held_list == list
                && *held_key == key
                && (store.peek().scroll_top - written).abs() > 1.0
            {
                return;
            }
            let written = scroll_span_to_top(store, total, span);
            shown.set(Some((list, key, written)));
        },
    ));
}

/// Keep the cursor row whole in the viewport, from the base (task 10
/// correction): the row-mounted reveal fires only on the row that paints
/// `cursor: true`, and the window paints only its rows plus its overscan rows
/// either side, so a key that jumps farther — First
/// or Last, or any jump across a queue longer than twice the overscan — lands on
/// a row that never mounts, and nothing scrolls. The base therefore writes the
/// offset the cursor's span needs into the list's scroll store, which moves the
/// window onto the row. The effect follows the cursor row and the reveal
/// trigger (design D5): the shell bumps it when the viewport or the scroll
/// content resizes, because either can move the cursor row out of view under
/// an unchanged span.
fn use_cursor_reveal<Key: Clone + PartialEq + 'static>(
    store: Signal<ListScroll>,
    total: f32,
    cursor: Option<(Key, (f32, f32))>,
    reveal: u64,
) {
    use_effect(use_reactive(&(cursor, reveal), move |(cursor, _reveal)| {
        let Some((_key, span)) = cursor else {
            return;
        };
        reveal_span(store, total, span);
    }));
}

/// Mirror the list's scroll store onto the element (design D3): a key that moved
/// the offset set it, and the element follows it. A user scroll already wrote
/// the offset back, so this write is a no-op for it.
///
/// The mirror writes again on each layout trigger (`laid_out`, which the
/// scroller's and the scroll content's `onresize` bump). A list that mounts
/// again (Settings, then Back) holds its old offset in its store, but the
/// mount's write lands before the scroller's first layout, and Blitz clamps a
/// scroll to the laid-out range, so the element stays at 0. The window then
/// paints the rows at the held offset while the element shows the top spacer,
/// and the list is blank until a wheel tick. The first `onresize` comes after
/// that first layout, so its write lands.
fn use_scroll_mirror(mounted: Signal<Option<Event<MountedData>>>, scroll_top: f32, laid_out: u64) {
    use_effect(use_reactive(
        &(scroll_top, laid_out),
        move |(scroll_top, _laid_out)| {
            let Some(event) = mounted.cloned() else {
                return;
            };
            spawn(async move {
                // The offset's round trip through the store's `f32` keeps sub-pixel
                // noise from re-scrolling an element the user just scrolled; a real
                // difference is at least a fraction of a row.
                if let Ok(offset) = event.get_scroll_offset().await
                    && (offset.y - f64::from(scroll_top)).abs() > 0.001
                {
                    let _ = event
                        .scroll(
                            PixelsVector2D::new(0.0, f64::from(scroll_top)),
                            ScrollBehavior::Instant,
                        )
                        .await;
                }
            });
        },
    ));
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
        rows_in_view_keys(rows, scrolled, sink)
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

//! The virtual window over a list's rows (design D3): the rows a viewport
//! paints, the list's painted height, and the row keys a `RowsInView` report
//! carries.
//!
//! The algorithm is the Library list's, made the base's
//! (`library_virtual_list`): only the rows
//! that intersect the measured viewport paint, and the two spacers the shell
//! paints hold the scroll range of the rows outside it. The heights come from
//! [`RowHeights`], keyed by the row's role (design D3), so a level's row model
//! carries no geometry of its own.

use std::sync::Arc;

use crate::bridge::frame::list::GuiRowKey;

use super::heights::RowHeights;
use crate::window::components::list::{ListRow, ListSink, RowMotion};

/// The rows a `RowsInView` report adds above and below the painted window (a
/// `gui-delineated-rows` design D7 rule the base keeps): the row art of the
/// rows just outside the viewport is fetched too, so a scroll of up to a screen
/// paints no empty thumb.
pub const ROWS_IN_VIEW_OVERSCAN: usize = 16;

/// The half-open range of row indexes the viewport paints (design D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListWindow {
    /// The first row in view.
    pub start: usize,
    /// One past the last row in view.
    pub end: usize,
}

/// The top edge of every row of one list, in paint order, with the display row
/// each one paints in (design D3; gui-library-first-layout design D9): built
/// once so the window, the list's painted height, and a row's span are reads
/// rather than walks. A list's rows and heights change far less often than its
/// scroll offset does, so the viewport holds one of these for the list's
/// revision and asks it where each frame's window starts.
///
/// The spans are the *display rows'*, not each row's own box: a Thumbnails tile
/// row paints its tiles inside the one box its first tile carries, so a later
/// tile's span is that box's — the same top edge and the same height its first
/// tile has. Every other row is a display row of its own, so its span is its
/// box.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowLayout {
    /// `spans[i]` is the display row the row at `i` paints in. The value is
    /// shared, so a view's per-render clone is a pointer copy.
    spans: Arc<[RowSpan]>,
    /// The list's painted height: the sum of its display rows' heights.
    total: f32,
}

/// The display row one row paints in (design D9): its top edge and its painted
/// height, and whether the row opens it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RowSpan {
    /// The display row's top edge, in logical pixels.
    top: f32,
    /// The display row's painted height, in logical pixels.
    height: f32,
    /// Whether the row is the one that opens the display row: a later tile of a
    /// Thumbnails tile row paints inside the box the row before it opened.
    opens: bool,
}

impl RowLayout {
    /// Lay `rows` out at `heights`, folding a Thumbnails tile row's tiles into
    /// the one display row its first tile carries.
    ///
    /// A row the level is shrinking out (a `Leave` mark, change
    /// `tree-accordion-animated-toggles`) takes no height: the animation ends
    /// there, so the layout the window, the spacers, the scroll range, and the
    /// accordion's anchor read is the state the animation ends in.
    #[must_use]
    pub fn new<Key, Extra>(rows: &[ListRow<Key, Extra>], heights: RowHeights) -> Self {
        Self::of(rows.iter(), heights)
    }

    /// The layout of the rows a list still paints: the same geometry as
    /// [`RowLayout::new`] over `rows`, with a row it is shrinking out left out
    /// entirely, because the list's published facts name only the rows a key can
    /// reach (change `tree-accordion-animated-toggles`).
    #[must_use]
    pub fn still<Key, Extra>(rows: &[ListRow<Key, Extra>], heights: RowHeights) -> Self {
        Self::of(
            rows.iter().filter(|row| row.motion != RowMotion::Leave),
            heights,
        )
    }

    /// The layout of one pass of display rows, at `heights`.
    fn of<'a, Key: 'a, Extra: 'a>(
        rows: impl Iterator<Item = &'a ListRow<Key, Extra>>,
        heights: RowHeights,
    ) -> Self {
        let mut spans = Vec::with_capacity(rows.size_hint().0);
        let mut total = 0.0;
        // The display row the next row paints in, and the height it paints at:
        // the box the row that opened it carries (design D9).
        let mut top = 0.0;
        let mut height = 0.0;
        for row in rows {
            let opening = opens(row);
            if opening {
                top = total;
                height = painted_height(row, heights);
                total += height;
            }
            spans.push(RowSpan {
                top,
                height,
                opens: opening,
            });
        }
        Self {
            spans: spans.into(),
            total,
        }
    }

    /// The number of rows laid out.
    #[must_use]
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// Whether the layout holds no row.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The painted height of the whole list: the sum of its display rows'
    /// heights (design D3).
    #[must_use]
    pub fn total(&self) -> f32 {
        self.total
    }

    /// The top edge of the row at `index`, from the list's first row (design
    /// D3), in the display row it paints in; an index past the last row names
    /// the list's painted height.
    #[must_use]
    pub fn top(&self, index: usize) -> f32 {
        self.spans.get(index).map_or(self.total, |span| span.top)
    }

    /// The top edge and the painted height of the row at `index`'s display row,
    /// or `None` when the list holds no such row (design D3, D9).
    #[must_use]
    pub fn span(&self, index: usize) -> Option<(f32, f32)> {
        self.spans.get(index).map(|span| (span.top, span.height))
    }

    /// The painted height of the display row whose span holds `offset` (design
    /// D2): the display row the first visible pixel belongs to, by one
    /// partition point over the top edges. A tile row's later tiles share their
    /// tile row's span, so a step from anywhere inside a tile row moves by the
    /// tile row's height. An empty layout has no row to cover anything, and an
    /// offset past the last row keeps the last display row's height, as the
    /// rows-walking rule it replaces did.
    #[must_use]
    pub fn height_covering(&self, offset: f32) -> f32 {
        if self.spans.is_empty() {
            return 0.0;
        }
        let top = offset.max(0.0);
        // The first top edge past `top`; the first edge is the list's first
        // edge, which is never past it.
        let index =
            (self.spans.partition_point(|span| span.top <= top) - 1).min(self.spans.len() - 1);
        self.span(index).map_or(0.0, |(_, height)| height)
    }

    /// The rows that intersect `[scroll_top, scroll_top + viewport_height)`
    /// (design D3, D9): an unmeasured viewport paints nothing, so a long list
    /// never paints in full while it waits for its first measurement. The top
    /// edges are sorted, so both ends of the window are a partition point, and
    /// the window starts and ends on whole display rows — a tile row paints
    /// every tile it holds, from the tile that opens it.
    #[must_use]
    pub fn window(&self, scroll_top: f32, viewport_height: f32) -> ListWindow {
        if viewport_height <= 0.0 {
            return ListWindow { start: 0, end: 0 };
        }
        let len = self.len();
        let top = scroll_top.max(0.0);
        let bottom = top + viewport_height;
        // The display row whose span holds the top edge, and no row once the
        // offset is past the last one: every row's first top edge is the list's
        // own, so an offset inside the list always names one.
        let covering = if top >= self.total {
            len
        } else {
            self.spans
                .partition_point(|span| span.top <= top)
                .saturating_sub(1)
        };
        // One past the last row whose top edge is inside the viewport. A tile
        // row's tiles share their tile row's top edge, so a tile row whose
        // first tile shows is painted whole.
        let end = self.spans[..len].partition_point(|span| span.top < bottom);
        ListWindow {
            start: self.display_start(covering),
            end,
        }
    }

    /// The row that opens the display row the row at `index` paints in (design
    /// D9): a later tile shares its tile row's top edge, so the row the top edge
    /// covered can be any tile of the run, and the window paints whole display
    /// rows. Walking back over the rows that open nothing names the tile that
    /// opened the run.
    fn display_start(&self, index: usize) -> usize {
        let mut start = index;
        while start > 0 && self.spans.get(start).is_some_and(|span| !span.opens) {
            start -= 1;
        }
        start
    }

    /// The window with its lower edge pushed on by the display rows that cover
    /// `by` pixels (change `tree-accordion-animated-toggles`): while a row
    /// animates, the rows the viewport already resolved slide down by the height
    /// it has not reached yet, so the shell paints the next rows too and no
    /// blank strip shows at the window's bottom.
    #[must_use]
    pub fn extended_below(&self, window: ListWindow, by: f32) -> ListWindow {
        let mut end = window.end;
        let mut covered = 0.0;
        while covered < by && end < self.len() {
            covered += self.span(end).map_or(0.0, |(_, height)| height);
            end += 1;
        }
        ListWindow {
            start: window.start,
            end,
        }
    }
}

/// Whether `row` opens a display row of its own (design D9): every row does,
/// but the later tiles of a Thumbnails tile row, which paint inside the box the
/// tile before them opened.
fn opens<Key, Extra>(row: &ListRow<Key, Extra>) -> bool {
    row.tile.is_none_or(|tile| tile.head)
}

/// The height `row` takes in the layout: the level's height for it, and none
/// while the row shrinks out (change `tree-accordion-animated-toggles`).
fn painted_height<Key, Extra>(row: &ListRow<Key, Extra>, heights: RowHeights) -> f32 {
    if row.motion == RowMotion::Leave {
        0.0
    } else {
        heights.of(row)
    }
}

/// The scroll offset that keeps the row nearest the top in view across a change
/// of the display rows (gui-library-first-layout design D9): the first row in
/// view of `layout`'s window anchors the new offset by its *key*, so a width or
/// a layout change that rebuilds the row model — which moves every row's index,
/// display row, and height — still shows the row the user was looking at.
///
/// The anchor's place inside its own display row is kept as a fraction of that
/// display row's height, so an offset part way through a tile row stays part way
/// through the tile row that holds the row now, and a row that a new grid puts
/// inside another row's tile row is placed by that tile row's box. The key is
/// the whole identity: no content, index, or height is compared.
///
/// `None` when there is no usable anchor — an unmeasured viewport, a list whose
/// window holds no row, or a key the new model does not hold (a row the new
/// model filtered out) — and the caller then keeps its own clamped offset.
#[must_use]
pub fn remap_scroll_top<Key: PartialEq, Extra>(
    rows: &[ListRow<Key, Extra>],
    layout: &RowLayout,
    next: &[ListRow<Key, Extra>],
    next_layout: &RowLayout,
    scroll_top: f32,
    viewport_height: f32,
) -> Option<f32> {
    if viewport_height <= 0.0 {
        return None;
    }
    let window = layout.window(scroll_top, viewport_height);
    let anchor = rows.get(window.start)?;
    let (top, height) = layout.span(window.start)?;
    let place = if height > 0.0 {
        ((scroll_top.max(0.0) - top) / height).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let index = next.iter().position(|row| row.key == anchor.key)?;
    let (next_top, next_height) = next_layout.span(index)?;
    Some(next_top + place * next_height)
}

/// The keys a `RowsInView` report carries (design D7): the painted window's
/// rows plus [`ROWS_IN_VIEW_OVERSCAN`] rows above and below it, narrowed to the
/// rows the level's [`crate::window::components::list::ListSource::reports_row`]
/// reports. An unmeasured viewport reports no row, so the set arrives once the
/// list is measured. Every reported row names its key through the level's sink,
/// the one mapping every other crossing key uses; the core names the rows it
/// holds a row art source for, and a heading or a draft row resolves to none.
#[must_use]
pub fn rows_in_view_keys<Key: Clone + 'static, Extra>(
    rows: &[ListRow<Key, Extra>],
    window: ListWindow,
    keep: impl Fn(&ListRow<Key, Extra>) -> bool,
    sink: &ListSink<Key>,
) -> Vec<GuiRowKey> {
    let span = in_view_span(window, rows.len(), ROWS_IN_VIEW_OVERSCAN);
    rows[span.start..span.end]
        .iter()
        .filter(|row| keep(row))
        .map(|row| sink.row_key(row.key.clone()))
        .collect()
}

/// The row span an in-view report carries for `window`: the window's rows plus
/// `overscan` rows either side of them, held inside a list of `len` rows. An
/// empty window reports no row, so an unmeasured list reports none. The viewport
/// passes [`ROWS_IN_VIEW_OVERSCAN`]; the summary panel's strip passes its own
/// window, because a screen of rows beside five cards would name most of the tab.
#[must_use]
pub(in crate::window::components::list) fn in_view_span(
    window: ListWindow,
    len: usize,
    overscan: usize,
) -> ListWindow {
    if window.end <= window.start {
        return ListWindow { start: 0, end: 0 };
    }
    ListWindow {
        start: window.start.saturating_sub(overscan),
        end: window.end.saturating_add(overscan).min(len),
    }
}

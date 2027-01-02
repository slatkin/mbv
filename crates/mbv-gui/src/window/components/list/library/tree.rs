//! TREE (`gui-component-architecture` design D1, D2, D4, D6, D7, D10, D11):
//! the Library list level whose rows open and close. It extends LIBRARY LIST
//! with what only a tree has: the expansion state machine over the window's
//! list state, the child load an open asks the core for (a `Toggle` intent,
//! which each destination's resolve maps to its own load), and the rename
//! draft's `Field` row over FIELD BASE.
//!
//! The frame carries every row the projection minted, in paint order, with
//! each row's depth. The level paints the rows whose ancestors are open,
//! narrowed by the `/` filter the way the Music and Shows trees narrowed
//! before: a row paints when its title matches or a descendant's does, a node
//! with a kept descendant paints open so no match hides, and a node the user
//! closed under the filter stays shut (`filter_closed`). Outside a filter a
//! node paints open when the window has it open.
//!
//! The state machine's values are the window's list map (design D11), keyed by
//! the list's [`GuiListId`] and each node's key, and a destination change mints
//! a new id, so a tree starts closed. The machine's one rule is the level's:
//! [`write_toggle`] below — an open closes the key's siblings, so every level is
//! an accordion (design D1), and the open path names them through the parent
//! index the row build makes from the frame's rows. The open also measures the
//! row's offset in the view before the write, and the render that follows
//! restores it ([`settle_anchor`]), so a sibling closing above the row leaves
//! the row where the user saw it (design D2).
//! The row build carries each painted row's open fact, so the base's rails,
//! its `aria-expanded`, and its hover toggle paint what the machine decided.
//! A write that changes which collection row is open reports that collection to
//! the core (`GuiListAct::OpenCollection`, change `tree-accordion-library-roots`
//! design D10), so the core keeps the open collection and asks a failed one
//! again; no other write reports one, and a toggle under the filter reports
//! nothing because it leaves the open set alone.

use std::collections::HashMap;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListId, GuiListNoticeFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::window::channel::CoreLink;
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::list::enqueue_source::use_enqueue_source;
use crate::window::components::list::row::{LIST_TOKENS, LevelRow, WellEdge};
use crate::window::components::list::viewport::{Collapse, ViewportWiring, list_viewport};
use crate::window::components::list::{
    ListCaps, ListRow, ListSink, ListSource, RowExtra, RowFill, RowState,
};
use crate::window::components::list_drag::DragSourceSpec;
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::list_states::{ListStates, PaintedLayout, SelectionSeed};
use crate::window::sections::SectionRef;

use super::heights::library_heights;
use super::rail::{LibraryLetterRail, RAIL_WIDTH_PX};
use super::rows::rail_entries;
use super::source::painted_pick;
use super::source::{LETTERED_CAPS, PLAIN_CAPS};
use super::view::{SECTION_HEADING_TOKENS, scroller_inset_px, scroller_padding};

mod band;
mod branch;
pub(in crate::window::components::list) mod geometry;
mod leaf;
mod motion;
mod paint;
mod pinned;
mod root;
mod rows;
mod write;

use motion::{moving, use_tree_motion};
use paint::painted;
use pinned::{BandWiring, pinned_band, pinned_band_height, rail_region};
use rows::use_tree_rows;

use super::fact_columns::fit_tree_fact_columns;
use super::view::row_width;
pub(super) use write::{intent_sink, key_activate, key_toggle, rename_cells, settle_anchor};

#[cfg(test)]
mod tests;

/// The level's own cells (design D2): a row paints none, or the rename draft's
/// FIELD BASE input the base's `Field`-row box holds. The input's writes come
/// from the view, which owns the draft's state reads; the cells stay data.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TreeExtra {
    /// The row paints the shared cells alone.
    None,
    /// A painted tree item's place (design D1, D3, D4, D5): the swatch position
    /// its branch painter reads, the well edge its well painter reads, the
    /// inset it sits at, and whether it indents under a branch. The row's own
    /// role says which facts the row has.
    Item {
        /// The 0-based place of the row among the frame's `Branch` rows under
        /// its root — a branch row's fact, and `None` on every other row. The
        /// frame counts it before any filter, so a filter repaints no swatch
        /// and a scroll never changes one.
        sibling: Option<usize>,
        /// The row's place in its painted well run — a `Branch` row's fact and a
        /// leaf's at depth 1 or more, and `None` on every other row. It sets the
        /// well's gaps above and below the row.
        well: Option<WellEdge>,
        /// The row's left inset (design D1): the root's own on a `Root`, and the
        /// last painted root's on a well row, so the well starts where the
        /// level-1 content starts.
        inset: WellInset,
        /// Whether the nearest painted row at `depth - 1` is a `Branch` — a
        /// `Leaf`'s fact, and `false` on every other row.
        under_branch: bool,
        /// Optional leading icon painted on a Filesystem Folders view row.
        icon: Option<TreeRowIcon>,
    },
    /// The row is the rename draft's: the input paints the draft's text, and
    /// its commit and cancel return to the view.
    Rename {
        /// The draft text the input paints.
        draft: String,
        /// A keystroke: the draft's new text.
        on_input: Callback<String>,
        /// The draft's commit: the view sends the `Rename` act and closes the
        /// draft.
        on_commit: Callback<()>,
        /// The draft's cancel: the view closes the draft and sends nothing.
        on_cancel: Callback<()>,
    },
}

/// The left inset a tree row paints at (design D1): a level-0 band's content and
/// the rows under a band start one indent further in than a tree with no band,
/// and a well starts where the content of its root does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum WellInset {
    /// A level-0 root, and every row under one: the list's own inset.
    #[default]
    Top,
    /// A root at depth 1 or more, and every row under one: its band's text
    /// inset plus one indent.
    Banded,
}

impl WellInset {
    /// The inset of a root at `depth` (design D1): a root under a band indents
    /// from it, and a top-level root has no band to indent from.
    #[must_use]
    pub(super) fn of(depth: usize) -> Self {
        if depth >= 1 { Self::Banded } else { Self::Top }
    }

    /// The row's left padding, in logical pixels (design D1, D2): a root under
    /// a band, and the well under it, start one indent in from the band's own
    /// text inset.
    #[must_use]
    pub(super) fn indent_px(self) -> f32 {
        match self {
            Self::Top => geometry::TREE_INSET_PX,
            Self::Banded => geometry::TREE_BANDED_INSET_PX,
        }
    }
}

/// Optional leading icon painted on a Filesystem Folders view row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TreeRowIcon {
    /// A folder / directory.
    Folder,
    /// A music / audio item.
    Music,
    /// An unknown or other item.
    Unknown,
}

/// The leading icon a row carries, if any.
fn row_icon(row: &ListRow<GuiRowKey, TreeExtra>) -> Option<TreeRowIcon> {
    match &row.extra {
        TreeExtra::Item { icon, .. } => *icon,
        TreeExtra::None | TreeExtra::Rename { .. } => None,
    }
}

/// Paint the leading row icon for a Filesystem Folders view row.
fn tree_row_icon_element(icon: TreeRowIcon, open: bool) -> Element {
    use crate::window::icons::EighthNotes;
    use crate::window::icons::library::{CircleHelp, Folder, FolderOpen};
    use crate::window::theme::{EfToken, ef_var};

    let color = ef_var(EfToken::Grey2);
    let size = 14u16;
    let (mark, glyph) = match icon {
        TreeRowIcon::Folder if open => (
            "folder",
            rsx! { FolderOpen { size, color, class: "flex-none" } },
        ),
        TreeRowIcon::Folder => (
            "folder",
            rsx! { Folder { size, color, class: "flex-none" } },
        ),
        TreeRowIcon::Music => (
            "music",
            rsx! { EighthNotes { size, color, class: "flex-none" } },
        ),
        TreeRowIcon::Unknown => (
            "unknown",
            rsx! { CircleHelp { size, color, class: "flex-none" } },
        ),
    };
    rsx! {
        span {
            class: "flex flex-none items-center justify-center",
            "aria-hidden": "true",
            "data-tree-row-icon": "{mark}",
            {glyph}
        }
    }
}

/// The left inset a row paints at (design D1): the fact the walk recorded on it,
/// and the tree's own inset on a row that carries none. A root and the well
/// under it read the one fact, so they start on one line.
fn indent_px(row: &ListRow<GuiRowKey, TreeExtra>) -> f32 {
    match &row.extra {
        TreeExtra::Item { inset, .. } => inset.indent_px(),
        TreeExtra::None | TreeExtra::Rename { .. } => WellInset::default().indent_px(),
    }
}

/// The mark a well row's segment carries in `data-tree-well` (design D8): the
/// painted-structure hook every well painter puts on its segment, naming the
/// row's place in its run.
fn well_edge_mark(edge: WellEdge) -> &'static str {
    match edge {
        WellEdge::Only => "only",
        WellEdge::First => "first",
        WellEdge::Middle => "middle",
        WellEdge::Last => "last",
    }
}

/// The row's place in its painted well run (design D7, D8): the row's own edge
/// fact, or `Only` on a row that carries none — a run of the row alone.
fn well_edge(row: &ListRow<GuiRowKey, TreeExtra>) -> WellEdge {
    match &row.extra {
        TreeExtra::Item {
            well: Some(well), ..
        } => *well,
        TreeExtra::None | TreeExtra::Item { .. } | TreeExtra::Rename { .. } => WellEdge::Only,
    }
}

/// The well's padding under the row, in logical pixels (design D2, D7): the
/// floor padding on the last row of a run, and nothing on the rows above it.
fn well_floor_pad(edge: WellEdge) -> f32 {
    match edge {
        WellEdge::Only | WellEdge::Last => geometry::WELL_FLOOR_PAD_PX,
        WellEdge::First | WellEdge::Middle => 0.0,
    }
}

impl RowExtra for TreeExtra {
    fn paint(&self, cells: &GuiRowCellsFrame) -> Option<Element> {
        let TreeExtra::Rename {
            draft,
            on_input,
            on_commit,
            on_cancel,
        } = self
        else {
            return None;
        };
        let on_input = *on_input;
        let on_commit = *on_commit;
        let on_cancel = *on_cancel;
        Some(rsx! {
            div {
                class: "flex min-w-0",
                style: "flex: 1; --field-flex: 1 1 auto; --field-min-width: 0;",
                "data-list-rename": "",
                Field {
                    value: draft.clone(),
                    look: FieldLook::Settings,
                    // The row's cells carry the field's accessible name, so
                    // the base words no destination's field itself.
                    aria_label: cells.title.clone(),
                    // The draft is open while its row paints, so the input
                    // takes the keyboard on its mount, as the rename field
                    // always did.
                    open: Some(true),
                    on_input,
                    on_commit: Some(on_commit),
                    on_cancel: Some(on_cancel),
                }
            }
        })
    }
}

impl crate::window::components::list::private::Sealed for TreeExtra {}

impl crate::window::components::list::private::RowPainter for TreeExtra {
    fn paint_row(paint: &LevelRow<'_, Self>) -> Option<Element> {
        match paint.row.role {
            GuiRowRole::Collection => Some(band::band(paint)),
            GuiRowRole::Root => Some(root::root(paint)),
            GuiRowRole::Branch => Some(branch::branch(paint)),
            GuiRowRole::Leaf if paint.row.depth >= 1 => Some(leaf::leaf(paint)),
            GuiRowRole::Leaf if row_icon(paint.row).is_some() => Some(root::root(paint)),
            GuiRowRole::Leaf | GuiRowRole::Heading | GuiRowRole::Spacer | GuiRowRole::Field => None,
        }
    }
}

/// The level's source (design D2): the tree's painted rows, its capabilities,
/// its sink, the painted open fact of each row, and the drag its rows arm.
pub(super) struct TreeSource {
    /// The list instance the core minted.
    id: GuiListId,
    /// The rows the list paints, in paint order.
    rows: Arc<[ListRow<GuiRowKey, TreeExtra>]>,
    /// The mechanics the level turns on.
    caps: ListCaps,
    /// Where the list's acts go.
    sink: ListSink<GuiRowKey>,
    /// The one notice the list paints above its rows.
    notice: Option<GuiListNoticeFrame>,
    /// The row the list fills, `None` while it fills none.
    selected: Option<GuiRowKey>,
    /// The painted open fact of each row that opens — an expandable row, and
    /// the rename draft's `Field` row, whose rail follows its parent's. The
    /// row build computed the facts (the machine's answer) and the tree's row
    /// hook shares them, so the source hands the base the facts without
    /// rebuilding the frame's walk.
    open: Arc<HashMap<GuiRowKey, bool>>,
    /// The drag the level's rows arm (`gui-native-drag-and-drop` design D3),
    /// `None` on a tree the panel made no source — the Playlists screen's.
    drag: Option<DragSourceSpec>,
}

impl TreeSource {
    /// The source of one tree: its identity, its painted rows, its one
    /// notice, the window state its rows paint from, the painted open
    /// facts, and the drag its rows arm.
    pub(super) fn new(
        id: GuiListId,
        rows: Arc<[ListRow<GuiRowKey, TreeExtra>]>,
        notice: Option<GuiListNoticeFrame>,
        selected: Option<GuiRowKey>,
        lettered: bool,
        open: Arc<HashMap<GuiRowKey, bool>>,
        sink: ListSink<GuiRowKey>,
        drag: Option<DragSourceSpec>,
    ) -> Self {
        let caps = if lettered { LETTERED_CAPS } else { PLAIN_CAPS };
        Self {
            id,
            rows,
            caps: ListCaps::new(caps),
            sink,
            notice,
            selected,
            open,
            drag,
        }
    }
}

impl crate::window::components::list::private::Sealed for TreeSource {}

impl ListSource for TreeSource {
    type Key = GuiRowKey;
    type Extra = TreeExtra;

    fn id(&self) -> &GuiListId {
        &self.id
    }

    fn rows(&self) -> &[ListRow<GuiRowKey, TreeExtra>] {
        &self.rows
    }

    fn caps(&self) -> ListCaps {
        self.caps
    }

    fn sink(&self) -> ListSink<GuiRowKey> {
        self.sink.clone()
    }

    fn pick(&self) -> Option<&GuiRowKey> {
        self.selected.as_ref()
    }

    fn row_state(&self, row: &ListRow<GuiRowKey, TreeExtra>) -> RowState {
        RowState {
            fill: if self.selected.as_ref() == Some(&row.key) {
                RowFill::Selected
            } else {
                RowFill::Rest
            },
            cursor: false,
            open: self.open.get(&row.key).copied(),
            carried: false,
            drop_target: false,
        }
    }

    fn notice(&self) -> Option<&GuiListNoticeFrame> {
        self.notice.as_ref()
    }

    fn drag_source(&self) -> Option<DragSourceSpec> {
        self.drag.clone()
    }
}

/// Whether a filter narrows the rows: its trimmed text holds.
fn narrowing(filter: &str) -> bool {
    !filter.trim().is_empty()
}

/// One tree Library destination's list (design D1, D4): the rows over native
/// scroll, and the letter rail where the frame carries one and the open
/// collection the viewport's first row belongs to scopes it
/// (`tree-accordion-library-roots` design D7). The header band and the summary
/// panel are the panel's own mounts above it (`library-summary-panel` design
/// D2), so the level paints its rows alone. The list reads its carried frame
/// through the section handle, so a panel repaint never deep-clones the frame's
/// rows for it.
///
/// `drag` makes the level an `Enqueue` drag source (`gui-native-drag-and-drop`
/// design D3): the Library panel passes it to the list it paints, and the
/// Playlists screen passes nothing, so its rows arm no drag.
#[component]
pub fn LibraryTreeView(
    section: SectionRef<GuiListFrame>,
    #[props(default)] drag: bool,
    #[props(default)] flush_top: bool,
) -> Element {
    let states = consume_context::<ListStates>();
    let link = consume_context::<CoreLink>();
    let frame = &*section;
    let id = frame.id.clone();
    // A core-driven Find in Library reveal opens the target row's expandable
    // ancestors (and the target itself when requested), clears any hiding `/`
    // filter, and scrolls it into view — once per monotonic reveal id.
    if let Some(reveal) = frame.reveal.as_ref()
        && states.peek_state(&id).last_reveal_id != Some(reveal.id)
        && let Some((ancestors, target_expandable)) = rows::row_ancestors(frame, &reveal.key)
    {
        let parents = rows::parent_index(frame);
        states.apply_list_reveal(&id, reveal, &ancestors, target_expandable, Some(&parents));
    }
    // The frame's open seed (change `tree-accordion-library-roots` design D10):
    // the core's saved collection opens one time once its row is present, and
    // no frame after that can reopen a collection the user closed. A seed that
    // names a nested row — the Books tree's author row — opens its ancestors
    // with it (change `add-opds-ebook-reader`, design D4).
    if let Some(seed) = frame.open_seed.as_ref() {
        states.apply_open_seed(&id, Some(seed), Some(&rows::parent_index(frame)));
    }
    // When a restored selection lands in the tree (for example a Music album
    // under an artist, or a Shows season under a series), open its expandable
    // ancestors once and arm a one-shot scroll reveal so the highlighted row is
    // visible.
    if states.peek_state(&id).selection_seed == SelectionSeed::Pending
        && let Some((selected, ancestors)) = rows::selected_ancestors(frame)
    {
        let parents = rows::parent_index(frame);
        states.apply_selection_seed(&id, selected, &ancestors, Some(&parents));
    }
    let state = states.state(&id);
    let heights = library_heights(frame);
    let lettered = frame.letters.is_some();

    // The painted rows and the machine's inputs (design D4, D6, D11): the
    // tree's row hook builds them once per revision of the frame, the filter,
    // the open nodes, the filter's closed set, the rename draft, and the motion
    // record, so a scroll tick rebuilds none of them. The published facts are
    // what the window's movement keys and Enter measure against, so no key press
    // walks the frame.
    let rows_width = row_width(states.scroll(&id).viewport_width);
    let shown_columns = fit_tree_fact_columns(rows_width, &frame.header.columns);
    let tree = use_tree_rows(&section, &state, heights, &link, &states, shown_columns);
    let cached = tree.cached.clone();
    let rows: Arc<[ListRow<GuiRowKey, TreeExtra>]> = Arc::clone(&cached.rows);
    let open = Arc::clone(&tree.open);
    states.publish_painted(
        &id,
        PaintedLayout {
            layout: tree.layout.clone(),
            keys: Some(Arc::clone(&tree.keys)),
            open: Some(Arc::clone(&open)),
            parents: Some(Arc::clone(&tree.parents)),
        },
    );
    // The open and close animation (change `tree-accordion-animated-toggles`):
    // the rows a write moved carry their mark on the `li`, and its one shot
    // retires them once the stylesheet's keyframes have run.
    use_tree_motion(&states, &id, moving(&rows));
    // The accordion's one shot (design D2): an open that closed a sibling above
    // moved this row up the painted rows, so it keeps the offset in view the
    // write measured.
    settle_anchor(&states, &id, &rows, &cached.layout, heights);
    if let Some(target) = states.pending_reveal(&id) {
        let band_height = pinned_band_height(&rows, &open, &cached.layout, &target);
        states.settle_reveal(&id, &rows, &cached.layout, band_height);
    }
    let collapse = states
        .state(&id)
        .motion
        .map_or_else(Collapse::default, |motion| Collapse {
            shift: motion.shift,
            alternate: motion.alternate,
        });
    // The drag the level's rows arm (`gui-native-drag-and-drop` design D3): the
    // panel's flag decides whether this tree is a source at all, so the
    // Playlists screen paints the same level and arms none.
    let drag_source = use_enqueue_source(drag, Arc::clone(&rows), &tree.sink);
    // The row this tree fills (design D6, D7 of `library-summary-panel`): the
    // core's pick and the window's own.
    let pick = painted_pick(frame, &state);
    let source = TreeSource::new(
        id.clone(),
        Arc::clone(&rows),
        frame.notice.clone(),
        pick.clone(),
        lettered,
        Arc::clone(&open),
        tree.sink.clone(),
        drag_source,
    );

    // The three DOM reports (design D11): the measured viewport, the native
    // offset, and the rows in view.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let selected = pick.clone();
    let measure_open = Arc::clone(&open);
    let on_measure = Callback::new(move |(width, height): (f32, f32)| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            selected.as_ref(),
            width,
            height,
        );
        if let Some(target) = measure_states.pending_reveal(&measure_id) {
            let band_height =
                pinned_band_height(&measure_rows, &measure_open, &measure_layout, &target);
            measure_states.settle_reveal(&measure_id, &measure_rows, &measure_layout, band_height);
        }
    });
    let scroll_states = states.clone();
    let scroll_id = id.clone();
    let total = cached.layout.total();
    let on_scroll = Callback::new(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, total, top);
    });
    let reports_art = frame.rows.iter().any(|row| row.art.is_some());
    // The rail's scope (`tree-accordion-library-roots` design D7): a tree that
    // paints collection rows shows the rail while a collection is open, and its
    // letters cover that collection's rows alone. A tree with no collection row
    // keeps the rail it paints today.
    let entries = rail_region(&rows, &open, &cached.layout, states.scroll(&id).scroll_top)
        .and_then(|scoped| {
            frame.letters.as_ref().map(|letters| {
                rail_entries(scoped, letters, frame.header.layout.unwrap_or_default())
            })
        });
    // Whether the rail paints: the scroller's padding and the band's span follow
    // this fact rather than the frame's letters, so the rows keep a rail's edge
    // only while the rail is beside them. The tree's rows are laid out by role, so
    // the padding moves no row and no scroll offset with it.
    let railed = entries.as_ref().is_some_and(|entries| !entries.is_empty());
    let wiring = ViewportWiring {
        collapse,
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport: use_signal(ListBox::default),
        padding: scroller_padding(flush_top),
        on_measure,
        on_scroll,
        report_rows_in_view: reports_art,
        keep_pick_in_view: false,
    };

    // The rail (design D6): a name-sorted tree's letters, each anchored on its
    // first painted row; a press scrolls that row into view.
    let rail = entries.map(|entries| {
        let jump_states = states.clone();
        let jump_id = id.clone();
        let jump_rows = Arc::clone(&rows);
        let jump_layout = cached.layout.clone();
        let jump_open = Arc::clone(&open);
        let jump = Callback::new(move |key: GuiRowKey| {
            // A jump stops a running open or close first (change
            // `tree-accordion-animated-toggles`): the rows it would move are the
            // rows the jump scrolls past, and a moving row would carry the target
            // out of the offset the jump writes.
            jump_states.set_motion(&jump_id, None);
            // The band covers the viewport's first rows (design D3), so the jump
            // asks for the offset above the height it covers there and its target
            // lands below it.
            let band = pinned_band_height(&jump_rows, &jump_open, &jump_layout, &key);
            jump_states.reveal(&jump_id, &jump_rows, &jump_layout, &key, band);
        });
        rsx! {
            LibraryLetterRail {
                letters: entries,
                jump,
            }
        }
    });

    // The pinned band (design D3): the open path the viewport has scrolled past,
    // painted at the viewport's top. It is no part of the scroller, so it takes
    // no layout space and the list's scroll range stays the rows' own. Its own
    // insets are the scroller's padding plus the rail beside it, so a pinned row
    // starts and ends where the same row does in the list.
    let (inset_left, inset_right) = scroller_inset_px();
    let band = pinned_band(&BandWiring {
        rows: &rows,
        layout: &cached.layout,
        open: open.as_ref(),
        heights,
        scroll: states.scroll(&id),
        total,
        store: states.store(&id),
        sender: tree.sink.sender(),
        pick,
        inset: (
            inset_left,
            inset_right + if railed { RAIL_WIDTH_PX } else { 0.0 },
        ),
    });

    // The base or the rail, inside the row that holds both, with the band over
    // the viewport's column.
    let shell = rsx! {
        div {
            class: "flex min-h-0 flex-1",
            style: "position: relative; overflow: hidden;",
            {list_viewport(&wiring)}
            {rail}
            {band}
        }
    };

    let tokens = if lettered { "" } else { SECTION_HEADING_TOKENS };
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            style: "{LIST_TOKENS}{tokens}",
            "data-library-tree": "",
            {shell}
        }
    }
}

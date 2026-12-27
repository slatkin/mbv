//! One row of a list level (design D2, D3): the neutral row the core minted,
//! keyed by the level's own identity, with the level's own cells as a
//! [`RowExtra`].
//!
//! The base paints the row's shared parts — the role's shape, the cell layout,
//! the play mark, the art thumb, the fills, the hover actions (design D3) — and
//! the level's [`RowExtra`] paints the cells that only it has: the Queue's
//! ordinal and ring, the Workspace's column grid. The extra stays data; it is
//! the level's own value, and the base never reaches inside it.

use std::fmt::Debug;

use dioxus_native::prelude::{Element, Event, MountedData, Signal};

use crate::bridge::frame::list::{
    GuiFactColumn, GuiHomeRowStateFrame, GuiListRowFrame, GuiMetaSegmentFrame, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole, GuiRowSpanFrame, GuiRowThumbFrame,
};
use crate::gui_core::GuiListLayout;

use super::host::RowHandlers;
use super::private;
use super::{ListCap, ListCaps};

/// The facts one level row's own paint reads (design D2, D3): the neutral row,
/// the window's state, the row's height, the sender, the row's three acts, and
/// the hover controls. A level whose rows keep their own look paints from it; the
/// base's shared painter reads the same facts.
#[derive(Clone, Debug)]
pub struct LevelRow<'a, Extra: RowExtra> {
    /// The row's neutral facts and the level's own cells.
    pub row: &'a ListRow<GuiRowKey, Extra>,
    /// The window's facts about the row (design D11).
    pub state: RowState,
    /// The row's height, from the level's own [`super::viewport::RowHeights`].
    pub height: f32,
    /// The row's three acts: the press, the double-click, and the right-press.
    pub handlers: &'a RowHandlers,
    /// The row's hover controls (design D3), `None` while the row offers
    /// none. The level places them; the base's shared painter puts them beside
    /// the row button.
    pub actions: Option<Element>,
    /// The list's one cursor reveal: a row that is the list's cursor mounts
    /// itself into it.
    pub(super) reveal: Signal<Option<Event<MountedData>>>,
}

/// A leaf's place in its painted run (design D3): `Only` is a run of one,
/// `First` and `Last` are its ends, and `Middle` is every leaf between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WellEdge {
    /// The run holds this leaf alone.
    Only,
    /// The first leaf of a run of more than one.
    First,
    /// A leaf between a run's two ends.
    Middle,
    /// The last leaf of a run of more than one.
    Last,
}

impl WellEdge {
    /// The edge of the leaf at `index` in a run of `len` painted leaves (design
    /// D3): a run of one is `Only`, its first leaf `First`, its last `Last`, and
    /// every other leaf `Middle`.
    #[must_use]
    pub fn of(index: usize, len: usize) -> Self {
        if len <= 1 {
            Self::Only
        } else if index == 0 {
            Self::First
        } else if index + 1 == len {
            Self::Last
        } else {
            Self::Middle
        }
    }

    /// The gap above the row's well: `WELL_GAP_TOP_PX` on a `First` or `Only` leaf.
    #[must_use]
    pub fn top_gap(self) -> f32 {
        match self {
            Self::Only | Self::First => WELL_GAP_TOP_PX,
            Self::Middle | Self::Last => 0.0,
        }
    }

    /// The gap below the row's well: `WELL_GAP_BOTTOM_PX` on a `Last` or `Only` leaf.
    #[must_use]
    pub fn bottom_gap(self) -> f32 {
        match self {
            Self::Only | Self::Last => WELL_GAP_BOTTOM_PX,
            Self::First | Self::Middle => 0.0,
        }
    }
}

/// The gap a leaf's well adds above its row, as part of the row's height
/// (design D3): a `First` or `Only` leaf carries it.
pub const WELL_GAP_TOP_PX: f32 = 4.0;

/// The gap a leaf's well adds below its row, as part of the row's height
/// (design D3): a `Last` or `Only` leaf carries it. The change
/// `tree-list-visual-hierarchy` design D2 makes it 8: the well's own 4 px
/// padding under the last row, then 4 px of the surface the well sits on.
pub const WELL_GAP_BOTTOM_PX: f32 = 8.0;

/// The motion one row paints on this render (change
/// `tree-accordion-animated-toggles`): a tree row that a node the user just
/// opened revealed grows from no height and fades in, and a row of a node that
/// just closed shrinks to no height and fades out. Every other row is `None`,
/// and so is every row of a level that moves nothing — the flat lists, the
/// Queue, and a Workspace table never mark a row.
///
/// The mark is data the row carries, so the level's own paint stays the level's:
/// the viewport puts it on the row's `li` as `data-row-motion`, and the
/// stylesheet's keyframes animate it. A `Leave` row is laid out at no height, so
/// the window, the spacers, the scroll range, and the accordion's anchor all
/// read the state the animation ends in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowMotion {
    /// The row stays where the layout puts it.
    #[default]
    None,
    /// The row was not painted before: it grows from no height.
    Enter,
    /// The row's node just closed: it shrinks to no height.
    Leave,
}

impl RowMotion {
    /// Whether the row moves: the fact that makes the shell paint the rows a
    /// moving row slides below itself.
    #[must_use]
    pub fn moves(self) -> bool {
        !matches!(self, Self::None)
    }

    /// The `data-row-motion` value the row's `li` carries, `None` on a row that
    /// stays put.
    #[must_use]
    pub fn attribute(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Enter => Some("enter"),
            Self::Leave => Some("leave"),
        }
    }
}

/// The cells one level paints beside the shared ones (design D2, D3).
pub trait RowExtra: private::Sealed + Clone + PartialEq + Debug + 'static {
    /// Paint the level's own cells for `cells`, or `None` when the level paints
    /// none there — the Library list's `()`.
    fn paint(&self, cells: &GuiRowCellsFrame) -> Option<Element>;
}

impl private::Sealed for () {}

/// The Library list's rows carry no cells of their own beyond the shared ones.
impl RowExtra for () {
    fn paint(&self, _cells: &GuiRowCellsFrame) -> Option<Element> {
        None
    }
}

/// One Fact column a row paints (gui-library-first-layout design D8): the
/// column's kind and the width the level's fit gave it. The level owns the
/// widths and the fit; the base paints the cell at the width it is handed, so
/// no destination fact and no column width reaches this module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowFactColumn {
    /// The column's kind, which names the cell in the painted structure.
    pub kind: GuiFactColumn,
    /// The width the cell paints at, in logical pixels: the column's fixed
    /// width, and the flexible column's basis and floor.
    pub width: f32,
}

impl RowFactColumn {
    /// Whether the column takes the row's remaining width rather than a fixed
    /// one: only the description column does (design D8).
    #[must_use]
    pub fn is_flexible(self) -> bool {
        self.kind == GuiFactColumn::Description
    }
}

/// One visible Fact column's cell on a row (gui-library-first-layout design
/// D8): the column it fills and the typed value the row carries, `None` on an
/// empty cell — which still paints its box, so the columns of a list align.
#[derive(Debug, Clone, PartialEq)]
pub struct FactColumnCell {
    /// The column the cell fills.
    pub column: RowFactColumn,
    /// The value the cell paints, `None` while the row carries none.
    pub value: Option<GuiMetaSegmentFrame>,
}

/// One Thumbnails tile's box (gui-library-first-layout design D9): the pixels
/// the tile paints at inside its tile row, and whether it opens that row.
///
/// A tile row is one display row of the list: its tiles paint side by side
/// inside the one box the tile that opens the row carries. Every tile is still
/// a row of the level's model, so each keeps its own key, fill, art, play
/// state, hover controls, and acts. The base reads these pixels as data and
/// names no size of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileBox {
    /// Whether the tile opens its tile row: it carries the display row's height
    /// and the tiles after it paint inside its box.
    pub head: bool,
    /// The tile's width, in logical pixels.
    pub width: f32,
    /// The tile's height, in logical pixels: its art box and the title band
    /// beneath it.
    pub height: f32,
    /// The art box's height, in logical pixels: the tile's width in the item's
    /// media shape.
    pub art_height: f32,
    /// The gap after the tile in its tile row, in logical pixels, and zero on
    /// the row's last tile.
    pub gap: f32,
}

/// One row of a list level (design D2, D3, D6): the level's identity, the
/// neutral facts the core minted, and the level's own cells.
#[derive(Debug, Clone, PartialEq)]
pub struct ListRow<Key, Extra> {
    /// The level's stable identity for the row: the value a key act, a pointer
    /// marker, and a reorder drop name.
    pub key: Key,
    /// The part the row plays in its list.
    pub role: GuiRowRole,
    /// The row's depth in a tree list; zero at a flat list's top level.
    pub depth: usize,
    /// The row's text cells.
    pub cells: GuiRowCellsFrame,
    /// The row's visible Fact columns, in paint order (gui-library-first-layout
    /// design D8): the columns the level's fit gave the row, empty on a level
    /// that paints no columns.
    pub fact_columns: Vec<FactColumnCell>,
    /// The row's description line, which the Large layout paints under the
    /// title (gui-library-first-layout design D8), `None` on a row that paints
    /// no description.
    pub description: Option<String>,
    /// The List layout the row paints in (gui-library-first-layout design D9):
    /// the level's own layout fact, which the Library level fills from its
    /// frame's header. Compact everywhere else, so a row of a list that offers
    /// no List layout keeps the compact cells.
    pub layout: GuiListLayout,
    /// The row's played or resume state, `None` on a list that carries none.
    pub play: Option<GuiHomeRowStateFrame>,
    /// Whether the playhead is on this row.
    pub playing: bool,
    /// The row's span on its item's timeline, `None` on every other row.
    pub span: Option<GuiRowSpanFrame>,
    /// The row's art thumb, `None` on a row that paints none.
    pub art: Option<GuiRowThumbFrame>,
    /// Whether the row opens to show children.
    pub expandable: bool,
    /// Whether the row is a letter-group band header (`A-C` through `Y-Z`, or
    /// `#`) painted with a folder icon and filled letter tile.
    pub letter_group: bool,
    /// The hover controls the row offers.
    pub hover_actions: GuiRowActionsFrame,
    /// The painted pixels the row adds to its role's height, zero on a row that
    /// adds none: an open section's block height and the season block gap above
    /// a season header (design D3, D5), the episode gap above an episode block
    /// (design D3), and a tree row's well gaps.
    pub extra_height: f32,
    /// The motion the row paints this render (change
    /// `tree-accordion-animated-toggles`): whether it grows in, shrinks out, or
    /// stays where the layout puts it.
    pub motion: RowMotion,
    /// The Thumbnails tile box this row paints in (gui-library-first-layout
    /// design D9), `None` on every row that paints a display row of its own.
    pub tile: Option<TileBox>,
    /// The level's own cells.
    pub extra: Extra,
}

impl<Extra> ListRow<GuiRowKey, Extra> {
    /// The row from one neutral row frame and the level's own cells: the
    /// frame's key is the level's key, so a Library list names its rows by the
    /// core's own key. The row starts with no Fact column — the level's fit
    /// fills the ones the measured width holds, because only the level knows
    /// its widths — and keeps the frame's description beside them.
    #[must_use]
    pub fn from_frame(frame: GuiListRowFrame, extra: Extra) -> Self {
        Self {
            key: frame.key,
            role: frame.role,
            depth: frame.depth,
            cells: frame.cells,
            fact_columns: Vec::new(),
            description: frame.description,
            layout: GuiListLayout::Compact,
            play: frame.play,
            playing: frame.playing,
            span: frame.span,
            art: frame.art,
            expandable: frame.expandable,
            letter_group: frame.letter_group,
            hover_actions: frame.hover_actions,
            extra_height: 0.0,
            motion: RowMotion::None,
            tile: None,
            extra,
        }
    }
}

impl<Key, Extra> ListRow<Key, Extra> {
    /// The same row under the core's key: the level maps its own key to a
    /// [`GuiRowKey`] once, and the row host paints the mapped row without
    /// knowing the level's key type.
    #[must_use]
    pub fn into_key<K2>(self, key: K2) -> ListRow<K2, Extra> {
        ListRow {
            key,
            role: self.role,
            depth: self.depth,
            cells: self.cells,
            fact_columns: self.fact_columns,
            description: self.description,
            layout: self.layout,
            play: self.play,
            playing: self.playing,
            span: self.span,
            art: self.art,
            expandable: self.expandable,
            letter_group: self.letter_group,
            hover_actions: self.hover_actions,
            extra_height: self.extra_height,
            motion: self.motion,
            tile: self.tile,
            extra: self.extra,
        }
    }
}

impl private::RowPainter for () {
    fn paint_row(_paint: &LevelRow<'_, Self>) -> Option<Element> {
        None
    }
}

/// The Library list's own fill tokens (tree-list-visual-hierarchy design D3;
/// user request 2026-12-14): a top-level row rests on the level-1 fill, a row
/// inside a well rests on the well's darker fill, and every Library row selects
/// on the same raised fill, with no rule over the list's first row (user
/// request 2026-12-11). The flat list, the tree, and the summary panel whose
/// rows are the same rows set it at their root, so a selected or nested row
/// reads the same in every one of them.
pub(super) const LIST_TOKENS: &str = "--list-frame-divider: 0; --list-row-fill: var(--ef-bg0); --list-row-fill-nested: var(--ef-bg-dim); --list-row-fill-selected: var(--ef-bg2);";

/// The one fill a row paints (design D3, D10): the state the row's level names,
/// which picks one of the list's fill tokens. A row paints exactly one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowFill {
    /// The row's level rest fill: the top-level or the nested one.
    #[default]
    Rest,
    /// The window's selection marks the row: it paints the selection fill and,
    /// on a nested row, the selection's corner radius and full-strength trail.
    Selected,
    /// The core's marks name the row: it paints the marked fill, which is the
    /// same token as the selection's.
    Marked,
    /// The row is the active row the playhead is on: it paints the active fill
    /// (the `ActiveRow` capability).
    Active,
    /// The row is an odd row of a striped list: it paints the striped fill.
    Striped,
}

/// The window's own facts about one row (design D11): what the row's level
/// state says about it, which the base paints as a fill and reveals as a
/// cursor. The core's data selection, the Queue's marks, and the active row
/// arrive as these facts; the base never reads a destination's state itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RowState {
    /// The fill the row paints.
    pub fill: RowFill,
    /// The row is the list's keyboard cursor: it reveals itself when the
    /// cursor lands on it.
    pub cursor: bool,
    /// The row's open state as a tree parent: `None` on a row that opens
    /// nothing.
    pub open: Option<bool>,
    /// The row is one the armed drag carries (gui-native-drag-and-drop design
    /// D7): it paints the carried mute, `data-list-carried`, which the
    /// stylesheet tones down through `--list-row-carried`.
    pub carried: bool,
    /// The row's drop key is the hovered one of an `Onto` target
    /// (gui-native-drag-and-drop design D7): it paints `data-drop-target`,
    /// which the stylesheet fills through `--list-row-drop-target`.
    pub drop_target: bool,
}

impl RowState {
    /// Whether the window's selection marks the row: the nested selection's
    /// corner radius and the parent trail's full-strength tone follow it.
    #[must_use]
    pub fn is_selected(self) -> bool {
        self.fill == RowFill::Selected
    }
}

/// The facts a row paints, with the core's marks applied: a row the marks name
/// takes the marked fill, whatever resting or striped fill its level gave it.
/// A row the window's own selection names keeps the selection fill, and the
/// now-playing row keeps the active fill [`painted_state`] gives it, so the
/// three fills cannot claim one row twice.
#[must_use]
pub fn marked_state(state: RowState, marked: bool) -> RowState {
    if marked && matches!(state.fill, RowFill::Rest | RowFill::Striped) {
        RowState {
            fill: RowFill::Marked,
            ..state
        }
    } else {
        state
    }
}

/// The facts the base paints for `row` (design D3): a list that turns the
/// `ActiveRow` capability on paints the row the playhead is on with the active
/// fill, and every other list keeps the level's own facts. The level states the
/// fact (the row is playing) and the base owns the mechanic, so the Queue's
/// cursor row and its now-playing row cannot paint two different fills.
#[must_use]
pub fn painted_state<Key, Extra>(
    row: &ListRow<Key, Extra>,
    state: RowState,
    caps: ListCaps,
) -> RowState {
    if caps.has(ListCap::ActiveRow) && row.playing {
        RowState {
            fill: RowFill::Active,
            ..state
        }
    } else {
        state
    }
}

/// The role's word in the painted structure: the `data-list-row` marker every
/// row carries.
#[must_use]
pub fn role_name(role: GuiRowRole) -> &'static str {
    match role {
        GuiRowRole::Root => "root",
        GuiRowRole::Branch => "branch",
        GuiRowRole::Leaf => "leaf",
        GuiRowRole::Collection => "collection",
        GuiRowRole::Heading => "heading",
        GuiRowRole::Spacer => "spacer",
        GuiRowRole::Field => "field",
    }
}

/// Whether a row of `role` offers the row's own hover actions, its right-press
/// menu, and its drag (`tree-accordion-library-roots` design D5, spec "A
/// collection row SHALL show no hover control other than Expand/collapse, SHALL
/// open no right-click menu, and SHALL start no drag"): a collection row offers
/// none of them, so the row's toggle is the one control it paints and the one
/// gesture it takes. Every other role offers what its frame row carries.
#[must_use]
pub fn role_offers_actions(role: GuiRowRole) -> bool {
    role != GuiRowRole::Collection
}

/// Whether a key acts on a row of `role` (design D3): a heading, a spacer, and
/// a draft field paint no press, so their pointer marker names no row and a key
/// over them acts on nothing.
#[must_use]
pub fn role_takes_press(role: GuiRowRole) -> bool {
    role.takes_press()
}

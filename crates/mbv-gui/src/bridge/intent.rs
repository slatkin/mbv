//! The neutral intents the window sends to the core (design D7, D8 of
//! `gui-component-architecture`): a list act keyed by the list and the row's
//! stable identity, a Hero act keyed the same way, a summary-panel act, and a
//! pointer act keyed by the semantic target the component painted. The core
//! resolves each act to the destination's own behaviour, so the window names no
//! destination.

use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiListId, GuiRowActionId, GuiRowKey};
use crate::bridge::frame::summary::{GuiSummaryMode, GuiSummaryTab};
use crate::bridge::layout::RegionTarget;
use crate::gui_core::{GuiListLayout, GuiListSort};

/// One list act (design D7): the list instance it belongs to and the act
/// itself. The core resolves the pair to the command the destination runs
/// today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListIntent {
    /// The list instance the act belongs to.
    pub list: GuiListId,
    /// The act the window reports.
    pub act: GuiListAct,
    /// The selection the act's press requests (design D7). Every act that is no
    /// press carries `Plain`; the Queue is the one list that applies the other
    /// two.
    pub press: GuiPressMode,
}

impl GuiListIntent {
    /// The intent of an act that requests the plain selection: a bare press, or
    /// any act that is no press at all.
    #[must_use]
    pub fn new(list: GuiListId, act: GuiListAct) -> Self {
        Self {
            list,
            act,
            press: GuiPressMode::Plain,
        }
    }
}

/// The selection a press on a row requests (design D7): the same choice the
/// TUI's click recognizer derives from the event's modifiers, so both Clients
/// toggle and range-select the same way. A list without marks or a range picks
/// the row whatever the mode says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiPressMode {
    /// A bare click: move the selection to the pressed row.
    Plain,
    /// A Ctrl-held click: toggle the pressed row's mark.
    Toggle,
    /// A Shift-held click: extend the selection to the pressed row.
    Range,
    /// A right press: pick the pressed row without dropping a mark set that
    /// holds it. A row outside the set becomes the only selection; a row
    /// inside it keeps the whole selection, because the menu the press opens
    /// acts on all of it (spec `media-list-multi-select`, "Context menu acts
    /// on the whole multi-selection").
    Context,
}

/// One neutral list act (design D7): a row gesture, a row action, a rename
/// commit, a header control, a dropdown choice, the List layout choice, or the
/// rows in view. A row is always named by its stable key, never by a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiListAct {
    /// A press on the row: it picks the row's item.
    Press(GuiRowKey),
    /// A double-click on the row: it runs the row's activate path.
    Activate(GuiRowKey),
    /// A press on the row's open control or a double-click on a tree parent,
    /// with the state the window wants.
    Toggle(GuiRowKey, bool),
    /// The collection a tree's write left open, or `None` while it left none
    /// (change `tree-accordion-library-roots` design D10): the tree sends it
    /// when a write changes which collection row is in its open set, so the
    /// open state the window owns reaches the core that saves it. A
    /// destination with no collection rows ignores it.
    OpenCollection(Option<GuiRowKey>),
    /// A right press on the row: it opens the row's context menu.
    Menu(GuiRowKey),
    /// A press on one of the row's hover actions.
    RowAction(GuiRowKey, GuiRowActionId),
    /// The rename draft's commit, with the new text.
    Rename(GuiRowKey, String),
    /// A drag drop that reorders the list: the carried rows in list order, and
    /// the row the drop lands before or after (design D9, D10).
    Reorder(Vec<GuiRowKey>, GuiRowAnchor),
    /// A drop of this list's row onto another list (design D10): the dragged
    /// row's key and the target list with the row's anchor there.
    Drop(GuiRowKey, GuiListDrop),
    /// A press on one of the list header's controls.
    Header(GuiListHeaderAct),
    /// A press on one entry of a header dropdown.
    Choose(GuiChoiceId, GuiChoiceKey),
    /// A press on one choice of the list's List layout switch
    /// (gui-library-first-layout design D7): the layout the list paints from
    /// then on. A list whose header paints no switch resolves it to nothing.
    Layout(GuiListLayout),
    /// The drag box's rows: every row whose box the box crossed, in paint
    /// order. The box is the whole selection it makes, so the marks it replaces
    /// keep no earlier row.
    SetMarks(Vec<GuiRowKey>),
    /// A server-backed search field's commit (change `add-opds-ebook-reader`,
    /// design D4): the text the field submitted, or `None` when the field was
    /// cleared and the feed it searched comes back. A list whose field
    /// narrows its own rows sends none, because its text never leaves the
    /// window.
    Search(Option<String>),
    /// The stable keys of the rows the list paints, plus its overscan, in
    /// paint order.
    RowsInView(Vec<GuiRowKey>),
    /// The stable keys of the open parent rows the list paints in view, in
    /// paint order (the tree carrier of `gui-component-architecture`): the
    /// open nodes whose children the core keeps loaded and whose children a
    /// refresh reloads. Empty for a list that paints no open parent.
    OpenRowsInView(Vec<GuiRowKey>),
}

/// Where a dragged row lands (design D9): the anchor row, named by its stable
/// key, and the position relative to it the dragged row takes — before it,
/// after it, onto it, or at the end of the list (design D10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiRowAnchor {
    /// The dragged row lands above the carried row.
    Before(GuiRowKey),
    /// The dragged row lands below the carried row.
    After(GuiRowKey),
    /// The dragged row lands on the carried row: the whole group it belongs to
    /// (design D10).
    Onto(GuiRowKey),
    /// The dragged row lands below every row of the list (design D10).
    End,
}

/// A drop of one list's row onto another list (design D10): the target list,
/// and the position in that list the row lands at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListDrop {
    /// The list the drop lands on.
    pub target: GuiListId,
    /// Where in the target list the row lands.
    pub anchor: GuiRowAnchor,
}

/// One list header act (design D7): the flat list's sort, and the refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiListHeaderAct {
    /// Set the list's sort to the carried choice.
    Sort(GuiListSort),
    /// Reload the destination's own content in place.
    Refresh,
}

/// One Hero act (design D7): the Hero's list instance and the act itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroIntent {
    /// The Hero's list instance.
    pub list: GuiListId,
    /// The act the window reports.
    pub act: GuiHeroAct,
}

/// One neutral Hero act (design D7): a press on one of the Hero's actions, a
/// press on the Hero's linked title, a list act over the Hero's body, a press
/// on one entry of the Hero's More-actions menu, or the favourite heart's new
/// state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiHeroAct {
    /// A press on one of the Hero's actions.
    Action(GuiHeroActionId),
    /// A press on the Hero's linked title (user request 2026-11-29): the core
    /// opens the item's place in its library. The title paints as a link only
    /// while the frame's `title_link` says so, so a Hero without a place
    /// sends none.
    Title,
    /// A list act over the Hero's body, with the selection its press requests —
    /// the same mode a list's own press carries, because the body resolves the
    /// destination's press. Every act that is no press carries `Plain`.
    Body(GuiListAct, GuiPressMode),
    /// A press on one entry of the Hero's More-actions menu: the entry's own
    /// shared-builder index, which the core rebuilds the action from.
    MenuEntry(usize),
    /// The favourite heart's new state: `true` favourites the item, `false`
    /// unfavourites it.
    SetFavourite(bool),
}

/// One summary-panel act (design D1 of `library-summary-panel`): the panel's
/// tab bar, its presentation-mode switch, its Hide played toggle, and its
/// rolling-window switch. The panel paints for the destination the window
/// shows, so the act names no list: the core resolves it against that
/// destination's own panel state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSummaryIntent {
    /// The act the window reports.
    pub act: GuiSummaryAct,
}

/// One neutral summary-panel act (design D1 of `library-summary-panel`): a
/// press on one of the panel's tabs, and the mode, Hide played, and rolling
/// window choices its toolbar makes. Every act is the destination's own state,
/// which the next summary frame paints back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiSummaryAct {
    /// Open the summary tab the press names.
    SelectTab(GuiSummaryTab),
    /// Paint the panel in the mode the press names.
    SetMode(GuiSummaryMode),
    /// Hide the played rows, or paint them, as the press asks.
    SetHidePlayed(bool),
    /// Cover the rolling window one `7d` / `14d` / `30d` option names: the
    /// option key the frame's `window_switch` paints.
    SetWindow(GuiChoiceKey),
}

/// One pointer act (design D8): the semantic target the component painted,
/// and the gesture that landed on it. The core runs the per-target handling
/// the hit map reaches today, so no component resolves a point.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiPointerAct {
    /// The target the component painted.
    pub target: RegionTarget,
    /// The gesture that landed on the target.
    pub gesture: GuiPointerGesture,
}

/// One pointer gesture a component reports (design D8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GuiPointerGesture {
    /// A press.
    Press,
    /// A double-click.
    DoubleClick,
    /// A right press.
    Context,
    /// A scrubber's seek to the carried fraction of the bar.
    Seek(f32),
    /// A slider's press or drag, as the absolute value the pointer names on
    /// that slider's own range: the Speaker dropdown's volume row
    /// (design D8 of `local-audio-output`).
    Slide(i64),
}

//! The list drag's state machine (`gui-native-drag-and-drop` design D1, D3, D4,
//! D6): what one drag carries, the facts a drop target offers one motion, the
//! position a release would land at, and the four steps the window drives —
//! `arm`, `pointer_move`, `pointer_up`, and `cancel`.
//!
//! Nothing here holds a signal, a callback, or a window: the window's
//! [`ListDragSession`](super::ListDragSession) keeps one [`Drag`] in a signal,
//! reads its registry into [`TargetFacts`] at every motion, and hands the facts
//! over, so the tests drive the machine over plain data. Every rule over a
//! point is the resolvers' ([`resolve`](super::resolve)); this file only
//! decides which target takes the drag, what a release there sends, and when
//! the drag ends with nothing.

use std::fmt;
use std::rc::Rc;

use dioxus_native::prelude::Callback;

use crate::bridge::frame::list::{GuiListId, GuiRowKey, GuiRowThumbFrame};
use crate::bridge::intent::{GuiListDrop, GuiRowAnchor};
use crate::window::components::gesture::DragPoint;
use crate::window::components::list_drag::resolve::{
    DropAccepts, DropKind, ListBox, RowBoxes, between, is_no_op, onto,
};

/// What a drag carries (design D3). It decides which targets take the drag, and
/// what the source level makes of the drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    /// A Library or Workspace row, whose drop inserts its items through the
    /// row's own Enqueue resolution.
    Enqueue,
    /// A Queue or Snapcast row, whose drop moves the rows it carries.
    Reorder,
}

/// The card a running drag shows (design D3, D8): the pressed row's art, its
/// title and subtitle, and how many further rows the drag carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragPreview {
    /// The pressed row's art thumb, `None` on a row that paints none.
    pub art: Option<GuiRowThumbFrame>,
    /// The pressed row's title.
    pub title: String,
    /// The pressed row's kind or subtitle, `None` on a row that carries none.
    pub subtitle: Option<String>,
    /// The rows the drag carries beyond the pressed one.
    pub more: usize,
}

/// The payload a source level arms a drag with (design D3): the source list and
/// the rows it carries, what the drag means, the card it shows, the grab
/// offset, and the level's own sender.
pub struct DragSource {
    /// The list the drag started in.
    pub list: GuiListId,
    /// The carried rows in list order. It is never empty and holds the pressed
    /// row.
    pub rows: Vec<GuiRowKey>,
    /// What the drop means.
    pub kind: DragKind,
    /// The card the drag shows.
    pub preview: DragPreview,
    /// The press point relative to the pressed row's top-left corner, so the
    /// preview keeps the offset the user grabbed the row at.
    pub grab: DragPoint,
    /// Where the drop goes: the level's own sender, which wraps the drop into
    /// the level's intent type.
    on_drop: Rc<dyn Fn(GuiListDrop)>,
}

impl DragSource {
    /// A drag the level arms from one of its rows: its list, the rows it
    /// carries, what the drag means, the card it shows, the grab offset, and the
    /// level's own sender (design D3).
    #[must_use]
    pub fn new(
        list: GuiListId,
        rows: Vec<GuiRowKey>,
        kind: DragKind,
        preview: DragPreview,
        grab: DragPoint,
        on_drop: Callback<GuiListDrop>,
    ) -> Self {
        Self {
            list,
            rows,
            kind,
            preview,
            grab,
            on_drop: Rc::new(move |drop| on_drop.call(drop)),
        }
    }

    /// Send the drop the session resolved to the level that armed this drag.
    fn sends(&self, drop: GuiListDrop) {
        (self.on_drop)(drop);
    }
}

impl fmt::Debug for DragSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The sender is the level's own closure; the payload is what a log can
        // name.
        f.debug_struct("DragSource")
            .field("list", &self.list)
            .field("rows", &self.rows)
            .field("kind", &self.kind)
            .field("preview", &self.preview)
            .field("grab", &self.grab)
            .finish_non_exhaustive()
    }
}

/// The position a release would land at (design D4, D5): the target list it
/// would drop on and the anchor there. The target is the drag's own list when
/// the drag reorders the list it started in, and the level then turns the drop
/// into its own reorder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragHover {
    /// The list the drop lands on.
    pub target: GuiListId,
    /// Where in that list the carried rows land.
    pub anchor: GuiRowAnchor,
}

/// The shape of an `Onto` level's own rule: whether a drop of the carried rows
/// onto an anchor changes anything.
type Holds = dyn Fn(&[GuiRowKey], &GuiRowAnchor) -> bool;

/// An `Onto` target's own no-op rule (design D4, D6): the level that paints the
/// rows decides whether a drop of `rows` onto an anchor changes anything, so the
/// window adds no rule for a screen it does not name.
#[derive(Clone)]
pub struct NoopRule(Rc<Holds>);

impl NoopRule {
    /// The level's rule, over the carried rows and the anchor they would land
    /// on.
    #[must_use]
    pub fn new(rule: impl Fn(&[GuiRowKey], &GuiRowAnchor) -> bool + 'static) -> Self {
        Self(Rc::new(rule))
    }

    /// Whether a drop of `rows` onto `anchor` changes nothing.
    fn holds(&self, rows: &[GuiRowKey], anchor: &GuiRowAnchor) -> bool {
        (self.0)(rows, anchor)
    }
}

impl fmt::Debug for NoopRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The rule is the level's own closure, which no log can name.
        f.debug_struct("NoopRule").finish_non_exhaustive()
    }
}

/// One drop target as one motion sees it (design D4): the drags it takes, where
/// its list sits on screen, the rows it paints now, and its own no-op rule on an
/// `Onto` target. The window reads these from the registered list's signals at
/// every motion, so a scroll or a filtered row set under the pointer is the one
/// the position resolves against.
#[derive(Debug, Clone)]
pub struct TargetFacts {
    /// The target list's identity: the list a drop there names.
    pub list: GuiListId,
    /// Whether a position is between two rows or on one row.
    pub kind: DropKind,
    /// Which drags the target takes.
    pub accepts: DropAccepts,
    /// The list's visible box in the window's client pixels.
    pub viewport: ListBox,
    /// The list's native scroll offset, which turns the pointer's window point
    /// into a content y.
    pub scroll_top: f32,
    /// Every row's box, in paint order.
    pub boxes: RowBoxes,
    /// The level's own no-op rule, `None` on a `Between` target, which uses the
    /// session's own rule.
    pub noop: Option<NoopRule>,
}

impl TargetFacts {
    /// Whether this target takes `source`'s drag (design D4): a
    /// `Between`+`EnqueueAndSelf` target takes `Enqueue` drags from another list
    /// and its own list's `Reorder` drags, and a `SelfOnly` target takes only its
    /// own list's `Reorder` drags.
    fn takes(&self, source: &DragSource) -> bool {
        match self.accepts {
            DropAccepts::EnqueueAndSelf => {
                matches!(source.kind, DragKind::Enqueue) || self.is_own_reorder(source)
            }
            DropAccepts::SelfOnly => self.is_own_reorder(source),
        }
    }

    /// Whether `source` reorders this target's own list: the drag that changes
    /// this list's order, whose no-op positions the session knows (design D6).
    fn is_own_reorder(&self, source: &DragSource) -> bool {
        matches!(source.kind, DragKind::Reorder) && source.list == self.list
    }

    /// The anchor a release at `at` would land at (design D5), `None` when an
    /// `Onto` pointer names no row that takes a drop. A `Between` target keeps
    /// the shown position until another edge beats it by the hysteresis.
    fn anchor(&self, shown: Option<&DragHover>, at: DragPoint) -> Option<GuiRowAnchor> {
        let content_y = self.viewport.content_y(at, self.scroll_top);
        match self.kind {
            DropKind::Between => {
                let held = shown
                    .filter(|hover| hover.target == self.list)
                    .map(|hover| &hover.anchor);
                Some(between(&self.boxes, held, content_y))
            }
            DropKind::Onto => onto(&self.boxes, content_y).map(GuiRowAnchor::Onto),
        }
    }

    /// Whether a release at `anchor` changes nothing (design D6): the carried
    /// rows of this list's own reorder are one contiguous run that gathers back
    /// where it was, or the `Onto` level's own rule says the drop moves nothing.
    fn drops_nothing(&self, source: &DragSource, anchor: &GuiRowAnchor) -> bool {
        match self.kind {
            DropKind::Between if self.is_own_reorder(source) => {
                is_no_op(&self.boxes, &source.rows, anchor)
            }
            DropKind::Onto => self
                .noop
                .as_ref()
                .is_some_and(|noop| noop.holds(&source.rows, anchor)),
            DropKind::Between => false,
        }
    }
}

/// The window's one list drag (design D1): the armed payload, the pointer's last
/// point, and the position a release would land at. The window's session keeps
/// it in one signal; a drag that ends takes its payload with it.
#[derive(Debug, Default)]
pub struct Drag {
    /// The armed drag's payload, `None` while no drag runs.
    source: Option<DragSource>,
    /// The pointer's last window point: the point a scroll or an autoscroll step
    /// re-resolves from (design D9).
    pointer: Option<DragPoint>,
    /// Where a release would drop now, `None` while the pointer names no target
    /// or a position that changes nothing.
    hover: Option<DragHover>,
}

impl Drag {
    /// A session with no drag armed.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Arm the drag a source level's press carries (design D1, D3). A new press
    /// cancels the drag already armed, so arming starts with no position.
    pub fn arm(&mut self, at: DragPoint, source: DragSource) {
        self.source = Some(source);
        self.pointer = Some(at);
        self.hover = None;
    }

    /// A motion: record the point and resolve the position it names (design D5).
    /// A point outside every accepting target's box, or on a position that
    /// changes nothing, leaves no position, so a release there sends nothing.
    pub fn pointer_move(&mut self, at: DragPoint, targets: &[TargetFacts]) {
        self.pointer = Some(at);
        self.hover = self.hover_at(at, targets);
    }

    /// The release that ends the drag (design D4): a release while a position
    /// shows sends its drop to the source level, and a release with no position
    /// sends nothing.
    pub fn pointer_up(&mut self, at: DragPoint) {
        self.pointer = Some(at);
        let source = self.source.take();
        let hover = self.hover.take();
        let (Some(source), Some(hover)) = (source, hover) else {
            return;
        };
        source.sends(GuiListDrop {
            target: hover.target,
            anchor: hover.anchor,
        });
    }

    /// Cancel the drag with no effect (design D1): Esc and a new press end it
    /// through the window's gesture, which reports this, and nothing is sent.
    pub fn cancel(&mut self) {
        self.source = None;
        self.hover = None;
    }

    /// The pointer's last window point, `None` before the first press.
    #[must_use]
    pub fn pointer(&self) -> Option<DragPoint> {
        self.pointer
    }

    /// Whether a source level armed this drag and nothing has ended it (design
    /// D1): the window root drives only the drag this session holds, never the
    /// scrubber's, which the scrubber's own element drives.
    #[must_use]
    pub fn armed(&self) -> bool {
        self.source.is_some()
    }

    /// What the armed drag means (design D3), `None` while no drag is armed.
    #[must_use]
    pub fn kind(&self) -> Option<DragKind> {
        self.source.as_ref().map(|source| source.kind)
    }

    /// The card the running drag shows, `None` while no drag runs (design D8).
    #[must_use]
    pub fn preview(&self) -> Option<&DragPreview> {
        self.source.as_ref().map(|source| &source.preview)
    }

    /// The position a release would land at, `None` while it would send nothing.
    #[must_use]
    pub fn hover(&self) -> Option<&DragHover> {
        self.hover.as_ref()
    }

    /// The position a pointer at `at` names over the registered targets (design
    /// D5, D6): the first target in registration order that takes the drag and
    /// holds the point, whose anchor the resolvers name, unless that position
    /// changes nothing.
    fn hover_at(&self, at: DragPoint, targets: &[TargetFacts]) -> Option<DragHover> {
        let source = self.source.as_ref()?;
        let target = targets
            .iter()
            .find(|target| target.takes(source) && target.viewport.contains(at))?;
        let anchor = target.anchor(self.hover.as_ref(), at)?;
        if target.drops_nothing(source, &anchor) {
            return None;
        }
        Some(DragHover {
            target: target.list.clone(),
            anchor,
        })
    }
}

#[cfg(test)]
mod tests;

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

use crate::bridge::frame::list::{GuiListId, GuiRowKey, GuiRowThumbFrame};
use crate::bridge::intent::{GuiListDrop, GuiRowAnchor};
use crate::window::clock::{Clock, TimerId};
use crate::window::components::gesture::DragPoint;
use crate::window::components::list_drag::autoscroll::{AUTOSCROLL_TICK, edge_depth, next_top};
use crate::window::components::list_drag::resolve::{
    DropAccepts, DropKind, ListBox, RowBoxes, between, content_height, is_no_op, onto,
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

impl DragPreview {
    /// The card a press on a row paints (design D3, D8): the row's own art,
    /// title, and subtitle, and how many further rows the drag carries.
    #[must_use]
    pub fn of(
        art: Option<GuiRowThumbFrame>,
        title: String,
        subtitle: Option<String>,
        carried: usize,
    ) -> Self {
        Self {
            art,
            title,
            subtitle,
            more: carried.saturating_sub(1),
        }
    }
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
        on_drop: Rc<dyn Fn(GuiListDrop)>,
    ) -> Self {
        Self {
            list,
            rows,
            kind,
            preview,
            grab,
            on_drop,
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
    /// The level's own no-op rule: the `Onto` level's, and the `Between` level's
    /// that paints no list of its own. `None` on a `Between` list, which uses the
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
    /// where it was, or the level states its own rule — the `Onto` level's, and
    /// the `Between` level that paints no list of its own and so resolves its
    /// positions itself (`output-priority` design D8).
    fn drops_nothing(&self, source: &DragSource, anchor: &GuiRowAnchor) -> bool {
        match self.kind {
            DropKind::Onto => self
                .noop
                .as_ref()
                .is_some_and(|noop| noop.holds(&source.rows, anchor)),
            DropKind::Between => match &self.noop {
                Some(noop) => noop.holds(&source.rows, anchor),
                None => self.is_own_reorder(source) && is_no_op(&self.boxes, &source.rows, anchor),
            },
        }
    }
}

/// One autoscroll step's write (design D9): the target list whose store takes
/// the offset, and the offset itself, already held inside the list's range.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollWrite {
    /// The target list whose scroll store the session writes.
    pub list: GuiListId,
    /// The offset to write, in pixels.
    pub top: f32,
}

/// The window's one list drag (design D1): the armed payload, the pointer's last
/// point, the position a release would land at, and the pending autoscroll tick.
/// The window's session keeps it in one signal; a drag that ends takes its
/// payload and its tick with it.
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
    /// The armed autoscroll tick (design D9), `None` while the pointer rests in
    /// no target's edge band.
    autoscroll: Option<TimerId>,
}

impl Drag {
    /// A session with no drag armed.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Arm the drag a source level's press carries (design D1, D3). A new press
    /// cancels the drag already armed, so arming starts with no position and no
    /// pending autoscroll.
    pub fn arm(&mut self, at: DragPoint, source: DragSource, clock: &dyn Clock) {
        self.stop_autoscroll(clock);
        self.source = Some(source);
        self.pointer = Some(at);
        self.hover = None;
    }

    /// A motion: record the point and resolve the position it names (design D5).
    /// A point outside every accepting target's box, or on a position that
    /// changes nothing, leaves no position, so a release there sends nothing. A
    /// motion into a target's edge band arms the autoscroll (design D9).
    pub fn pointer_move(&mut self, at: DragPoint, targets: &[TargetFacts], clock: &dyn Clock) {
        self.pointer = Some(at);
        self.hover = self.hover_at(at, targets);
        self.follow_autoscroll(at, targets, clock);
    }

    /// The release that ends the drag (design D4): a release while a position
    /// shows sends its drop to the source level, and a release with no position
    /// sends nothing. Either way the pending autoscroll ends with the drag
    /// (design D9).
    pub fn pointer_up(&mut self, at: DragPoint, clock: &dyn Clock) {
        self.stop_autoscroll(clock);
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
    pub fn cancel(&mut self, clock: &dyn Clock) {
        self.stop_autoscroll(clock);
        self.source = None;
        self.hover = None;
    }

    /// One autoscroll tick (design D9): the offset the tick writes and the target
    /// whose store takes it. The position is resolved again at the pointer's last
    /// point over the scrolled target, so the insertion line follows the rows
    /// under the pointer, and the next tick is armed only while the pointer still
    /// rests in a band and the step moved the list. A list at its end arms none,
    /// which is how the ticks stop.
    pub fn autoscroll_tick(
        &mut self,
        timer: TimerId,
        clock: &dyn Clock,
        targets: &[TargetFacts],
    ) -> Option<ScrollWrite> {
        if self.autoscroll != Some(timer) {
            return None;
        }
        self.autoscroll = None;
        let at = self.pointer?;
        let index = self.target_index(at, targets)?;
        let target = targets.get(index)?;
        let top = next_top(
            target.viewport,
            at,
            target.scroll_top,
            content_height(&target.boxes),
        )?;
        let mut scrolled = targets.to_vec();
        if let Some(slot) = scrolled.get_mut(index) {
            slot.scroll_top = top;
        }
        self.hover = self.hover_at(at, &scrolled);
        self.autoscroll = Some(clock.after(AUTOSCROLL_TICK));
        Some(ScrollWrite {
            list: target.list.clone(),
            top,
        })
    }

    /// The armed autoscroll tick (design D9), `None` while the pointer rests in
    /// no band. The window root reads it to find the tick it consumes, so the
    /// read subscribes.
    #[must_use]
    pub fn autoscroll(&self) -> Option<TimerId> {
        self.autoscroll
    }

    /// Re-read the band after the registered targets changed (design D9): the
    /// target that unmounted under the pointer takes its pending tick with it.
    pub fn recheck_autoscroll(&mut self, targets: &[TargetFacts], clock: &dyn Clock) {
        let Some(at) = self.pointer else {
            self.stop_autoscroll(clock);
            return;
        };
        self.follow_autoscroll(at, targets, clock);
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

    /// The rows the armed drag carries, in list order, `None` while no drag is
    /// armed (design D3): the rows a release would move, and the rows that paint
    /// as carried while the drag runs.
    #[must_use]
    pub fn carried(&self) -> Option<&[GuiRowKey]> {
        self.source.as_ref().map(|source| source.rows.as_slice())
    }

    /// The card the running drag shows, `None` while no drag runs (design D8).
    #[must_use]
    pub fn preview(&self) -> Option<&DragPreview> {
        self.source.as_ref().map(|source| &source.preview)
    }

    /// The offset the user grabbed the pressed row at, `None` while no drag runs
    /// (design D8). The preview layer places its card at the pointer minus it.
    #[must_use]
    pub fn grab(&self) -> Option<DragPoint> {
        self.source.as_ref().map(|source| source.grab)
    }

    /// The position a release would land at, `None` while it would send nothing.
    #[must_use]
    pub fn hover(&self) -> Option<&DragHover> {
        self.hover.as_ref()
    }

    /// Arm the autoscroll while the pointer rests in a target's edge band, and
    /// cancel it otherwise (design D9). A motion within the band keeps the timer
    /// already armed, so the ticks stay one frame apart.
    fn follow_autoscroll(&mut self, at: DragPoint, targets: &[TargetFacts], clock: &dyn Clock) {
        if !self.rests_in_band(at, targets) {
            self.stop_autoscroll(clock);
            return;
        }
        if self.autoscroll.is_none() {
            self.autoscroll = Some(clock.after(AUTOSCROLL_TICK));
        }
    }

    /// Cancel the pending autoscroll tick, if one is armed (design D9).
    fn stop_autoscroll(&mut self, clock: &dyn Clock) {
        if let Some(timer) = self.autoscroll.take() {
            clock.cancel(timer);
        }
    }

    /// Whether the pointer rests in an accepting target's edge band (design D9):
    /// the band an autoscroll arms in, whether or not the position there takes
    /// the drop.
    fn rests_in_band(&self, at: DragPoint, targets: &[TargetFacts]) -> bool {
        self.target_index(at, targets)
            .and_then(|index| targets.get(index))
            .is_some_and(|target| edge_depth(target.viewport, at).is_some())
    }

    /// The position a pointer at `at` names over the registered targets (design
    /// D5, D6): the first target in registration order that takes the drag and
    /// holds the point, whose anchor the resolvers name, unless that position
    /// changes nothing.
    fn hover_at(&self, at: DragPoint, targets: &[TargetFacts]) -> Option<DragHover> {
        let index = self.target_index(at, targets)?;
        let target = targets.get(index)?;
        let anchor = target.anchor(self.hover.as_ref(), at)?;
        if target.drops_nothing(self.source.as_ref()?, &anchor) {
            return None;
        }
        Some(DragHover {
            target: target.list.clone(),
            anchor,
        })
    }

    /// The index of the target that takes this drag at `at` (design D4): the
    /// first registered target that accepts the drag and holds the point.
    fn target_index(&self, at: DragPoint, targets: &[TargetFacts]) -> Option<usize> {
        let source = self.source.as_ref()?;
        targets
            .iter()
            .position(|target| target.takes(source) && target.viewport.contains(at))
    }
}

#[cfg(test)]
mod tests;

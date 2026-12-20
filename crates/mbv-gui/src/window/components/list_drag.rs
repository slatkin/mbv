//! The window's one list drag (`gui-native-drag-and-drop` design D1, D4): the
//! session the window root provides, the targets a list registers with it, and
//! the resolution of a pointer against them, so the Library, Workspace, Queue,
//! and Snapcast row drags share one hover rule, one preview, and one capture
//! site.
//!
//! [`session`] is the state machine: what a drag carries, the facts a target
//! offers, and the four steps `arm`, `pointer_move`, `pointer_up`, and `cancel`
//! over plain data, so its tests need no window. [`resolve`] is the pure
//! resolution of a point against a target's boxes (design D5) and of the
//! positions that change nothing (design D6). [`preview`] is the card a started
//! drag shows over every panel, at the offset the row was grabbed at (design
//! D8).
//!
//! [`ListDragSession`] is the value the root creates once and provides as
//! context: it keeps the machine and the registry in signals, reads the
//! registry into the machine's facts at every motion, and arms the window's one
//! [`DragGesture`] so the threshold, the release's click hold-back, the Esc
//! rule, and the cancel causes keep one implementation. A list that accepts
//! drops calls [`use_drop_target`], which registers its spec and retires it when
//! the list unmounts.
//!
//! A drag that rests near a target's edge scrolls its list (design D9): the
//! machine arms a [`Clock`] timer, the root's effect hands the fired tick back
//! ([`ListDragSession::autoscroll_timer`]), and the step's offset goes into the
//! target's scroll store.

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::intent::{GuiListDrop, GuiRowAnchor};
use crate::window::clock::{Clock, FiredTimers, TimerId};
use crate::window::components::gesture::{DragGesture, DragHandlers, DragPoint};
use crate::window::components::list::viewport::{ListScroll, set_scroll_top};
use crate::window::components::list_drag::resolve::{DropAccepts, DropKind, ListBox, RowBoxes};
use crate::window::components::list_drag::session::{Drag, NoopRule, ScrollWrite, TargetFacts};

pub mod autoscroll;
pub mod preview;
pub mod resolve;
pub mod session;

pub use session::{DragHover, DragKind, DragPreview, DragSource};

/// Whether `press` is a plain primary press (design D3): the primary button, and
/// no Ctrl, Shift, or Meta held. Those three are the selection's own presses — a
/// toggle and a range — and never start a move. Every source level reads its
/// press through this, so one rule decides which presses drag.
#[must_use]
pub fn plain_primary(press: &PointerEvent) -> bool {
    matches!(press.data.trigger_button(), Some(MouseButton::Primary))
        && !press
            .data
            .modifiers()
            .intersects(Modifiers::CONTROL | Modifiers::SHIFT | Modifiers::META)
}

/// One list's drop target (design D4): what the list takes, the signals its
/// view reporters write, and the level's own no-op rule on an `Onto` target. The
/// session reads the signals at every motion, so a scroll or a filtered row set
/// under the pointer is the one a position resolves against.
#[derive(Debug, Clone)]
pub struct DropTargetSpec {
    /// The target list's identity: the registry's key, and the list a drop there
    /// names.
    pub list: GuiListId,
    /// Whether a position is between two rows or on one row.
    pub kind: DropKind,
    /// Which drags the list takes.
    pub accepts: DropAccepts,
    /// The list's visible box in the window's client pixels, as the shell
    /// measures it.
    pub viewport: Signal<ListBox>,
    /// The list's scroll store, which turns the pointer's window point into a
    /// content y.
    pub scroll: Signal<ListScroll>,
    /// Every row's box in paint order, over every row the level paints, not only
    /// the mounted ones.
    pub boxes: Signal<RowBoxes>,
    /// The level's own no-op rule: a `Between` target that paints no list of
    /// its own states its positions here (`output-priority` design D8), and an
    /// `Onto` target states which group a drop would move. `None` on a `Between`
    /// list, which uses the session's own rule (design D6).
    pub noop: Option<Callback<(Vec<GuiRowKey>, GuiRowAnchor), bool>>,
}

/// One list's drag source (design D3): what a press on one of its rows arms the
/// window's drag with, and where the drop goes. A source level builds one per
/// render and reads it back to the shell through
/// [`ListSource::drag_source`](crate::window::components::list::ListSource). Its
/// rows rule is a `use_callback`, so a re-render keeps one id for it; its drop
/// sender is a plain closure over the level's sink, because the armed drag keeps
/// it after the list that armed it unmounts (design D2). The Library and the
/// Workspace pass `Enqueue` and their own senders; the Queue passes `Reorder`
/// and fills its rows from its marks.
#[derive(Clone)]
pub struct DragSourceSpec {
    /// What the drop means.
    kind: DragKind,
    /// The rows a drag starting on the row the key names carries, in list order.
    /// An empty list is a row that arms no drag — a Library row that offers no
    /// Enqueue.
    rows: Callback<GuiRowKey, Vec<GuiRowKey>>,
    /// The level's own sender, over the rows the drag carries and the drop it
    /// releases: the level wraps the two into its own intent. It is a plain
    /// closure, not a scope-owned callback, so a drag that outlives its list
    /// still reaches it.
    on_drop: Rc<dyn Fn(Vec<GuiRowKey>, GuiListDrop)>,
}

impl DragSourceSpec {
    /// One level's drag source: what the drop means, the rows-to-carry rule,
    /// and the level's sender.
    #[must_use]
    pub fn new(
        kind: DragKind,
        rows: Callback<GuiRowKey, Vec<GuiRowKey>>,
        on_drop: impl Fn(Vec<GuiRowKey>, GuiListDrop) + 'static,
    ) -> Self {
        Self {
            kind,
            rows,
            on_drop: Rc::new(on_drop),
        }
    }

    /// What the drop means (design D3).
    #[must_use]
    pub fn kind(&self) -> DragKind {
        self.kind
    }

    /// The rows a drag starting on `pressed` carries, in list order (design D3);
    /// empty when the row arms no drag.
    #[must_use]
    pub fn rows(&self, pressed: GuiRowKey) -> Vec<GuiRowKey> {
        self.rows.call(pressed)
    }

    /// The level's sender over one drag's carried rows (design D3): the session
    /// hands the drop to it, and the level wraps the rows and the drop into its
    /// own intent. It is a plain closure, so no scope owns it.
    #[must_use]
    pub fn sender(&self, rows: Vec<GuiRowKey>) -> Rc<dyn Fn(GuiListDrop)> {
        let on_drop = Rc::clone(&self.on_drop);
        Rc::new(move |drop: GuiListDrop| on_drop(rows.clone(), drop))
    }
}

impl fmt::Debug for DragSourceSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The rules are the level's own closures, which no log can name.
        f.debug_struct("DragSourceSpec")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// The drag's steps over the window's stores (design D1, D9): the armed drag,
/// the registered targets, and the clock the autoscroll arms. The root owns
/// them through [`ListDragSession`], and the gesture handlers capture these
/// rather than the session value, so a handler armed at the root outlives every
/// list that arms a drag.
#[derive(Clone)]
struct DragSteps {
    /// The armed drag, its pointer, and the position a release would land at.
    state: Signal<Drag>,
    /// The mounted targets, in registration order: a list appears once, and a
    /// list that unmounts leaves none.
    targets: Signal<Vec<DropTargetSpec>>,
    /// The window's clock, which the drag's autoscroll arms (design D9).
    clock: Arc<dyn Clock>,
}

impl DragSteps {
    /// The mounted targets as the machine sees them (design D4): each spec's
    /// signals read now, in registration order.
    fn facts(&self) -> Vec<TargetFacts> {
        self.targets.peek().iter().map(facts_of).collect()
    }

    /// A motion: the position it names over the mounted targets (design D5). A
    /// point outside every accepting target's box leaves no position, and a
    /// point in a target's edge band arms that list's autoscroll (design D9).
    fn pointer_move(&mut self, at: DragPoint) {
        let facts = self.facts();
        self.state
            .write()
            .pointer_move(at, &facts, self.clock.as_ref());
    }

    /// The release that ends the drag (design D4): a release while a position
    /// shows sends the source level one drop, and a release with no position
    /// sends nothing. The pending autoscroll ends with the drag (design D9).
    fn pointer_up(&mut self, at: DragPoint) {
        self.state.write().pointer_up(at, self.clock.as_ref());
    }

    /// Cancel the drag with no effect (design D1). The gesture reports it for a
    /// new press, a cancelled pointer, a lost capture, and Esc, and the pending
    /// autoscroll ends with it (design D9).
    fn cancel(&mut self) {
        self.state.write().cancel(self.clock.as_ref());
    }

    /// The handlers the armed drag reports to (design D1, D2): these steps,
    /// built once in the root scope that creates the session, so a source list
    /// that unmounts mid-drag cannot drop them.
    fn handlers(&self) -> DragHandlers {
        let mut moved = self.clone();
        let mut dropped = self.clone();
        let mut cancelled = self.clone();
        DragHandlers::new(
            Callback::new(move |at: DragPoint| moved.pointer_move(at)),
            Callback::new(move |at: DragPoint| dropped.pointer_up(at)),
            Callback::new(move |()| cancelled.cancel()),
        )
    }
}

/// The window's list drag session (design D1): the machine, the registered
/// targets, the window's one drag gesture it arms, and the root-owned handlers
/// it reports to. The root creates it once and provides it as context; a source
/// level arms it, a target list registers with it, and the root's own handlers
/// drive it.
#[derive(Clone)]
pub struct ListDragSession {
    /// The window's one drag gesture, `None` in a tree that provides none (a
    /// headless list paints no drag).
    gesture: Option<DragGesture>,
    /// The armed drag, its pointer, and the position a release would land at.
    steps: DragSteps,
    /// The handlers the gesture reports to, owned by the root scope: a drag
    /// keeps reporting after the list that armed it unmounts (design D2).
    handlers: DragHandlers,
}

impl ListDragSession {
    /// The session of one window: the window's drag gesture, the clock its
    /// autoscroll arms, and no registered target. The handlers are built here,
    /// in the root scope, so they live as long as the window.
    #[must_use]
    pub fn new(gesture: Option<DragGesture>, clock: Arc<dyn Clock>) -> Self {
        let steps = DragSteps {
            state: Signal::new(Drag::new()),
            targets: Signal::new(Vec::new()),
            clock,
        };
        let handlers = steps.handlers();
        Self {
            gesture,
            steps,
            handlers,
        }
    }

    /// Arm the drag a source level's press carries (design D1, D3). The gesture
    /// arms first, so it ends the drag already armed and reports that cancel to
    /// this session, and the new payload then takes the drag.
    pub fn arm(&mut self, at: DragPoint, source: DragSource) {
        if let Some(mut gesture) = self.gesture {
            gesture.arm(at, self.handlers.clone());
        }
        self.steps
            .state
            .write()
            .arm(at, source, self.steps.clock.as_ref());
    }

    /// A motion: the position it names over the mounted targets (design D5). A
    /// point outside every accepting target's box leaves no position, and a
    /// point in a target's edge band arms that list's autoscroll (design D9).
    pub fn pointer_move(&mut self, at: DragPoint) {
        self.steps.pointer_move(at);
    }

    /// The release that ends the drag (design D4): a release while a position
    /// shows sends the source level one drop, and a release with no position
    /// sends nothing. The pending autoscroll ends with the drag (design D9).
    pub fn pointer_up(&mut self, at: DragPoint) {
        self.steps.pointer_up(at);
    }

    /// Cancel the drag with no effect (design D1). The gesture reports it for a
    /// new press, a cancelled pointer, a lost capture, and Esc, and the pending
    /// autoscroll ends with it (design D9).
    pub fn cancel(&mut self) {
        self.steps.cancel();
    }

    /// One fired autoscroll tick (design D9): the machine steps the list the
    /// pointer rests in, resolves the position again at the pointer's last point,
    /// and arms the next tick, and the step's offset goes into the target's
    /// scroll store. A tick the session did not arm, or one it already took,
    /// changes nothing.
    pub fn autoscroll(&mut self, timer: TimerId, fired: &mut FiredTimers) {
        if !fired.take(timer) {
            return;
        }
        let facts = self.steps.facts();
        let Some(write) =
            self.steps
                .state
                .write()
                .autoscroll_tick(timer, self.steps.clock.as_ref(), &facts)
        else {
            return;
        };
        self.write_scroll(&write);
    }

    /// The armed autoscroll tick (design D9), `None` while the pointer rests in
    /// no band. The root's effect reads it to find the tick it consumes, so the
    /// read subscribes.
    #[must_use]
    pub fn autoscroll_timer(&self) -> Option<TimerId> {
        self.steps.state.read().autoscroll()
    }

    /// Register a list's drop target (design D4), replacing the entry a previous
    /// registration of the same list left.
    pub fn register(&mut self, spec: DropTargetSpec) {
        let mut mounted = self.steps.targets.write();
        match mounted.iter_mut().find(|target| target.list == spec.list) {
            Some(slot) => *slot = spec,
            None => mounted.push(spec),
        }
    }

    /// Retire a list's drop target (design D4): a list that unmounts is no
    /// target, and the registry holds only the targets that are mounted. The
    /// band is read again, so the tick a target took with it is cancelled
    /// (design D9).
    pub fn unregister(&mut self, list: &GuiListId) {
        self.steps
            .targets
            .write()
            .retain(|target| &target.list != list);
        let facts = self.steps.facts();
        self.steps
            .state
            .write()
            .recheck_autoscroll(&facts, self.steps.clock.as_ref());
    }

    /// The card the running drag shows, `None` while no drag runs (design D8).
    #[must_use]
    pub fn preview(&self) -> Option<DragPreview> {
        self.steps.state.read().preview().cloned()
    }

    /// The drag's last pointer, `None` before the first press (design D8). The
    /// preview layer places its card at this point minus the grab offset, so the
    /// read subscribes to the drag.
    #[must_use]
    pub fn pointer(&self) -> Option<DragPoint> {
        self.steps.state.read().pointer()
    }

    /// The offset the user grabbed the pressed row at, `None` while no drag runs
    /// (design D8). The preview layer places its card at the pointer minus it.
    #[must_use]
    pub fn grab(&self) -> Option<DragPoint> {
        self.steps.state.read().grab()
    }

    /// Whether the window's gesture has started the armed drag (design D8): a
    /// press that has not moved past the threshold is still a click, so the
    /// preview layer paints no card for it. A tree that provides no gesture
    /// starts no drag.
    #[must_use]
    pub fn started(&self) -> bool {
        self.gesture.is_some_and(|gesture| gesture.started())
    }

    /// The position a release would land at, `None` while it would send nothing.
    #[must_use]
    pub fn hover(&self) -> Option<DragHover> {
        self.steps.state.read().hover().cloned()
    }

    /// Whether a source level armed a drag that nothing has ended yet (design
    /// D1, D2): the window root drives only the drag this session holds, never
    /// the scrubber's, which the scrubber's own element drives.
    #[must_use]
    pub fn armed(&self) -> bool {
        self.steps.state.peek().armed()
    }

    /// What the armed drag means (design D3), `None` while no drag is armed. The
    /// root's cursor reads it (design D7), so the read subscribes.
    #[must_use]
    pub fn kind(&self) -> Option<DragKind> {
        self.steps.state.read().kind()
    }

    /// The rows the armed drag carries, in list order, `None` while no drag is
    /// armed (design D3): the rows a release would move, which the rows paint as
    /// carried while the drag runs.
    #[must_use]
    pub fn carried(&self) -> Option<Vec<GuiRowKey>> {
        self.steps.state.read().carried().map(<[GuiRowKey]>::to_vec)
    }

    /// Write one autoscroll step's offset into its target's scroll store (design
    /// D9). The step already held the value inside the list's range, because the
    /// store writes it as given.
    fn write_scroll(&self, write: &ScrollWrite) {
        let target = self
            .steps
            .targets
            .peek()
            .iter()
            .find(|target| target.list == write.list)
            .map(|target| target.scroll);
        if let Some(scroll) = target {
            set_scroll_top(scroll, write.top);
        }
    }
}

impl fmt::Debug for ListDragSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The clock is the window's resource; the drag and its targets are what
        // a log can name.
        f.debug_struct("ListDragSession")
            .field("armed", &self.armed())
            .field("targets", &self.steps.targets.peek().len())
            .finish_non_exhaustive()
    }
}

/// One registered target's facts (design D4): the spec's signals read at this
/// motion.
fn facts_of(spec: &DropTargetSpec) -> TargetFacts {
    TargetFacts {
        list: spec.list.clone(),
        kind: spec.kind,
        accepts: spec.accepts,
        viewport: spec.viewport.cloned(),
        scroll_top: spec.scroll.cloned().scroll_top,
        boxes: spec.boxes.cloned(),
        noop: spec.noop.map(noop_rule),
    }
}

/// The level's no-op callback as the machine's rule (design D4, D6).
fn noop_rule(callback: Callback<(Vec<GuiRowKey>, GuiRowAnchor), bool>) -> NoopRule {
    NoopRule::new(move |rows: &[GuiRowKey], anchor: &GuiRowAnchor| {
        callback.call((rows.to_vec(), anchor.clone()))
    })
}

/// Register the calling list's drop target with the window's session (design
/// D4), and retire it when the list unmounts. A tree without a session (a
/// headless list) registers nowhere.
pub fn use_drop_target(spec: DropTargetSpec) {
    let session = try_consume_context::<ListDragSession>();
    let list = spec.list.clone();
    let registering = session.clone();
    use_hook(move || {
        if let Some(mut session) = registering {
            session.register(spec);
        }
    });
    use_drop(move || {
        if let Some(mut session) = session {
            session.unregister(&list);
        }
    });
}

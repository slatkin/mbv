//! Where a jump lands inside the chapter it points at (design D5, D8, D9 of
//! `add-opds-ebook-reader`; review fix for PR #1166): a contents entry and an
//! internal link both name an `id` inside the document they point at, and the
//! reader scrolls its own reading pane onto the node that carries it — also when
//! the jump stays in the chapter the reader shows, as a footnote does.
//!
//! Blitz's `scroll_into_view` scrolls the root element and nothing else, so it
//! cannot move the `reader-scroll` pane a chapter scrolls in. The pane is moved
//! by the node the pending `id` names instead: that node is the only one that
//! records its own handle, and it measures on its own `onresize`, which is the
//! first event that reads the layout the chapter was laid out in — a rect read
//! while the render that paints the node is still running is the layout before
//! it (`window/layout.rs`). A chapter that paints no such `id` lands at its first
//! line, and a jump reports the position the pane comes to rest at, so no reading
//! position reaches the core before the pane sits there.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dioxus_html::geometry::PixelsVector2D;
use dioxus_native::prelude::dioxus_vdom::AttributeValue;
use dioxus_native::prelude::*;
use num_traits::ToPrimitive as _;

use super::chapter::ChapterCache;
use super::epub_view;
use super::keys::{ReaderKeys, ReaderRequest};
use super::{ChapterTurn, OpdsReadingPosition, ReaderBook, scroll_fraction, turned_chapter};

/// The `id` a jump lands on and the chapter it names (design D9; review fix for
/// PR #1166): a jump that stays in the chapter it is in names one too.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    /// The chapter of the reading order the jump points at.
    spine_idx: usize,
    /// The `id` inside that chapter the jump names.
    id: String,
}

/// The reader's landing (design D5, D9; review fix for PR #1166): the `id` the
/// reader is landing on, the node the chapter recorded it with, and the pane and
/// state the landing writes.
#[derive(Clone)]
pub(super) struct Landing {
    /// The `id` the pane is landing on, `None` while the pane sits where a jump
    /// or a turn left it — or asks to land at its chapter's first line.
    target: Signal<Option<Target>>,
    /// The node the chapter painted for `target`, recorded as it mounts.
    node: Rc<RefCell<Option<Event<MountedData>>>>,
    /// The reading pane the landing scrolls.
    pane: Signal<Option<Event<MountedData>>>,
    /// The reader's state, where the landed position is written.
    keys: Signal<ReaderKeys>,
    /// The chapter a scroll last measured, which the landing replaces with the
    /// fraction it comes to rest at.
    measured: Rc<Cell<Option<(usize, f64)>>>,
    /// The chapters the reader holds, which a jump reads to learn whether the
    /// chapter it points at paints the `id` it names.
    chapters: ChapterCache,
}

/// The reader's landing, held for the reader's life (design D9; review fix for PR
/// #1166).
#[must_use]
pub(super) fn use_landing(
    keys: Signal<ReaderKeys>,
    pane: Signal<Option<Event<MountedData>>>,
    measured: Rc<Cell<Option<(usize, f64)>>>,
    chapters: ChapterCache,
) -> Landing {
    Landing {
        target: use_signal(|| None::<Target>),
        node: use_hook(|| Rc::new(RefCell::new(None))),
        pane,
        keys,
        measured,
        chapters,
    }
}

impl Landing {
    /// Whether a jump is landing inside the chapter `spine_idx`: that jump moves
    /// the pane itself, where a chapter a turn lands on starts at its first line
    /// through the reader's own reset.
    #[must_use]
    pub(super) fn armed_in(&self, spine_idx: usize) -> bool {
        self.target
            .peek()
            .as_ref()
            .is_some_and(|target| target.spine_idx == spine_idx)
    }

    /// Whether the jump the reader landed last is `id` inside `spine_idx`, so the
    /// handle it recorded lands the pane again (review fix for PR #1166).
    fn armed_at(&self, spine_idx: usize, id: &str) -> bool {
        self.target
            .peek()
            .as_ref()
            .is_some_and(|target| target.spine_idx == spine_idx && target.id == id)
    }

    /// Forgets the jump the reader landed last, so no node keeps recording a box
    /// and the reader's own reset owns the pane again (design D9): a chapter turn
    /// and a jump naming no node of its chapter land at the chapter's first line
    /// through it.
    pub(super) fn disarm(&mut self) {
        self.target.set(None);
        self.node.replace(None);
    }

    /// The pane jumps to `spine_idx` of `book`, landing on `fragment` (design D9;
    /// review fix for PR #1166): a chapter that paints the `id` lands on it, and
    /// every other jump — no `id`, an `id` the chapter does not paint, a chapter
    /// the archive cannot give — lands at the chapter's first line.
    pub(super) fn jump(&mut self, book: &ReaderBook, spine_idx: usize, fragment: Option<String>) {
        let spine_idx = turned_chapter(spine_idx, book.len(), ChapterTurn::Jump);
        let landing = match book {
            ReaderBook::Epub(document) => fragment.filter(|id| {
                let chapter = self.chapters.chapter(document, spine_idx);
                matches!(&*chapter, Ok(nodes) if epub_view::carries(nodes, id))
            }),
            ReaderBook::Pages(_) => None,
        };
        let Some(id) = landing else {
            self.disarm();
            scroll_to_top(self.pane);
            self.keys
                .write()
                .jump(OpdsReadingPosition::chapter(spine_idx));
            return;
        };
        // A repeat of the jump the reader has already landed arms nothing new:
        // the node's box has not changed, so no resize event comes again, and the
        // handle it recorded lands the pane again.
        if self.armed_at(spine_idx, &id) {
            let landed = self.clone();
            spawn(async move { landed.land().await });
            return;
        }
        self.node.replace(None);
        self.target.set(Some(Target { spine_idx, id }));
        self.keys.write().position = OpdsReadingPosition::chapter(spine_idx);
    }

    /// The attributes the node carrying `id` paints (review fix for PR #1166): the
    /// node the pending `id` names records its own handle as it mounts and
    /// measures as its box is laid out. No other node records anything, and no
    /// per-node map of boxes exists.
    #[must_use]
    pub(super) fn attributes(&self, id: Option<&str>) -> Vec<Attribute> {
        let pending = self.target.peek();
        let Some(target) = pending.as_ref() else {
            return Vec::new();
        };
        if id != Some(target.id.as_str()) {
            return Vec::new();
        }
        let node = Rc::clone(&self.node);
        let mounted =
            EventHandler::new(move |event: Event<MountedData>| *node.borrow_mut() = Some(event));
        let landed = self.clone();
        let resize = EventHandler::new(move |_event: Event<ResizeData>| {
            let landed = landed.clone();
            spawn(async move { landed.land().await });
        });
        vec![listener("onmounted", mounted), listener("onresize", resize)]
    }

    /// Lands the pane on the node the pending jump names (design D9; review fix
    /// for PR #1166): the node's box at the pane's own top edge, and the position
    /// the pane comes to rest at. A box this build cannot read lands the chapter
    /// at its first line.
    async fn land(self) {
        let (Some(node), Some(pane)) = (self.node.borrow().clone(), self.pane.cloned()) else {
            return;
        };
        let (offset, fraction) = landed_at(&node, &pane).await.unwrap_or((0.0, 0.0));
        let _ = pane
            .scroll(PixelsVector2D::new(0.0, offset), ScrollBehavior::Instant)
            .await;
        self.settle(fraction);
    }

    /// Writes the position the pane came to rest at and owes it a report (design
    /// D8; review fix for PR #1166): a jump reports the place it landed, so no
    /// position the pane only passed through reaches the core. A reader that
    /// moved to another chapter before the landing arrived writes nothing.
    fn settle(&self, fraction: f64) {
        let Some(target) = self.target.cloned() else {
            return;
        };
        let mut keys = self.keys;
        if keys.peek().position.spine_idx() != Some(target.spine_idx) {
            return;
        }
        self.measured.set(Some((target.spine_idx, fraction)));
        let mut state = keys.write();
        state.position = OpdsReadingPosition::Chapter {
            spine_idx: target.spine_idx,
            scroll_fraction: fraction,
        };
        state.request = Some(ReaderRequest::Report);
    }
}

/// The offset and the fraction of the chapter the pane lands at (design D5, D9;
/// review fix for PR #1166): the node's top edge on the pane's own top edge, and
/// how far into the chapter that offset sits. `None` when a box the landing reads
/// is gone.
async fn landed_at(anchor: &Event<MountedData>, pane: &Event<MountedData>) -> Option<(f64, f64)> {
    let anchor_rect = anchor.get_client_rect().await.ok()?;
    let pane_rect = pane.get_client_rect().await.ok()?;
    let offset = pane.get_scroll_offset().await.ok()?;
    let scroll = pane.get_scroll_size().await.ok()?;
    let landed = landing_offset(anchor_rect.origin.y, pane_rect.origin.y, offset.y);
    let scroll_height = scroll.height.round().to_i32().unwrap_or(0);
    let client_height = pane_rect.size.height.round().to_i32().unwrap_or(0);
    Some((
        landed,
        scroll_fraction(landed, scroll_height, client_height),
    ))
}

/// The reading pane's offset that puts the node at `anchor_top` on the pane's own
/// top edge (design D9; review fix for PR #1166): the gap the node sits at in the
/// viewport is the distance the pane moves, and a node above the pane's top holds
/// the offset at the start.
#[must_use]
fn landing_offset(anchor_top: f64, pane_top: f64, scroll_top: f64) -> f64 {
    (scroll_top + anchor_top - pane_top).max(0.0)
}

/// Puts the reading pane back at the top of the chapter it now paints (design D5;
/// review fix for PR #1166): the pane keeps painting across a chapter turn, and
/// Blitz holds the scroll offset on the box it paints into, so nothing else
/// starts the chapter a turn lands on at its first line.
pub(super) fn scroll_to_top(pane: Signal<Option<Event<MountedData>>>) {
    let Some(pane) = pane.cloned() else {
        return;
    };
    spawn(async move {
        let _ = pane
            .scroll(PixelsVector2D::new(0.0, 0.0), ScrollBehavior::Instant)
            .await;
    });
}

/// The event attribute `name` answering `handler` (review fix for PR #1166): the
/// platform event converted to the typed data a named `on<name>` attribute hands
/// its handler, which is the conversion a spread attribute must do itself.
fn listener<T>(name: &'static str, handler: EventHandler<Event<T>>) -> Attribute
where
    T: for<'a> From<&'a PlatformEventData> + 'static,
{
    let value = AttributeValue::listener(move |event: Event<PlatformEventData>| {
        handler.call(event.map(|data| T::from(data)));
    });
    Attribute::new(name, value, None, false)
}

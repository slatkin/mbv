//! The summary panel's Carousel body (design D3 of `library-summary-panel`):
//! the horizontal strip of media-shaped cards inside the panel's fixed `220 px`
//! body, with its `<` and `>` stepping controls and its wheel stepping.
//!
//! The cards are sized by the frame's art shape ([`GuiSummaryArtShape`]): the
//! track reports its border-box width, and the number of cards it shows follows
//! from the shape's target width, never fewer than [`MIN_CARDS`], so a narrow
//! Library still shows three cards and a wider one shows more
//! ([`visible_cards`]). Every card keeps the still's one height whatever its
//! width, because the height is design D2's and the width is the track's.
//!
//! Stepping is one item at a time, from the `<` and `>` controls, from the
//! bare `Left` and `Right` the one Keyboard Router resolves while the pointer
//! rests over the strip, or from the wheel over it. Every step moves the strip's
//! cards one card over, so the press is always visible: a playable tab also
//! steps the pick by that one card and sends the [`GuiListAct::Press`] the core
//! selects and shows in the Hero, while a display-only tab — Shows Upcoming,
//! whose premieres take no selection — shifts the strip alone and sends nothing
//! ([`Step`]).
//!
//! The strip's whole visible box carries the carousel's pointer marker
//! ([`CAROUSEL_ATTRIBUTE`](crate::window::pointer_target::CAROUSEL_ATTRIBUTE)),
//! gutters and track alike, so a hover anywhere over it is one fact: the two
//! arrows are the strip's steps there and nowhere else. A card is one row of
//! the panel's list, painted by [`card`]: its press, double-click, right-press,
//! hover Play/Enqueue, played mark, and resume run are the ones every other row
//! paints, and its acts name the panel's own list identity.
//!
//! The strip reports the cards it paints, with a window either side, as
//! [`GuiListAct::RowsInView`] on the panel's list, so the core fetches the
//! cards' art without touching the main list's scope. A card starts no drag, as
//! a Thumbnails tile does (design D3).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::sync::Arc;

use dioxus_native::prelude::dioxus_html::geometry::WheelDelta;
use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryStep};
use crate::bridge::intent::GuiListAct;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::list::ListSink;
use crate::window::components::list::geometry::TREE_GAP_PX;
use crate::window::components::list::row::LIST_TOKENS;
use crate::window::components::list::viewport::{ListWindow, in_view_span};
use crate::window::layout::width_resize;
use crate::window::sections::SectionRef;

use super::summary_sink;

mod card;

/// The cards a strip never falls below, in cards (design D3): a narrow Library
/// paints three, and the count only grows with the track's width.
const MIN_CARDS: u16 = 3;

/// The most cards a strip paints (design D3 bounds the count by the track's
/// width alone): a column wide enough for more than this is beyond any window,
/// and the bound keeps the count off the end of the fixed-width number the
/// geometry scales by.
const MAX_CARDS: u16 = 64;

/// The gap between two cards, in logical pixels (design D3): the tree's own row
/// gap, so the panel's strip and the destination's rows keep one 10 px rhythm.
const CARD_GAP_PX: f32 = TREE_GAP_PX;

/// The accumulated pixel delta a trackpad gesture crosses before stepping the
/// strip by one card: keeps two-finger horizontal swipes smooth and controllable
/// rather than stepping on every small pixel event.
const WHEEL_STEP_PX: f64 = 48.0;

/// The track's box (design D3): the strip's width, measured between the two
/// gutters.
const TRACK_STYLE: &str = concat!(
    "flex: 1 1 0%; min-width: 0; height: 100%; display: flex; ",
    "align-items: center; overflow: hidden;",
);

/// The cards' run (design D3): one card width each, at the [`CARD_GAP_PX`] gap,
/// inside the body's `8 px` padding above and below. The body's inner height is
/// `SUMMARY_BODY_HEIGHT_PX` less those two paddings, which holds
/// [`card::CARD_HEIGHT_PX`] with room to spare, so a card with its date line
/// never clips.
const STRIP_STYLE: &str = concat!(
    "display: flex; align-items: center; gap: 10px; height: 100%; ",
    "padding: 8px 0; box-sizing: border-box;",
);

/// One stepping control's gutter (design D3): the `28 px` slot each chevron
/// reserves beside the track.
const GUTTER_STYLE: &str = concat!(
    "width: 28px; flex: none; height: 100%; display: flex; ",
    "align-items: center; justify-content: center;",
);

/// The card width an art shape aims for, in logical pixels (design D3): the
/// strip shows how many of those slots fit.
#[must_use]
const fn target_width(shape: GuiSummaryArtShape) -> f32 {
    match shape {
        GuiSummaryArtShape::Portrait => 112.0,
        GuiSummaryArtShape::Square => 156.0,
        GuiSummaryArtShape::Landscape => 210.0,
    }
}

/// The cards a track `track_width` wide shows of `shape` (design D3): every
/// target-width slot that fits with its gap, and never fewer than
/// [`MIN_CARDS`], so the strip stays at least three cards wide however narrow
/// the Library column is.
#[must_use]
pub(super) fn visible_cards(track_width: f32, shape: GuiSummaryArtShape) -> usize {
    let slot = target_width(shape) + CARD_GAP_PX;
    let mut cards = MIN_CARDS;
    // One more card fits while the wider strip stays inside the measured
    // width; the design's floor of three cards is where the count starts, so a
    // narrow Library still paints three.
    while cards < MAX_CARDS && strip_width(cards + 1, slot) <= track_width {
        cards += 1;
    }
    usize::from(cards)
}

/// The width one card takes in a track `track_width` wide showing `cols` cards
/// (design D3): the track's width less the gaps between them, shared evenly.
#[must_use]
pub(super) fn card_width(track_width: f32, cols: usize) -> f32 {
    let cols = cards_u16(cols);
    ((track_width - f32::from(cols - 1) * CARD_GAP_PX) / f32::from(cols)).max(0.0)
}

/// The track width `cards` cards of one slot width take, in logical pixels,
/// gaps included.
fn strip_width(cards: u16, slot: f32) -> f32 {
    f32::from(cards) * slot - CARD_GAP_PX
}

/// The card count as the fixed-width number the geometry scales by: every count
/// comes from [`visible_cards`], which stays inside it by construction.
fn cards_u16(cols: usize) -> u16 {
    u16::try_from(cols).unwrap_or(u16::MAX).max(MIN_CARDS)
}

/// The furthest first card a strip of `len` rows holding `cols` cards paints:
/// its last window (design D3).
fn max_offset(len: usize, cols: usize) -> usize {
    len.saturating_sub(cols)
}

/// One step of the strip (design D3): the first card the step paints, and the
/// index of the card it selects — `None` on a display-only tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Step {
    /// The first painted card's index after the step.
    offset: usize,
    /// The index of the card the step selects into the Hero, `None` while it
    /// selects none.
    target: Option<usize>,
}

impl Step {
    /// The step `forward` or backward from `offset` (design D3). Every step
    /// moves the strip's window one card in its direction — the visible motion
    /// a `<` press, a `>` press, a bare arrow, and a wheel tick all share, so a
    /// press never leaves the cards standing still. A playable strip also
    /// moves its pick one card on and keeps that card in view; a strip at the
    /// end of its window holds the window and walks the pick through the cards
    /// it shows. A display-only strip selects nothing, because its items take
    /// no selection.
    ///
    /// `selected` is the picked row's index, computed once per paint: the rules
    /// compare indexes, so a step clones no key.
    fn of(
        len: usize,
        selected: Option<usize>,
        offset: usize,
        cols: usize,
        playable: bool,
        forward: bool,
    ) -> Self {
        let max = max_offset(len, cols);
        let offset = offset.min(max);
        let shifted = if forward {
            (offset + 1).min(max)
        } else {
            offset.saturating_sub(1)
        };
        if !playable {
            return Self {
                offset: shifted,
                target: None,
            };
        }
        let last = len.saturating_sub(1);
        let next = match (selected, forward) {
            (Some(index), true) => (index + 1).min(last),
            (Some(index), false) => index.saturating_sub(1),
            // Nothing is picked: a forward step picks the card its window leads
            // with after the shift, and a backward one the card the window
            // leads with now, so the step picks the card it shows first.
            (None, true) => shifted,
            (None, false) => offset,
        };
        Self {
            offset: window_after(shifted, next, cols),
            target: Some(next),
        }
    }

    /// Whether the step moves the strip at all: a control at a still edge
    /// paints disabled and sends nothing (design D3).
    fn moves(self, offset: usize, selected: Option<usize>) -> bool {
        self.offset != offset || self.target != selected
    }
}

/// The window that paints card `index` after a step shifted to `offset` (design
/// D3): the shift stands while the card the step picked is inside the window,
/// and a pick that lay outside it — the destination's pick, made in the list or
/// on another tab — pulls the window to hold that card instead of leaving the
/// strip showing cards the step does not name.
///
/// The viewport's reveal helpers (`scroll_top_to_show_span` and the pick and
/// cursor reveals over them) work in scroll pixels over a row layout, so an
/// index-space window like this one has none to reuse.
fn window_after(offset: usize, index: usize, cols: usize) -> usize {
    if index < offset {
        index
    } else if index >= offset + cols {
        index + 1 - cols
    } else {
        offset
    }
}

/// The frame facts a strip's offset belongs to (design D3), as one cheap key: the
/// panel's list, its active tab, that tab's Hide played state, and its rolling
/// window. A frame that changes one of them starts the strip at its first card
/// again.
fn strip_key(frame: &GuiSummaryFrame) -> u64 {
    let mut key = DefaultHasher::new();
    frame.id.hash(&mut key);
    frame
        .tabs
        .iter()
        .find(|tab| tab.active)
        .map(|tab| tab.tab)
        .hash(&mut key);
    frame.hide_played.hash(&mut key);
    frame
        .window_switch
        .as_ref()
        .and_then(|switch| switch.options.iter().find(|option| option.active))
        .map(|option| option.key.as_str())
        .hash(&mut key);
    key.finish()
}

/// The stronger of the horizontal and vertical wheel axes, preferring
/// horizontal when equal so diagonal trackpad swipes favour the strip's axis.
fn dominant_axis(x: f64, y: f64) -> f64 {
    if x.abs() >= y.abs() { x } else { y }
}

/// The step direction one wheel or trackpad gesture produces, if any:
/// `Some(true)` steps forward, `Some(false)` steps backward, and `None` waits
/// for more pixel motion.
///
/// Reads the dominant axis (`x` when horizontal motion is at least as large as
/// vertical, `y` otherwise), so two-finger horizontal trackpad swipes and
/// vertical mouse wheels both drive the strip. Follows Blitz's wheel sign
/// convention (`viewport/scroll.rs`): a negative delta advances the strip
/// forward, and a positive delta steps back.
pub(super) fn wheel_step(accum: &mut f64, delta: WheelDelta) -> Option<bool> {
    let (axis, discrete) = match delta {
        WheelDelta::Pixels(delta) => (dominant_axis(delta.x, delta.y), false),
        WheelDelta::Lines(delta) => (dominant_axis(delta.x, delta.y), true),
        WheelDelta::Pages(delta) => (dominant_axis(delta.x, delta.y), true),
    };
    if axis == 0.0 {
        return None;
    }
    if discrete {
        *accum = 0.0;
        return Some(axis < 0.0);
    }
    if *accum != 0.0 && accum.signum() != axis.signum() {
        *accum = 0.0;
    }
    *accum += axis;
    if accum.abs() < WHEEL_STEP_PX {
        return None;
    }
    let forward = *accum < 0.0;
    // Keep residual motion inside one threshold so continuous swipes stay
    // responsive without double-stepping against one render's selection.
    *accum = (*accum - WHEEL_STEP_PX * accum.signum()).clamp(-WHEEL_STEP_PX, WHEEL_STEP_PX);
    Some(forward)
}

/// The strip's offset and the frame key it belongs to (design D3): a frame the
/// held offset was not written in paints its first card, so a tab press, a Hide
/// played toggle, or a rolling-window press resets the strip without anyone
/// writing a second fact.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct StripOffset {
    /// The key of the frame the held offset belongs to, `None` before the first
    /// step.
    frame: Option<u64>,
    /// The first painted card's index.
    offset: usize,
}

impl StripOffset {
    /// The offset the frame key names: the held one while it belongs to `key`,
    /// clamped into the strip, and the strip's first card otherwise.
    fn of(self, key: u64, max_offset: usize) -> usize {
        if self.frame == Some(key) {
            self.offset.min(max_offset)
        } else {
            0
        }
    }
}

/// The facts one step reads, held off the frame's borrow so the strip's controls
/// can carry them into their one callback (design D3).
struct Stepping {
    /// The frame's rows, in paint order.
    rows: Arc<[GuiListRowFrame]>,
    /// The cards the track holds.
    cols: usize,
    /// The index of the item the destination's pick names, while it is one of the
    /// rows.
    selected: Option<usize>,
    /// Whether the tab's items take a press at all.
    playable: bool,
    /// Where the step's `Press` goes.
    sink: ListSink<GuiRowKey>,
}

impl Stepping {
    /// One step in `forward`'s direction (design D3): it writes the offset the
    /// step paints and sends the `Press` it selects, if it selects one. A step
    /// that changes nothing writes nothing, so a wheel tick at a still edge marks
    /// no reader.
    fn step(&self, mut held: Signal<StripOffset>, frame: u64, forward: bool) {
        let current = *held.peek();
        let step = self.at(current.of(frame, self.max_offset()), forward);
        let next = StripOffset {
            frame: Some(frame),
            offset: step.offset,
        };
        if next != current {
            held.set(next);
        }
        if let Some(row) = step.target.and_then(|index| self.rows.get(index)) {
            self.sink.send(GuiListAct::Press(row.key.clone()));
        }
    }

    /// The step from `offset` in `forward`'s direction.
    fn at(&self, offset: usize, forward: bool) -> Step {
        Step::of(
            self.rows.len(),
            self.selected,
            offset,
            self.cols,
            self.playable,
            forward,
        )
    }

    /// The furthest first card the strip paints: its last window.
    fn max_offset(&self) -> usize {
        max_offset(self.rows.len(), self.cols)
    }
}

/// Scroll the strip by one card in `forward`'s direction without changing the
/// destination's selection: a wheel or trackpad gesture moves the visible
/// window of cards alone, leaving the Hero pick untouched.
fn scroll_strip(mut held: Signal<StripOffset>, frame: u64, max: usize, forward: bool) {
    let offset = held.peek().of(frame, max);
    let shifted = if forward {
        (offset + 1).min(max)
    } else {
        offset.saturating_sub(1)
    };
    if shifted != offset {
        held.set(StripOffset {
            frame: Some(frame),
            offset: shifted,
        });
    }
}

/// The props of the Carousel body: the neutral summary frame the panel paints.
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct SummaryCarouselProps {
    /// The frame whose cards the strip paints.
    pub section: SectionRef<GuiSummaryFrame>,
}

/// The Carousel body (design D3): the frame's cards inside the panel's fixed
/// body, between the two stepping controls, with the wheel stepping over them.
///
/// The body holds the strip's own offset and its measured track width, and
/// nothing else: the pick, the tab, the mode, and the rows are the core's, and
/// every card act names the panel's list identity so the core resolves it beside
/// the main list's.
#[component]
pub(super) fn SummaryCarousel(props: SummaryCarouselProps) -> Element {
    let section = props.section;
    let frame = &*section;
    let rows: Arc<[GuiListRowFrame]> = Arc::clone(&frame.rows);
    // The picked row's index, and whether any card takes a press (design D3,
    // D4): both scans run once per paint, and a step compares indexes, not keys.
    // A premiere takes no selection, so a display-only tab offers no press and
    // its stepping moves the strip alone.
    let selected = frame.selected.as_ref();
    let selected_index = selected.and_then(|key| rows.iter().position(|row| &row.key == key));
    let playable = rows
        .iter()
        .any(|row| row.play.is_some() || !row.hover_actions.actions.is_empty());

    // The track's own width (design D3): the border-box the `onresize` report
    // writes, deduped at half a pixel, and the cards follow that width.
    let width = use_signal(|| 0.0_f32);
    let measured = width();
    let cols = visible_cards(measured, frame.art_shape);
    let card_px = card_width(measured, cols);

    // The strip's offset (design D3): the window's own, held here because the
    // panel's scroll state is not the strip's.
    let frame_key = strip_key(frame);
    let held = use_signal(StripOffset::default);
    let offset = held().of(frame_key, max_offset(rows.len(), cols));

    // The panel's acts (design D3): every card act names the panel's own list,
    // so the core resolves it beside the main list's.
    let sink = summary_sink(frame);
    let sender = ListSink::sender(&sink);

    // The step's facts, then the one step the three controls share (design D3):
    // the chevrons and the wheel move the same strip, so they hold one callback
    // and one copy of its facts.
    let stepping = Stepping {
        rows: Arc::clone(&rows),
        cols,
        selected: selected_index,
        playable,
        sink: sink.clone(),
    };
    let previous = stepping.at(offset, false);
    let next = stepping.at(offset, true);
    let step = use_callback(move |forward: bool| stepping.step(held, frame_key, forward));
    let on_prev = use_callback(move |()| step.call(false));
    let on_next = use_callback(move |()| step.call(true));

    // The core's own step (spec "Carousel mode shows at least three cards
    // responsively and steps one item at a time"): a bare Left or Right the
    // router resolved over the strip arrives on the frame, and the strip
    // applies each request it has not applied — exactly the step a `<` or `>`
    // press runs. The value the strip started at is the last request it counts
    // as applied, so a strip that mounts after a request steps nothing for it.
    let mut applied = use_hook(|| CopyValue::new(frame.step.map(|request| request.seq)));
    let request = frame.step;
    let step_on_request = use_callback(move |request: GuiSummaryStep| {
        let last = *applied.peek();
        applied.set(Some(request.seq));
        if last.is_none_or(|seq| request.seq > seq) {
            step.call(request.forward);
        }
    });
    use_effect(use_reactive(
        &request,
        move |request: Option<GuiSummaryStep>| {
            if let Some(request) = request {
                step_on_request.call(request);
            }
        },
    ));
    // The wheel or trackpad gesture over the strip scrolls the visible cards
    // without moving selection: horizontal two-finger swipes and vertical
    // wheels both shift the strip window, accumulating pixel deltas so
    // trackpad gestures scroll smoothly.
    let max = max_offset(rows.len(), cols);
    let mut wheel_accum = use_hook(|| CopyValue::new(0.0_f64));
    let on_wheel = move |event: WheelEvent| {
        let mut accum = *wheel_accum.peek();
        let direction = wheel_step(&mut accum, event.data().delta());
        wheel_accum.set(accum);
        if let Some(forward) = direction {
            scroll_strip(held, frame_key, max, forward);
        }
    };

    // The cards this paint shows (design D3): the window's slice of the rows,
    // left-aligned at the one card width, painted by [`card`].
    let visible = rows.len().saturating_sub(offset).min(cols);
    let cards: Vec<Element> = rows[offset..offset + visible]
        .iter()
        .map(|row| {
            card::card(
                row,
                &card::CardFacts {
                    width: card_px,
                    selected,
                    sender: &sender,
                },
            )
        })
        .collect();

    // The art report (design D3): the cards the strip shows and one window
    // either side, so a step shows the next card's art without a second report,
    // and never the whole tab. The effect follows the window and the frame's
    // handle — a tab press keeps the window but names other rows — builds the
    // keys itself, and reports nothing on a strip that carries no art.
    let reports_art = rows.iter().any(|row| row.art.is_some());
    let span = in_view_span(
        ListWindow {
            start: offset,
            end: offset + visible,
        },
        rows.len(),
        cols,
    );
    let mut reported = use_hook(|| CopyValue::new(Vec::<GuiRowKey>::new()));
    use_effect(use_reactive(
        &(span.start, span.end, SectionRef::clone(&section)),
        move |(from, to, _)| {
            if !reports_art {
                return;
            }
            let keys: Vec<GuiRowKey> = rows[from..to].iter().map(|row| row.key.clone()).collect();
            if *reported.peek() == keys {
                return;
            }
            reported.set(keys.clone());
            sink.send(GuiListAct::RowsInView(keys));
        },
    ));

    rsx! {
        div {
            // The row fills are the Library list's own, as List mode paints
            // them, so a selected or played card reads the same as its row.
            style: "{LIST_TOKENS} height: 100%; display: flex; align-items: center;",
            "data-summary-carousel": "",
            // The whole visible strip is the carousel's hover area: a Left or
            // Right while the pointer rests on either gutter or on the track is
            // the strip's step, resolved by the one Keyboard Router.
            "data-pointer-carousel": "{frame.id}",
            div {
                style: GUTTER_STYLE,
                IconButton {
                    glyph: ControlGlyph::ChevronStepLeft,
                    label: "Previous summary item".to_owned(),
                    tooltip: "Previous item".to_owned(),
                    look: IconButtonLook::TabsChevron,
                    disabled: !previous.moves(offset, selected_index),
                    attrs: vec![Attribute::new("data-summary-prev", "", None, false)],
                    onpress: Some(on_prev),
                }
            }
            div {
                style: TRACK_STYLE,
                "data-summary-track": "",
                "data-pointer-list": "{frame.id}",
                onresize: width_resize(width),
                onwheel: on_wheel,
                div {
                    style: STRIP_STYLE,
                    for card in cards {
                        {card}
                    }
                }
            }
            div {
                style: GUTTER_STYLE,
                IconButton {
                    glyph: ControlGlyph::ChevronStepRight,
                    label: "Next summary item".to_owned(),
                    tooltip: "Next item".to_owned(),
                    look: IconButtonLook::TabsChevron,
                    disabled: !next.moves(offset, selected_index),
                    attrs: vec![Attribute::new("data-summary-next", "", None, false)],
                    onpress: Some(on_next),
                }
            }
        }
    }
}

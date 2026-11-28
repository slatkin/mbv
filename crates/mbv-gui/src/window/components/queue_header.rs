//! The Queue header (task 5.6, the port of `QueueHeader`; rewritten by design
//! D7 of `gui-queue-panel-redesign`; BAR BASE's `queue-header` look,
//! `gui-component-architecture` task 4.12): the 48 px bar over the Queue rows.
//! It paints one row of controls in the design's order — the playback target
//! control (user request 2026-11-20), the Queue switcher, the
//! new-queue control, the close control, a spacer, and the filter control at
//! the trailing edge — and nothing else (spec
//! `gui-queue-chooser` "The queue header holds the chooser and its controls").
//!
//! The switcher always paints (design D7): it is not a row of tabs and it does
//! not wait for a second entry. It carries the list glyph, the shown entry's
//! name — or `Queue` while that name is empty (user decision 2026-11-17) — the
//! shown queue's slot count, and a chevron that points up while the Queue
//! chooser's dropdown is open. The count is the shown queue's whole slot
//! count: the Queue filter narrows the painted rows, never the queue.
//!
//! Every fact the controls paint is the frame's; the filter's text and the
//! caret are Client-core state (design D4a), so the header holds none. The band
//! is BAR BASE's, in the queue column's `--ef-*` tokens (design D1) and with
//! the shared pointer veil turned off: the bar's controls answer the pointer
//! with raised fills and brighter glyphs in their own control tokens, rather
//! than the canvas veil every other button takes.
//!
//! The band clips no child: the switcher sits in its own positioning anchor and
//! the Queue chooser's dropdown mounts inside it (design D8), so the card hangs
//! under the switcher with its leading edge on the switcher's and paints over
//! the queue rows below. `QueuePanel` builds the chooser's rows and their marks,
//! and passes them as this component's data, so the header carries no chooser
//! facts of its own. The title keeps its own clipping, so a long name still
//! cannot push the controls.
//!
//! Each control carries a pointer target, and the control and the matching
//! GUI-only chord run one path. The filter, the new-queue control, the close
//! control, and the rename control send their own act (design D8, task 10.4)
//! naming the target they painted — `filter`, `newQueue`, `closeQueue`,
//! `renameQueue` — so the core runs the per-target handling without resolving
//! a point. They report no region: the core has no dedupe, so a region beside
//! the act would let the hit map dispatch the same press twice.
//!
//! The switcher keeps its `queueChooser` region report, and the panel keeps
//! marking it: the switcher owns the Queue chooser's overlay, and the point
//! path's outside-press dismissal reads that region to keep an open chooser
//! open. Its act would arrive on the click, after the press, so a switcher that
//! sent one would reopen what the press had just dismissed. The chooser's rows
//! keep their marks for the same reason.
//!
//! The close and rename controls paint disabled while they act on nothing (the
//! only local queue has no close, and the peer has no name to edit), and a
//! disabled control answers no pointer.
//!
//! The four mark props stay in the props until `QueuePanel`'s own lane hands
//! the acts down: this component no longer attaches them, so their regions
//! retract.

use dioxus_native::prelude::*;

use crate::bridge::frame::queue::GuiQueueSummary;
use crate::bridge::layout::{QueueTargetId, RegionTarget};
use crate::window::channel::CoreLink;
use crate::window::components::bar::{
    Bar, BarFilter, BarIcon, BarLook, BarSlot, BarSwitcher, press_act,
};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButtonLook, IconButtonTone};
use crate::window::components::queue_chooser_menu::{QueueChooserMenuState, chooser_entries};
use crate::window::layout::region_set::MarkHandler;

/// The title the header paints while the shown entry has no name (the label
/// the header once led with is gone, user request 2026-11-19). The title
/// paints as plain text, never through `Truncate`: its box is sized by its own
/// text, so a measure that read a narrow first layout would cut a name such as
/// `Default` and keep the cut.
const DEFAULT_TITLE: &str = "Queue";

/// The props of the Queue header (the `QueueHeader` props, plus the mark
/// closures the panel's region set reports its controls' regions from).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct QueueHeaderProps {
    /// The queue summary the header's controls read.
    pub summary: GuiQueueSummary,
    /// Whether the Queue chooser's dropdown is open: the switcher's chevron
    /// points up while it is (design D7).
    pub chooser_open: bool,
    /// The Queue chooser button's mark — the closure that records the handle
    /// the `queueChooser` region reads.
    pub chooser: MarkHandler,
    /// The filter control's mark — the closure that records the handle the
    /// `filter` region reads. The header sends the control's act instead
    /// (design D8), so it no longer attaches this mark.
    pub filter: MarkHandler,
    /// The new-queue control's mark — the closure that records the handle the
    /// `newQueue` region reads. The header sends the control's act instead
    /// (design D8), so it no longer attaches this mark.
    pub new_queue: MarkHandler,
    /// The close control's mark — the closure that records the handle the
    /// `closeQueue` region reads. The panel passes none while the control is
    /// disabled, which is what disables it here; the header sends the control's
    /// act instead (design D8), so it attaches no mark.
    pub close: Option<MarkHandler>,
    /// The rename control's mark — the closure that records the handle the
    /// `renameQueue` region reads. The panel passes none while the shown entry
    /// is no local queue, which is what disables it here; the header sends the
    /// control's act instead (design D8), so it attaches no mark.
    pub rename: Option<MarkHandler>,
    /// The open Queue chooser's facts, built by `QueuePanel`
    /// (`queue_chooser_menu.rs`), and the marks of its painted rows, in row
    /// order. `None` while the chooser is closed.
    pub chooser_state: Option<QueueChooserMenuState>,
    /// The painted chooser rows' marks, in row order.
    pub chooser_marks: Vec<MarkHandler>,
}

/// The Queue header: the playback target and the switcher on the leading edge,
/// the new-queue, close, and rename controls beside it, and the filter at the
/// trailing edge.
#[component]
pub fn QueueHeader(props: QueueHeaderProps) -> Element {
    // The window's link, the edge a control's press leaves through (design
    // D8). A tree without one sends no act.
    let link = try_consume_context::<CoreLink>();
    let summary = &props.summary;
    let title = if summary.header.shown_name.is_empty() {
        DEFAULT_TITLE.to_owned()
    } else {
        summary.header.shown_name.clone()
    };
    let chooser_rows = props
        .chooser_state
        .as_ref()
        .map_or_else(Vec::new, chooser_entries);
    let switcher = BarSwitcher::new(
        title,
        summary.header.shown_len.to_string(),
        props.chooser,
        chooser_rows,
    )
    .open(props.chooser_open)
    .row_marks(props.chooser_marks)
    .attrs(vec![
        Attribute::new("data-queue-chooser", "", None, false),
        Attribute::new("title", "Queue chooser (t)", None, false),
        Attribute::new("aria-label", "Queue chooser", None, false),
    ])
    .menu_attrs(vec![Attribute::new(
        "data-chooser-menu",
        "queue",
        None,
        false,
    )]);

    // The new-queue control: a press asks the local Owner for a new Named
    // queue, the same request `Ctrl+T` dispatches.
    let new_queue = BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::Plus,
        label: "New queue".to_owned(),
        title: Some("New queue (Ctrl+T)".to_owned()),
        look: IconButtonLook::QueueHeader,
        tone: IconButtonTone::Look,
        disabled: false,
        spin: false,
        onmount: None,
        onpress: press_act(link.clone(), RegionTarget::Queue(QueueTargetId::NewQueue)),
        attrs: vec![Attribute::new("data-new-queue", "", None, false)],
    });
    // The close control: a press closes the shown entry, the same request
    // `Ctrl+W` dispatches. It is disabled on the only local queue — there is
    // nothing to close — and a disabled control reports no region and answers
    // no pointer.
    let close = BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::Close,
        label: "Close queue".to_owned(),
        title: Some("Close queue (Ctrl+W)".to_owned()),
        look: IconButtonLook::QueueHeader,
        tone: IconButtonTone::Look,
        disabled: props.close.is_none(),
        spin: false,
        onmount: None,
        onpress: press_act(link.clone(), RegionTarget::Queue(QueueTargetId::CloseQueue)),
        attrs: vec![Attribute::new("data-close-queue", "", None, false)],
    });
    // The rename control: a press opens the shown local queue's name for edit,
    // in the draft a new queue's name opens in. It is disabled while the shown
    // entry is the peer, which has no name to edit, and — like the close
    // control — attaches its mark only while it acts.
    let rename = BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::Rename,
        label: "Rename queue".to_owned(),
        title: Some("Rename queue".to_owned()),
        look: IconButtonLook::QueueHeader,
        tone: IconButtonTone::Look,
        disabled: props.rename.is_none(),
        spin: false,
        onmount: None,
        onpress: press_act(
            link.clone(),
            RegionTarget::Queue(QueueTargetId::RenameQueue),
        ),
        attrs: vec![Attribute::new("data-rename-queue", "", None, false)],
    });
    // A press on the filter sends the `filter` act, and the core runs the `/`
    // chord's text entry with it.
    let filter = BarSlot::Filter(BarFilter::new(
        summary.filter.clone(),
        summary.filter_active,
        press_act(link.clone(), RegionTarget::Queue(QueueTargetId::Filter)),
    ));

    rsx! {
        Bar {
            look: BarLook::QueueHeader,
            lead: vec![
                BarSlot::PlaybackTarget,
                BarSlot::Switcher(switcher),
                new_queue,
                close,
                rename,
            ],
            spacer: true,
            trail: vec![filter],
            attrs: vec![Attribute::new("data-queue-header", "", None, false)],
        }
    }
}

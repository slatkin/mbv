//! The Queue header (task 5.6, the port of `QueueHeader`; rewritten by design
//! D7 of `gui-queue-panel-redesign`; BAR BASE's `queue-header` look,
//! `gui-component-architecture` task 4.12): the 48 px bar over the Queue rows.
//! It paints one row of controls in the design's order — the playback target
//! control (user request 2026-11-20), the Queue switcher, the
//! new-queue control, the close control, a spacer, and, at the trailing edge,
//! the filter control, the video-in-window toggle (design D5 of
//! `toggle-video-in-window`), and then the Speaker control (user decision
//! 2026-12-06) — and nothing else (spec `gui-queue-chooser` "The queue header
//! holds the chooser and its controls").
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
//! The Speaker control's card hangs below the band too (design D8 of
//! `local-audio-output`, spec "The Queue header carries the Speaker control"):
//! the header sits at the column's top, so the room a card needs is under it,
//! and the card paints over the queue rows.
//!
//! Each control carries a pointer target, and the control and the matching
//! GUI-only chord run one path. The filter, the new-queue control, the close
//! control, and the rename control send their own act (design D8, task 10.4)
//! naming the target they painted — `filter`, `newQueue`, `closeQueue`,
//! `renameQueue` — so the core runs the per-target handling without resolving
//! a point. They report no region: the core has no dedupe, so a region beside
//! the act would let the hit map dispatch the same press twice.
//!
//! The switcher and the chooser's rows send their own acts naming the target
//! they painted, like every other control here: a press on either reaches the
//! core once, and the press stops at the trigger or the row (design D8).
//!
//! The video-in-window toggle is the one control here with no chord: it names
//! its own target and the press runs the Client core's toggle, which flips and
//! saves `[mpv] video_in_window` and states the route on the local Owner.
//!
//! The close and rename controls paint disabled while they act on nothing (the
//! only local queue has no close, and the peer has no name to edit), and a
//! disabled control answers no pointer.

use dioxus_native::prelude::*;

use crate::bridge::frame::queue::GuiQueueSummary;
use crate::bridge::layout::{QueueTargetId, RegionTarget};
use crate::window::channel::{CoreLink, press_act};
use crate::window::components::bar::{Bar, BarFilter, BarIcon, BarLook, BarSlot, BarSwitcher};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButtonLook, IconButtonTone};
use crate::window::components::queue_chooser_menu::{QueueChooserMenuState, chooser_entries};

/// The title the header paints while the shown entry has no name (the label
/// the header once led with is gone, user request 2026-11-19). The title
/// paints as plain text, never through `Truncate`: its box is sized by its own
/// text, so a measure that read a narrow first layout would cut a name such as
/// `Default` and keep the cut.
const DEFAULT_TITLE: &str = "Queue";

/// The props of the Queue header: the summary its controls read, the Queue
/// chooser's open fact and rows, and whether the close and rename controls
/// act.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct QueueHeaderProps {
    /// The queue summary the header's controls read.
    pub summary: GuiQueueSummary,
    /// Whether the Queue chooser's dropdown is open: the switcher's chevron
    /// points up while it is (design D7).
    pub chooser_open: bool,
    /// Whether the close control acts. The panel passes `false` on the only
    /// local queue — there is nothing to close.
    pub close_enabled: bool,
    /// Whether the rename control acts. The panel passes `false` while the
    /// shown entry is the peer, which has no name to edit.
    pub rename_enabled: bool,
    /// The open Queue chooser's facts, built by `QueuePanel`
    /// (`queue_chooser_menu.rs`), and the targets of its painted rows, in row
    /// order. `None` while the chooser is closed.
    pub chooser_state: Option<QueueChooserMenuState>,
    /// The painted chooser rows' targets, in row order.
    pub chooser_targets: Vec<RegionTarget>,
}

/// The Queue header: the playback target and the switcher on the leading edge,
/// the new-queue, close, and rename controls beside it, and the filter and the
/// Speaker control at the trailing edge.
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
        RegionTarget::Queue(QueueTargetId::QueueChooser),
        chooser_rows,
    )
    .open(props.chooser_open)
    .row_targets(props.chooser_targets)
    .attrs(vec![
        Attribute::new("data-queue-chooser", "", None, false),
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
        tooltip: "New queue".to_owned(),
        look: IconButtonLook::QueueHeader,
        tone: IconButtonTone::Look,
        disabled: false,
        spin: false,
        onpress: press_act(link.clone(), RegionTarget::Queue(QueueTargetId::NewQueue)),
        onsecondary: None,
        attrs: vec![Attribute::new("data-new-queue", "", None, false)],
    });
    // The close control: a press closes the shown entry, the same request
    // `Ctrl+W` dispatches. It is disabled on the only local queue — there is
    // nothing to close — and a disabled control reports no region and answers
    // no pointer.
    let close = BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::Close,
        label: "Close queue".to_owned(),
        tooltip: "Close queue".to_owned(),
        look: IconButtonLook::QueueHeader,
        tone: IconButtonTone::Look,
        disabled: !props.close_enabled,
        spin: false,
        onpress: press_act(link.clone(), RegionTarget::Queue(QueueTargetId::CloseQueue)),
        onsecondary: None,
        attrs: vec![Attribute::new("data-close-queue", "", None, false)],
    });
    // The rename control: a press opens the shown local queue's name for edit,
    // in the draft a new queue's name opens in. It is disabled while the shown
    // entry is the peer, which has no name to edit.
    let rename = BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::Rename,
        label: "Rename queue".to_owned(),
        tooltip: "Rename queue".to_owned(),
        look: IconButtonLook::QueueHeader,
        tone: IconButtonTone::Look,
        disabled: !props.rename_enabled,
        spin: false,
        onpress: press_act(
            link.clone(),
            RegionTarget::Queue(QueueTargetId::RenameQueue),
        ),
        onsecondary: None,
        attrs: vec![Attribute::new("data-rename-queue", "", None, false)],
    });
    // A press on the filter sends the `filter` act, and the core runs the `/`
    // chord's text entry with it.
    let filter = BarSlot::Filter(BarFilter::new(
        summary.filter.clone(),
        summary.filter_active,
        press_act(link.clone(), RegionTarget::Queue(QueueTargetId::Filter)),
    ));
    // The video-in-window toggle (design D5 of `toggle-video-in-window`): the
    // click-only control of `[mpv] video_in_window` beside the Speaker
    // control, and the toggle keeps no chord. It paints only while the frame
    // carries the fact — `None` is a Client that cannot host video, which
    // paints no control — and the glyph takes the accent while video plays in
    // the window, the look's own ink while it plays in the player.
    let video_in_window = summary.video_in_window.map(|in_window| {
        BarSlot::Icon(BarIcon {
            glyph: ControlGlyph::MonitorPlay,
            label: "Video in window".to_owned(),
            // The toggle names what a press does now, so its tooltip says the
            // action rather than the state (design D5 of `gui-tooltips`).
            tooltip: "Inline video".to_owned(),
            look: IconButtonLook::QueueHeader,
            tone: if in_window {
                IconButtonTone::Accent
            } else {
                IconButtonTone::Look
            },
            disabled: false,
            spin: false,
            onpress: press_act(
                link.clone(),
                RegionTarget::Queue(QueueTargetId::ToggleVideoInWindow),
            ),
            onsecondary: None,
            attrs: vec![
                Attribute::new("data-video-in-window", "", None, false),
                Attribute::new("aria-pressed", in_window.to_string(), None, false),
            ],
        })
    });

    // The trailing edge in the design's order: the filter, the video-in-window
    // toggle while the frame carries it, then the Speaker control.
    let mut trail = vec![filter];
    trail.extend(video_in_window);
    trail.push(BarSlot::Speaker);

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
            trail: trail,
            attrs: vec![Attribute::new("data-queue-header", "", None, false)],
        }
    }
}

#[cfg(test)]
mod tests;

//! The Queue footer (task 5.6, the port of `QueueFooter`; BAR BASE's
//! `queue-footer` look, `gui-component-architecture` task 4.12): one 40 px
//! band at the queue column's bottom, with the canvas's top border and side
//! padding, that merges what the TUI paints as the queue footer's status
//! pills and the Status bar's prefix row — the playback target and the
//! collapse control, the queue source, the dirty mark, the prefix-armed
//! state, and the shown queue's totals.
//!
//! The left group leads with the collapse control that the player panel's
//! header used to paint (`move-playback-header-into-queue-footer` D1, D2),
//! whose press runs the same toggle as the `z` chord. It compacts to the
//! band's 28 px control height, keeps its aria-label and its
//! `Collapse panel (z)` title, and paints a muted `ChevronsRight` glyph — the
//! inverse of the collapsed rail's `ChevronsLeft` expand control (user request
//! 2026-11-20). The playback target control moved to the Queue header
//! (`queue_target_control.rs`, user request 2026-11-20). Then the queue source
//! and its state follow: the autosave indicator (while save-on-consume is on
//! for a saved playlist), the playlist text, and the dirty mark (while the
//! queue differs from its saved playlist), which sits beside the source it
//! describes. The canvas paints the source as plain text with no leading icon,
//! and the text reports no hit region — the GUI presents no playlists surface,
//! so a press on it would have nowhere to go, and a reported target that can
//! never fire is a lie in the layout report. (The TUI's pill opens its
//! Playlists overlay.)
//!
//! The centre carries the armed prefix badge and nothing else. The badge is
//! the same `PREFIX` badge the TUI's status row paints, and it paints for as
//! long as prefix mode stays armed: the line shows no toast, so no arrival
//! drops it. The centre is empty while prefix mode is not armed, as the canvas
//! draws it.
//!
//! The right group is the queue's times (gui-named-queues task 8.5, design
//! D9): the marked rows' total beside the shown queue's total, so a reader
//! compares what a marked selection would play against the whole queue. The
//! marked total paints only while rows are marked — `Sel` names it — and a sum
//! over an unknown runtime carries a `+` as a lower bound. The filter narrows
//! neither sum. The footer carries no Player-owner label and no liveness dot:
//! the shown queue's owner reads from the playback target in the Queue header.
//!
//! The armed prefix is one fact, and it paints once a frame (design D10):
//! while the Library panel shows, its Library Status bar paints it, so this
//! line paints none and the band under the Library column owns it. While the
//! Library panel does not show, this line paints it as the TUI's status row
//! does. Toasts show as floating cards over the window, never in this line.
//!
//! The band paints the canvas's type over the queue column's floor (mono
//! 12 px, the 1 px `--ef-bg3` top border and the `--ef-bg0` fill design D2 and
//! D1 name of the redesign), so the footer reads as the column's own band under
//! the list. The text keeps the secondary-title token
//! (`--canvas-type-secondary`, the queue source is a secondary title) and the
//! canvas's time token for the totals (design D14: the colour carries the data
//! type). The slice's `GuiStatusBar` carries no volume,
//! mute, or visual-mode content, so the line paints no interactive status pill.
//! The collapse control sends its own act (design D8, task 10.4): the control
//! names the `collapse` target it painted and the core runs the same toggle the
//! `z` chord dispatches, so no point is resolved for it. It reports no region —
//! the core has no dedupe, so a region beside the act would fire the toggle
//! twice — and the band reports nothing else, so the footer owns no region set.

use dioxus_native::prelude::*;

use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::channel::{CoreLink, press_act};
use crate::window::components::bar::{
    Bar, BarGap, BarGlyph, BarGroup, BarIcon, BarInk, BarLook, BarPill, BarSlot, BarText,
};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButtonLook, IconButtonTone};
use crate::window::components::control::pill::{PillKind, PillTone};
use crate::window::pointer_target::PointerZone;
use crate::window::sections::Sections;
use crate::window::time::format_duration_short;

/// The props of the Queue footer (the `QueueFooter` props).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct QueueFooterProps {
    /// Whether the Library panel shows beside this one: the Library Status
    /// bar owns the armed prefix then, so the footer line does not paint it.
    /// The collapse control paints only then: a queue-only window does not
    /// collapse.
    #[props(default)]
    pub library_visible: bool,
    /// Whether the window is pinned (gui-pin-window design D7 *Rail*): the
    /// collapse control paints in a pinned window even with no Library panel
    /// beside this one.
    #[props(default)]
    pub pinned: bool,
}

/// A footer time: the queue's shared `H:MM:SS` duration formatter, marked as a
/// lower bound with a `+` while a slot's runtime is unknown, so a reader knows
/// the sum is not the whole story (design D9).
fn footer_time(secs: i64, partial: bool) -> String {
    let text = format_duration_short(secs.max(0));
    if partial {
        return format!("{text}+");
    }
    text
}

/// The Queue footer: the canvas footer band, painted from the `footer`,
/// `status`, and `summary` sections. The band reports no region: its one
/// control sends its own act (design D8).
#[component]
pub fn QueueFooter(props: QueueFooterProps) -> Element {
    let sections = consume_context::<Sections>();
    // The window's link, the edge the collapse control's press leaves through
    // (design D8). A tree without one sends no act.
    let link = try_consume_context::<CoreLink>();

    let footer = sections.footer.cloned();
    let summary = sections.summary.cloned();
    let status = sections.status.cloned();
    // Whether this line paints the armed prefix badge: prefix mode is armed,
    // and the Library panel does not show (design D10).
    let prefix = !props.library_visible && status.prefix_armed;
    // The queue's total, then the marked rows' total while rows are marked:
    // the marked one first, so a reader meets the selection beside the whole
    // queue (design D9).
    let total = footer_time(summary.total_secs, summary.total_partial);
    let marked = summary
        .marked_secs
        .map(|secs| footer_time(secs, summary.marked_partial));

    // The left group: the collapse control, the autosave indicator, the queue's
    // source text — no leading icon, as the canvas paints it — and the dirty
    // mark beside the source it describes.
    let mut left: Vec<BarSlot> = Vec::new();
    if props.library_visible || props.pinned {
        left.push(BarSlot::Icon(BarIcon {
            glyph: ControlGlyph::ChevronsRight,
            label: "Collapse panel".to_owned(),
            title: Some("Collapse panel (z)".to_owned()),
            look: IconButtonLook::Collapse,
            tone: IconButtonTone::Muted,
            disabled: false,
            spin: false,
            onpress: press_act(
                link.clone(),
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::Collapse),
            ),
            attrs: vec![Attribute::new("data-target", "collapse", None, false)],
        }));
    }
    if let Some(autosave) = footer.autosave.as_ref() {
        left.push(BarSlot::Glyph(
            BarGlyph::new(ControlGlyph::SaveOn, 14, 2.0)
                .role(autosave.role)
                .attrs(vec![Attribute::new("class", "shrink-0", None, false)]),
        ));
    }
    if !footer.playlist.text.is_empty() {
        // The queue's source is a secondary title, so it paints the secondary
        // token (design D14); the window paints no role here.
        left.push(BarSlot::Text(
            BarText::ink(footer.playlist.text.clone(), BarInk::Secondary).attrs(vec![
                Attribute::new("class", "truncate", None, false),
                Attribute::new("data-footer-source", "", None, false),
            ]),
        ));
    }
    if let Some(dirty) = footer.dirty.as_ref() {
        // The dirty mark sits beside the source: the icon then its word, in the
        // pill's role.
        let mut text = BarText::role(dirty.text.clone(), dirty.role);
        text.bold = dirty.bold;
        text.attrs = vec![Attribute::new("data-footer-dirty-text", "", None, false)];
        let glyph = BarGlyph::new(ControlGlyph::SaveOff, 14, 2.0)
            .role(dirty.role)
            .attrs(vec![Attribute::new("class", "shrink-0", None, false)]);
        left.push(BarSlot::Group(
            BarGroup::new(vec![BarSlot::Glyph(glyph), BarSlot::Text(text)], BarGap::Sm)
                .attrs(vec![Attribute::new("data-footer-dirty", "", None, false)]),
        ));
    }

    // The right group: the marked rows' total while rows are marked, then the
    // shown queue's total, flush at the row's right edge. Both are times, so
    // they paint the canvas's time token (design D14: the colour carries the
    // data type); `Sel` names the marked one.
    let mut right: Vec<BarSlot> = Vec::new();
    if let Some(marked) = marked {
        right.push(BarSlot::Group(
            BarGroup::new(
                vec![
                    BarSlot::Text(BarText::ink("Sel", BarInk::Secondary).attrs(vec![
                        Attribute::new("data-footer-marked-label", "", None, false),
                    ])),
                    BarSlot::Text(
                        BarText::ink(marked, BarInk::Time).attrs(vec![Attribute::new(
                            "data-footer-marked-value",
                            "",
                            None,
                            false,
                        )]),
                    ),
                ],
                BarGap::Xs,
            )
            .attrs(vec![Attribute::new("data-footer-marked", "", None, false)]),
        ));
    }
    right.push(BarSlot::Text(
        BarText::ink(total, BarInk::Time).attrs(vec![Attribute::new(
            "data-footer-total",
            "",
            None,
            false,
        )]),
    ));
    // While the Library panel is hidden this line is the status row, so it
    // carries the Speaker control at its right end as the Library Status bar
    // does (design D8 of `local-audio-output`). With the panel beside it, that
    // bar owns the control and this line paints none.
    if !props.library_visible {
        right.push(BarSlot::Speaker);
    }

    let title = prefix
        .then(|| BarSlot::Pill(BarPill::new("PREFIX", PillKind::Label).tone(PillTone::Accent)));
    rsx! {
        Bar {
            look: BarLook::QueueFooter,
            lead: vec![BarSlot::Group(BarGroup::new(left, BarGap::Md))],
            title,
            trail: vec![BarSlot::Group(BarGroup::new(right, BarGap::Lg))],
            attrs: vec![
                Attribute::new("data-footer-line", "", None, false),
                Attribute::new("data-pointer-zone", PointerZone::Queue.token(), None, false),
            ],
        }
    }
}

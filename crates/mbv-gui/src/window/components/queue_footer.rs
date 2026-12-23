//! The Queue footer (task 5.6, the port of `QueueFooter`; BAR BASE's
//! `queue-footer` look, `gui-component-architecture` task 4.12): one 40 px
//! band at the queue column's bottom, with the canvas's top border and side
//! padding, that merges what the TUI paints as the queue footer's status
//! pills and the Status bar's row — the playback target and the collapse
//! control, the queue source, the dirty mark, and the shown queue's totals.
//!
//! The left group leads with the collapse control that the player panel's
//! header used to paint (`move-playback-header-into-queue-footer` D1, D2),
//! whose press runs the same toggle as the `z` chord. It compacts to the
//! band's 28 px control height, keeps its aria-label and names
//! `Collapse panel` as its short tooltip, and paints a muted `ChevronsRight`
//! glyph — the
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
//! The right group is the queue's times (gui-named-queues task 8.5, design
//! D9): the marked rows' total beside the shown queue's total, so a reader
//! compares what a marked selection would play against the whole queue. The
//! marked total paints only while rows are marked — `Sel` names it — and a sum
//! over an unknown runtime carries a `+` as a lower bound. The filter narrows
//! neither sum. The footer carries no Player-owner label and no liveness dot:
//! the shown queue's owner reads from the playback target in the Queue header.
//!
//! The line paints no armed-mode badge: no GUI surface shows that state
//! (`tree-accordion-library-roots` design D8), and the mode stays a fact of the
//! core. Toasts show as floating cards over the window, never in this line.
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

use crate::bridge::layout::{QueuePlaybackTargetId, QueueTargetId, RegionTarget};
use crate::window::channel::{CoreLink, press_act};
use crate::window::components::bar::{
    Bar, BarGap, BarGlyph, BarGroup, BarIcon, BarInk, BarLook, BarSlot, BarText,
};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButtonLook, IconButtonTone};
use crate::window::pointer_target::PointerZone;
use crate::window::sections::Sections;
use crate::window::time::format_duration_short;
use crate::window::truncate::TextStyle;

/// The props of the Queue footer (the `QueueFooter` props).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct QueueFooterProps {
    /// Whether the Library panel shows beside this one: the collapse control
    /// paints then, and a queue-only window does not collapse.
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
    // The queue's total, then the marked rows' total while rows are marked:
    // the marked one first, so a reader meets the selection beside the whole
    // queue (design D9).
    let total = footer_time(summary.total_secs, summary.total_partial);
    let marked = summary
        .marked_secs
        .map(|secs| footer_time(secs, summary.marked_partial));

    // The leading controls (user request 2026-12-23): the Speaker dropdown
    // first, followed by the video-in-window toggle while the frame carries it
    // (design D5 of `toggle-video-in-window`). The toggle keeps no chord and
    // takes the accent while video plays in the window.
    let mut controls: Vec<BarSlot> = vec![BarSlot::Speaker];
    if let Some(in_window) = summary.video_in_window {
        controls.push(BarSlot::Icon(BarIcon {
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
        }));
    }

    // The queue's source and its state: the autosave indicator, the source
    // text — no leading icon, as the canvas paints it — and the dirty mark
    // beside the source it describes.
    let mut source: Vec<BarSlot> = Vec::new();
    if let Some(autosave) = footer.autosave.as_ref() {
        source.push(BarSlot::Glyph(
            BarGlyph::new(ControlGlyph::SaveOn, 14, 2.0)
                .role(autosave.role)
                .attrs(vec![Attribute::new("class", "shrink-0", None, false)]),
        ));
    }
    if !footer.playlist.text.is_empty() {
        // The queue's source is a secondary title, so it paints the secondary
        // token (design D14); the window paints no role here. The band's own
        // mono 12 px line is the measure the cut reads.
        source.push(BarSlot::Text(
            BarText::ink(footer.playlist.text.clone(), BarInk::Secondary)
                .truncate(TextStyle::sans(12.0, 400.0))
                .attrs(vec![Attribute::new("data-footer-source", "", None, false)]),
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
        source.push(BarSlot::Group(
            BarGroup::new(vec![BarSlot::Glyph(glyph), BarSlot::Text(text)], BarGap::Sm)
                .attrs(vec![Attribute::new("data-footer-dirty", "", None, false)]),
        ));
    }

    let mut lead = vec![BarSlot::Group(BarGroup::new(controls, BarGap::Xs).attrs(
        vec![
            Attribute::new("data-footer-controls", "", None, false),
            Attribute::new("style", "flex: none;", None, false),
        ],
    ))];
    if !source.is_empty() {
        lead.push(BarSlot::Group(BarGroup::new(source, BarGap::Md)));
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
    if props.library_visible || props.pinned {
        right.push(BarSlot::Icon(BarIcon {
            glyph: ControlGlyph::ChevronLeft,
            label: "Collapse panel".to_owned(),
            tooltip: "Collapse panel".to_owned(),
            look: IconButtonLook::Collapse,
            tone: IconButtonTone::Muted,
            disabled: false,
            spin: false,
            onpress: press_act(
                link.clone(),
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::Collapse),
            ),
            onsecondary: None,
            attrs: vec![Attribute::new("data-target", "collapse", None, false)],
        }));
    }

    rsx! {
        Bar {
            look: BarLook::QueueFooter,
            lead,
            trail: vec![BarSlot::Group(BarGroup::new(right, BarGap::Lg))],
            attrs: vec![
                Attribute::new("data-footer-line", "", None, false),
                Attribute::new("data-pointer-zone", PointerZone::Queue.token(), None, false),
            ],
        }
    }
}

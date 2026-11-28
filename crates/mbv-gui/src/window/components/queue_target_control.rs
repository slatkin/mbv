//! The playback-target control of the Queue header (user request 2026-11-20,
//! moved from the Queue footer): the button that names the Owner's attached
//! output and opens the core's target chooser, and the chooser's popover. It
//! leads the header, to the left of the Queue switcher.
//!
//! The button's glyph is the glyph the chooser paints for the same choice —
//! the local monitor, the Cast mark, the Emby mark, or the direct-peer mark —
//! read from the attached choice the frame carries, so the control never paints
//! a fixed Cast icon. Its label is the playback host, and its colour the local
//! or remote role.
//!
//! The popover hangs under the button (`top`), as the Queue chooser's dropdown
//! hangs under its switcher, in the shared `ChooserMenu` card over shared
//! `ChooserRow`s (change `gui-shared-chooser-menu`, D1–D3). Each row reports its
//! `targetChoice` index as its `data-chooser-entry` — the
//! core resolves a row press against the same live choice list the frame
//! carries — under the control's one overlay key, first inserted when the
//! chooser opens, so it lands after the queue rows in the merged report: the
//! hit map's last push wins where a row paints over a queue row beneath it. The
//! window holds no open, cursor, or hover state; Esc and a press elsewhere close
//! the popover through the core's key and pointer paths.
//!
//! The control owns its one region set: the button is its base contribution and
//! the open chooser's rows are its one overlay. The control marks both in its
//! own render — the row closures reach the presentation-only popover as props —
//! so a painted chooser's rows always record and a closed chooser's overlay
//! retracts, whatever order the mount effects run in.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::playback::{GuiTargetChoice, GuiTargetKey};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::brand_icons::TargetBrand;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuIcon, MenuMark};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::layout::region_set::{MarkHandler, use_region_set};
use crate::window::sections::Sections;

/// The same glyph as CONTROL BASE and MENU data, for the control's own button
/// and the chooser's rows: both paint a [`ControlGlyph`], never a consumer's
/// markup.
fn target_glyph(choice: &GuiTargetChoice) -> ControlGlyph {
    match &choice.key {
        GuiTargetKey::Local => ControlGlyph::Monitor,
        GuiTargetKey::Cast(_) => ControlGlyph::Brand(TargetBrand::Cast),
        GuiTargetKey::Emby(_) if choice.is_direct_peer => {
            ControlGlyph::Brand(TargetBrand::DirectPeer)
        }
        GuiTargetKey::Emby(_) => ControlGlyph::Brand(TargetBrand::Emby),
    }
}

/// The playback-target control: the button, and the open chooser's popover.
/// Every paint that moved a region reports — the button's region as the
/// control's base contribution, and the open chooser's rows as its one overlay.
#[component]
pub fn QueueTargetControl() -> Element {
    let sections = consume_context::<Sections>();

    // Each paint that moved a region reports (design D1): the region set's one
    // effect watches the `playback` and `overlay` sections and the layout epoch
    // through the set's own read. The button is the base contribution; the open
    // chooser's rows are overlay 0, so they merge after the areas beneath the
    // popover and the overlay retracts while the popover is closed.
    let watch_playback = sections.playback;
    let watch_overlay = sections.overlay;
    let region_set = use_region_set(1, move || {
        let _playback = watch_playback.cloned();
        let _overlay = watch_overlay.cloned();
    });

    // The playback target chooser: the overlay section's `targetChooser`
    // variant, `None` while another overlay (or none) is up.
    let (chooser, refreshing) = match sections.overlay.cloned() {
        Some(GuiOverlayFrame::TargetChooser {
            cursor,
            choices,
            refreshing,
        }) => (Some((cursor, choices)), refreshing),
        _ => (None, false),
    };

    let target_mark = region_set.mark(RegionTarget::QueuePlayback(
        QueuePlaybackTargetId::PlaybackTarget,
    ));

    let playback = sections.playback.cloned();
    // The control's tone: the flag picks the local or the remote role, which
    // the nav pill paints as its ink and its border.
    let tone = if playback.host_is_remote {
        PillTone::Remote
    } else {
        PillTone::Local
    };
    // The attached output's choice: its glyph is the chooser's glyph for it.
    // The local output is always the list's first choice, so it stands in while
    // the frame names no attached one.
    let attached = playback
        .target_choices
        .iter()
        .find(|choice| choice.is_active)
        .or_else(|| playback.target_choices.first())
        .cloned();

    rsx! {
        div {
            // The trailing gap separates the target control from the Queue
            // switcher (user request 2026-11-24): the bar's own 2 px flex gap
            // is too tight between two dropdown controls.
            style: "position: relative; min-width: 0; margin-inline-end: 8px;",
            class: "flex items-center",
            "data-queue-target-anchor": "",
            Pill {
                label: playback.host.clone(),
                kind: PillKind::Nav,
                tone,
                // The name paints as plain clipped text, never through
                // `Truncate`: this box is sized by the text it paints, so a
                // measured cut would shrink the box and ratchet the name down
                // to `…` on the next session switch (b3c8d874b's rule, kept on
                // the control's moves).
                glyph: attached.as_ref().map(target_glyph),
                trail: Some(ControlGlyph::ChevronDown),
                acts: true,
                onmount: Some(target_mark),
                attrs: vec![
                    Attribute::new("data-target", "playbackTarget", None, false),
                    Attribute::new("aria-label", "Playback target", None, false),
                    Attribute::new("title", "Playback target", None, false),
                    Attribute::new("aria-expanded", chooser.is_some().to_string(), None, false),
                ],
            }
            if let Some((cursor, choices)) = chooser {
                {
                    // The chooser's rows mark the set's one overlay, one per
                    // painted row in row order (design D1, D2): each row's
                    // `targetChoice` index is its region target, and a closed
                    // chooser marks none, so the overlay retracts.
                    let row_marks = (0..choices.len())
                        .map(|index| {
                            region_set.mark_over(
                                0,
                                RegionTarget::QueuePlayback(QueuePlaybackTargetId::TargetChoice(
                                    index,
                                )),
                            )
                        })
                        .collect::<Vec<_>>();
                    // The Refresh row closes the overlay's rows: its own
                    // target, the last one painted and the last one marked.
                    let refresh_mark = region_set.mark_over(
                        0,
                        RegionTarget::QueuePlayback(QueuePlaybackTargetId::RefreshTargets),
                    );
                    rsx! {
                        TargetChooserPopover {
                            cursor,
                            choices,
                            row_marks,
                            refresh_mark,
                            refreshing,
                        }
                    }
                }
            }
        }
    }
}

/// The open playback-target chooser's props: the core's cursor, the live choice
/// list, and the marks of the rows the control reports.
#[derive(Props, Clone, PartialEq)]
struct TargetChooserPopoverProps {
    /// The core's cursor row.
    cursor: usize,
    /// The choices the frame's `targetChoices` list carries.
    choices: Vec<GuiTargetChoice>,
    /// The painted rows' marks, in row order — the closures the control that
    /// owns the chooser produced with its region set's `mark_over`. A row takes
    /// its own entry when the vector reaches it.
    #[props(default)]
    row_marks: Vec<MarkHandler>,
    /// The Refresh row's mark, below the choices.
    #[props(default)]
    refresh_mark: Option<MarkHandler>,
    /// Whether a discovery is in flight, so the Refresh row paints busy.
    refreshing: bool,
}

impl std::fmt::Debug for TargetChooserPopoverProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TargetChooserPopoverProps")
            .field("cursor", &self.cursor)
            .field("choices", &self.choices)
            .field("refreshing", &self.refreshing)
            .finish_non_exhaustive()
    }
}

/// The chooser's popover, hung under the button with its leading edge on the
/// button's. Each row is a MENU chooser row whose mount hands its event to the
/// control's mark for that row, under the row's `data-chooser-entry` value.
#[component]
fn TargetChooserPopover(props: TargetChooserPopoverProps) -> Element {
    let mut entries: Vec<MenuEntry> = props
        .choices
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let mut flags = vec![MenuFlag::Truncate];
            if index == props.cursor {
                flags.push(MenuFlag::Current);
            }
            MenuEntry {
                label: choice.label.clone(),
                key: Some(index.to_string()),
                mark: choice.is_active.then_some(MenuMark::Check),
                icon: Some(MenuIcon::new(target_glyph(choice), 14)),
                flags,
                ..MenuEntry::default()
            }
        })
        .collect();
    // The Refresh row (user request): a press starts the same session and cast
    // discovery the TUI's F3 refresh starts, and the chooser stays open. While
    // one runs the label says so, the row dims, and its glyph spins; the core
    // refuses a second discovery until it lands.
    entries.push(MenuEntry {
        label: if props.refreshing {
            "Refreshing…".to_owned()
        } else {
            "Refresh".to_owned()
        },
        key: Some("refresh".to_owned()),
        icon: Some(MenuIcon::new(ControlGlyph::RefreshTargets, 16)),
        flags: if props.refreshing {
            vec![MenuFlag::Busy]
        } else {
            Vec::new()
        },
        ..MenuEntry::default()
    });
    let mut row_marks = props.row_marks.clone();
    if let Some(mark) = props.refresh_mark {
        row_marks.push(mark);
    }
    rsx! {
        Menu {
            look: MenuLook::Chooser,
            entries,
            row_marks,
            attrs: vec![Attribute::new("data-chooser-menu", "target", None, false)],
        }
    }
}

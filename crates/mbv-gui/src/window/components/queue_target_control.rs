//! The playback-target control of the Queue header (user request 2026-11-20,
//! moved from the Queue footer): the button that names the Owner's attached
//! output and opens the core's target chooser, and the chooser's popover. It
//! leads the header, to the left of the Queue switcher.
//!
//! The button's glyph is the glyph the chooser paints for the same kind of
//! choice — the local monitor, the Cast mark, the Emby mark, or the direct-peer
//! mark — read from the attached output's kind the frame carries (the fact the
//! host label reads, not the discovered target list), so the control never
//! paints a fixed icon and never falls back to the local monitor for a remote
//! output. Its label is the playback host (hidden while the window is pinned,
//! leaving the icon, chevron, and tooltip), and its colour the local or remote
//! role.
//!
//! The popover hangs under the button (`top`), as the Queue chooser's dropdown
//! hangs under its switcher, in MENU's chooser look. The button and each row
//! send their own `GuiPointerAct` naming what they painted (design D8, task
//! 10.4) — the button its `playbackTarget`, a row its `targetChoice` index, and
//! the Refresh row its own target — and the core resolves each against the same
//! live choice list the frame carries. The control reports no region: a closed
//! chooser cannot leave a stale region swallowing presses on the surfaces
//! beneath it. The window holds no open, cursor, or hover state; Esc and a press
//! elsewhere close the popover through the core's key and pointer paths.

use dioxus_native::prelude::*;
use mbv_client_core::AttachedTargetKind;

use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::playback::{GuiTargetChoice, GuiTargetKey};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::brand_icons::TargetBrand;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuIcon, MenuMark};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::pin::state::PinState;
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

/// The button's glyph for the attached output's kind: the glyph the chooser
/// paints for the same kind of choice.
fn attached_glyph(kind: AttachedTargetKind) -> ControlGlyph {
    match kind {
        AttachedTargetKind::Local => ControlGlyph::Monitor,
        AttachedTargetKind::Cast => ControlGlyph::Brand(TargetBrand::Cast),
        AttachedTargetKind::EmbySession => ControlGlyph::Brand(TargetBrand::Emby),
        AttachedTargetKind::DirectPeer => ControlGlyph::Brand(TargetBrand::DirectPeer),
    }
}

/// The playback-target control: the button, and the open chooser's popover.
/// The button and every row send their own press act (design D8), so the
/// control reports no region.
#[component]
pub fn QueueTargetControl() -> Element {
    let sections = consume_context::<Sections>();
    let pin_state = use_hook(try_consume_context::<Signal<PinState>>);
    let pinned = pin_state.is_some_and(|state| matches!(state.cloned(), PinState::Pinned { .. }));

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

    let playback = sections.playback.cloned();
    // The control's tone: the flag picks the local or the remote role, which
    // the nav pill paints as its ink and its border.
    let tone = if playback.host_is_remote {
        PillTone::Remote
    } else {
        PillTone::Local
    };
    // The attached output's kind picks the glyph. It is the Owner's output
    // state, the fact the host label reads, never the discovered target list:
    // an attached output the list has not (yet) named keeps its own icon.
    let glyph = attached_glyph(playback.attached_target);
    let open = chooser.is_some();
    let chevron = if open {
        ControlGlyph::ChevronUp
    } else {
        ControlGlyph::ChevronDown
    };
    let label = if pinned {
        String::new()
    } else {
        playback.host.clone()
    };
    let mut attrs = vec![
        Attribute::new("data-target", "playbackTarget", None, false),
        Attribute::new("aria-label", "Playback target", None, false),
        Attribute::new("aria-expanded", open.to_string(), None, false),
    ];
    if pinned {
        attrs.push(Attribute::new(
            "data-tooltip",
            "Playback target",
            None,
            false,
        ));
    }

    rsx! {
        div {
            // The trailing gap separates the target control from the Queue
            // switcher (user request 2026-11-24): the bar's own 2 px flex gap
            // is too tight between two dropdown controls.
            style: "position: relative; min-width: 0; margin-inline-end: 8px;",
            class: "flex items-center",
            "data-queue-target-anchor": "",
            Pill {
                label,
                kind: PillKind::Nav,
                tone,
                // The name paints as plain clipped text, never through
                // `Truncate`: this box is sized by the text it paints, so a
                // measured cut would shrink the box and ratchet the name down
                // to `…` on the next session switch (b3c8d874b's rule, kept on
                // the control's moves).
                glyph: Some(glyph),
                trail: Some(chevron),
                target: Some(RegionTarget::QueuePlayback(
                    QueuePlaybackTargetId::PlaybackTarget,
                )),
                attrs,
            }
            if let Some((cursor, choices)) = chooser {
                {
                    // The chooser's rows send their own acts, one per painted
                    // row in row order (design D8): each row's `targetChoice`
                    // index is its target, and the Refresh row's own target
                    // closes the list.
                    let mut row_targets = (0..choices.len())
                        .map(|index| {
                            RegionTarget::QueuePlayback(QueuePlaybackTargetId::TargetChoice(
                                index,
                            ))
                        })
                        .collect::<Vec<_>>();
                    row_targets.push(RegionTarget::QueuePlayback(
                        QueuePlaybackTargetId::RefreshTargets,
                    ));
                    rsx! {
                        TargetChooserPopover {
                            cursor,
                            choices,
                            row_targets,
                            refreshing,
                        }
                    }
                }
            }
        }
    }
}

/// The open playback-target chooser's props: the core's cursor, the live choice
/// list, and the targets of the rows the control paints.
#[derive(Props, Clone, PartialEq)]
struct TargetChooserPopoverProps {
    /// The core's cursor row.
    cursor: usize,
    /// The choices the frame's `targetChoices` list carries.
    choices: Vec<GuiTargetChoice>,
    /// The painted rows' targets, in row order — each choice's
    /// `targetChoice` index, then the Refresh row's own target. A row takes its
    /// own entry when the vector reaches it.
    #[props(default)]
    row_targets: Vec<RegionTarget>,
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
/// button's. Each row is a MENU chooser row whose press sends its own act.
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
                mark: Some(MenuMark::Check(choice.is_active)),
                icon: Some(MenuIcon::new(target_glyph(choice), 14)),
                flags,
                // The local row names mbv's current output device under its
                // label (design D9 of `local-audio-output`); the line takes no
                // press of its own, and no other row carries one.
                subtitle: choice.subtitle.clone(),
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
    rsx! {
        Menu {
            look: MenuLook::Chooser,
            entries,
            row_targets: props.row_targets,
            attrs: vec![Attribute::new("data-chooser-menu", "target", None, false)],
        }
    }
}

#[cfg(test)]
mod tests;

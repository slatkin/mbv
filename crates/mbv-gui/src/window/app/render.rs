//! The window shell's render helpers (gtds 12.4): the sub-trees of `App`'s
//! rsx that hang together — the Library panel's slot, the Queue column, and
//! the window-modal overlays. Each returns the `Element` its parent splices
//! inline, so the painted tree keeps the nodes, attributes, and order it had
//! when `App` built them itself.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::layout::LayoutSize;
use crate::window::arrangement::GuiArrangement;
use crate::window::components::confirm_overlay::ConfirmOverlay;
use crate::window::components::daemon_lost_overlay::DaemonLostOverlay;
use crate::window::components::library::LibraryPanel;
use crate::window::components::panel::{DividerName, DividerSide, Panel, PanelDivider};
use crate::window::components::playlists::PlaylistsScreen;
use crate::window::components::snapcast::SnapcastScreen;
use crate::window::resize::{PanelWidths, PanelWidthsStore};

/// The screen that takes the Library panel's slot (design D8), `None` while no
/// screen shows. The two screens never show together, so one value names
/// whichever shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotScreen {
    /// The Playlists screen.
    Playlists,
    /// The Snapcast screen.
    Snapcast,
}

/// The Library panel's slot (design D8): the screen that shows while one does,
/// the active destination's Library panel while the window holds one, and
/// nothing otherwise. The Queue divider and the Queue column mount after it.
pub(super) fn library_column(
    visible: bool,
    screen: Option<SlotScreen>,
    has_library_list: bool,
    arrangement: GuiArrangement,
    widths: PanelWidths,
) -> Element {
    if visible && screen == Some(SlotScreen::Playlists) {
        // The Playlists screen takes the Library panel's slot, with the Queue
        // to its right.
        rsx! {
            PlaylistsScreen {
                arrangement,
                list_width: widths.list,
                library_column: widths.library_column,
            }
        }
    } else if visible && screen == Some(SlotScreen::Snapcast) {
        // The Snapcast screen takes the same slot, with the Queue to its right.
        rsx! {
            SnapcastScreen {
                library_column: widths.library_column,
            }
        }
    } else if visible && has_library_list {
        rsx! {
            LibraryPanel {
                arrangement,
                list_width: widths.list,
                library_column: widths.library_column,
            }
        }
    } else {
        rsx! {}
    }
}

/// The Queue panel's divider (design D4): dragging it resizes the Queue column
/// and, with it, the Library column the arrangement measures; a double-click
/// returns the canvas width. The width callback (D14) clamps and saves every
/// step, as the former client `dragQueueWidth` did. It needs no layout bump: the
/// step writes the width the tree paints, so the frame that resolves the new
/// inline width reports the change and the measure follows (D9).
pub(super) fn queue_divider(
    width: f32,
    widths: PanelWidthsStore,
    container: Signal<LayoutSize>,
) -> Element {
    let mut drag_widths = widths.clone();
    let mut reset_widths = widths;
    rsx! {
        PanelDivider {
            side: DividerSide::Right,
            name: DividerName::Queue,
            width,
            on_drag: move |width| {
                drag_widths.drag_queue_width(width, container.cloned().width);
            },
            on_reset: move |()| {
                reset_widths.reset_queue_width();
            },
        }
    }
}

/// The window facts the Queue panel's mount takes from the root (design D7
/// *Rail*, D10): whether the Library panel shows beside the Queue, and whether
/// the window is pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct QueueFacts {
    pub(super) library_visible: bool,
    pub(super) pinned: bool,
}

/// The Queue column's mount (design D8): the Player panel over the measured
/// container, in the column class the arrangement and the collapsed state
/// pick, and the divider's resized width while two columns paint.
pub(super) fn queue_column(
    visible: bool,
    two_columns: bool,
    class: &'static str,
    width: f32,
    container: Signal<LayoutSize>,
    facts: QueueFacts,
) -> Element {
    if !visible {
        return rsx! {};
    }
    rsx! {
        div {
            class,
            "data-queue-column": "",
            style: if two_columns {
                format!("width: {width}px;")
            } else {
                String::new()
            },
            Panel {
                container: container.cloned(),
                library_visible: facts.library_visible,
                pinned: facts.pinned,
            }
        }
    }
}

/// The window's window-modal overlays (D6): the raised `Confirm` and
/// `DaemonLost` frames, painted over every panel. The row menu, track popover,
/// and playback-target chooser paint inside their panels; the root mounts
/// nothing for them, as `App` does.
pub(super) fn overlay_layer(overlay: Option<&GuiOverlayFrame>) -> Element {
    match overlay {
        // The App's raised confirmation modal, window-modal over every panel
        // (add-gui-library-panel queue fixes): Enter and Esc answer in the
        // core's overlay key rules, and the buttons report their press
        // regions.
        Some(GuiOverlayFrame::Confirm { message, buttons }) => rsx! {
            ConfirmOverlay {
                message: message.clone(),
                buttons: buttons.clone(),
            }
        },
        // The App's raised daemon-lost recovery dialog, window-modal over
        // every panel: the dialog blocks every other input until one of its
        // choices runs, and the buttons report their press regions.
        Some(GuiOverlayFrame::DaemonLost {
            last_playing_title,
            daemon_log_path,
            restart_error,
            buttons,
        }) => rsx! {
            DaemonLostOverlay {
                last_playing_title: last_playing_title.clone(),
                daemon_log_path: daemon_log_path.clone(),
                restart_error: restart_error.clone(),
                buttons: buttons.clone(),
            }
        },
        _ => rsx! {},
    }
}

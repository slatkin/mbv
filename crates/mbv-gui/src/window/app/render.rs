//! The window shell's render helpers (gtds 12.4): the sub-trees of `App`'s
//! rsx that hang together — the global header, the Library panel's slot, the
//! Queue column, and the window-modal overlays. Each returns the `Element` its
//! parent splices inline, so the painted tree keeps the nodes, attributes, and
//! order it had when `App` built them itself.

use dioxus_native::prelude::*;

use super::views::{HeaderFacts, RailFacts};
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::layout::LayoutSize;
use crate::window::arrangement::GuiArrangement;
use crate::window::components::confirm_overlay::ConfirmOverlay;
use crate::window::components::daemon_lost_overlay::DaemonLostOverlay;
use crate::window::components::library::LibraryPanel;
use crate::window::components::library_top_bar::{
    HeaderPress, HeaderScreen, LibraryTopBar, LibraryTopBarProps,
};
use crate::window::components::panel::{
    DividerName, DividerSide, LibraryPlaybackPanel, Panel, PanelDivider, rail,
};
use crate::window::components::playlists::PlaylistsScreen;
use crate::window::components::snapcast::SnapcastScreen;
use crate::window::layout::height_resize;
use crate::window::resize::{PanelWidths, PanelWidthsStore};

/// The window's global header (design D7): the bar above the panel row, in
/// every arrangement. The panel row keeps the box the arrangement measures, so
/// the header's 56 px band sits outside that measure. The Settings screen
/// paints under this same header, so the tab bar stays the way in and out of
/// it (user request 2026-12-03); a pinned collapsed window paints no header at
/// all, because the rail paints beside the Queue alone (gui-pin-window design
/// D7 *Rail*).
/// Build the props for `LibraryTopBar` from the root's header facts.
pub(super) fn top_bar_props(
    header: HeaderFacts,
    screen: Option<HeaderScreen>,
    mini: bool,
    queue_active: bool,
    on_destination_opened: Callback<HeaderPress>,
) -> LibraryTopBarProps {
    LibraryTopBarProps {
        tabs: header.tabs,
        // A screen of the window is the selected route while it shows:
        // its own control marks itself, and no tab and not Home does.
        current_tab: if screen.is_some() {
            None
        } else {
            header.current_tab
        },
        home_active: header.home_active && screen.is_none(),
        screen,
        snapcast: header.snapcast,
        on_destination_opened: Some(on_destination_opened),
        mini,
        queue_active: queue_active && screen.is_none(),
    }
}

pub(super) fn top_bar(
    visible: bool,
    header: HeaderFacts,
    screen: Option<HeaderScreen>,
    mini: bool,
    queue_active: bool,
    on_destination_opened: Callback<HeaderPress>,
) -> Element {
    if !visible {
        return rsx! {};
    }
    let props = top_bar_props(header, screen, mini, queue_active, on_destination_opened);
    rsx! {
        LibraryTopBar {
            tabs: props.tabs,
            current_tab: props.current_tab,
            home_active: props.home_active,
            screen: props.screen,
            snapcast: props.snapcast,
            on_destination_opened: props.on_destination_opened,
            mini: props.mini,
            queue_active: props.queue_active,
        }
    }
}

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

/// The navigation rail's mount beside the Library column (design D3 of
/// `add-miniview-navigation-rail`): the sections and pins its facts hold, and the
/// height its row measured.
#[derive(Clone)]
pub(super) struct LibraryRail {
    pub(super) facts: RailFacts,
    /// The height the column's row last measured, the rail's whole height.
    pub(super) height: Signal<Option<f32>>,
    /// The height the rail counts its slots from until the row reports one: the
    /// panel row's own, which is above the column's, so the first frame holds
    /// every section rather than dropping one.
    pub(super) fallback_height: f32,
}

/// Which column paints the playback panel (`queue-playback-panel` *The Library
/// playback panel renders exactly when the queue column is hidden*): the Queue
/// column paints it whenever it shows, and the window root paints it for the
/// Library column while that is the window's only column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PlaybackPanel {
    /// A Queue column shows, and paints the panel itself.
    QueueColumn,
    /// No Queue column shows: the root paints the panel first in the window,
    /// above the header and the rail, where the Queue column paints its own, at
    /// the size the Queue column would paint it in this container (user report
    /// 2026-12-23: the panel moved when the library showed).
    LibraryColumn(LayoutSize),
}

/// The playback panel the window root paints for the Library column: the panel
/// while [`PlaybackPanel::LibraryColumn`] holds and no Settings screen takes
/// the row, and nothing otherwise.
pub(super) fn library_playback_panel(
    playback_panel: PlaybackPanel,
    settings_open: bool,
) -> Element {
    match playback_panel {
        PlaybackPanel::LibraryColumn(container) if !settings_open => rsx! {
            LibraryPlaybackPanel { container }
        },
        PlaybackPanel::LibraryColumn(_) | PlaybackPanel::QueueColumn => rsx! {},
    }
}

/// The Library panel's slot (design D8): the Playlists or Snapcast screen while
/// one shows, the active destination's Library panel while the window holds one,
/// and nothing otherwise. The Queue divider and the Queue column mount after it.
/// The miniview's rail mounts at its left edge (design D3), inside the row the
/// column measures, so the 52 px it takes never reaches the queue.
pub(super) fn library_column(
    visible: bool,
    screen: Option<SlotScreen>,
    has_library_list: bool,
    arrangement: GuiArrangement,
    widths: PanelWidths,
    mini_browse: bool,
    mount: Option<LibraryRail>,
) -> Element {
    if !visible {
        return rsx! {};
    }
    let pane = if screen == Some(SlotScreen::Playlists) {
        // The Playlists screen takes the Library panel's slot, with the Queue
        // to its left.
        rsx! {
            PlaylistsScreen {
                arrangement,
                list_width: widths.playlists_tree,
                library_column: widths.library_column,
            }
        }
    } else if screen == Some(SlotScreen::Snapcast) {
        // The Snapcast screen takes the same slot, with the Queue to its left.
        rsx! {
            SnapcastScreen {
                library_column: widths.library_column,
            }
        }
    } else if has_library_list {
        rsx! {
            LibraryPanel {
                arrangement,
                hero_width: widths.hero,
                library_column: widths.library_column,
                mini_browse,
            }
        }
    } else {
        rsx! {}
    };
    let column = rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            {pane}
        }
    };
    let Some(mount) = mount else {
        return column;
    };
    let height = mount.height.cloned().unwrap_or(mount.fallback_height);
    let resize = height_resize(mount.height);
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1",
            onresize: resize,
            {rail(mount.facts, height)}
            {column}
        }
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
            side: DividerSide::Left,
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
/// *Rail*, D10): whether the Library panel shows beside the Queue, whether the
/// window is pinned, the reduced Mini tab bar while the toolbar sits here, and
/// whether the miniview's rail mounts in this column.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct QueueFacts {
    pub(super) library_visible: bool,
    pub(super) pinned: bool,
    pub(super) mini_bar: Option<LibraryTopBarProps>,
    pub(super) rail: bool,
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
                mini_bar: facts.mini_bar,
                rail: facts.rail,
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

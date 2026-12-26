//! The window shell's render helpers (gtds 12.4): the sub-trees of `App`'s
//! rsx that hang together — the global header, the Library panel's slot, the
//! Queue column, and the window-modal overlays. Each returns the `Element` its
//! parent splices inline, so the painted tree keeps the nodes, attributes, and
//! order it had when `App` built them itself.

use dioxus_native::prelude::*;

use super::views::{HeaderFacts, RailFacts, RightNavMode, nav_column_width};
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::layout::LayoutSize;
use crate::window::arrangement::GuiArrangement;
use crate::window::components::confirm_overlay::ConfirmOverlay;
use crate::window::components::daemon_lost_overlay::DaemonLostOverlay;
use crate::window::components::library::LibraryPanel;
use crate::window::components::library_sidebar::LibrarySidebar;
use crate::window::components::library_top_bar::{
    HeaderPress, HeaderScreen, LibraryTopBar, LibraryTopBarProps,
};
use crate::window::components::navigation_rail::{NavigationRail, RailPlacement};
use crate::window::components::panel::{
    DividerName, DividerSide, LibraryPlaybackPanel, Panel, PanelDivider, rail,
};
use crate::window::components::playlists::PlaylistsScreen;
use crate::window::components::reader::ReaderMount;
use crate::window::components::settings_screen::SettingsScreen;

use super::reader_wiring::ReaderHost;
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
/// screen shows. Two screens never show together, so one value names whichever
/// shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotScreen {
    /// The Playlists screen.
    Playlists,
    /// The Snapcast screen.
    Snapcast,
    /// The ebook reader (design D7 of `add-opds-ebook-reader`).
    Reader,
}

/// The ebook reader's place in the Library panel's slot (design D7 of
/// `add-opds-ebook-reader`): whether it holds the slot, and whether focus mode
/// collapses the Queue column so it fills the window. The window's own state
/// until the reader tree lands (task 8.2), which opens it and toggles its
/// focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ReaderSlot {
    /// Whether the reader holds the Library panel's slot.
    pub(crate) open: bool,
    /// Whether focus mode is on. Only meaningful while `open`:
    /// [`ReaderSlot::focus`] reads both, so a stale focus cannot hide the
    /// Queue once the reader closes.
    pub(crate) focus_mode: bool,
}

impl ReaderSlot {
    /// The place a superseding screen leaves for the frame it opens in (design
    /// D7): Settings, Playlists, and Snapcast come first, so the reader closes
    /// and drops its focus, and closing that screen never strands the window
    /// with the Queue hidden. This is the render-time mask alone;
    /// [`use_reader_reset`] owns the reset that outlives the screen.
    #[must_use]
    pub(super) fn yielded(self, superseded: bool) -> Self {
        if superseded { Self::default() } else { self }
    }

    /// Whether the reader takes the Library panel's slot.
    #[must_use]
    pub(crate) fn shows(self) -> bool {
        self.open
    }

    /// Whether focus mode collapses the Queue column and fills the window with
    /// the reader (design D7).
    #[must_use]
    pub(super) fn focus(self) -> bool {
        self.open && self.focus_mode
    }
}

/// The reader's yield made real (design D7 of `add-opds-ebook-reader`): a
/// screen that opens over the row closes the reader and drops its focus, so
/// closing that screen never strands the window with the Queue hidden.
/// [`ReaderSlot::yielded`] masks the frame the screen opens in; this effect
/// writes [`ReaderSlot::default`] back to the signal, so the reset outlives the
/// screen. `superseding` reports whether such a screen shows, and the effect
/// reads it in its own body, so each change of the screens behind it re-runs
/// the effect.
pub(super) fn use_reader_reset(
    mut reader: Signal<ReaderSlot>,
    superseding: impl Fn() -> bool + 'static,
) {
    let mut screens_before = use_signal(|| false);
    use_effect(move || {
        let now = superseding();
        let before = *screens_before.peek();
        if now == before {
            return;
        }
        screens_before.set(now);
        if now && reader.peek().shows() {
            reader.set(ReaderSlot::default());
        }
    });
}

/// The screen that takes the Library panel's slot (design D8, D7 of
/// `add-opds-ebook-reader`): the Playlists or Snapcast screen while one shows,
/// then the reader while it holds the slot.
#[must_use]
pub(super) fn slot_screen(
    playlists_open: bool,
    snapcast_open: bool,
    reader: ReaderSlot,
) -> Option<SlotScreen> {
    if playlists_open {
        Some(SlotScreen::Playlists)
    } else if snapcast_open {
        Some(SlotScreen::Snapcast)
    } else if reader.shows() {
        Some(SlotScreen::Reader)
    } else {
        None
    }
}

/// The panel row's two columns under the reader (design D7): focus mode
/// collapses the Queue column and keeps the Library column, so the reader
/// fills the window; every other state keeps the columns the arrangement and
/// the pin resolved.
#[must_use]
pub(super) fn reader_columns(
    reader: ReaderSlot,
    (queue_visible, library_visible): (bool, bool),
) -> (bool, bool) {
    if reader.focus() {
        (false, true)
    } else {
        (queue_visible, library_visible)
    }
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

/// The right-edge navigation the Library column or the Settings screen stands
/// (design D1, D2, D4, D7): the mode the root resolved, and the section facts
/// the sidebar or the rail reads. The column's left rail carries the same facts
/// in its own mount, and no window stands both.
#[derive(Clone)]
pub(super) struct LibraryNav {
    pub(super) mode: RightNavMode,
    pub(super) facts: RailFacts,
    /// The height the rail counts its slots from until its own box reports one:
    /// the panel row's, which is above the column's, so the first frame holds
    /// every section rather than dropping one.
    pub(super) fallback_height: f32,
}

/// One right-edge navigation (design D1, D2, D4): the Library sidebar while the
/// mode names it, the navigation rail at the right edge while it names the rail,
/// and nothing while it names neither. The box measures itself, so the rail
/// counts its slots from the row it stands in.
#[component]
pub(super) fn LibraryNavigation(
    mode: RightNavMode,
    facts: RailFacts,
    fallback_height: f32,
) -> Element {
    let height: Signal<Option<f32>> = use_signal(|| None);
    if mode == RightNavMode::None {
        return rsx! {};
    }
    let measured = height.cloned().unwrap_or(fallback_height);
    let cells = match mode {
        // The Wide Library's sidebar: the presented destinations in their
        // Service groups, and the press the Library's one destination path
        // takes (design D2).
        RightNavMode::Sidebar => rsx! {
            LibrarySidebar {
                tabs: facts.tabs,
                current_tab: facts.current_tab,
                on_destination_opened: facts.on_destination_opened,
            }
        },
        // The rail at the window's right edge, whose floor carries the collapsed
        // Wide Hero's expand control (design D4).
        RightNavMode::Rail { hero_collapsed } => rsx! {
            NavigationRail {
                tabs: facts.tabs,
                pins: facts.pins,
                current_tab: facts.current_tab,
                screen: facts.screen,
                queue_active: facts.queue_active,
                on_destination_opened: facts.on_destination_opened,
                height: measured,
                placement: RailPlacement::Right { hero_collapsed },
            }
        },
        RightNavMode::None => rsx! {},
    };
    rsx! {
        div {
            class: "flex h-full min-h-0 flex-none",
            "data-library-nav": "",
            onresize: height_resize(height),
            {cells}
        }
    }
}

/// The Settings screen's row (design D7): the screen in the Library column's
/// place, and the right-edge navigation rail beside it, which the mode resolves
/// away on the Mini screen. The row is the window's panel row, so the rail
/// stands at the window's right edge under the same global header.
pub(super) fn settings_screen_row(arrangement: GuiArrangement, nav: Option<LibraryNav>) -> Element {
    rsx! {
        SettingsScreen { arrangement }
        if let Some(nav) = nav {
            LibraryNavigation {
                mode: nav.mode,
                facts: nav.facts,
                fallback_height: nav.fallback_height,
            }
        }
    }
}

/// The playback panel the window root paints for the Library column: the panel
/// over `container` while that is `Some` — exactly when the window root paints
/// the Library column's panel (queue column hidden, no Settings screen) — and
/// nothing otherwise.
pub(super) fn library_playback_panel(container: Option<LayoutSize>) -> Element {
    match container {
        Some(container) => rsx! {
            LibraryPlaybackPanel { container }
        },
        None => rsx! {},
    }
}

/// The Library panel's slot (design D8): the Playlists, Snapcast, or Reader
/// screen while one shows, the active destination's Library panel while the
/// window holds one, and nothing otherwise. The Queue divider and the Queue
/// column mount after it.
/// The miniview's rail mounts at its left edge (design D3), inside the row the
/// column measures, so the 52 px it takes never reaches the queue. `nav` stands
/// the right edge's navigation in the row's last cell (change
/// `gui-library-navigation-sidebar` design D1, D2), and takes its room from the
/// screens that paint content beside it (design D6).
/// `reader` is the book the window has open (design D5 of
/// `add-opds-ebook-reader`), which the Reader screen paints and the other
/// screens leave alone.
pub(super) fn library_column(
    visible: bool,
    screen: Option<SlotScreen>,
    has_library_list: bool,
    arrangement: GuiArrangement,
    widths: PanelWidths,
    mini_browse: bool,
    mount: Option<LibraryRail>,
    nav: Option<LibraryNav>,
    reader: Option<ReaderMount>,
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
        // The Snapcast screen takes the same slot, with the Queue to its left,
        // and paints its rows at the width the right-edge navigation leaves it
        // (design D6).
        let mode = nav.as_ref().map_or(RightNavMode::None, |nav| nav.mode);
        rsx! {
            SnapcastScreen {
                library_column: nav_column_width(widths.library_column, mode),
            }
        }
    } else if screen == Some(SlotScreen::Reader) {
        // The reader takes the same slot (design D5, D7 of
        // `add-opds-ebook-reader`): the chapter its book opens at paints in the
        // box. No book open paints the box alone, so a surface the GUI does not
        // present stays absent.
        rsx! {
            div {
                class: "flex min-h-0 min-w-0 flex-1 flex-col",
                "data-reader-slot": "",
                {reader_pane(reader)}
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
    // The row the navigation stands in: the left rail first, the column, and the
    // right edge's navigation last, which measures its own height.
    let nav_cell = nav.map(|nav| {
        rsx! {
            LibraryNavigation {
                mode: nav.mode,
                facts: nav.facts,
                fallback_height: nav.fallback_height,
            }
        }
    });
    let Some(mount) = mount else {
        return match nav_cell {
            Some(nav_cell) => rsx! {
                div {
                    class: "flex min-h-0 min-w-0 flex-1",
                    {column}
                    {nav_cell}
                }
            },
            None => column,
        };
    };
    let height = mount.height.cloned().unwrap_or(mount.fallback_height);
    let resize = height_resize(mount.height);
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1",
            onresize: resize,
            {rail(mount.facts, height)}
            {column}
            if let Some(nav_cell) = nav_cell {
                {nav_cell}
            }
        }
    }
}

/// The reader's mount in the Library panel's slot (design D5 of
/// `add-opds-ebook-reader`): one chapter or page of the book the window has
/// open, and nothing while it has opened none.
///
/// The book the core opened becomes the mount the reader paints, and the
/// reader's own controls write the window's two facts (design D7) and report
/// the positions it reaches (design D8), so the host owns both.
fn reader_pane(mount: Option<ReaderMount>) -> Element {
    let Some(mount) = mount else {
        return rsx! {};
    };
    rsx! {
        ReaderHost { mount }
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

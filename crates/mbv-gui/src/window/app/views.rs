//! The view and header helpers of the window root (`window/app.rs`): the Mini
//! panel pick, the pinned and Mini column rules, the header's press rule, and
//! the header facts it reads. Moved out of the root to
//! keep it under the push-time line cap; the root imports every name it uses.

use dioxus_native::prelude::*;
use mbv_core::service_runtime::ServiceState;

use super::render::SlotScreen;
use crate::bridge::frame::library::{GuiLibraryPinFrame, GuiLibraryTabFrame};
use crate::window::arrangement::{GuiArrangement, LIBRARY_SIDEBAR_WIDTH_PX, NAV_RAIL_WIDTH_PX};
use crate::window::components::library_top_bar::{HOME_POSITION, HeaderPress, HeaderScreen};
use crate::window::components::reader::{ReaderKeys, ReaderRequest};
use crate::window::pin::state::{PinState, PinnedView, pinned_header_press};
use crate::window::sections::Sections;

/// The screen the window shows in place of the Library panel (design D2, D8):
/// the Playlists screen, the Settings screen, or the Snapcast screen while it
/// shows, and none otherwise. The core closes one when another opens, except
/// that Settings opens over the Snapcast screen.
#[must_use]
pub(crate) fn header_screen(
    playlists_open: bool,
    settings_open: bool,
    snapcast_open: bool,
) -> Option<HeaderScreen> {
    if playlists_open {
        Some(HeaderScreen::Playlists)
    } else if settings_open {
        Some(HeaderScreen::Settings)
    } else if snapcast_open {
        Some(HeaderScreen::Snapcast)
    } else {
        None
    }
}

/// The panel the Mini arrangement shows (design D8): the Queue until a press
/// on a destination tab shows the Library in its place. Every other
/// arrangement shows both columns, so only Mini reads this value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MiniView {
    /// The Queue column alone, the mounted value.
    #[default]
    Queue,
    /// The Library panel in the Queue column's place.
    Library,
}

/// The view the Mini arrangement paints (design D8): the mounted pick, except
/// while the Playlists screen shows. The screen takes the Library panel's
/// slot, and Mini paints that slot on the Library pick only, so the screen
/// would open invisibly in the Queue view otherwise — its control and the
/// `playlists_open` action reach it in every arrangement, and the mounted pick
/// changes only on a destination press. The pick stays untouched, so closing
/// the screen returns to it.
#[must_use]
pub(crate) fn painted_view(view: MiniView, screen_open: bool) -> MiniView {
    if screen_open { MiniView::Library } else { view }
}

/// Whether the Queue column shows (design D8): every arrangement but Mini
/// shows it beside the Library panel, and Mini shows the view's pick.
#[must_use]
pub(crate) fn queue_column_shows(
    panel_shows: bool,
    arrangement: GuiArrangement,
    view: MiniView,
) -> bool {
    !panel_shows || arrangement != GuiArrangement::Mini || view == MiniView::Queue
}

/// Whether the Library panel shows (design D8): its content must be present,
/// and Mini shows it only while the view picks it.
#[must_use]
pub(crate) fn library_column_shows(
    panel_shows: bool,
    arrangement: GuiArrangement,
    view: MiniView,
) -> bool {
    panel_shows && (arrangement != GuiArrangement::Mini || view == MiniView::Library)
}

/// Whether the pinned window shows the Full view, which paints no rail beside
/// either column (design D3 of `add-miniview-navigation-rail`).
#[must_use]
fn full_view(pin: PinState) -> bool {
    matches!(
        pin,
        PinState::Pinned {
            view: PinnedView::Full,
            ..
        }
    )
}

/// Whether the navigation rail mounts beside the Library column (design D3 of
/// `add-miniview-navigation-rail`; spec *The miniview shows a navigation
/// rail*): in the miniview, while that column shows, and never on the Full view
/// or while the panel is collapsed to its own rail. The rail takes 52 px of the
/// column at all times, so no rail action changes the queue's size.
///
/// `queue_visible` is the Queue column's own fact, and it is what decides
/// whether the collapsed rail paints at all: that rail is the Queue panel's, so
/// a window collapsed with no Queue column beside it paints no rail to be hidden
/// for. Hiding our rail on the bare collapse toggle would leave the Mini Library
/// view — no tab strip there — with no way back to the Queue.
#[must_use]
pub(crate) fn library_rail_shows(
    arrangement: GuiArrangement,
    pin: PinState,
    library_visible: bool,
    queue_visible: bool,
    collapsed: bool,
) -> bool {
    // The panel's own collapse gate (`library_visible || pinned`) holds whenever
    // this rail mounts, so the toggle alone decides beside a mounted Queue
    // column.
    let collapsed_rail_paints = collapsed && queue_visible;
    arrangement == GuiArrangement::Mini
        && library_visible
        && !full_view(pin)
        && !collapsed_rail_paints
}

/// Whether the navigation rail mounts beside the Queue column (the same
/// requirement): in the miniview or in the pinned Queue view, whichever
/// arrangement the column resolves, and never on the Full view, which has no
/// rail even while no Library content stands beside the Queue. The unpinned
/// Narrow and Wide arrangements show the Queue column alone only while no
/// Library content stands beside it, and that bare column still shows no rail.
/// The column's other mounting fact — the toolbar sits in it — is the root's
/// `mini_bar`, read apart from this one, because the Full view keeps that
/// toolbar and the bare unpinned column keeps it too.
#[must_use]
pub(crate) fn queue_rail_shows(arrangement: GuiArrangement, pin: PinState) -> bool {
    let pinned = matches!(pin, PinState::Pinned { .. });
    !full_view(pin) && (arrangement == GuiArrangement::Mini || pinned)
}

/// Where the Library column's right edge stands its navigation (change
/// `gui-library-navigation-sidebar` design D1): the Library sidebar while the
/// Wide Library paints no Hero, and the navigation rail wherever a right edge
/// stands beside content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RightNavMode {
    /// No right-edge navigation paints.
    None,
    /// The Library sidebar: the Service groups of the presented destinations.
    Sidebar,
    /// The navigation rail, whose floor carries the Wide Hero's expand control
    /// while `hero_collapsed` (design D4).
    Rail {
        /// Whether the Wide Hero pane is collapsed to the rail.
        hero_collapsed: bool,
    },
}

impl RightNavMode {
    /// Whether this mode paints a navigation at all.
    #[must_use]
    pub(crate) fn mounted(self) -> bool {
        self != Self::None
    }
}

/// The width a slot screen paints its content at (design D6): the Library
/// column less the room the right-edge navigation takes beside it. The Library
/// panel and the Playlists screen keep the width they are handed, because the
/// rail and the sidebar stand beside the column and not inside their content.
#[must_use]
pub(crate) fn nav_column_width(library_column: f32, mode: RightNavMode) -> f32 {
    match mode {
        RightNavMode::None => library_column,
        RightNavMode::Sidebar => library_column - LIBRARY_SIDEBAR_WIDTH_PX,
        RightNavMode::Rail { .. } => library_column - NAV_RAIL_WIDTH_PX,
    }
}

/// The Wide Library panel's Hero, whose pane takes the column's right edge while
/// it shows (design D1, D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WideHero {
    /// The active destination carries no Hero: the Wide list has the right edge
    /// to itself.
    Absent,
    /// The Hero pane paints beside the list.
    Expanded,
    /// The user collapsed the pane to the rail, whose floor then carries its
    /// expand control.
    Collapsed,
}

impl WideHero {
    /// The Hero an active destination carries: `presents` is whether the section
    /// holds one, and `collapsed` is the pane's collapse, which rides unused
    /// while no Hero shows.
    #[must_use]
    pub(crate) fn of(presents: bool, collapsed: bool) -> Self {
        match (presents, collapsed) {
            (false, _) => Self::Absent,
            (true, false) => Self::Expanded,
            (true, true) => Self::Collapsed,
        }
    }
}

/// The facts the right edge's navigation resolves from (design D1): the screens,
/// the arrangements, the pinned view, the slot the Library column holds, and the
/// Wide Hero's own fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RightNavFacts {
    /// Whether the Settings screen takes the panel row.
    pub settings_open: bool,
    /// The arrangement the Settings screen measures, which decides whether the
    /// screen stands a rail of its own.
    pub settings_arrangement: GuiArrangement,
    /// The arrangement the Library column paints.
    pub arrangement: GuiArrangement,
    /// The pinned view, whose Queue view stands no right edge.
    pub pin: PinState,
    /// The screen that takes the Library panel's slot, `None` on the list.
    pub slot: Option<SlotScreen>,
    /// Whether the reader's focus mode fills the window.
    pub reader_focus: bool,
    /// The Wide Hero the active destination carries.
    pub hero: WideHero,
}

/// The navigation the right edge stands (design D1): the Settings screen's own
/// rail, and otherwise the Library column's, which the Mini arrangement, the
/// pinned Queue view, and the reader's focus mode leave with no right edge of
/// its own.
#[must_use]
pub(crate) fn right_nav_mode(facts: RightNavFacts) -> RightNavMode {
    // The Settings screen takes the panel row, and the rail stands at its right
    // edge as it does beside the Library column (design D7). The Mini screen
    // fills the window, so it stands none.
    if facts.settings_open {
        return if facts.settings_arrangement == GuiArrangement::Mini {
            RightNavMode::None
        } else {
            RightNavMode::Rail {
                hero_collapsed: false,
            }
        };
    }
    // Mini and the pinned Queue view show one column at a time, and the Queue
    // column stands no navigation at its right edge.
    if facts.arrangement == GuiArrangement::Mini
        || matches!(
            facts.pin,
            PinState::Pinned {
                view: PinnedView::Queue,
                ..
            }
        )
    {
        return RightNavMode::None;
    }
    // Focus mode fills the window with the reader, which stands no right edge
    // beside it.
    if facts.reader_focus {
        return RightNavMode::None;
    }
    let narrow = facts.arrangement == GuiArrangement::Narrow;
    // The rail as a screen's or a Narrow column's right edge paints it: no Hero
    // floor, because no Hero pane stands beside it.
    let rail = RightNavMode::Rail {
        hero_collapsed: false,
    };
    match facts.slot {
        // The Playlists and Reader screens take the Library panel's slot, and
        // the rail stands beside them.
        Some(SlotScreen::Playlists | SlotScreen::Reader) => rail,
        // A Narrow right edge has room for the rail alone: beside a library
        // catalog, and beside the list a Wide column pairs with a Hero.
        Some(SlotScreen::Snapcast) | None if narrow => rail,
        // A Wide library catalog reads in the sidebar.
        Some(SlotScreen::Snapcast) => RightNavMode::Sidebar,
        // The Wide list: the sidebar has the right edge while no Hero takes it,
        // and the rail stands where the Hero pane would, its floor carrying the
        // pane's expand control while the user collapsed it (design D4).
        None => match facts.hero {
            WideHero::Absent => RightNavMode::Sidebar,
            WideHero::Expanded => rail,
            WideHero::Collapsed => RightNavMode::Rail {
                hero_collapsed: true,
            },
        },
    }
}

/// The window's answer to a section press (design D8): the reader closes on a
/// destination press while it holds the Library panel's slot, so it reports the
/// position it left (`ProgressKind::Close`) before the slot clears, and a pinned
/// Full view stays open because the press covered the destination the reader
/// shows. The header's own rule then answers the same press with the reader's
/// covering fact.
pub(crate) fn destination_opened(
    press: HeaderPress,
    reader_open: bool,
    keys: &mut Signal<ReaderKeys>,
    arrangement: GuiArrangement,
    pin_state: &mut Signal<PinState>,
    view: &mut Signal<MiniView>,
    current_tab: Option<usize>,
    home_active: bool,
) {
    if reader_open && matches!(press, HeaderPress::Destination(_)) {
        keys.write().request = Some(ReaderRequest::Close);
    }
    destination_pressed(
        arrangement,
        pin_state,
        view,
        press,
        current_tab,
        home_active,
        reader_open,
    );
}

/// The window's answer to a header press (design D8, D7 *Header*). A
/// destination tab or the Home icon names its position, and the Playlists icon
/// names its screen's state. `already_active` is the press's own active fact:
/// the destination's, or the screen's. The rule is the same for every press.
///
/// `reader_open` is whether the reader holds the Library panel's slot: it covers
/// the destination it opened on, so that destination's press is no press on the
/// content already showing, and the view stays where it is while the reader
/// closes (`destination_opened`, design D8).
///
/// While the window is pinned, the press follows `pinned_header_press`, in every
/// arrangement: the Queue view browses in place, and the Full view closes on a
/// press on its active destination. Unpinned, Mini takes the Library panel into
/// the Queue column's place: while the Library shows, a press on the already
/// active destination's own control — its tab, or the Home icon while the Home
/// content is present — puts the Queue back, so that control is the
/// Queue/Library toggle there. The navigation rail's Queue section selects
/// the Queue view in both pinned and unpinned windows. The Playlists screen
/// never moves the Mini pick (`painted_view` shows it), so its press leaves the
/// pick alone, and closing the screen returns to it. Every other arrangement
/// paints both columns, so the press leaves the view alone.
pub(crate) fn destination_pressed(
    arrangement: GuiArrangement,
    pin_state: &mut Signal<PinState>,
    view: &mut Signal<MiniView>,
    press: HeaderPress,
    current_tab: Option<usize>,
    home_active: bool,
    reader_open: bool,
) {
    let state = *pin_state.peek();
    let already_active = match press {
        HeaderPress::Destination(HOME_POSITION) => home_active && !reader_open,
        // The reader covers the destination it opened on, so a press on that
        // destination is a press on the content the reader hides: it closes the
        // book and leaves the view alone (design D8).
        HeaderPress::Destination(pressed) => current_tab == Some(pressed) && !reader_open,
        HeaderPress::Playlists { screen_shows } => screen_shows,
        // The Queue row names no destination, so its press carries no active
        // fact, and the rule reads none for it.
        HeaderPress::Queue => false,
    };
    if let PinState::Pinned { view: pinned, pick } = state {
        let (pinned, pick) = pinned_header_press(pinned, pick, press, already_active);
        let next = PinState::Pinned { view: pinned, pick };
        if next != state {
            pin_state.set(next);
        }
        return;
    }
    if matches!(press, HeaderPress::Queue) {
        if arrangement == GuiArrangement::Mini {
            view.set(MiniView::Queue);
        }
        return;
    }
    if arrangement != GuiArrangement::Mini || matches!(press, HeaderPress::Playlists { .. }) {
        return;
    }
    let showing_library = *view.peek() == MiniView::Library;
    view.set(if showing_library && already_active {
        MiniView::Queue
    } else {
        MiniView::Library
    });
}

/// The global header's facts (design D7): the presented destination tabs, the
/// active one, whether the Home content is present, and the Snapcast toggle's
/// facts. The header paints the same sections the Library panel narrows for
/// its lists, so the two cannot name different destinations.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeaderFacts {
    /// The presented destination tabs in catalog order.
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position, or `None` while no tab is active.
    pub current_tab: Option<usize>,
    /// Whether the Home content is present, which the Home icon marks.
    pub home_active: bool,
    /// The Snapcast facts the top bar's Connect-to-Snapserver toggle paints.
    pub snapcast: SnapcastToggleFacts,
}

/// The top bar's Connect-to-Snapserver toggle's facts (user decision
/// 2026-12-02): the shortcut paints the play-here preference and is disabled
/// while Snapcast has no saved setup, or while the Service is disabled (change
/// `per-source-settings-pages`, design D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapcastToggleFacts {
    /// Whether the Service is enabled: the play-here control requires an
    /// enabled Service beside a saved setup.
    pub enabled: bool,
    /// Whether Snapcast has a saved setup, which enables the toggle.
    pub configured: bool,
    /// Whether the local Owner process runs this machine's Snapclient: the
    /// toggle's state, which the status tone marks.
    pub play_here: bool,
}

impl SnapcastToggleFacts {
    /// Whether the play-here control acts: an enabled Service with a saved
    /// setup, so the preference it flips has something to apply to (design D8).
    #[must_use]
    pub fn acts(self) -> bool {
        self.enabled && self.configured
    }
}

/// The Snapcast toggle's facts from the frame the core sends (design D8 of
/// `per-source-settings-pages`). The top bar's Connect-to-Snapserver control
/// and the pinned rail's Snapcast quick toggle both read them, so the enabled
/// and configured rules have one owner.
#[must_use]
pub(crate) fn snapcast_facts(sections: &Sections) -> SnapcastToggleFacts {
    let snapcast = sections.snapcast.cloned();
    SnapcastToggleFacts {
        // A disabled Service's runtime state is `Disabled`, so the frame's own
        // state is the enabled fact the toggle reads.
        enabled: snapcast.state != ServiceState::Disabled,
        configured: snapcast.host.is_some(),
        play_here: snapcast.play_here,
    }
}

/// Read the header's facts from the sections the frame carries.
#[must_use]
pub(crate) fn header_facts(sections: &Sections) -> HeaderFacts {
    let section = sections.library.cloned();
    HeaderFacts {
        tabs: section
            .as_ref()
            .map(|section| section.tabs.clone())
            .unwrap_or_default(),
        current_tab: section.as_ref().and_then(|section| section.current_tab),
        home_active: section.as_ref().is_some_and(|section| section.home_active),
        snapcast: snapcast_facts(sections),
    }
}

/// The navigation rail's data (`add-miniview-navigation-rail` design D3): the
/// sections it lists in rail order, the active one, the pins that lead it
/// (design D5), and the screen and Queue facts its current mark reads. The rail's
/// own set index is the Library store's, which its presses move, so the mount
/// hands it no copy of it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RailFacts {
    /// The presented destination tabs in catalog order.
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position, `None` while no tab is active.
    pub current_tab: Option<usize>,
    /// The pinned sections in pin order, as the core resolved them: a pin that
    /// names no presented destination is absent here.
    pub pins: Vec<GuiLibraryPinFrame>,
    /// The screen that shows in place of the Library panel (design D2, D8): the
    /// Playlists section marks itself current on it, and no tab does on the
    /// Playlists screen.
    pub screen: Option<HeaderScreen>,
    /// Whether the Queue column shows: the Queue section marks itself current on
    /// it.
    pub queue_active: bool,
    /// A section press reported to the root, which shows the Library in place of
    /// the Queue while the Mini arrangement holds (design D8).
    pub on_destination_opened: Option<Callback<HeaderPress>>,
}

/// Read the navigation rail's data, with `tabs` the presented destinations the
/// caller already holds (design D7 of `move-playback-header-into-queue-footer`):
/// the section's own active tab and pins (design D5), so the rail and the
/// toolbar cannot name different destinations.
#[must_use]
pub(crate) fn rail_facts(
    sections: &Sections,
    tabs: Vec<GuiLibraryTabFrame>,
    screen: Option<HeaderScreen>,
    queue_active: bool,
    on_destination_opened: Option<Callback<HeaderPress>>,
) -> RailFacts {
    let section = sections.library.cloned();
    RailFacts {
        tabs,
        current_tab: section.as_ref().and_then(|section| section.current_tab),
        pins: section
            .map(|section| section.rail_pins.clone())
            .unwrap_or_default(),
        screen,
        queue_active,
        on_destination_opened,
    }
}

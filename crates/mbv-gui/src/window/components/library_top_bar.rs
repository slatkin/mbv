//! The window's global header (`replace-tauri-with-blitz` task 7.1, the port of
//! `LibraryTopBar`; add-gui-library-panel design D2, D12; design D7 of
//! `move-playback-header-into-queue-footer`; BAR BASE's `top-bar` look,
//! `gui-component-architecture` task 4.12): the root mounts it above the
//! panel row, across the full window width, in every arrangement — the
//! Settings screen included, so that screen paints below the same tab bar as
//! every other one. It paints the canvas's Home icon, then one tab
//! per presented destination in the frame's catalog order, with the active
//! destination's tab marked current. The icon is current while the Home
//! content is present (the destinations are exclusive), and a press on the
//! icon or on a tab sends the open-destination command with that destination's
//! own position.
//!
//! The bar carries the Library pointer zone (design D7): the pointer over the
//! header is over the Library, so a key pressed there routes as it does over
//! the Library column. A destination press also reports to the root, which
//! shows the Library in place of the Queue while the Mini arrangement holds
//! (design D8).
//!
//! In the Mini arrangement the destination tabs paint as one dropdown in the
//! strip's place (user request 2026-11-25): the trigger names the current tab,
//! and its rows are the same tabs in the same order. QUEUE leads the rows, and
//! the trigger and QUEUE row show while the Queue column shows (user request
//! 2026-12-19). The Home and Playlists icons stay beside it.
//!
//! The Search control sits at the bar's right end, before the Settings
//! control (user request 2026-11-19). It paints a Search icon at rest, and the
//! field inline in the bar once a press or `Ctrl+K` expands it (user request
//! 2026-11-30). It paints on every screen but the Settings screen: the screen's
//! key router takes every key, so a field mounted there could not be walked, and
//! `Ctrl+K` keeps its core effect. The Connect-to-Snapserver shortcut sits just
//! left of the Settings control in every arrangement (user decision 2026-12-02):
//! its press flips the Connect-to-Snapserver toggle, its tone marks the toggle's
//! state, and Snapcast without a saved setup leaves it disabled. The Pin control
//! sits at the bar's trailing edge while it shows, with the Settings control
//! just inside it (user request 2026-11-30); the Pin press sends the re-dock
//! request, and a Settings press opens the Settings screen at Services while it
//! is closed, so the pointer has its own way into the screen and the same
//! control back out of it.
//!
//! Every part of the bar is BAR BASE data: the Home, Playlists, and Settings
//! routes and the Snapcast shortcut are icon controls, the tab strip is the
//! bar's tab slot with its
//! overflow window, the Mini dropdown is a menu slot, and the Search control is
//! the bar's one stateful content slot.
//!
//! The Pin control sits beside the Settings control while a panel host is in
//! context (`gui-pin-window` design D7). Its press sends the re-dock request
//! through the shell proxy (design D5); the press never changes the pin state.
//!
//! While the window is pinned, a Close control sits outside the Pin control. Its
//! press sends `ShellCommand::CloseCurrent` through the shell proxy, the same
//! close the window's Quit takes. An unpinned window shows none: the compositor
//! closes it.

use std::rc::Rc;

use blitz_shell::{BlitzShellEvent, BlitzShellProxy};
use dioxus_native::prelude::*;

use crate::bridge::frame::library::GuiLibraryTabFrame;
use crate::bridge::playlists::GuiPlaylistsCommand;
use crate::bridge::settings::GuiSettingsCommand;
use crate::gui_core::{GuiLibraryIcon, GuiSnapcastCommand};
use crate::window::app::SnapcastToggleFacts;
use crate::window::components::bar::{
    Bar, BarIcon, BarLook, BarMenu, BarMenuKind, BarSlot, BarTab, BarTabsProps,
};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButtonLook, IconButtonTone};
use crate::window::components::library_dropdown::LibraryDropdownProps;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuMark, chosen_flags};
use crate::window::components::snapcast::CONNECT_TO_SNAPSERVER_LABEL;
use crate::window::launch::ShellCommand;
use crate::window::library::state::LibraryState;
use crate::window::pin::host::PinAvailability;
use crate::window::pin::request::redock_event;
use crate::window::pin::state::PinState;
use crate::window::pointer_target::PointerZone;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;

/// A header press the root answers (design D7 *Header*, D8). A destination
/// control names its position; the Playlists icon names its screen's state
/// before the press, which is the active fact its press reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderPress {
    /// A destination tab, or the Home icon at [`HOME_POSITION`].
    Destination(usize),
    /// The Playlists icon, with whether its screen shows before the press.
    Playlists { screen_shows: bool },
    /// The Mini destination dropdown's QUEUE row.
    Queue,
}

/// A screen the window shows in place of the Library panel, which the bar
/// marks and whose own control it presses. The screens never show together, so
/// one fact names both (design D2, D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderScreen {
    /// The Playlists screen, which the Playlists icon opens and closes.
    Playlists,
    /// The Settings screen, which the Settings control opens and closes.
    Settings,
    /// The Snapcast screen, which the Snapcast icon's right-click opens and
    /// closes.
    Snapcast,
}

/// The props of the Library top bar (the `LibraryTopBar` props, in
/// order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibraryTopBarProps {
    /// The presented destination tabs in catalog order (design D2).
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position, or `None` while the active destination is
    /// not one of the tabs (design D2): Home, every destination the GUI does
    /// not present yet, and every screen of [`HeaderScreen`], whose own
    /// control marks itself instead.
    pub current_tab: Option<usize>,
    /// Whether the Home content is present (design D12): the Home icon
    /// marks itself current on it alone.
    #[props(default)]
    pub home_active: bool,
    /// The screen that shows in place of the Library panel, whose own control
    /// marks itself current, as the Home icon does on its content. The
    /// Settings control's press closes that screen instead of opening it, so
    /// the bar's own trail is the pointer's way back out.
    #[props(default)]
    pub screen: Option<HeaderScreen>,
    /// The Connect-to-Snapserver shortcut's facts: the toggle's state and
    /// whether Snapcast has a saved setup. No default: a mount that leaves
    /// the facts out would paint a permanently disabled shortcut.
    pub snapcast: SnapcastToggleFacts,
    /// A header press reported to the root (design D8): a destination press
    /// carries its position, and the Playlists icon's press carries its
    /// screen's state. The root shows the Library in place of the Queue while
    /// the Mini arrangement holds, and the active control puts the Queue back.
    #[props(default)]
    pub on_destination_opened: Option<Callback<HeaderPress>>,
    /// Whether the Mini arrangement holds: the tabs paint as one dropdown.
    #[props(default)]
    pub mini: bool,
    /// Whether the Queue view shows in Mini: the destination dropdown marks
    /// QUEUE and its trigger names it.
    #[props(default)]
    pub queue_active: bool,
}

/// The destination dropdown's trigger label while no tab is current (Home,
/// or a screen other than Playlists).
const DESTINATIONS_LABEL: &str = "Libraries";

/// Key for the Playlists entry inside the Mini destination dropdown.
const PLAYLISTS_DROPDOWN_KEY: &str = "playlists";

/// Key for the Queue entry inside the Mini destination dropdown.
const QUEUE_DROPDOWN_KEY: &str = "queue";

/// One destination row, marked as the selected radio row.
fn destination_row(label: String, key: String, selected: bool) -> MenuEntry {
    let row_key = key.clone();
    MenuEntry {
        label,
        key: Some(key),
        mark: Some(MenuMark::Radio(selected)),
        mark_attrs: vec![Attribute::new(
            "data-library-destinations-mark",
            "",
            None,
            false,
        )],
        flags: chosen_flags(selected),
        attrs: vec![Attribute::new(
            "data-library-destinations-row",
            row_key,
            None,
            false,
        )],
        ..MenuEntry::default()
    }
}

/// The destination dropdown's rows: Queue first, then one per tab in catalog
/// order, then Playlists (since the Playlists icon is hidden in Mini view).
fn destination_rows(
    tabs: &[GuiLibraryTabFrame],
    current_tab: Option<usize>,
    queue_active: bool,
    playlists_active: bool,
) -> Vec<MenuEntry> {
    let mut entries = Vec::with_capacity(tabs.len() + 2);
    entries.push(destination_row(
        "Queue".to_owned(),
        QUEUE_DROPDOWN_KEY.to_owned(),
        queue_active,
    ));
    entries.extend(tabs.iter().map(|tab| {
        let selected = !queue_active && !playlists_active && Some(tab.position) == current_tab;
        destination_row(tab.label.clone(), tab.position.to_string(), selected)
    }));
    entries.push(destination_row(
        "Playlists".to_owned(),
        PLAYLISTS_DROPDOWN_KEY.to_owned(),
        !queue_active && playlists_active,
    ));
    entries
}

/// The Mini arrangement's destination dropdown, in the tab strip's place: a
/// row press opens that destination (or Playlists), and closes the popover.
fn destinations_dropdown(
    library: &LibraryState,
    tabs: &[GuiLibraryTabFrame],
    current_tab: Option<usize>,
    queue_active: bool,
    playlists_active: bool,
    on_destination_opened: Option<Callback<HeaderPress>>,
) -> BarMenu {
    let label = if queue_active {
        "Queue".to_owned()
    } else if playlists_active {
        "Playlists".to_owned()
    } else {
        tabs.iter()
            .find(|tab| Some(tab.position) == current_tab)
            .map_or_else(|| DESTINATIONS_LABEL.to_owned(), |tab| tab.label.clone())
    };
    let open = library.ui.cloned().destinations.is_open();
    let toggle_library = library.clone();
    let on_toggle = Callback::new(move |()| toggle_library.toggle_destinations_dropdown());
    let inside_library = library.clone();
    let on_inside_press = Callback::new(move |()| inside_library.close_library_row_menu());
    let select_library = library.clone();
    let on_select = Callback::new(move |key: String| {
        select_library.close_destinations_dropdown();
        if key == QUEUE_DROPDOWN_KEY {
            // A destination row closes the Playlists screen before its view
            // opens; QUEUE does the same.
            select_library.link.playlists(GuiPlaylistsCommand::Close);
            if let Some(opened) = on_destination_opened {
                opened.call(HeaderPress::Queue);
            }
            return;
        }
        if key == PLAYLISTS_DROPDOWN_KEY {
            open_playlists(&select_library, playlists_active, on_destination_opened);
            return;
        }
        let Ok(position) = key.parse::<usize>() else {
            return;
        };
        open_destination(&select_library, position, on_destination_opened);
    });
    BarMenu::new(LibraryDropdownProps {
        label,
        open,
        entries: destination_rows(tabs, current_tab, queue_active, playlists_active),
        aria_label: "Library destination",
        trigger_attr: "data-library-destinations-trigger",
        menu_attr: "data-library-destinations-menu",
        filter: None,
        on_toggle,
        on_select,
        on_inside_press,
        align_end: false,
    })
    .kind(BarMenuKind::Tabs)
    .attrs(vec![Attribute::new(
        "data-library-tabs-menu",
        "",
        None,
        false,
    )])
}

/// Home's own position in the destination order (design D2): the Home icon
/// opens it, and the window reads the position to tell a Home press from a tab
/// press.
pub(crate) const HOME_POSITION: usize = 0;

/// Open the destination tab at `position` (design D2): the Home icon opens
/// [`HOME_POSITION`]. The window's own report follows the command and carries
/// the pressed position (design D8).
fn open_destination(
    library: &LibraryState,
    position: usize,
    on_destination_opened: Option<Callback<HeaderPress>>,
) {
    // A destination opens over the Playlists screen: the screen closes first
    // (a close with the screen shut changes nothing).
    library.link.playlists(GuiPlaylistsCommand::Close);
    library.open_destination(position);
    if let Some(on_destination_opened) = on_destination_opened {
        on_destination_opened.call(HeaderPress::Destination(position));
    }
}

/// The command a Settings press sends: open the screen at Services
/// (design D11 *Mouse-centric*), or close it while it already shows, so the
/// one control both enters and leaves the screen the pointer can see beneath
/// the bar.
fn settings_press(active: bool) -> GuiSettingsCommand {
    if active {
        GuiSettingsCommand::Close
    } else {
        GuiSettingsCommand::Open
    }
}

/// Send the Settings command a Settings press asks for.
fn open_settings(library: &LibraryState, active: bool) {
    library.link.settings(settings_press(active));
}

/// The Settings control's own attributes: its marker, and the current mark
/// while the screen shows, as the Home and Playlists icons mark theirs.
fn settings_attrs(active: bool) -> Vec<Attribute> {
    let mut attrs = vec![Attribute::new("data-library-settings", "", None, false)];
    if active {
        attrs.push(Attribute::new("aria-current", "page", None, false));
    }
    attrs
}

/// Open the Playlists screen, and close it while it shows — the
/// `playlists_open` action's toggle: the icon beside Home is the screen's
/// route. The root hears the press with the screen's state before it.
fn open_playlists(
    library: &LibraryState,
    screen_shows: bool,
    on_destination_opened: Option<Callback<HeaderPress>>,
) {
    library.link.playlists(GuiPlaylistsCommand::Toggle);
    if let Some(on_destination_opened) = on_destination_opened {
        on_destination_opened.call(HeaderPress::Playlists { screen_shows });
    }
}

/// The bar's route icon at `glyph`: the Home and Playlists marks share one
/// look, and each marks itself current in the tab hue.
fn route_icon(
    glyph: ControlGlyph,
    label: &str,
    current: bool,
    active_attr: &'static str,
    onpress: Callback<()>,
) -> BarSlot {
    let mut attrs = vec![Attribute::new(active_attr, "", None, false)];
    if current {
        attrs.push(Attribute::new("aria-current", "page", None, false));
    }
    let look = if glyph == ControlGlyph::Home {
        IconButtonLook::TopBarHome
    } else {
        IconButtonLook::TopBar
    };
    BarSlot::Icon(BarIcon {
        glyph,
        label: label.to_owned(),
        tooltip: label.to_owned(),
        look,
        tone: if current {
            IconButtonTone::Selected
        } else {
            IconButtonTone::Look
        },
        disabled: false,
        spin: false,
        onpress: Some(onpress),
        onsecondary: None,
        attrs,
    })
}

/// The top bar's Connect-to-Snapserver toggle icon (user decision
/// 2026-12-02): the same glyph the route icons paint, marked selected while
/// this machine's Snapclient runs (the toggle's on state), and disabled while
/// Snapcast has no saved setup or its Service is disabled (change
/// `per-source-settings-pages`, design D8). Its two presses stay its own: the
/// primary flips the toggle, and the secondary opens the Snapcast screen — both
/// on the icon itself, so the surface behind it resolves neither (design D1 of
/// `gui-tooltips`).
fn snapcast_toggle_icon(
    facts: SnapcastToggleFacts,
    onpress: Callback<()>,
    onsecondary: Callback<()>,
) -> BarSlot {
    BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::Snapcast,
        label: CONNECT_TO_SNAPSERVER_LABEL.to_owned(),
        tooltip: "Snapcast".to_owned(),
        look: IconButtonLook::TopBarTrail,
        tone: if facts.play_here {
            IconButtonTone::Selected
        } else {
            IconButtonTone::Look
        },
        disabled: !facts.acts(),
        spin: false,
        onpress: facts.acts().then_some(onpress),
        // The right press stops at the icon whether the shortcut acts or not,
        // so the surface behind it never resolves the same press as its own
        // context gesture; the disabled control runs no callback (`IconButton`).
        onsecondary: Some(onsecondary),
        attrs: vec![Attribute::new("data-library-snapcast", "", None, false)],
    })
}

/// Whether a Pin press asks for the pinned state: the opposite of `state`.
fn press_pins(state: PinState) -> bool {
    matches!(state, PinState::Unpinned)
}

/// Whether the header shows its Close control: only while the window is pinned,
/// because the compositor's own close covers an unpinned window (spec *A pinned
/// window can be closed*).
fn close_available(state: PinState) -> bool {
    matches!(state, PinState::Pinned { .. })
}

/// The contexts a Pin press reads when it computes the panel options (design
/// D5 step 1): the panel's live toggles, which carry the `[panel]` config, and
/// the dragged widths. The root provides both; a header without them has no
/// Pin press to answer.
#[derive(Clone)]
struct PinInputs {
    sections: Sections,
    widths: PanelWidthsStore,
}

/// Send the re-dock request a Pin or Unpin press asks for (design D5). The
/// press computes the panel options from the state it reads now (design D5
/// step 1). Without a shell proxy or the press's inputs the press has no
/// channel, so it does nothing.
fn request_redock(shell: Option<&BlitzShellProxy>, inputs: Option<&PinInputs>, state: PinState) {
    let (Some(shell), Some(inputs)) = (shell, inputs) else {
        return;
    };
    let pinned = press_pins(state);
    let toggles = inputs.sections.panel.cloned();
    let event = redock_event(pinned, &toggles, &inputs.widths.dragged());
    shell.send_event(BlitzShellEvent::embedder_event(event));
}

/// The Pin control beside Settings (design D7): Pin while unpinned, Unpin while
/// pinned.
fn pin_slot(state: PinState, shell: Option<BlitzShellProxy>, inputs: Option<PinInputs>) -> BarSlot {
    let pinned = !press_pins(state);
    let (glyph, label) = if pinned {
        (ControlGlyph::PinOff, "Unpin")
    } else {
        (ControlGlyph::Pin, "Pin")
    };
    BarSlot::Icon(BarIcon {
        glyph,
        label: label.to_owned(),
        tooltip: label.to_owned(),
        look: IconButtonLook::TopBarTrail,
        tone: IconButtonTone::Look,
        disabled: false,
        spin: false,
        onpress: Some(Callback::new(move |()| {
            request_redock(shell.as_ref(), inputs.as_ref(), state);
        })),
        onsecondary: None,
        attrs: vec![Attribute::new("data-library-pin", "", None, false)],
    })
}

/// The Close control at the trailing edge while the window is pinned. A press
/// sends the window's own close, `ShellCommand::CloseCurrent`, the orderly path
/// the window's Quit takes. Without a shell proxy the press does nothing.
fn close_slot(shell: Option<BlitzShellProxy>) -> BarSlot {
    BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::CloseWindow,
        label: "Close".to_owned(),
        tooltip: "Close".to_owned(),
        look: IconButtonLook::TopBarTrail,
        tone: IconButtonTone::Look,
        disabled: false,
        spin: false,
        onpress: Some(Callback::new(move |()| {
            if let Some(shell) = shell.as_ref() {
                shell.send_event(BlitzShellEvent::embedder_event(ShellCommand::CloseCurrent));
            }
        })),
        onsecondary: None,
        attrs: vec![Attribute::new("data-library-close", "", None, false)],
    })
}

/// The pin controls the header paints beside Settings (design D7): the Pin or
/// Unpin control while pinning is available, then the Close control while the
/// window is pinned. Without a panel host the header paints neither.
fn pin_controls(
    host: Option<&PinAvailability>,
    pin_state: Option<Signal<PinState>>,
    shell: Option<BlitzShellProxy>,
    inputs: Option<PinInputs>,
) -> Vec<BarSlot> {
    let available = matches!(host, Some(PinAvailability::Available(_)));
    let Some(state) = pin_state.filter(|_| available).map(|state| state.cloned()) else {
        return Vec::new();
    };
    let mut slots = vec![pin_slot(state, shell.clone(), inputs)];
    if close_available(state) {
        slots.push(close_slot(shell));
    }
    slots
}

/// The window's global header.
#[component]
pub fn LibraryTopBar(props: LibraryTopBarProps) -> Element {
    let library = consume_context::<LibraryState>();

    // The lead's two routes, each pressing its own destination or screen.
    let home_library = library.clone();
    let home_opened = props.on_destination_opened;
    let home = route_icon(
        ControlGlyph::Home,
        "Home",
        props.home_active,
        "data-library-home",
        Callback::new(move |()| open_destination(&home_library, HOME_POSITION, home_opened)),
    );
    let playlists_library = library.clone();
    let playlists_opened = props.on_destination_opened;
    let playlists_active = props.screen == Some(HeaderScreen::Playlists);
    let queue_active = props.queue_active && props.screen.is_none();
    let playlists = route_icon(
        ControlGlyph::Library(GuiLibraryIcon::Playlists),
        "Playlists",
        playlists_active,
        "data-library-playlists",
        Callback::new(move |()| {
            open_playlists(&playlists_library, playlists_active, playlists_opened);
        }),
    );

    // The tab strip, or the Mini arrangement's destination dropdown.
    let title = if props.mini {
        BarSlot::Menu(destinations_dropdown(
            &library,
            &props.tabs,
            props.current_tab,
            queue_active,
            playlists_active,
            props.on_destination_opened,
        ))
    } else {
        BarSlot::Tabs(BarTabsProps {
            tabs: props
                .tabs
                .iter()
                .map(|tab| {
                    let tab_library = library.clone();
                    let tab_opened = props.on_destination_opened;
                    let position = tab.position;
                    BarTab {
                        label: tab.label.clone(),
                        current: Some(tab.position) == props.current_tab,
                        glyph: None,
                        lead: Some(ControlGlyph::Library(tab.icon)),
                        onpress: Callback::new(move |()| {
                            open_destination(&tab_library, position, tab_opened);
                        }),
                        attrs: vec![Attribute::new(
                            "data-library-tab",
                            position.to_string(),
                            None,
                            false,
                        )],
                    }
                })
                .collect(),
            attrs: vec![Attribute::new("data-library-tabs", "", None, false)],
        })
    };

    // The Search control, before the Settings control at the bar's right end
    // (user request 2026-11-19): the icon at rest, the field once expanded
    // (user request 2026-11-30). Omitted on the Settings screen and in Mini
    // view.
    let settings_active = props.screen == Some(HeaderScreen::Settings);
    let mut trail = Vec::new();
    if !settings_active && !props.mini {
        trail.push(BarSlot::Search);
    }
    // The Pin control shows only with a panel host in context (design D7). The
    // tests' header has none, so the lookups stay optional.
    let pin_host = use_hook(try_consume_context::<Rc<PinAvailability>>);
    let pin_state = use_hook(try_consume_context::<Signal<PinState>>);
    let shell = use_hook(try_consume_context::<BlitzShellProxy>);
    let pin_inputs = use_hook(|| -> Option<PinInputs> {
        Some(PinInputs {
            sections: try_consume_context::<Sections>()?,
            widths: try_consume_context::<PanelWidthsStore>()?,
        })
    });
    let pin_trail = pin_controls(pin_host.as_deref(), pin_state, shell, pin_inputs);
    // The Connect-to-Snapserver shortcut (user decision 2026-12-02): the
    // toggle the Snapcast rows' header also paints, as an icon at the bar's
    // right end. Its tone marks the toggle's state, and Snapcast without a
    // saved setup leaves it disabled — there is nothing to connect to yet.
    let snapcast_library = library.clone();
    let list_library = library.clone();
    let snapcast = snapcast_toggle_icon(
        props.snapcast,
        Callback::new(move |()| {
            snapcast_library
                .link
                .snapcast(GuiSnapcastCommand::PlayHere {
                    on: !props.snapcast.play_here,
                });
        }),
        Callback::new(move |()| {
            list_library.link.snapcast(GuiSnapcastCommand::Toggle);
        }),
    );
    let settings_library = library.clone();
    let settings = BarSlot::Icon(BarIcon {
        glyph: ControlGlyph::Settings,
        label: "Settings".to_owned(),
        tooltip: "Settings".to_owned(),
        look: IconButtonLook::TopBarTrail,
        tone: if settings_active {
            IconButtonTone::Selected
        } else {
            IconButtonTone::Look
        },
        disabled: false,
        spin: false,
        onpress: Some(Callback::new(move |()| {
            open_settings(&settings_library, settings_active);
        })),
        onsecondary: None,
        attrs: settings_attrs(settings_active),
    });

    // The trail runs Search, then the Connect-to-Snapserver shortcut, then
    // Settings, then the Pin control, then the Close control while pinned, at
    // the bar's trailing edge (user request 2026-11-30: the pin is the
    // outermost control, and Close sits outside it).
    trail.push(snapcast);
    trail.push(settings);
    trail.extend(pin_trail);

    let lead = if props.mini {
        vec![home]
    } else {
        vec![home, playlists]
    };

    rsx! {
        Bar {
            look: BarLook::TopBar,
            lead,
            title,
            trail,
            attrs: vec![
                Attribute::new("aria-label", "Libraries", None, false),
                Attribute::new("role", "navigation", None, false),
                Attribute::new("data-library-region", "topBar", None, false),
                Attribute::new(
                    "data-pointer-zone",
                    PointerZone::Library.token(),
                    None,
                    false,
                ),
            ],
        }
    }
}

#[cfg(test)]
mod tests;

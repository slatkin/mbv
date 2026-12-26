//! The miniview's navigation rail (`add-miniview-navigation-rail` design D3):
//! the one column of icon buttons beside the shown panel, under the toolbar,
//! that reaches every section and keeps the pinned ones in view. It mounts at
//! the window's left edge in Mini and the pinned Queue view, and at the right
//! edge of the two-column window, where it lists the presented libraries alone
//! and carries the collapsed Wide Hero's expand control at its floor (change
//! `gui-library-navigation-sidebar` design D4).
//!
//! [`overflow`] holds the rail's arithmetic as pure functions over a height and
//! a section, slot and pin count, with no layout read. This module is the paint
//! over it: the sections in rail order, one [`IconButton`] per shown section
//! carrying its full name as its accessible name and its tooltip, a divider
//! after the pinned run, and the overflow button that shows the next set.
//!
//! The rail counts its slots from its own height, which its mount measures and
//! passes as the `height` prop, less the floor band the rail mounts itself: the
//! paint reads no layout of its own, so a caller decides where the rail sits and
//! how tall it is, and the paint only decides what the user sees. It paints the
//! slot's height as `--nav-rail-slot-height`, which the stylesheet sizes each
//! button with, so the buttons, the count, and the Queue header bar beside them
//! take one value ([`crate::window::chrome`]).
//!
//! A press shows its section through the fns the top bar's own routes call
//! ([`crate::window::components::library_section`]), and it opens nothing
//! outside the rail. A right press pins or unpins the section: it sends the one
//! pin command, never the section press, and returns the rail to its first set.

pub mod overflow;

#[cfg(test)]
mod tests;

use dioxus_native::prelude::*;
use mbv_config::GuiRailPin;

use self::overflow::{RailMark, RailRow, RailSection, rail_row, slot_height, slots, window};
use crate::bridge::frame::library::{GuiLibraryPinFrame, GuiLibraryTabFrame};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::GuiLibraryIcon;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::components::hero_footer::HeroFooter;
use crate::window::components::library_section::{open_destination, open_playlists, open_queue};
use crate::window::components::library_top_bar::{HeaderPress, HeaderScreen};
use crate::window::library::state::LibraryState;
use crate::window::pointer_target::PointerZone;

/// The name the rail's own box carries: the column holds section buttons, and no
/// one of them is the rail.
const RAIL_LABEL: &str = "Sections";

/// The name the overflow button carries: what a press on it shows, since the
/// sections it hides are not the button's own.
const OVERFLOW_LABEL: &str = "More sections";

/// The height the collapsed Wide Hero's expand band takes at the right rail's
/// floor, in CSS pixels (change `gui-library-navigation-sidebar` design D4):
/// the 40 px `BarLook::HeroFooter` bar, whose 1 px top rule the stylesheet
/// keeps inside that height (`assets/app.css`). The rail counts its slots over
/// the room above the band, so the band never takes a slot the buttons paint
/// over.
const HERO_FLOOR_BAND_PX: f32 = 40.0;

/// One section of the rail (design D3): the Queue, a presented destination at
/// its tab position, or the Playlists screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RailKey {
    /// The Queue column.
    Queue,
    /// The presented destination at this tab position.
    Tab(usize),
    /// The Playlists screen.
    Playlists,
}

/// Where the rail mounts (change `gui-library-navigation-sidebar` design D4):
/// the left edge under the toolbar in Mini and the pinned Queue view, or the
/// right edge of the two-column window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RailPlacement {
    /// The left edge: the Queue, the presented destinations, and Playlists,
    /// with no floor band.
    #[default]
    Left,
    /// The right edge: the presented destinations alone, and the Wide Hero's
    /// expand control on the rail's floor while `hero_collapsed`.
    Right {
        /// Whether the Wide Hero pane is collapsed to the rail: the floor then
        /// carries the Hero footer's expand control.
        hero_collapsed: bool,
    },
}

/// The props of the navigation rail.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct NavigationRailProps {
    /// The presented destination tabs in catalog order (design D2).
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The rail's pinned sections in pin order (design D5), as the core resolved
    /// them: a pin that names no presented destination is absent here.
    pub pins: Vec<GuiLibraryPinFrame>,
    /// The active tab's position, or `None` while the active destination is not
    /// one of the tabs (design D2).
    pub current_tab: Option<usize>,
    /// The screen that shows in place of the Library panel (design D2, D8): the
    /// Playlists section marks itself current on it, and no tab does.
    #[props(default)]
    pub screen: Option<HeaderScreen>,
    /// Whether the Queue column shows: the Queue section marks itself current
    /// on it.
    #[props(default)]
    pub queue_active: bool,
    /// The rail's available height, in CSS pixels, which the mount measured: the
    /// slots and the sets follow from it (design D4).
    pub height: f32,
    /// A section press reported to the root, which shows the Library in place of
    /// the Queue while the Mini arrangement holds, as the top bar reports its own
    /// (design D8).
    #[props(default)]
    pub on_destination_opened: Option<Callback<HeaderPress>>,
    /// Where the rail mounts (design D4): the left edge of the miniview, or the
    /// right edge of the two-column window.
    #[props(default)]
    pub placement: RailPlacement,
}

/// The rail's sections in section order (design D3, D4; spec *The rail lists
/// every section*): in the left placement the Queue, then each presented
/// destination in tab order, then Playlists; in the right placement the
/// presented destinations alone.
///
/// `current` names the section the pane behind the rail shows, so exactly one
/// section marks itself current while a section of the rail shows, and none does
/// while the Home content or a screen of its own shows.
fn rail_sections(
    placement: RailPlacement,
    tabs: &[GuiLibraryTabFrame],
    current_tab: Option<usize>,
    queue_active: bool,
    playlists_active: bool,
) -> Vec<RailSection<RailKey>> {
    let mut sections = Vec::with_capacity(tabs.len() + 2);
    if placement == RailPlacement::Left {
        sections.push(RailSection {
            key: RailKey::Queue,
            current: queue_active,
        });
    }
    sections.extend(tabs.iter().map(|tab| RailSection {
        key: RailKey::Tab(tab.position),
        current: !queue_active && !playlists_active && Some(tab.position) == current_tab,
    }));
    if placement == RailPlacement::Left {
        sections.push(RailSection {
            key: RailKey::Playlists,
            current: !queue_active && playlists_active,
        });
    }
    sections
}

/// The rail's pinned keys in pin order, narrowed to the sections this rail lists
/// (design D4, D5): the core leaves out a pin that names no presented
/// destination, and a saved Queue or Playlists pin names no section of the right
/// rail, so it adds no section and takes no slot. The saved pins stay as the
/// user set them.
fn rail_pins(sections: &[RailSection<RailKey>], pins: &[GuiLibraryPinFrame]) -> Vec<RailKey> {
    pins.iter()
        .filter_map(pin_key)
        .filter(|key| sections.iter().any(|section| section.key == *key))
        .collect()
}

/// The section a pin frame names, or `None` for a destination pin that carries
/// no position.
fn pin_key(frame: &GuiLibraryPinFrame) -> Option<RailKey> {
    match &frame.pin {
        GuiRailPin::Queue => Some(RailKey::Queue),
        GuiRailPin::Playlists => Some(RailKey::Playlists),
        GuiRailPin::Destination { .. } => frame.position.map(RailKey::Tab),
    }
}

/// The saved pin a section's right press toggles (design D5). A destination
/// section pins by the destination's stable identity, so the pin the next launch
/// restores names the section the press named now.
fn section_pin(key: RailKey, tabs: &[GuiLibraryTabFrame]) -> Option<GuiRailPin> {
    match key {
        RailKey::Queue => Some(GuiRailPin::Queue),
        RailKey::Playlists => Some(GuiRailPin::Playlists),
        RailKey::Tab(position) => {
            tabs.iter()
                .find(|tab| tab.position == position)
                .map(|tab| GuiRailPin::Destination {
                    destination: tab.identity.clone(),
                })
        }
    }
}

/// The name and mark a section paints (design D3): the Queue and Playlists names
/// the top bar carries, and a destination's own full name with the icon the core
/// resolved for it.
fn section_marks(key: RailKey, tabs: &[GuiLibraryTabFrame]) -> Option<(String, ControlGlyph)> {
    match key {
        RailKey::Queue => Some((
            "Queue".to_owned(),
            ControlGlyph::Library(GuiLibraryIcon::Queue),
        )),
        RailKey::Playlists => Some((
            "Playlists".to_owned(),
            ControlGlyph::Library(GuiLibraryIcon::Playlists),
        )),
        RailKey::Tab(position) => tabs
            .iter()
            .find(|tab| tab.position == position)
            .map(|tab| (tab.label.clone(), ControlGlyph::Library(tab.icon))),
    }
}

/// Show the section `key` names: the top bar's own section presses, with the
/// Playlists screen's state before the press.
fn press_section(
    library: &LibraryState,
    key: RailKey,
    playlists_active: bool,
    opened: Option<Callback<HeaderPress>>,
) {
    match key {
        RailKey::Queue => open_queue(library, opened),
        RailKey::Playlists => open_playlists(library, playlists_active, opened),
        RailKey::Tab(position) => open_destination(library, position, opened),
    }
}

/// Pin or unpin a section (design D5; spec *The user pins sections*): the one pin
/// command, then the rail's first set, because the sections the change made lead
/// it. The press never shows the section.
fn pin_section(library: &LibraryState, pin: GuiRailPin) {
    library
        .link
        .library(GuiLibraryCommand::ToggleRailPin { pin });
    library.reset_rail_set();
}

/// One shown section's button, as the paint builds it (design D3).
#[derive(Debug)]
struct SectionCell {
    /// The section the button shows and pins.
    key: RailKey,
    /// The section's full name, which the button carries as its accessible name
    /// and its tooltip.
    label: String,
    /// The section's mark.
    glyph: ControlGlyph,
    /// Whether the current mark is on this button.
    current: bool,
    /// Whether the user pinned the section, so the button carries the pin mark.
    pinned: bool,
    /// The pin the button's right press toggles.
    pin: Option<GuiRailPin>,
}

impl SectionCell {
    /// The cell at `index` of `row`, or `None` while the section paints no name.
    fn of(
        key: RailKey,
        index: usize,
        row: &RailRow<RailKey>,
        tabs: &[GuiLibraryTabFrame],
    ) -> Option<Self> {
        let (label, glyph) = section_marks(key, tabs)?;
        Some(Self {
            key,
            label,
            glyph,
            current: row.mark == RailMark::Section(index),
            pinned: index < row.pinned,
            pin: section_pin(key, tabs),
        })
    }

    /// The section's button: a press shows the section, and a right press pins it
    /// — which stops at the button, so the surface behind resolves no context
    /// gesture of its own.
    fn button(
        &self,
        library: &LibraryState,
        playlists_active: bool,
        opened: Option<Callback<HeaderPress>>,
    ) -> Element {
        let press_library = library.clone();
        let key = self.key;
        let onpress = Callback::new(move |()| {
            press_section(&press_library, key, playlists_active, opened);
        });
        let onsecondary = self.pin.clone().map(|pin| {
            let pin_library = library.clone();
            Callback::new(move |()| pin_section(&pin_library, pin.clone()))
        });
        let mut attrs = vec![Attribute::new("data-rail-button", "", None, false)];
        if self.pinned {
            attrs.push(Attribute::new("data-rail-pin", "", None, false));
        }
        rail_button(
            self.glyph,
            &self.label,
            self.current,
            onpress,
            onsecondary,
            attrs,
        )
    }
}

/// One rail button (design D3): `glyph` under the `label` the button carries as
/// its accessible name and its tooltip, the current mark while `current`, and
/// the acts and markers the caller built.
fn rail_button(
    glyph: ControlGlyph,
    label: &str,
    current: bool,
    onpress: Callback<()>,
    onsecondary: Option<Callback<()>>,
    mut attrs: Vec<Attribute>,
) -> Element {
    if current {
        attrs.push(Attribute::new("aria-current", "page", None, false));
    }
    let tone = if current {
        IconButtonTone::Selected
    } else {
        IconButtonTone::Look
    };
    rsx! {
        IconButton {
            glyph,
            label: label.to_owned(),
            tooltip: label.to_owned(),
            look: IconButtonLook::NavigationRail,
            tone,
            onpress: Some(onpress),
            onsecondary,
            attrs,
        }
    }
}

/// The rule between the pinned run and the rest of the rail (design D3).
fn divider() -> Element {
    rsx! {
        div { role: "separator", "data-rail-divider": "" }
    }
}

/// The overflow button: the last slot's mark while the sections take more than
/// one set, carrying the current mark while the shown section is out of view
/// (spec *The rail marks the shown section*).
fn overflow_button(library: &LibraryState, sets: usize, current: bool) -> Element {
    // Show the rail's next set (spec *Overflow stays inside the rail*): `sets`
    // is the set count the paint resolved, so the first set follows the last.
    let overflow_library = library.clone();
    let onpress = Callback::new(move |()| overflow_library.advance_rail_set(sets));
    let attrs = vec![
        Attribute::new("data-rail-button", "", None, false),
        Attribute::new("data-rail-overflow", "", None, false),
    ];
    rail_button(
        ControlGlyph::Library(GuiLibraryIcon::Overflow),
        OVERFLOW_LABEL,
        current,
        onpress,
        None,
        attrs,
    )
}

/// The height the rail's floor band takes, in CSS pixels (design D4): the
/// collapsed Wide Hero's expand band on the right rail, and nothing on the left
/// rail or while the Hero is expanded.
fn floor_band(placement: RailPlacement) -> f32 {
    match placement {
        RailPlacement::Left => 0.0,
        RailPlacement::Right { hero_collapsed } => {
            if hero_collapsed {
                HERO_FLOOR_BAND_PX
            } else {
                0.0
            }
        }
    }
}

/// The miniview's navigation rail.
#[component]
pub fn NavigationRail(props: NavigationRailProps) -> Element {
    let library = consume_context::<LibraryState>();
    let queue_active = props.queue_active && props.screen.is_none();
    let playlists_active = props.screen == Some(HeaderScreen::Playlists);
    let sections = rail_sections(
        props.placement,
        &props.tabs,
        props.current_tab,
        queue_active,
        playlists_active,
    );
    let pins = rail_pins(&sections, &props.pins);
    // The collapsed Wide Hero's floor band (design D4): the Hero footer's
    // expand control sits at the rail's floor, and the slots count the room
    // above it, so the control never covers a library.
    let band = floor_band(props.placement);
    // The height each button paints (design D4): the count above and the paint
    // here read the same number, so the slots that show are the slots that fit,
    // and a button is the Queue header bar's height while three of those fit.
    let height = (props.height - band).max(0.0);
    let window = window(sections.len(), slots(height), pins.len());
    let set = library.ui.read().rail_set_index;
    let row = rail_row(&sections, &pins, window, set);
    let slot_style = format!("--nav-rail-slot-height: {}px;", slot_height(height));
    let edge = if props.placement == RailPlacement::Left {
        "left"
    } else {
        "right"
    };

    let mut cells = Vec::with_capacity(row.shown.len() + 2);
    for (index, key) in row.shown.iter().enumerate() {
        // The divider follows the pinned run, and shows nothing while no section
        // follows it.
        if row.pinned > 0 && index == row.pinned {
            cells.push(divider());
        }
        if let Some(cell) = SectionCell::of(*key, index, &row, &props.tabs) {
            cells.push(cell.button(&library, playlists_active, props.on_destination_opened));
        }
    }
    if row.overflow {
        cells.push(overflow_button(
            &library,
            window.sets,
            row.mark == RailMark::Overflow,
        ));
    }
    rsx! {
        div {
            role: "navigation",
            "aria-label": RAIL_LABEL,
            "data-navigation-rail": "",
            "data-navigation-rail-edge": edge,
            "data-pointer-zone": PointerZone::Library.token(),
            style: "{slot_style}",
            div {
                class: "flex min-h-0 flex-1 flex-col",
                for cell in cells {
                    {cell}
                }
            }
            if band > 0.0 {
                HeroFooter { collapsed: true }
            }
        }
    }
}

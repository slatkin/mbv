//! The Library sidebar (change `gui-library-navigation-sidebar` design D2, D3):
//! the 240 px column of library destinations at the right edge of the Library
//! column, which Wide paints while no Hero pane shows.
//!
//! [`sidebar_groups`] holds the grouping as a pure function over the presented
//! destinations in catalog order. It partitions the contiguous runs that share
//! a Service label, so the paint never names a destination or matches a
//! `ServiceKind`: a Service that presents more than one destination gets a
//! non-selectable heading over its rows, and a Service that presents one gets
//! the row alone, separated from a headed group above it so the unheaded row
//! cannot read as that group's child.
//!
//! This module is the paint over it: CONTROL BASE's row in the sidebar look,
//! carrying each library's own 16 px mark and its full name, the active
//! destination's fill, and a press that takes the Library's one destination path
//! ([`crate::window::components::library_section`]). The sidebar pins nothing:
//! a destination stays in its Service group in catalog order, and no right press
//! reaches it — the row it paints takes no secondary press.

#[cfg(test)]
mod tests;

use dioxus_native::prelude::*;

use crate::bridge::frame::library::GuiLibraryTabFrame;
use crate::window::arrangement::LIBRARY_SIDEBAR_WIDTH_PX;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::row::{Row, RowLook, RowState};
use crate::window::components::library_section::open_destination;
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::library::state::LibraryState;
use crate::window::pointer_target::PointerZone;

/// The name the sidebar's own box carries: the column holds library rows, and
/// no one of them is the sidebar.
const SIDEBAR_LABEL: &str = "Libraries";

/// One block of the sidebar (design D2).
#[derive(Debug, Clone, PartialEq, Eq)]
enum SidebarGroup {
    /// A Service that presents more than one destination: its heading over the
    /// destinations it presents.
    Headed {
        /// The Service's group label, as the core resolved it.
        heading: String,
        /// The Service's destinations, in catalog order.
        tabs: Vec<GuiLibraryTabFrame>,
    },
    /// A Service that presents one destination: the row alone, with no heading
    /// and no indent.
    Single {
        /// The Service's one destination.
        tab: GuiLibraryTabFrame,
        /// Whether a headed group stands directly above, so the paint separates
        /// the row from it.
        separated: bool,
    },
}

/// The sidebar's blocks, in catalog order (design D2).
///
/// A run of destinations that share a Service is one block: two or more of them
/// make a heading and its indented rows, and one makes a bare row. The row of a
/// one-destination Service that follows a headed group is separated from it, so
/// scrolling a catalog of mixed Services never reads a lone library as the last
/// child of the Service above it.
fn sidebar_groups(tabs: &[GuiLibraryTabFrame]) -> Vec<SidebarGroup> {
    let mut groups: Vec<SidebarGroup> = Vec::new();
    let mut start = 0;
    while start < tabs.len() {
        let service = tabs[start].service.as_str();
        let run = tabs[start..]
            .iter()
            .position(|tab| tab.service != service)
            .map_or(&tabs[start..], |offset| &tabs[start..start + offset]);
        let separated = matches!(groups.last(), Some(SidebarGroup::Headed { .. }));
        groups.push(group_of(service, run, separated));
        start += run.len();
    }
    groups
}

/// The block a run of `run` holds: a heading over two or more destinations, and
/// a bare row over one.
fn group_of(service: &str, run: &[GuiLibraryTabFrame], separated: bool) -> SidebarGroup {
    match run {
        [tab] => SidebarGroup::Single {
            tab: tab.clone(),
            separated,
        },
        _ => SidebarGroup::Headed {
            heading: service.to_owned(),
            tabs: run.to_vec(),
        },
    }
}

/// The props of the Library sidebar.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibrarySidebarProps {
    /// The presented destination tabs in catalog order (design D2).
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position, or `None` while the active destination is not
    /// one of the tabs (design D2): on Home and on Snapcast no row marks itself
    /// current.
    pub current_tab: Option<usize>,
    /// A destination press reported to the root, which shows the Library
    /// elsewhere while the press lands, as the top bar reports its own (design
    /// D8).
    #[props(default)]
    pub on_destination_opened: Option<Callback<HeaderPress>>,
}

/// The Library sidebar.
#[component]
pub fn LibrarySidebar(props: LibrarySidebarProps) -> Element {
    let library = consume_context::<LibraryState>();
    let groups = sidebar_groups(&props.tabs);
    // The width the sidebar paints (design D3): the column takes the width the
    // layout reserves for it, so the reserved room and the painted box are one
    // number.
    let width = format!("width: {LIBRARY_SIDEBAR_WIDTH_PX}px;");
    let mut blocks = Vec::with_capacity(groups.len());
    for group in groups {
        match group {
            SidebarGroup::Headed { heading, tabs } => {
                blocks.push(heading_block(&heading));
                blocks.extend(tabs.iter().map(|tab| {
                    entry(
                        &library,
                        tab,
                        props.current_tab,
                        true,
                        props.on_destination_opened,
                    )
                }));
            }
            SidebarGroup::Single { tab, separated } => {
                if separated {
                    blocks.push(divider());
                }
                blocks.push(entry(
                    &library,
                    &tab,
                    props.current_tab,
                    false,
                    props.on_destination_opened,
                ));
            }
        }
    }
    rsx! {
        nav {
            class: "flex h-full min-h-0 flex-none flex-col overflow-y-auto",
            style: "{width}",
            "aria-label": SIDEBAR_LABEL,
            "data-library-sidebar": "",
            "data-pointer-zone": PointerZone::Library.token(),
            for block in blocks {
                {block}
            }
        }
    }
}

/// A Service group's heading (design D2): a label the paint never makes a row,
/// so no press, cursor, or current mark reaches it.
fn heading_block(heading: &str) -> Element {
    rsx! {
        div {
            "data-library-sidebar-heading": "",
            {heading.to_owned()}
        }
    }
}

/// The rule before a Service's lone destination that follows a headed group
/// (design D2).
fn divider() -> Element {
    rsx! {
        div { role: "separator", "data-library-sidebar-divider": "" }
    }
}

/// One destination row (design D3): the library's own mark and full name, the
/// current fill while it is the active destination, and a press that opens it
/// through the Library's one section press. `indent` nests the row under the
/// heading above it.
fn entry(
    library: &LibraryState,
    tab: &GuiLibraryTabFrame,
    current_tab: Option<usize>,
    indent: bool,
    opened: Option<Callback<HeaderPress>>,
) -> Element {
    let position = tab.position;
    let current = current_tab == Some(position);
    let press_library = library.clone();
    let press_tab = tab.clone();
    let onpress = Callback::new(move |()| press_entry(&press_library, &press_tab, opened));
    let mut attrs = vec![Attribute::new(
        "data-library-sidebar-entry",
        tab.label.clone(),
        None,
        false,
    )];
    if current {
        attrs.push(Attribute::new("aria-current", "page", None, false));
    }
    rsx! {
        Row {
            key: "{position}",
            label: tab.label.clone(),
            look: RowLook::LibraryNav,
            glyph: Some(ControlGlyph::Library(tab.icon)),
            state: RowState { current, cursor: false },
            indent: indent,
            onpress: Some(onpress),
            attrs,
        }
    }
}

/// A press on a destination row: the Library's one section press, opening the
/// tab the row paints. The sidebar holds no press of its own — its row takes no
/// right press — so this is the row's whole act.
fn press_entry(
    library: &LibraryState,
    tab: &GuiLibraryTabFrame,
    opened: Option<Callback<HeaderPress>>,
) {
    open_destination(library, tab.position, opened);
}

//! The LIBRARY composite (design D1): the column beside the Queue panel. It
//! paints the shell and the arrangement's regions — in Wide the Hero pane, its
//! divider, and then the list (design D1 of `gui-library-first-layout`); in
//! Narrow and Mini the list alone, with the Hero mounting as an overlay over
//! the list once an item is picked. The top bar is the window's global header
//! above both columns, so the composite mounts none (design D7 of
//! `move-playback-header-into-queue-footer`). One list and one Hero mount from
//! the neutral section the core mints (design D6): the list through LIBRARY
//! LIST's FLAT or the TREE level, by the frame's own shape, and the Hero
//! through HERO BASE, from the section's Hero frame. The
//! Status bar closes the column under both.
//!
//! The collection dropdown is not a panel region (gui-collection-dropdown design
//! D6a): it rides the list header's title line, so the panel paints nothing
//! above the list, and the list's own component carries the destination's
//! collections frame to its header.
//!
//! The panel's interaction state lives in
//! [`crate::window::library::state`], the state of a list the levels paint in the
//! window's list map ([`crate::window::list_states::ListStates`]), and the
//! position a right-press opens a menu at in
//! [`crate::window::menu_anchor::MenuAnchor`], so this shell holds no state of
//! its own. The lists read their carried frames from the section store
//! themselves, so a panel repaint never deep-clones a list's rows for them.
//! The collection dropdowns ride the list headers (gui-collection-dropdown row
//! 8.2).
//!
//! A press inside the panel stores no focus (design D2 of
//! `gui-pointer-target-interaction`): the pointer names the key target, so the
//! press acts on the row it lands on. The press that lands while the
//! right-click item menu or the collection dropdown is up closes it — the
//! outside-press rule — unless it landed on the menu or the dropdown itself,
//! whose handler stops this one.
//!
//! The Narrow Hero overlay covers the list, so it must be dismissible: its
//! backdrop press closes it, and Esc closes it in the key router (design
//! D3). The panel also reports the arrangement it paints, so the router
//! closes an overlay only where one actually paints.

use dioxus_native::prelude::*;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{GuiListFrame, GuiListShape};
use crate::window::arrangement::{GuiArrangement, HERO_RAIL_WIDTH_PX};
use crate::window::components::hero::HeroView;
use crate::window::components::hero_footer::HeroFooter;
use crate::window::components::library::row_menu::{
    VIEW_DETAIL_INDEX, row_menu_entries, view_detail_entry,
};
use crate::window::components::library_status_bar::LibraryStatusBar;
use crate::window::components::list::{LibraryListView, LibraryTreeView};
use crate::window::components::panel::{DividerName, DividerSide, PanelDivider};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::pointer_target::PointerZone;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::SectionRef;

mod row_menu;

#[cfg(test)]
mod tests;

/// The props of the Library panel (the `LibraryPanel` props, in
/// order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibraryPanelProps {
    /// The arrangement picked from the Library column width (design D4).
    pub arrangement: GuiArrangement,
    /// The Hero pane's painted width (design D2 of
    /// `gui-library-first-layout`): the session's dragged width, or its
    /// default. Only Wide paints the pane.
    pub hero_width: f32,
    /// The Library column the list column sits in: the drag's clamp.
    pub library_column: f32,
}

/// A press inside the panel (design D8, D15; gui-collection-dropdown design
/// D7): the press closes the right-click item menu — the outside-press rule —
/// the destination dropdown, and the neutral header dropdowns, whose open fact
/// lives in the list map (design D6), so their next open starts with an empty
/// filter. The menu's and the dropdowns' own handlers stop this one from
/// running, so a press on either surface acts on it instead of closing it.
fn press_in_panel(library: &LibraryState, lists: &ListStates) {
    if library.ui.peek().row_menu.is_some() {
        library.close_library_row_menu();
    }
    library.close_destinations_dropdown();
    lists.close_choices();
}

/// The shown list's frame handle (design D1 of `share-gui-sections-by-rc`): the
/// section's handle changes only when the core mints a new section, so the list
/// frame's handle is rebuilt from it only then. A panel re-render that leaves
/// the section alone — a divider drag's width — hands the list the same handle,
/// so the list's props compare equal and it paints nothing.
fn use_list_frame(
    section: Option<&SectionRef<GuiLibrarySection>>,
) -> Option<SectionRef<GuiListFrame>> {
    let mut cache: CopyValue<Option<(SectionRef<GuiLibrarySection>, SectionRef<GuiListFrame>)>> =
        use_hook(|| CopyValue::new(None));
    let section = section?;
    let stale = cache
        .peek()
        .as_ref()
        .is_none_or(|(held, _)| held != section);
    if stale {
        cache.set(Some((
            section.clone(),
            SectionRef::new(section.list.clone()),
        )));
    }
    cache.peek().as_ref().map(|(_, frame)| frame.clone())
}

/// The list the neutral section carries (tasks 6.4, 7.2, and 7.3): one list
/// level paints the frame the core minted, by the frame's own shape. The
/// list reads its carried frame through the panel's one handle for it, so a
/// repaint never deep-clones a list's rows for it.
///
/// Both levels are the panel's `Enqueue` drag source
/// (`gui-native-drag-and-drop` design D3): the flag is passed here and nowhere
/// else, so the Search results list and the Playlists tree — which mount the
/// same levels — arm no drag.
fn list_painter(section: &SectionRef<GuiListFrame>) -> Element {
    match section.shape {
        GuiListShape::Flat => rsx! {
            LibraryListView { section: section.clone(), drag: true }
        },
        GuiListShape::Tree => rsx! {
            LibraryTreeView { section: section.clone(), drag: true }
        },
    }
}

/// The Hero the neutral section carries (task 8.3): the same painter the Wide
/// pane and the Narrow overlay mount, so the two cannot drift (design D4).
/// The Hero paints through HERO BASE: the core minted the neutral frame, so
/// the window paints one Hero level and no destination painter, and the
/// frame's acts ride the Hero's own identity. The Hero's item key is the
/// list's selected row — the picked item the Hero shows — so the overview's
/// expanded fact follows the pick (design D4 of `gui-library-first-layout`).
/// `None` while the section carries no Hero, so a section whose Hero carries
/// none paints none.
fn hero_painter(neutral: &GuiLibrarySection) -> Option<Element> {
    let frame = neutral.hero.clone()?;
    Some(rsx! {
        HeroView {
            frame,
            list: neutral.list.id.clone(),
            item: neutral.list.selected.clone(),
        }
    })
}

/// The Library composite: the shell the arrangement's regions hang in
/// (design D1), with one list and one Hero mounted from the neutral section.
#[component]
pub fn LibraryPanel(props: LibraryPanelProps) -> Element {
    let library = consume_context::<LibraryState>();
    let lists = consume_context::<ListStates>();
    let widths_store = consume_context::<PanelWidthsStore>();

    // The sections the composite reads (design D8): the destination tabs and
    // the Status bar's facts; and the neutral Library section, whose list and
    // Hero frames drive the mounts (design D6); and the right-click item menu
    // the window last opened.
    let status = library.sections.status.cloned();
    let menu = library.sections.row_menu.cloned();
    // The neutral Library section (design D6): the shown list and Hero frames.
    let neutral = library.sections.library.cloned();
    // The list's frame through the panel's one handle for it, so a re-render the
    // section did not change paints no list.
    let list_frame = use_list_frame(neutral.as_ref());
    let ui = library.ui.cloned();
    // The pointer point a row's right-press opened its menu at (design D7,
    // D8): a level's rows write the window's anchor, and the destinations whose
    // rows still paint themselves write the window's menu state.
    let anchor = consume_context::<MenuAnchor>();

    // The destination reset (design D2 of `gui-pointer-target-interaction`):
    // the core cannot reach the window state an open clears, so the panel
    // runs the reset itself when the carried active tab changes — a press on a
    // tab, a window digit, a router tab step, and the launch restore's open
    // all change `current_tab`, so one check covers them all. The first value
    // seen only sets the baseline.
    let watched_section = library.sections.library;
    let destination_reset = library.clone();
    let reset_lists = lists.clone();
    let reset_anchor = anchor;
    use_effect(move || {
        let section = watched_section.cloned();
        let current_tab = section.as_ref().and_then(|section| section.current_tab);
        // Another destination opens no pointer-anchored menu: the point a
        // level wrote belonged to the list that left the panel.
        if destination_reset.settle_destination_tab(current_tab, &reset_lists) {
            reset_anchor.close();
        }
    });

    // Whether the arrangement paints the Hero pane beside the list.
    let arrangement = props.arrangement;
    let wide = arrangement == GuiArrangement::Wide;
    // Whether the section carries a Hero: the Wide pane's and the Narrow
    // overlay's mount fact (design D1 of `gui-library-first-layout`; design D4,
    // D12). The arrangement is the window's own value, the same one the keys
    // read (design D4), so the paint and Esc cannot disagree.
    let hero_presents = neutral
        .as_ref()
        .is_some_and(|section| section.hero.is_some());
    let overlay_open = arrangement == GuiArrangement::Narrow && hero_presents && !ui.hero_dismissed;
    // The Wide Hero pane's collapse (user request 2026-12-08): the Hero
    // footer's chevron toggles the pane between its full width and its
    // rail, the way the Queue panel's `z` toggle collapses it. The
    // collapsed rail paints the footer alone — no Hero frame, no divider
    // to drag — and the list takes the room the pane frees.
    let hero_collapsed = ui.hero_collapsed;
    let pane_width = if hero_collapsed {
        HERO_RAIL_WIDTH_PX
    } else {
        props.hero_width
    };

    // The right-click item menu's press surface (design D8, D15): the
    // viewport-anchored card at the pointer position, painted while the
    // content carries the named item's entries. It belongs to the Library,
    // not to one destination, so a row of any destination opens it. A press
    // runs the entry the core built, resolved by that item's stable id.
    let menu_point = anchor.point();
    let menu_open = match (menu.as_ref(), menu_point) {
        (Some(menu), Some(point)) if !menu.entries.is_empty() => Some((menu, point)),
        _ => None,
    };

    // The per-press handlers' own state handles (D4): every handler holds
    // its own clone.
    let press_library = library.clone();
    let press_lists = lists.clone();
    let backdrop_library = library.clone();
    // The list column's divider drag (design D4, D14): the store the drag's
    // width clamps and saves through. It needs no layout bump: the drag writes
    // the width the tree paints, so the frame that resolves the new inline
    // width reports the change and the measure follows (D9).
    let mut drag_widths = widths_store.clone();
    let mut reset_widths = widths_store;

    rsx! {
        div {
            class: "relative flex h-full min-h-0 min-w-0 flex-1 flex-col",
            style: "background: var(--canvas-library-column);",
            "data-library-panel": "",
            "data-library-arrangement": arrangement.name(),
            // The Library zone (`gui-pointer-target-interaction` D1): every key
            // whose pointer rests anywhere in this column is the Library's,
            // and the row and list markers under it name what the key acts
            // on.
            "data-pointer-zone": PointerZone::Library.token(),
            onpointerdown: move |_| press_in_panel(&press_library, &press_lists),
            div {
                class: "relative flex min-h-0 flex-1",
                // The Wide Hero pane (design D1 of `gui-library-first-layout`):
                // the canvas's index, at the Hero pane's width (design D2).
                // The pane scrolls nothing itself (task 8.3, user direction
                // 2026-12-07): the Hero's frame pins its artwork and title and
                // scrolls the parts under them, so the pane holds the one
                // scroll site the frame paints. While the section carries no
                // Hero, the pane and its divider are absent and the list
                // fills the Library column.
                if wide && hero_presents {
                    div {
                        "data-library-region": "hero",
                        class: "flex min-h-0 flex-none flex-col border-r",
                        style: format!(
                            "width: {pane_width}px; background: var(--canvas-library-column); border-color: var(--canvas-border);",
                        ),
                        ..if hero_collapsed {
                            vec![Attribute::new("data-library-hero-collapsed", "", None, false)]
                        } else {
                            Vec::new()
                        },
                        if !hero_collapsed {
                            if let Some(section) = neutral.as_deref()
                                && let Some(hero) = hero_painter(section)
                            {
                                    { hero }
                            }
                        }
                        // The collapsed rail keeps the footer on the pane's
                        // floor (user report 2026-12-10: the control jumped to
                        // the top of the rail). The expanded pane's Hero takes
                        // the room above the band; the rail paints no Hero, so
                        // a spacer takes that room and the band keeps its exact
                        // height and place in both states.
                        if hero_collapsed {
                            div { class: "min-h-0 flex-1" }
                        }
                        // The pane's footer band: the collapse control, at
                        // the pane's floor in both states.
                        HeroFooter { collapsed: hero_collapsed }
                    }
                    // The Wide Hero pane's divider (design D1, D2): dragging
                    // it resizes the pane, a double-click returns its default
                    // width. The collapsed rail carries none: its width is
                    // the toggle's own.
                    if !hero_collapsed {
                        PanelDivider {
                            side: DividerSide::Left,
                            name: DividerName::Hero,
                            width: props.hero_width,
                            on_drag: move |width| {
                                drag_widths.drag_hero_width(width, props.library_column);
                            },
                            on_reset: move |()| {
                                reset_widths.reset_hero_width();
                            },
                        }
                    }
                }
                // The list region: the neutral section's one list (design D6),
                // painted by the level its frame's shape names. It takes the
                // width the Hero pane leaves, and the whole Library column
                // while no Hero paints beside it (design D1). The Library
                // Status bar closes this column only (user request
                // 2026-12-08): the Hero pane's own footer is its floor, so
                // the two bands never stack in the column.
                div {
                    "data-library-region": "list",
                    class: "flex min-h-0 min-w-0 flex-1 flex-col",
                    style: "background: var(--canvas-library-panel);",
                    if let Some(section) = list_frame.as_ref() {
                        { list_painter(section) }
                    }
                    LibraryStatusBar {
                        section: neutral.clone(),
                        status,
                    }
                }
                if overlay_open {
                    // The Narrow Hero overlay (design D4): picking an item
                    // paints the Hero over the list, through the same painter
                    // the Wide pane uses, so the two cannot drift. The
                    // backdrop press and Esc close it (design D3), so a picked
                    // item never leaves an overlay no input dismisses; the
                    // card swallows the presses that land on it. It scrolls
                    // nothing itself: the Hero's frame pins the artwork and the
                    // title and scrolls the parts under them (task 8.3, user
                    // direction 2026-12-07), so the overlay and the Wide pane
                    // hold the one scroll the frame paints. The overlay sits at
                    // `z-20`, above the root's Queue divider (`z-10`), whose
                    // band overlaps the Library column's edge by 3 px: a press
                    // there closes the overlay, it never starts a Queue resize.
                    div {
                        "data-library-region": "heroOverlay",
                        class: "absolute inset-0 z-20 flex",
                        style: "background: rgba(0, 0, 0, 0.45);",
                        button {
                            "type": "button",
                            class: "absolute inset-0",
                            style: "background: none; border: 0;",
                            "aria-label": "Close the Hero",
                            "data-library-hero-backdrop": "",
                            onclick: move |_| backdrop_library.close_library_hero(),
                        }
                        div {
                            class: "relative m-3 flex min-h-0 min-w-0 flex-1 flex-col",
                            style: "background: var(--canvas-library-column); border: 1px solid var(--canvas-border); border-radius: 8px;",
                            "data-library-hero-card": "",
                            if let Some(section) = neutral.as_deref()
                                && let Some(hero) = hero_painter(section)
                            {
                                { hero }
                            }
                        }
                    }
                }
            }
            if let Some((menu, point)) = menu_open {
                {
                    let menu_library = library.clone();
                    let menu_anchor = anchor;
                    // The menu reports the entry's own index (the core's
                    // shared-builder order), so the press names the entry it
                    // painted, for the row the core's own frame names.
                    let row = menu.row.clone();
                    let on_select = Callback::new(move |index: usize| {
                        menu_anchor.close();
                        menu_library.close_library_row_menu();
                        if index == VIEW_DETAIL_INDEX {
                            menu_library.view_library_detail();
                        } else {
                            menu_library.run_library_row_menu_entry(row.clone(), index);
                        }
                    });
                    let mut entries = row_menu_entries(&menu.entries);
                    if arrangement == GuiArrangement::Narrow && !overlay_open {
                        entries.insert(0, view_detail_entry());
                    }
                    let placement = PopupPlacement {
                        top: Some(format!("{}px", point.y)),
                        left: Some(format!("{}px", point.x)),
                        ..PopupPlacement::default()
                    };
                    rsx! {
                        div {
                            class: "fixed",
                            style: "left: 0; top: 0; width: 0; height: 0; z-index: 30;",
                            onpointerdown: move |event: PointerEvent| {
                                // A press on the menu does not close it: the
                                // outside-press rule skips the menu, and the
                                // stop keeps the panel's close from running.
                                event.stop_propagation();
                            },
                            Menu {
                                look: MenuLook::RowActions,
                                placement,
                                entries,
                                on_select: Some(on_select),
                                label: Some("Row actions".to_owned()),
                            }
                        }
                    }
                }
            }
        }
    }
}

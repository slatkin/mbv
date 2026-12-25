//! The LIBRARY composite (design D1): the column beside the Queue panel. It
//! paints the shell and the arrangement's regions — in Wide the list, its Hero
//! divider, and then the Hero pane (design D1 of `gui-library-first-layout`); in
//! Narrow and Mini the list alone, with the Hero mounting as an overlay over
//! the list once an item is picked. The top bar is the window's global header
//! above both columns, so the composite mounts none (design D7 of
//! `move-playback-header-into-queue-footer`). One list and one Hero mount from
//! the neutral section the core mints (design D6): the list through LIBRARY
//! LIST's FLAT or the TREE level, by the frame's own shape, and the Hero
//! through HERO BASE, from the section's Hero frame. The column's three stacked
//! parts mount here and only here — the list level's header band, the
//! destination's summary panel, and the list — so the fixed panel sits between
//! the other two and no list level carries it (`library-summary-panel` design
//! D2). No bar closes the column
//! under the list (`tree-accordion-library-roots` design D8): the list ends a
//! clear gap above the column's floor.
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
use crate::bridge::frame::list::{GuiListFrame, GuiListShape, GuiRowKey};
use crate::bridge::frame::summary::GuiSummaryFrame;
use crate::window::arrangement::GuiArrangement;
use crate::window::components::epoch::note_epoch;
use crate::window::components::hero::HeroView;
use crate::window::components::hero_footer::HeroFooter;
use crate::window::components::library::opds_band::OpdsBand;
use crate::window::components::library::row_menu::{
    VIEW_DETAIL_INDEX, row_menu_entries, view_detail_entry,
};
use crate::window::components::list::LibrarySummaryPanel;
use crate::window::components::list::{LibraryListHeader, LibraryListView, LibraryTreeView};
use crate::window::components::panel::{DividerName, DividerSide, PanelDivider};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::pointer_target::PointerZone;
use crate::window::resize::{LIBRARY_HERO_RANGE, PanelWidthsStore};
use crate::window::sections::SectionRef;

mod opds_band;
mod row_menu;

#[cfg(test)]
mod tests;

/// The props of the Library panel.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibraryPanelProps {
    /// The arrangement picked from the Library column width (design D4).
    pub arrangement: GuiArrangement,
    /// The Hero pane's painted width (design D2 of `gui-library-first-layout`):
    /// the session's dragged width, or its default. Only Wide paints the pane.
    pub hero_width: f32,
    /// The Library column the list column sits in: the Hero divider drag's
    /// clamp.
    pub library_column: f32,
    /// Whether the window paints the Mini browse (design D9 of
    /// `gui-pinned-mini-browse`): the panel then paints no summary panel, so the
    /// list's own measured box takes the panel's height.
    pub mini_browse: bool,
}

/// A press inside the panel (design D8, D15; gui-collection-dropdown design
/// D7): the press closes the right-click item menu — the outside-press rule —
/// and the neutral header dropdowns, whose open fact lives in the list map
/// (design D6), so their next open starts with an empty filter. The menu's and
/// the dropdowns' own handlers stop this one from running, so a press on either
/// surface acts on it instead of closing it.
fn press_in_panel(library: &LibraryState, lists: &ListStates) {
    if library.ui.peek().row_menu.is_some() {
        library.close_library_row_menu();
    }
    lists.close_choices();
}

/// The handles of the two frames the panel mounts besides the Hero (design D1
/// of `share-gui-sections-by-rc`; `library-summary-panel` design D2): the shown
/// list's frame and the destination's summary panel frame.
///
/// The section's handle changes only when the core mints a new section, so both
/// handles are rebuilt from it only then. A panel re-render that leaves the
/// section alone — a divider drag's width, an open menu — hands the levels the
/// same handles, so their props compare equal and they paint nothing. Both come
/// from one hook because they share that one condition, and the summary handle
/// is `None` while the section carries no summary frame, so a destination with
/// no summary categories mounts no panel.
fn use_frames(
    section: Option<&SectionRef<GuiLibrarySection>>,
) -> (
    Option<SectionRef<GuiListFrame>>,
    Option<SectionRef<GuiSummaryFrame>>,
) {
    type Cached = (
        SectionRef<GuiLibrarySection>,
        SectionRef<GuiListFrame>,
        Option<SectionRef<GuiSummaryFrame>>,
    );
    let mut cache: CopyValue<Option<Cached>> = use_hook(|| CopyValue::new(None));
    let Some(section) = section else {
        return (None, None);
    };
    let stale = cache
        .peek()
        .as_ref()
        .is_none_or(|(held, ..)| held != section);
    if stale {
        cache.set(Some((
            section.clone(),
            SectionRef::new(section.list.clone()),
            section.summary.clone().map(SectionRef::new),
        )));
    }
    let cached = cache.peek();
    let list = cached.as_ref().map(|(_, list, _)| list.clone());
    let summary = cached.as_ref().and_then(|(_, _, summary)| summary.clone());
    (list, summary)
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
            item: hero_item(neutral),
        }
    })
}

/// The item key the Hero shows (design D4 of `gui-library-first-layout`, design
/// D7 of `library-summary-panel`): the main list frame's `selected`, which is
/// the destination's one pick. A pick that names a summary panel card is that
/// frame's `selected` too — the list paints no row of it — so the overview still
/// expands the item the panel picked, and the window reads no second frame to
/// find it.
fn hero_item(neutral: &GuiLibrarySection) -> Option<GuiRowKey> {
    neutral.list.selected.clone()
}

/// The Library composite: the shell the arrangement's regions hang in
/// (design D1), with one list and one Hero mounted from the neutral section.
#[component]
pub fn LibraryPanel(props: LibraryPanelProps) -> Element {
    let library = consume_context::<LibraryState>();
    let lists = consume_context::<ListStates>();
    let widths_store = consume_context::<PanelWidthsStore>();

    // The sections the composite reads (design D8): the right-click item menu
    // the window last opened, and the neutral Library section, whose list and
    // Hero frames drive the mounts (design D6).
    let menu = library.sections.row_menu.cloned();
    // The neutral Library section (design D6): the shown list and Hero frames.
    let neutral = library.sections.library.cloned();
    // The list's frame and the destination's summary panel frame, through the
    // panel's one handle for each, so a re-render the section did not change
    // paints neither (`library-summary-panel` design D2). The summary handle is
    // `None` on a destination that offers no summary categories.
    let (list_frame, summary_frame) = use_frames(neutral.as_ref());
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

    // The Find in Library clear (change `expand-global-search-services` design
    // D5): a request that settles naming no row to reveal — a Feed
    // subscription whose destination holds no entry — bumps
    // `find_clear_filter_id`, so the window clears the `/` filter that would
    // hide the row the request could not reveal. The id the panel last answered
    // lives in the root's Library state, not in this component, because the
    // filter it clears lives in the root's list state: a find that settles
    // while another surface covers the panel (the Mini view, the Playlists and
    // Snapcast screens, Settings) bumps the id before the panel mounts, and the
    // mount then clears the filter it would otherwise leave standing (PR 1165
    // review). A mount that sees an id the stored one already names clears
    // nothing, so a re-render never clears the same filter twice.
    let clear_watch = library.sections.library;
    let mut last_clear_filter_id = library.last_clear_filter_id;
    let clear_lists = lists.clone();
    use_effect(move || {
        let Some(section) = clear_watch.cloned() else {
            return;
        };
        if !note_epoch(&mut last_clear_filter_id, section.find_clear_filter_id) {
            return;
        }
        clear_lists.close_filter(&section.list.id);
    });

    // Whether the arrangement paints the Hero pane beside the list.
    let arrangement = props.arrangement;
    let wide = arrangement == GuiArrangement::Wide;
    // The Mini browse (design D9 of `gui-pinned-mini-browse`): the window's
    // pinned Queue view on the Library pick, which paints no summary panel.
    let mini_browse = props.mini_browse;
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
    // to drag — and the list takes the room the pane frees. Its 33 px is the
    // 1 px border, the 28 px chevron, and 2 px padding on either side, written
    // here while this branch retires (change `gui-library-navigation-sidebar`,
    // design D6).
    let hero_collapsed = ui.hero_collapsed;
    let pane_width = if hero_collapsed {
        33.0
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
    // The Hero divider's drag (design D4, D14): the store the drag's width
    // clamps and saves through. It needs no layout bump: the drag writes the
    // width the tree paints, so the frame that resolves the new inline width
    // reports the change and the measure follows (D9).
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
                // The list region: the neutral section's one list (design D6),
                // painted by the level its frame's shape names. It sits left of
                // the Hero pane so the Queue (left column) and Hero (right pane)
                // bracket the list rather than placing two lists side by side.
                // Its top rule closes the frame the Library column's `border-l`
                // (`app.rs`) and the Hero pane's own open, in the same 1 px
                // `--canvas-border`: it sits under the top bar and spans the
                // list's width alone, so the Hero pane keeps no rule of its own
                // there (user request 2026-12-20).
                div {
                    "data-library-region": "list",
                    class: "flex min-h-0 min-w-0 flex-1 flex-col border-t",
                    style: "background: var(--canvas-library-panel); border-color: var(--canvas-border);",
                    // The header band, then the destination's summary panel
                    // (`library-summary-panel` design D2), then the list: the
                    // panel stacks fixed between the two, so opening a node or
                    // filtering the list leaves it alone. The Mini browse paints
                    // no summary panel (design D9 of `gui-pinned-mini-browse`),
                    // and the list's own measured box takes its height.
                    // The catalog's browse band (change
                    // `add-opds-ebook-reader`, design D4): the mode pills, the
                    // Back control, and the placeholder sit over the list's own
                    // header, so a catalog that cannot present paints its
                    // placeholder where the book list would be. A destination
                    // that browses no catalog carries no band and paints none.
                    if let Some(band) = neutral.as_ref().and_then(|section| section.opds.clone()) {
                        OpdsBand { band }
                    }
                    if let Some(section) = list_frame.as_ref() {
                        LibraryListHeader { section: section.clone() }
                        if !mini_browse
                            && let Some(summary) = summary_frame.as_ref()
                        {
                            LibrarySummaryPanel { section: summary.clone(), drag: true }
                        }
                        { list_painter(section) }
                    }
                }
                // The Wide Hero pane on the right of the list: its divider
                // precedes it (`DividerSide::Right`), so a drag widens the
                // pane from its 368 px default up to its cap, and while the
                // section carries no Hero both are absent so the list fills
                // the column. A collapsed pane paints its rail alone, with no
                // divider to drag. Its ground is the canvas's dim, not the
                // Library column's fill, so the series Hero's `--ef-bg0` season
                // bars and episode blocks and the gaps between them read
                // against it (design D3).
                if wide && hero_presents {
                    if !hero_collapsed {
                        PanelDivider {
                            side: DividerSide::Right,
                            name: DividerName::Hero,
                            width: props.hero_width,
                            on_drag: move |width| {
                                drag_widths.drag_hero_width(
                                    width,
                                    props.library_column,
                                    LIBRARY_HERO_RANGE,
                                );
                            },
                            on_reset: move |()| {
                                reset_widths.reset_hero_width();
                            },
                        }
                    }
                    div {
                        "data-library-region": "hero",
                        class: "flex min-h-0 flex-none flex-col border-l",
                        style: format!(
                            "width: {pane_width}px; background: var(--canvas-dim); border-color: var(--canvas-border);",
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
                        if hero_collapsed {
                            div { class: "min-h-0 flex-1" }
                        }
                        HeroFooter { collapsed: hero_collapsed }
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
                            // The row menu stacks above the top bar's dropdowns
                            // (`35`) and the Search scope menu (`36`) and below
                            // the toast stack (`40`), because a Search result's
                            // row menu opens over the results card itself.
                            style: "left: 0; top: 0; width: 0; height: 0; z-index: 37;",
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

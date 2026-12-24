//! The Library's Search control (user request 2026-11-19, expanded inline by
//! user request 2026-11-30): the global search field at the top bar's right
//! end. The control paints a Search icon at rest, at every window width. A
//! press on the icon, or the `Ctrl+K` chord, expands the field inline in the
//! bar and focuses it. The expansion collapses back to the icon on Esc, on a
//! result activation, or on a blur while the query is empty; a blur with a
//! non-empty query keeps it open. The results open downward under the control —
//! the bar sits at the window's top edge.
//!
//! A Global Search that may ask more than one Service carries a scope
//! (change `expand-global-search-services` design D5): the expanded control
//! then joins an icon-only scope trigger to the field's leading edge, and the
//! trigger opens the scope menu — `All` and one row per searchable Service —
//! as a popover of the control's own. The trigger and its menu live outside the
//! slide box that clips the field, so neither is cut to the box's width.
//!
//! The field's mount, focus, and highlight facts are the store's
//! (`window/library/search.rs`), and the expansion is the store's
//! `search_expanded` fact (`window/library/state.rs`). The control mounts the
//! field while it paints it and retracts the facts when it stops painting it —
//! so the collapsed control arms no keyboard, and the key router's `Ctrl+K` gate
//! stays honest.
//!
//! The field itself is FIELD BASE's (`gui-component-architecture` task 4.8): this
//! control names the Search look, hands the field the store's writes and its
//! focus-while-open fact, and paints the results dropdown beside it. The
//! results paint through LIBRARY LIST (task 6.4c), so the control carries the
//! frame the card mounts and writes the field's highlight into the window's list
//! state, which is the pick the list paints.

use dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;
use mbv_ui_model::search_sidebar::{SearchScope, SearchService};

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey, GuiRowRole};
use crate::gui_core::GuiCore;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::epoch::note_epoch;
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::list::LibraryListView;
use crate::window::components::list::viewport::reset_scroll_top;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuMark, MenuScope};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::icons::ChevronDown;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;
use crate::window::service_mark::{scope_mark, search_service_mark};

#[cfg(test)]
mod tests;

/// The Library Search control: the Search icon while collapsed, the inline
/// field and its results while expanded.
#[component]
pub fn LibrarySearchControl() -> Element {
    let library = consume_context::<LibraryState>();

    // The field's mount fact (design D3, step 3): the key router arms and
    // routes the field only while the control paints it. The effect re-runs
    // when the expansion changes, so a collapse that hides the field retracts
    // the facts with it, and the teardown retracts them when the bar unmounts.
    // The read subscribes to the ui store (`read`, never `peek`: the effect
    // must re-run on its fact) and never touches the search state the mount
    // writes, so the effect cannot loop on its own write.
    let mount_library = library.clone();
    use_effect(move || {
        let expanded = mount_library.ui.read().search_expanded;
        if expanded {
            mount_library.mount_search_field();
        } else {
            mount_library.unmount_search_field();
        }
    });
    let drop_library = library.clone();
    use_drop(move || drop_library.unmount_search_field());

    // The field follows the focus fact into DOM focus and out of it (design D3,
    // step 2): the icon's press and `Ctrl+K` arm the fact, and a press elsewhere
    // retracts it through this same element's blur event. The effect that reads
    // the fact is FIELD BASE's.

    // A results frame keeps the held highlight by id (design D9): a first
    // landing and an id a new frame no longer carries — a new query's rows,
    // or a closed section's leftovers — fall to the first row. Rows compare
    // by id, never object identity, so a refresh keeps the held id. The read
    // subscribes to the Search section, so the effect re-runs when a frame
    // lands; the held id reads through `peek`, so the effect never re-runs
    // on its own write. Only a `Leaf` row is a result (change
    // `expand-global-search-services` design D5): a grouped body's `Heading`
    // and `Spacer` rows paint no press, so the highlight never lands on one.
    let highlight_library = library.clone();
    use_effect(move || {
        let Some(frame) = highlight_library.sections.search.cloned() else {
            return;
        };
        let held = highlight_library.search.peek().highlight.clone();
        if held.is_some_and(|held| frame.rows.iter().any(|row| row.key.as_str() == held)) {
            return;
        }
        highlight_library.set_search_highlight(first_leaf(Some(&frame)));
    });

    // The field's text and the held highlight, read once per render. The
    // Search section rides its one shared handle (design D1 of
    // `share-gui-sections-by-rc`): the read clones the handle, never the
    // frame.
    let search = library.sections.search.cloned();
    let search_state = library.search.cloned();
    let query = search_state.query;

    // The results' neutral frame (design D6, task 6.4c): the core minted the
    // Search frame, and the list level paints one list for it. The list takes
    // the section's own handle, so a repaint copies only the handles it read.
    let list: Option<&SectionRef<GuiListFrame>> = search.as_ref();

    // The pick the list paints is the window's list state (design D11), and the
    // field's highlight is the search state's, because the arrows and Enter move
    // it while the field holds the keyboard (design D3). The one write follows
    // the highlight, so the row the field walks is the row the list fills, and
    // nothing holds a second copy of the pick. The read subscribes to the search
    // store, and the write marks the list only when the pick changed.
    let lists = consume_context::<ListStates>();
    let pick_library = library.clone();
    let pick_lists = lists.clone();
    let pick_frame = list.cloned();
    use_effect(move || {
        // The read comes first, so the effect subscribes to the search store
        // even while no results frame is carried yet.
        let held = pick_library.search.read().highlight.clone();
        let Some(frame) = pick_frame.as_deref() else {
            return;
        };
        pick_lists.select(&frame.id, held.map(GuiRowKey::new));
    });

    // A new result set opens the dropdown at its first row (bug: the dropdown
    // opened scrolled away from the top): a new query, or a new Scope, asks for
    // rows the set before it names nothing of, so the results' scroll goes back
    // to the top and the highlight lands on the frame's first `Leaf`. The pick
    // is made here and not left to the effect above, because a narrowed Scope
    // can leave the frame exactly as it was — the ledger omits a section that
    // did not change — and then no frame write runs to make it (PR 1165
    // review). A Service that answers late is no new set: its rows join the set
    // the live query already holds. The read is the query and the Scope alone —
    // the frame reads through `peek` — so an arrow's highlight write, which
    // lands on the same search store, resets nothing.
    let reset_library = library.clone();
    let reset_lists = lists.clone();
    use_effect(use_reactive(
        &(query.clone(), search_state.scope),
        move |_result_set| {
            let frame = reset_library.sections.search.peek().clone();
            reset_library.set_search_highlight(first_leaf(frame.as_deref()));
            reset_scroll_top(reset_lists.store(&GuiCore::gui_search_list_id()));
        },
    ));

    // The Library section's Search facts (change `expand-global-search-services`
    // design D5): the Services the core lets the Search ask, the epoch a result
    // activation bumps, and the combo's own scope pick.
    let searchable = library.searchable_services();
    let reset_epoch = library.search_reset_epoch();

    // A result activation the core answered resets the field (design D5): a
    // mouse press on a result takes this path, because the press never reaches
    // the control's own activation, so the epoch is the one fact both the
    // keyboard and the pointer raise. The first value seen only sets the
    // baseline — mounting over an epoch the window did not cause resets
    // nothing.
    let mut last_reset_epoch = use_signal(|| reset_epoch);
    let reset_library = library.clone();
    use_effect(move || {
        if !note_epoch(&mut last_reset_epoch, reset_library.search_reset_epoch()) {
            return;
        }
        reset_library.reset_search_field();
    });

    // A Service that leaves the searchable set invalidates the pick in the
    // background (design D5): the scope returns to `All`, so the held query asks
    // every Service that is left and the results stop painting the departed
    // one. The departure may land while the user types in another field, so the
    // write is the store's quiet one — it takes no keyboard. The same departure
    // can drop the searchable set below the two Services a combo needs, and then
    // no trigger hangs the menu off, so an open menu retracts with it: a stale
    // open fact would swallow the next Esc.
    let scope_library = library.clone();
    use_effect(move || {
        let searchable = scope_library.searchable_services();
        let (scope, menu_open) = {
            let held = scope_library.search.read();
            (held.scope, held.scope_menu_open)
        };
        if searchable.len() < 2 && menu_open {
            scope_library.set_search_scope_menu_open(false);
        }
        let SearchScope::Service(service) = scope else {
            return;
        };
        if searchable.contains(&service) {
            return;
        }
        scope_library.reset_search_scope_quietly();
    });

    // The expansion is read through a subscribed read (`peek` would arm no
    // re-render): the render paints the icon or the field on it.
    let expanded = library.ui.read().search_expanded;
    let field = expanded.then(|| paint_search_field(&library, &query));
    let expand_library = library.clone();
    // The scope the combo paints (design D5): the store's pick, and whether its
    // menu is up. The trigger sells the pick; the menu is the popover it opens.
    let scope = search_state.scope;
    let scope_menu_open = search_state.scope_menu_open;
    // A Search that may ask two or more Services carries a scope choice, so the
    // combo joins the trigger to the field and takes the room the trigger needs
    // (design D5). One Service or none leaves the field alone: a pick between
    // All and one Service picks nothing.
    let scoped = searchable.len() >= 2;
    let expanded_width = if scoped {
        COMBO_WIDTH_PX + SCOPE_TRIGGER_WIDTH_PX
    } else {
        COMBO_WIDTH_PX
    };

    // The one wrapper (design D9) is the positioning context the results
    // dropdown anchors to; it clips nothing, so the dropdown escapes the slide
    // box. The slide box inside it carries the width the expansion animates
    // (user request 2026-11-30): the box persists across both states, so its
    // width transition plays on the expansion and the collapse — the icon's
    // one icon box while closed, the field's 220 px while open, and the joined
    // trigger's 36 px on top of that when the combo is scoped — and its overflow
    // clips the field the widening or narrowing box does not cover yet. The
    // width is definite in both states: a flex basis alone sizes the item but
    // leaves the bar's trailing group with the field's intrinsic (text) width,
    // so the group runs wider than its slots and the Settings control stops
    // short of the bar's right edge. The closed width is the bar's one icon box
    // (`--top-bar-icon-width`), the box the glyph inside it paints, so the slot
    // measures the same in both states.
    //
    // The scope menu hangs off the wrapper, beside the slide box and never
    // inside it (design D5): the box clips everything it holds to its own
    // width, so a menu mounted in it would be cut to the combo's 256 px.
    rsx! {
        div {
            class: "relative flex flex-none items-center",
            "data-library-search": expanded.then_some(""),
            div {
                class: "flex items-center overflow-hidden",
                style: if expanded {
                    format!(
                        "transition: width 160ms ease-out; flex: 0 1 {expanded_width}px; width: {expanded_width}px; min-width: 0;",
                    )
                } else {
                    "transition: width 160ms ease-out; flex: none; width: var(--top-bar-icon-width, 28px);"
                        .to_owned()
                },
                if let Some(field) = field {
                    if scoped {
                        div {
                            class: "flex min-w-0 items-center",
                            style: "width: 100%;",
                            "data-search-scope-combo": "",
                            { scope_trigger(&library, scope, scope_menu_open) }
                            { field }
                        }
                    } else {
                        { field }
                    }
                } else {
                    IconButton {
                        glyph: ControlGlyph::Search,
                        label: "Search".to_owned(),
                        tooltip: "Search".to_owned(),
                        look: IconButtonLook::TopBarTrail,
                        attrs: vec![Attribute::new("data-library-search-control", "", None, false)],
                        onpress: move |()| {
                            expand_library.expand_search();
                            expand_library.focus_search_field();
                        },
                    }
                }
            }
            if scoped && expanded && scope_menu_open {
                { paint_scope_menu(&library, scope, &searchable) }
            }
            if expanded {
                if let Some(list) = list {
                    { paint_search_results(list) }
                }
            }
        }
    }
}

/// The expanded combo's width without a scope trigger, in logical pixels: the
/// room the field takes in the bar (user request 2026-11-30).
const COMBO_WIDTH_PX: u32 = 220;

/// The row a result set opens on: the frame's first `Leaf`, or `None` while no
/// frame stands or the frame carries no result. A grouped body's `Heading` and
/// `Spacer` paint no press (design D5), so neither can hold the highlight.
fn first_leaf(frame: Option<&GuiListFrame>) -> Option<String> {
    frame?
        .rows
        .iter()
        .find(|row| row.role == GuiRowRole::Leaf)
        .map(|row| row.key.as_str().to_owned())
}

/// The joined scope trigger's width, in logical pixels (change
/// `expand-global-search-services` design D5): the combo's expanded width takes
/// this on top of the field's, so joining the trigger never narrows the field.
/// `assets/app.css` sizes the trigger's box to the same 36 px.
const SCOPE_TRIGGER_WIDTH_PX: u32 = 36;

/// The scope trigger the scoped combo paints at the field's leading edge
/// (change `expand-global-search-services` design D5): the icon-only button
/// that names the pick and opens the scope menu. The button shows the pick and
/// no word — the Service's own mark, or the neutral `All` icon, and a chevron —
/// so the joined row keeps the field's room; its accessible name and tooltip
/// carry the words. A press is the pointer's alone: no chord opens the menu, so
/// the window's keys stay the field's, and only the primary button is the
/// trigger's press — a right press is the window's own context gesture.
fn scope_trigger(library: &LibraryState, scope: SearchScope, open: bool) -> Element {
    let label = match scope {
        SearchScope::All => "Search: All".to_owned(),
        SearchScope::Service(service) => format!("Search: {}", service.display_name()),
    };
    let mark = match scope {
        SearchScope::All => None,
        SearchScope::Service(service) => Some(search_service_mark(service)),
    };
    let press_library = library.clone();
    let click_library = library.clone();
    rsx! {
        button {
            "type": "button",
            "data-library-search-scope": "",
            "aria-label": "{label}",
            "aria-haspopup": "menu",
            "aria-expanded": open.to_string(),
            title: "{label}",
            onpointerdown: move |event: PointerEvent| {
                // Only the primary button is the trigger's own press: a right
                // press is the window's context gesture, and a control must
                // never do a left press's work.
                if !matches!(event.data.trigger_button(), Some(MouseButton::Primary)) {
                    return;
                }
                event.stop_propagation();
                press_library.mark_search_scope_press();
            },
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                click_library.toggle_search_scope_menu();
            },
            {
                scope_mark(mark, 14)
            }
            ChevronDown { size: 10, color: "var(--canvas-muted)".to_owned() }
        }
    }
}

/// The scope menu the trigger opens (change `expand-global-search-services`
/// design D5): `All` and one row per searchable Service, the pick marked by a
/// radio ring. The card hangs below the combo's trailing edge, so a long Service
/// name runs leftwards over the bar rather than off the window's right edge.
///
/// The card is mounted beside the slide box, inside the wrapper the results
/// card anchors to, and its own press stops at its wrapper: the window root
/// closes the menu on every press it receives, so a press on a row would
/// otherwise close the menu before the row's own `onclick` picked the scope.
fn paint_scope_menu(
    library: &LibraryState,
    scope: SearchScope,
    searchable: &[SearchService],
) -> Element {
    let entries = scope_entries(scope, searchable);
    let services = searchable.to_vec();
    let pick_library = library.clone();
    let on_select = Callback::new(move |index: usize| {
        let chosen = match index
            .checked_sub(1)
            .and_then(|position| services.get(position))
        {
            Some(service) => SearchScope::Service(*service),
            None => SearchScope::All,
        };
        pick_library.set_search_scope(chosen);
    });
    let placement = PopupPlacement {
        top: Some("calc(100% + 4px)".to_owned()),
        right: Some("0".to_owned()),
        ..PopupPlacement::default()
    };
    rsx! {
        Menu {
            look: MenuLook::Dropdown,
            placement,
            label: Some("Search scope".to_owned()),
            entries,
            on_select: Some(on_select),
            // The card owns no act of its own, and it must still stop a press
            // at itself: the window root closes the open overlay on every press
            // it receives, so a press on the card's padding would dismiss the
            // menu. MENU installs the stop only for the card that passes an
            // inside press.
            on_press: Some(Callback::new(|()| {})),
            attrs: vec![Attribute::new("data-search-scope-menu", "", None, false)],
        }
    }
}

/// The scope menu's rows (change `expand-global-search-services` design D5):
/// `All` first, with the look's extra space below it, then one row per
/// searchable Service in the core's own order. Each row names the pick it
/// makes, so the menu paints what a press does. A Service's label is
/// [`SearchService::display_name`]'s (`"Feeds"`, never the mark's `"RSS"`).
fn scope_entries(scope: SearchScope, searchable: &[SearchService]) -> Vec<MenuEntry> {
    let mut entries = vec![MenuEntry {
        label: "All".to_owned(),
        mark: Some(MenuMark::Radio(scope == SearchScope::All)),
        scope: Some(MenuScope::All),
        flags: vec![MenuFlag::SpaceBelow],
        ..MenuEntry::default()
    }];
    entries.extend(searchable.iter().map(|service| MenuEntry {
        label: service.display_name().to_owned(),
        mark: Some(MenuMark::Radio(scope == SearchScope::Service(*service))),
        scope: Some(MenuScope::Service(search_service_mark(*service))),
        ..MenuEntry::default()
    }));
    entries
}

/// The results dropdown's height, in logical pixels (user report 2026-12-23): one
/// box for every result set, so the dropdown never changes size under the pointer
/// as rows land, a query empties, or a load shows. It holds five 56 px result rows
/// with their Group heading and the shell's 8 px inset, which is the cap the
/// dropdown took before (`task 6.4c`); a longer list scrolls inside the card, and
/// the notice lines paint in the same box.
const RESULTS_HEIGHT_PX: f32 = 320.0;

/// The card the Search results paint in: the Library panel card look the
/// results list shares.
const SEARCH_CARD_STYLE: &str = "background: var(--canvas-library-panel); border: 1px solid var(--canvas-border); border-radius: 6px;";

/// The field and its results dropdown the frame carries (design D9): the markup
/// The field the expanded control paints: FIELD BASE's Search look. The
/// results paint beside the slide box, anchored to the control's own
/// positioned wrapper. The handlers clone their own state handles (D4), as
/// every call site does.
fn paint_search_field(library: &LibraryState, query: &str) -> Element {
    let focus_library = library.clone();
    let blur_library = library.clone();
    let input_library = library.clone();
    let clear_library = library.clone();
    let open = library.search.cloned().focused;
    rsx! {
        Field {
            value: query.to_owned(),
            look: FieldLook::Search,
            aria_label: "Search".to_owned(),
            placeholder: Some("Search".to_owned()),
            open: Some(open),
            clear: Some("Clear search".to_owned()),
            // The clear empties the query and puts the keyboard back into the
            // field, as the control did before FIELD BASE owned the clear: the
            // press's focus-keeping cannot re-arm a field that was not focused
            // when it was cleared.
            on_cleared: Some(Callback::new(move |()| clear_library.focus_search_field())),
            on_input: move |query: String| input_library.set_search_query(query),
            on_focus: move |()| focus_library.focus_search_field(),
            on_blur: move |()| blur_library.blur_search_field(),
            input_attrs: vec![Attribute::new("data-library-search-input", "", None, false)],
        }
    }
}

/// The results dropdown the frame carries (design D9): LIBRARY LIST over the
/// results' neutral frame (`gui-component-architecture` task 6.4c), inside the
/// card the field anchors. The card keeps the dropdown's position beside the
/// field and the `data-library-search-results` hook that names it; the rows,
/// their pick fill, their hover, and the loading, failed, and empty lines are
/// the list level's, so no results painter of the control's own exists.
///
/// The bar sits at the window's top edge, so the results open downward. The card
/// takes one height for every result set ([`RESULTS_HEIGHT_PX`]), so a landing, a
/// load, and an emptied query all paint in the same box and no rows ever move the
/// box under the pointer; the list's own scroller holds the rows past it. The
/// card's own height is the scroller's box, so the empty and loading lines rest at
/// its top rather than centring in a box that grew with the rows. It stacks at
/// `z-index: 35`, above the Queue stage's top layer (`z-30`) its results overlap,
/// and below the toast stack (`40`).
///
/// The list keeps its pick in view instead of resting it at the viewport's top
/// edge (design D11): the pick here is the field's highlight, which walks the
/// rows a step at a time, so the dropdown opens on its first row and an arrow
/// that stays inside the card moves no offset.
///
/// The card is exactly as wide as the search field it hangs under (user report
/// 2026-12-23): it takes the field's own width ([`COMBO_WIDTH_PX`]) and its
/// trailing edge, so the box is the same for every result set and every scroll
/// position. A width the layout derived from the rows (`min-width`, `auto`,
/// `max-content`, or `fit-content`) grew the card to its widest row, so long
/// titles, subtitles, and Group headings resized the dropdown as the list moved.
/// A cut to the field's width can never run past the window's right edge, because
/// the control sits at the bar's end.
fn paint_search_results(list: &SectionRef<GuiListFrame>) -> Element {
    rsx! {
        div {
            class: "absolute flex flex-col",
            style: "right: 0; width: {COMBO_WIDTH_PX}px; top: calc(100% + 4px); height: {RESULTS_HEIGHT_PX}px; overflow: hidden; z-index: 35; {SEARCH_CARD_STYLE}",
            "data-library-search-results": "",
            role: "listbox",
            LibraryListView { section: list.clone(), keep_pick_in_view: true }
        }
    }
}

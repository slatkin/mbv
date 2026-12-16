//! The Library's Search control (user request 2026-11-19, expanded inline by
//! user request 2026-11-30): the global search field at the top bar's right
//! end. The control paints a Search icon at rest, at every window width. A
//! press on the icon, or the `Ctrl+K` chord, expands the field inline in the
//! bar and focuses it. The expansion collapses back to the icon on Esc, on a
//! result activation, or on a blur while the query is empty; a blur with a
//! non-empty query keeps it open. The results open downward under the control —
//! the bar sits at the window's top edge.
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

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::list::LibraryListView;
use crate::window::components::list::library::library_list_content_height;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;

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
    // on its own write.
    let highlight_library = library.clone();
    use_effect(move || {
        let Some(frame) = highlight_library.sections.search.cloned() else {
            return;
        };
        let held = highlight_library.search.peek().highlight.clone();
        if held.is_some_and(|held| frame.rows.iter().any(|row| row.key.as_str() == held)) {
            return;
        }
        highlight_library
            .set_search_highlight(frame.rows.first().map(|row| row.key.as_str().to_owned()));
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

    // The expansion is read through a subscribed read (`peek` would arm no
    // re-render): the render paints the icon or the field on it.
    let expanded = library.ui.read().search_expanded;
    let field = expanded.then(|| paint_search_field(&library, &query));
    let expand_library = library.clone();

    // The one wrapper (design D9) is the positioning context the results
    // dropdown anchors to; it clips nothing, so the dropdown escapes the slide
    // box. The slide box inside it carries the width the expansion animates
    // (user request 2026-11-30): the box persists across both states, so its
    // width transition plays on the expansion and the collapse — the icon's
    // one icon box while closed, the field's 220 px while open — and its overflow
    // clips the field the widening or narrowing box does not cover yet. The
    // width is definite in both states: a flex basis alone sizes the item but
    // leaves the bar's trailing group with the field's intrinsic (text) width,
    // so the group runs wider than its slots and the Settings control stops
    // short of the bar's right edge. The closed width is the bar's one icon box
    // (`--top-bar-icon-width`), the box the glyph inside it paints, so the slot
    // measures the same in both states.
    rsx! {
        div {
            class: "relative flex flex-none items-center",
            "data-library-search": expanded.then_some(""),
            div {
                class: "flex items-center overflow-hidden",
                style: if expanded {
                    "transition: width 160ms ease-out; flex: 0 1 220px; width: 220px; min-width: 0;"
                } else {
                    "transition: width 160ms ease-out; flex: none; width: var(--top-bar-icon-width, 28px);"
                },
                if let Some(field) = field {
                    {field}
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
            if expanded {
                if let Some(list) = list {
                    { paint_search_results(list) }
                }
            }
        }
    }
}

/// The results dropdown's height cap, in logical pixels: the height the results
/// dropdown capped its scroller at before LIBRARY LIST painted the rows (task
/// 6.4c). A longer list scrolls inside the card.
const RESULTS_MAX_HEIGHT_PX: f32 = 320.0;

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
/// takes the list's painted content height up to the dropdown's cap, so the card
/// holds the rows it painted and the list's own scroller holds the rest. It
/// stacks at `z-index: 35`, above the Queue stage's top layer (`z-30`) its
/// results overlap, and below the toast stack (`40`).
fn paint_search_results(list: &SectionRef<GuiListFrame>) -> Element {
    let height = library_list_content_height(list).min(RESULTS_MAX_HEIGHT_PX);
    rsx! {
        div {
            class: "absolute flex flex-col",
            style: "left: 0; right: 0; top: calc(100% + 4px); height: {height}px; overflow: hidden; z-index: 35; {SEARCH_CARD_STYLE}",
            "data-library-search-results": "",
            role: "listbox",
            LibraryListView { section: list.clone() }
        }
    }
}

//! The Library's Search control (user request 2026-11-19): the global search
//! field at the top bar's right end, moved back out of the Library Status bar.
//! The bar's measure decides between the two forms: wide enough, the field
//! paints inline; too narrow, the control paints the
//! Search icon whose press opens a dropdown panel that carries the same field
//! and results. The results open downward — the bar sits at the window's
//! top edge — and the collapsed panel's own surface stops the outside-press
//! rule that closes it.
//!
//! The field's mount, focus, and highlight facts are the store's
//! (`window/library/search.rs`); the control mounts the field while it paints
//! it, in either form, and retracts the facts when it stops painting it — so
//! the collapsed-and-closed control arms no keyboard, and the key router's
//! `Ctrl+K` gate stays honest.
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

/// The props of the Search control: the bar's collapse decision.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibrarySearchControlProps {
    /// The top bar's collapse decision (user request 2026-11-19): `true`
    /// paints the icon-and-panel form, `false` the inline field.
    pub collapsed: bool,
}

/// The Library Search control.
#[component]
pub fn LibrarySearchControl(props: LibrarySearchControlProps) -> Element {
    let library = consume_context::<LibraryState>();

    // The field's mount fact (design D3, step 3): the key router arms and
    // routes the field only while the control paints it — inline, or inside
    // the collapsed panel. The effect re-runs when the collapse or the panel
    // fact changes, so a collapse that hides the field retracts the facts
    // with it, and the teardown retracts them when the bar unmounts. The
    // reads subscribe to the ui store (`read`, never `peek`: the effect
    // must re-run on its facts) and never touch the search state the mount
    // writes, so the effect cannot loop on its own write.
    let mount_library = library.clone();
    use_effect(move || {
        let (collapsed, panel_open) = {
            let ui = mount_library.ui.read();
            (ui.search_control.collapsed, ui.search_control.panel_open)
        };
        let painted = !collapsed || panel_open;
        if painted {
            mount_library.mount_search_field();
        } else {
            mount_library.unmount_search_field();
        }
    });
    let drop_library = library.clone();
    use_drop(move || drop_library.unmount_search_field());

    // The field follows the focus fact into DOM focus and out of it (design
    // D3, step 2): `Ctrl+K` arms the fact in the key router, and a press
    // elsewhere retracts it through this same element's blur event. The
    // effect that reads the fact is FIELD BASE's; the control reads it to name
    // the field's open state.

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

    let toggle_library = library.clone();

    let field = paint_search_box(list, &library, &query);

    // The collapsed panel's open fact: the render reads it through a
    // subscribed read (`peek` would arm no re-render).
    let panel_open = library.ui.read().search_control.panel_open;
    // Both forms paint the one wrapper (design D9): the collapsed form hangs
    // the icon and panel off it and is the control's own surface — a press
    // inside it stops the outside-press rule, so typing into the field and
    // pressing a row act on the control instead of closing it — while the
    // inline form holds no panel, so its presses stay outside-presses.
    rsx! {
        div {
            class: "relative flex flex-none items-center",
            onpointerdown: move |event: PointerEvent| {
                if props.collapsed {
                    event.stop_propagation();
                }
            },
            "data-library-search": (!props.collapsed).then_some(""),
            // The inline field's width is definite as well as its flex basis:
            // a flex basis alone sizes the item but leaves the bar's trailing
            // group with the field's intrinsic (text) width, so the group runs
            // wider than its slots and the Settings control stops short of the
            // bar's right edge. The width is the intrinsic size the group
            // reads, and the shrink still lets the field give way.
            style: if props.collapsed {
                ""
            } else {
                "flex: 0 1 220px; width: 220px; min-width: 0;"
            },
            if props.collapsed {
                IconButton {
                    glyph: ControlGlyph::Search,
                    label: "Search".to_owned(),
                    look: IconButtonLook::TopBar,
                    attrs: vec![
                        Attribute::new("aria-haspopup", "menu", None, false),
                        Attribute::new(
                            "aria-expanded",
                            if panel_open { "true" } else { "false" },
                            None,
                            false,
                        ),
                        Attribute::new("data-library-search-control", "", None, false),
                    ],
                    onpress: move |()| toggle_library.toggle_search_panel(),
                }
                if panel_open {
                    // The collapsed control's panel: the same field and
                    // results in the Library panel card's look, anchored under
                    // the icon. The results open downward with the card.
                    div {
                        class: "absolute z-20 flex flex-col",
                        style: "top: calc(100% + 4px); right: 0; width: 280px; z-index: 35; {SEARCH_CARD_STYLE} padding: 6px;",
                        "data-library-search-panel": "",
                        {field}
                    }
                }
            } else {
                {field}
            }
        }
    }
}

/// The results card's height cap, in logical pixels: the height the results
/// dropdown capped its scroller at before LIBRARY LIST painted the rows (task
/// 6.4c). A longer list scrolls inside the card.
const RESULTS_MAX_HEIGHT_PX: f32 = 320.0;

/// The card the Search dropdowns paint in: the Library panel card look the
/// collapsed panel and the results list share.
const SEARCH_CARD_STYLE: &str = "background: var(--canvas-library-panel); border: 1px solid var(--canvas-border); border-radius: 6px;";

/// The field, its results dropdown the frame carries (design D9): the markup
/// both forms paint. The field is FIELD BASE's Search look; the results sit
/// beside it and anchor to the consumer's own positioned box, which is the
/// control's wrapper inline and the collapsed panel's card. The handlers clone
/// their own state handles (D4), as every call site does.
fn paint_search_box(
    list: Option<&SectionRef<GuiListFrame>>,
    library: &LibraryState,
    query: &str,
) -> Element {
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
        if let Some(list) = list {
            { paint_search_results(list) }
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

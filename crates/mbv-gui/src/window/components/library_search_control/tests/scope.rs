//! Global Search scope combo and grouped results contracts (change
//! `expand-global-search-services` design D5): one vs two searchable Services,
//! the icon-only scope trigger and menu, grouped result highlighting, scroll
//! reset, scope narrow highlight preservation, core reset epoch, and Service
//! departure handling.

use super::*;

/// Contract (change `expand-global-search-services` design D5): one searchable
/// Service leaves nothing to pick between, so the expanded control paints the
/// field alone, with no scope trigger and no menu.
#[test]
fn one_searchable_service_paints_no_scope_trigger() {
    let mut fixture = built();
    fixture.write_section(library_section(vec![SearchService::Emby]));

    let state = fixture.state.clone();
    fixture.in_runtime(move || state.expand_search());

    assert!(
        fixture.presents("[data-library-search-input]"),
        "the field paints"
    );
    assert!(
        !fixture.presents("[data-library-search-scope]"),
        "one Service offers no scope pick, so no trigger paints"
    );
    assert!(
        !fixture.presents("[data-search-scope-combo]"),
        "the field paints unwrapped, as before the scope existed"
    );
}

/// Contract (change `expand-global-search-services` design D5): two searchable
/// Services carry a scope choice, so the expanded control joins an icon-only
/// trigger to the field's leading edge. The trigger paints the mark and no word
/// — its accessible name and tooltip carry the pick — and nothing in the bar's
/// search control paints the Library header's own mark hook.
#[test]
fn two_searchable_services_paint_the_icon_only_scope_trigger() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));

    let state = fixture.state.clone();
    fixture.in_runtime(move || state.expand_search());

    assert!(
        fixture.presents("[data-search-scope-combo] [data-library-search-scope]"),
        "the trigger joins the field in the expanded combo"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-library-search-scope", "aria-label"),
        ["Search: All"],
        "the trigger's accessible name carries the pick the icon shows"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-library-search-scope", "title"),
        ["Search: All"],
        "the trigger's tooltip names the same pick"
    );
    assert_eq!(
        marked_texts(&fixture.doc, "data-library-search-scope"),
        [""],
        "the trigger paints no text label, only its marks"
    );
    assert!(
        !fixture.presents("[data-library-search] [data-library-list-mark]"),
        "the top bar's search control paints no Library header mark"
    );
}

/// Contract (change `expand-global-search-services` design D5): the trigger's
/// press opens the scope menu on the search control, and it lists `All` and
/// every searchable Service under their own marks. A Service's label is its
/// display name, so Feeds reads `Feeds`, not `RSS`.
#[test]
fn the_scope_trigger_opens_a_menu_on_the_search_control() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
        state.mark_search_scope_press();
        state.toggle_search_scope_menu();
    });

    assert!(
        fixture.presents("[data-search-scope-menu]"),
        "the trigger's press paints the scope menu"
    );
    assert_eq!(
        marked_texts(&fixture.doc, "data-menu-label-text"),
        ["All", "Emby", "Feeds"],
        "the menu lists All and every searchable Service in the core's order"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-menu-mark", "data-menu-mark-checked"),
        ["true", "false", "false"],
        "the menu marks the pick the control holds, which is All"
    );
    assert!(
        nested_under(
            &fixture.doc,
            "[data-search-scope-menu]",
            "data-library-search"
        ),
        "the menu hangs off the search control"
    );
}

/// Contract (change `expand-global-search-services` design D5): a grouped
/// results body paints its Group heading and its result rows, and the initial
/// highlight lands on the first `Leaf` — a `Heading` takes no press, so the
/// arrows must never start on one.
#[test]
fn grouped_results_highlight_their_first_leaf() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));
    fixture.write_search(grouped_results());

    let state = fixture.state.clone();
    fixture.in_runtime(move || state.expand_search());
    fixture.lay_out();

    assert!(
        fixture.presents("[data-library-search-results] [data-list-row=\"heading\"]"),
        "the grouped body's Group heading paints"
    );
    assert!(
        fixture.presents("[data-library-search-results] [data-list-row=\"leaf\"]"),
        "the results paint under it"
    );
    assert_eq!(
        fixture.state.search.peek().highlight.as_deref(),
        Some("result:one"),
        "the highlight lands on the first result"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-list-selected", "data-list-row"),
        ["leaf"],
        "the picked row is a result, never the heading above it"
    );
}

/// Contract (bug: the results dropdown opened scrolled away from its first row):
/// a new result set — a new query, or a new Scope — asks for rows the set before
/// it names nothing of, so the results list goes back to its first row instead of
/// keeping the offset the user left on the old set.
#[test]
fn a_new_result_set_resets_the_results_scroll_to_the_top() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));
    fixture.write_search(long_results("first"));
    let state = fixture.state.clone();
    fixture.in_runtime(move || state.expand_search());
    fixture.lay_out();
    fixture.scroll_results_to_end();

    let state = fixture.state.clone();
    fixture.in_runtime(move || state.set_search_query("second".to_owned()));
    fixture.write_search(long_results("second"));
    fixture.lay_out();

    assert_eq!(
        fixture.results_scroll().scroll_top,
        0.0,
        "a new result set opens the dropdown at its first row"
    );
}

/// Contract (change `expand-global-search-services` design D5, PR 1165 review):
/// narrowing the Scope can leave the results frame exactly as it was — only the
/// Service that answered still answers — so no frame write arrives to pick a
/// highlight. The narrowed result set still opens on its first result, because an
/// Enter on the visible rows must activate one of them.
#[test]
fn a_scope_narrow_that_keeps_the_frame_keeps_the_first_result_highlighted() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));
    fixture.write_search(grouped_results());
    let state = fixture.state.clone();
    fixture.in_runtime(move || state.expand_search());
    fixture.lay_out();
    assert_eq!(
        fixture.state.search.peek().highlight.as_deref(),
        Some("result:one"),
        "the first result opens highlighted"
    );

    let state = fixture.state.clone();
    fixture.in_runtime(move || state.set_search_scope(SearchScope::Service(SearchService::Emby)));
    fixture.lay_out();

    let held = fixture.state.search.peek().clone();
    assert_eq!(held.scope, SearchScope::Service(SearchService::Emby));
    assert_eq!(
        held.highlight.as_deref(),
        Some("result:one"),
        "the unchanged frame keeps a result highlighted"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-list-selected", "data-list-row"),
        ["leaf"],
        "the picked row is a result, never the heading above it"
    );
}

/// Contract (change `expand-global-search-services` design D5): a result
/// activation the core answers — a mouse press takes this path, since the press
/// never reaches the control's own activation — bumps the carried epoch, and the
/// control then collapses to its icon, clears the query, and returns the scope to
/// `All`.
#[test]
fn the_core_reset_epoch_collapses_the_search() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
        state.set_search_query("album".to_owned());
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
    });
    assert!(
        fixture.presents("[data-library-search-input]"),
        "the expanded field paints before the activation"
    );

    let mut section = library_section(two_services());
    section.search_reset_epoch = 1;
    fixture.write_section(section);

    assert!(
        !fixture.presents("[data-library-search-input]"),
        "the reset collapses the field back to the icon"
    );
    assert!(
        fixture.presents("[data-library-search-control]"),
        "the icon paints again"
    );
    let held = fixture.state.search.peek().clone();
    assert!(held.query.is_empty(), "the query clears");
    assert_eq!(held.scope, SearchScope::All, "the scope returns to All");
}

/// Contract (change `expand-global-search-services` design D5, PR 1165 review):
/// a Service that leaves the searchable set invalidates the pick in the
/// background — the user may be typing in another field — so the scope returns
/// to `All` without taking the keyboard, and the held query is asked again under
/// it so the core stops painting the departed Service's hits.
#[test]
fn a_service_that_leaves_the_search_returns_the_scope_to_all_without_the_keyboard() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.set_search_query("album".to_owned());
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        state.blur_search_field();
    });
    assert_eq!(
        fixture.state.search.peek().scope,
        SearchScope::Service(SearchService::Feeds)
    );
    assert!(
        !fixture.state.search.peek().focused,
        "the field is unfocused before the departure"
    );
    // The pick asks the held query at once; that send is the pick's, and the
    // assertion below answers only for the departure.
    fixture.drain_core_inputs();

    fixture.write_section(library_section(vec![SearchService::Emby]));

    let held = fixture.state.search.peek().clone();
    assert_eq!(
        held.scope,
        SearchScope::All,
        "the picked Feeds left the searchable set, so the scope returns to All"
    );
    assert!(
        !held.focused,
        "the departure leaves the keyboard where the user left it"
    );
    assert!(
        matches!(
            fixture.drain_core_inputs().as_slice(),
            [CoreInput::Library(
                crate::gui_core::GuiLibraryCommand::SearchQuery { query, scope }
            )] if query == "album" && *scope == SearchScope::All
        ),
        "the departure asks the held query under All, so no departed hit paints"
    );
}

/// Contract (change `expand-global-search-services` design D5): the combo paints
/// only while two or more Services are searchable, so a set that drops below two
/// leaves its menu no trigger. The open fact retracts with the trigger — even
/// though the pick is already `All` — so the next Esc reaches the field instead
/// of a menu nothing paints.
#[test]
fn a_searchable_set_below_two_retracts_the_scope_menu() {
    let mut fixture = built();
    fixture.write_section(library_section(two_services()));

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
        state.mark_search_scope_press();
        state.toggle_search_scope_menu();
    });
    assert!(
        fixture.presents("[data-search-scope-menu]"),
        "the menu paints while the combo offers a pick"
    );

    fixture.write_section(library_section(vec![SearchService::Emby]));

    let held = fixture.state.search.peek().clone();
    assert_eq!(held.scope, SearchScope::All, "the pick was already All");
    assert!(
        !held.scope_menu_open,
        "the trigger's departure retracts the open menu"
    );
    assert!(
        !fixture.presents("[data-search-scope-menu]"),
        "no menu paints over a combo that offers no pick"
    );
}

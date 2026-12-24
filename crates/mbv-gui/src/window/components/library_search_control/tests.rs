//! The Search control's contracts (user request 2026-11-19, expanded inline by
//! user request 2026-11-30): the icon paints at rest, the field paints inline
//! while the expansion holds, the field's mount and focus facts follow the
//! expansion, and focus armed before the mount reaches the field's DOM focus.
//! The expansion's own writes are the store's (`window/library/search/tests.rs`,
//! `window/library/state/tests.rs`); these tests own what the control paints on
//! them. The results paint through LIBRARY LIST (`gui-component-architecture`
//! task 6.4c), so the rows, their fill, and the notices are that level's
//! contracts. No test opens a window, sleeps, or reaches the core.
//!
//! The scope combo (change `expand-global-search-services` design D5) is this
//! control's own: the tests own what it paints for one Service and for two, the
//! icon-only trigger's accessible name, the scope menu's entries and its place
//! on the search control, and the two facts the store answers to — the core's
//! reset epoch and a Service that leaves the searchable set.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_ui_model::search_sidebar::{SearchScope, SearchService};

use super::LibrarySearchControl;
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::list::viewport::{ListMove, ListScroll};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::{SectionRef, Sections};
use crate::window::test_fixture::{MountedBoxes, marked_texts, marked_values};

/// The results list's identity: the id the core mints for the Search results
/// frame (`gui_core::gui_library::search::neutral`).
const RESULTS_LIST: &str = "search";

/// The hits the long results body carries: enough rows that the dropdown's
/// scroller holds a range to scroll.
const LONG_RESULT_HITS: usize = 20;

/// The context handles the root hands the test: the Library store, the section
/// store the test writes the core's frames through, and the conditional-mount
/// toggle the unmount test drives.
struct Handles {
    state: LibraryState,
    sections: Sections,
    show: Signal<bool>,
    lists: ListStates,
}

/// The harness's props: the mock core sender and the handle the test reads the
/// store through.
#[derive(Clone)]
struct FixtureProps {
    sender: mpsc::Sender<CoreInput>,
    handle: Rc<RefCell<Option<Handles>>>,
}

/// The root: provides the Library store over the mock core link and paints the
/// control, as the top bar composes it.
fn control_app(props: FixtureProps) -> Element {
    let FixtureProps { sender, handle } = props;
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    // The two contexts the mounted list level reads: the window's list state,
    // and the core link a list act goes through. The tests hold no act's
    // command; the field's own sends are the state layer's contracts
    // (`window/library/search/tests.rs`).
    let lists = use_hook(ListStates::new);
    provide_context(lists.clone());
    // The handle the tests read the results list's scroll store through.
    let lists_handle = lists.clone();
    let list_sender = sender.clone();
    provide_context(CoreLink::new(list_sender));
    // The section store the Search facts ride: the Library store holds it, and
    // the test keeps its own handle to write a batch's frames through.
    let sections = use_hook(Sections::new);
    let section_handle = sections.clone();
    let state = use_hook(move || {
        // The playhead position the Search state reads: none — the tests hold
        // it at 0.
        let playhead_position = Memo::new(|| 0.0);
        LibraryState::new(
            sections,
            CoreLink::new(sender),
            playhead_position,
            Arc::clone(&clock),
        )
    });
    provide_context(state.clone());
    let show = use_signal(|| true);
    handle.borrow_mut().replace(Handles {
        state,
        sections: section_handle,
        show,
        lists: lists_handle,
    });
    if show.cloned() {
        rsx! {
            LibrarySearchControl {}
        }
    } else {
        rsx! {}
    }
}

/// The carried Library section: the Services the Search may ask, the reset
/// epoch the core bumps on an activation, and the shown destination's list. No
/// other fact of the section is this control's, so the rest is empty.
fn library_section(searchable: Vec<SearchService>) -> GuiLibrarySection {
    GuiLibrarySection {
        list: GuiListFrame {
            id: GuiListId::new("library"),
            shape: GuiListShape::Flat,
            selected: None,
            header: Box::new(GuiListHeaderFrame {
                heading: GuiListHeadingFrame::Title("Music".to_owned()),
                sort: None,
                layout: None,
                columns: Vec::new(),
                choices: Vec::new(),
                filter: None,
                refresh: GuiListRefreshFrame::None,
                view_switch: None,
            }),
            rows: Vec::new().into(),
            letters: None,
            notice: None,
            open_seed: None,
            reveal: None,
        },
        hero: None,
        summary: None,
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        reveal_panel: 0,
        searchable_services: searchable,
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
    }
}

/// The two Services the scoped combo tests search: the narrowest set that
/// carries a scope choice.
fn two_services() -> Vec<SearchService> {
    vec![SearchService::Emby, SearchService::Feeds]
}

/// One row of a results frame: the identity, the role, and the title the row
/// paints.
fn row(key: &str, role: GuiRowRole, title: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: title.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The results frame a grouped Search body arrives in: a Group heading over two
/// results, then the gap a body paints between two sections. Only the `Leaf`
/// rows are results.
fn grouped_results() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("search"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title(String::new()),
            sort: None,
            layout: None,
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            view_switch: None,
        }),
        rows: vec![
            row("group:music", GuiRowRole::Heading, "Music"),
            row("result:one", GuiRowRole::Leaf, "One"),
            row("result:two", GuiRowRole::Leaf, "Two"),
            row("gap", GuiRowRole::Spacer, ""),
        ]
        .into(),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// A results frame of one Group heading over [`LONG_RESULT_HITS`] hits keyed by
/// `prefix`: a body long enough that the dropdown scrolls inside its box, and a
/// body a new query lands beside the one before it.
fn long_results(prefix: &str) -> GuiListFrame {
    let mut rows = vec![row("group:music", GuiRowRole::Heading, "Music")];
    rows.extend(
        (0..LONG_RESULT_HITS)
            .map(|index| row(&format!("result:{prefix}-{index}"), GuiRowRole::Leaf, "Hit")),
    );
    GuiListFrame {
        rows: rows.into(),
        ..grouped_results()
    }
}

struct Fixture {
    doc: DioxusDocument,
    state: LibraryState,
    sections: Sections,
    show: Signal<bool>,
    /// The window's list state, which holds the results list's scroll store.
    lists: ListStates,
    /// The mock core channel's receiver: held so the link's sends land, and
    /// drained by the tests that assert a write sends nothing.
    receiver: mpsc::Receiver<CoreInput>,
}

impl Fixture {
    /// Poll the document until the effects have run and their re-renders
    /// landed (a fixed poll count with a tripwire: never an unbounded wait).
    fn poll_until_idle(&mut self) {
        for _ in 0..8 {
            if !self.doc.poll(None) {
                return;
            }
        }
        panic!("document did not become idle");
    }

    /// Run `f` inside the virtual dom's runtime, so the signal writes mark
    /// their subscribers.
    fn in_runtime(&mut self, f: impl FnOnce() + 'static) {
        self.doc.vdom.in_runtime(f);
        self.poll_until_idle();
    }

    /// Whether the selector names a node in the painted tree.
    fn presents(&self, selector: &str) -> bool {
        matches!(self.doc.inner().query_selector(selector), Ok(Some(_)))
    }

    /// Write the carried Library section, as the core's batch would.
    fn write_section(&mut self, section: GuiLibrarySection) {
        let mut sections = self.sections.clone();
        self.in_runtime(move || sections.library.set(Some(SectionRef::new(section))));
    }

    /// Write the carried Search results frame, as the core's batch would.
    fn write_search(&mut self, frame: GuiListFrame) {
        let mut sections = self.sections.clone();
        self.in_runtime(move || sections.search.set(Some(SectionRef::new(frame))));
    }

    /// The commands the mock core has received since the last drain, in send
    /// order. A control test only asks whether a write sent any: the field's
    /// own sends are the state layer's contracts.
    fn drain_core_inputs(&self) -> Vec<CoreInput> {
        self.receiver.try_iter().collect()
    }

    /// Lay the painted tree out, then let the rows a measured scroller reveals
    /// land.
    fn lay_out(&mut self) {
        self.doc.lay_out();
        self.poll_until_idle();
    }

    /// The results list's scroll position, as the window holds it.
    fn results_scroll(&self) -> ListScroll {
        self.lists.scroll(&GuiListId::new(RESULTS_LIST))
    }

    /// Scroll the results list to its last row, as the End key over the dropdown
    /// does.
    fn scroll_results_to_end(&mut self) {
        let lists = self.lists.clone();
        self.in_runtime(move || {
            lists.step_painted(&GuiListId::new(RESULTS_LIST), ListMove::End);
        });
    }
}

/// Whether the node `selector` names sits under an ancestor that carries
/// `attribute`. The control's own marker holds the scope menu.
fn nested_under(doc: &DioxusDocument, selector: &str, attribute: &str) -> bool {
    let dom = doc.inner();
    let Ok(Some(node)) = dom.query_selector(selector) else {
        return false;
    };
    let Some(node) = dom.get_node(node) else {
        return false;
    };
    let mut ancestor = node.parent_node();
    while let Some(current) = ancestor {
        if current.attr(attribute.into()).is_some() {
            return true;
        }
        ancestor = current.parent_node();
    }
    false
}

/// Build the document over the control and let its first render and effects
/// land. The control starts collapsed: the store holds no expansion.
fn built() -> Fixture {
    let (sender, receiver) = mpsc::channel::<CoreInput>();
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            control_app,
            FixtureProps {
                sender,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![
                blitz_dom::UserAgentStylesheet::default_sheet(),
                // The utilities the control tree sizes its boxes with, as the
                // status bar's harness carried them.
                blitz_dom::UserAgentStylesheet::parse(concat!(
                    ".w-full { width: 100%; }",
                    ".flex { display: flex; }",
                    ".flex-col { flex-direction: column; }",
                    ".flex-none { flex: none; }",
                    ".items-center { align-items: center; }",
                    ".justify-center { justify-content: center; }",
                    ".min-h-0 { min-height: 0; }",
                    ".min-w-0 { min-width: 0; }",
                    ".h-full { height: 100%; }",
                    ".overflow-hidden { overflow: hidden; }",
                    ".relative { position: relative; }",
                    ".absolute { position: absolute; }",
                    ".z-20 { z-index: 20; }",
                )),
            ],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    let Handles {
        state,
        sections,
        show,
        lists,
    } = handle
        .borrow_mut()
        .take()
        .expect("the root handed the store over");
    let mut fixture = Fixture {
        doc,
        state,
        sections,
        show,
        lists,
        receiver,
    };
    fixture.poll_until_idle();
    fixture
}

/// Contract (user request 2026-11-30): at rest the control paints the Search
/// icon and no field, and the field is not mounted.
#[test]
fn the_icon_paints_at_rest_with_no_field() {
    let fixture = built();

    assert!(
        fixture.presents("[data-library-search-control]"),
        "the icon paints"
    );
    assert!(
        !fixture.presents("[data-library-search-input]"),
        "no field paints"
    );
    assert!(
        !fixture.state.search.peek().mounted,
        "the field is not mounted"
    );
}

/// Contract (user request 2026-11-30): the expansion paints the field inline in
/// the bar in place of the icon, and mounts it.
#[test]
fn the_expansion_paints_the_field_inline_and_mounts_it() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || state.expand_search());

    assert!(
        fixture.presents("[data-library-search-input]"),
        "the field paints"
    );
    assert!(
        !fixture.presents("[data-library-search-control]"),
        "the icon gives way to the field"
    );
    assert!(fixture.state.search.peek().mounted, "the field mounts");
}

/// Contract (user request 2026-11-30): focus armed before the field mounts lands
/// in the field's DOM focus once it paints, so the icon's press and `Ctrl+K`
/// reach the keyboard on the same frame they expand the control.
#[test]
fn focus_armed_with_the_expansion_lands_in_the_field() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
    });

    let dom = fixture.doc.inner();
    let focused = dom.get_focussed_node_id();
    let input = dom
        .query_selector("[data-library-search-input]")
        .expect("the selector is valid");
    assert_eq!(focused, input, "the field holds the DOM focus");
}

/// Contract (user request 2026-11-30): a collapse back to the icon removes the
/// field and retracts its mount and focus facts, so no keyboard stays armed on
/// an element nothing paints.
#[test]
fn collapsing_removes_the_field_and_retracts_its_facts() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
    });
    let state = fixture.state.clone();
    fixture.in_runtime(move || state.collapse_search());

    assert!(
        !fixture.presents("[data-library-search-input]"),
        "the field leaves the bar"
    );
    assert!(
        fixture.presents("[data-library-search-control]"),
        "the icon paints again"
    );
    let held = fixture.state.search.peek().clone();
    assert!(!held.mounted, "the field unmounts");
    assert!(!held.focused, "the focus fact retracts");
}

/// Contract (the moved contract): unmounting the control retracts the mount and
/// focus facts, so an arrangement change never leaves the keyboard armed on a
/// field whose element nothing paints.
#[test]
fn unmounting_the_control_retracts_the_mount_and_focus_facts() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
    });
    assert!(fixture.state.search.peek().focused);

    let mut show = fixture.show;
    fixture.in_runtime(move || show.set(false));

    let held = fixture.state.search.peek().clone();
    assert!(!held.mounted);
    assert!(!held.focused);
}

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

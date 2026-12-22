//! Headless tests of the Library interaction state (D16): the popover,
//! filter, and Narrow Hero overlay contracts the shared store owns. The
//! harness builds a `DioxusDocument` whose root creates the store and then
//! either runs the scenario in one effect or hands the store out for the test
//! to drive (a read that would otherwise subscribe the effect to the fact it
//! writes). No test opens a window or sleeps, and the carried content is mock
//! data: no IPC runs.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::frame::list::GuiRowKey;
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::library::reset::reset_library_interaction;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::Sections;

/// The facts one scenario recorded, in its run order.
type Facts = Arc<Mutex<Vec<String>>>;

/// One scenario the harness runs against the built store.
type Scenario = std::rc::Rc<dyn Fn(&LibraryState, &Facts)>;

/// The root: creates the store once and runs the scenario in one effect.
fn harness((tx, facts, scenario): (mpsc::Sender<CoreInput>, Facts, Scenario)) -> Element {
    let state = use_hook(|| {
        // The playhead position the Audiobooks Workspace reads: the tests
        // hold it at 0, which marks no chapter but feeds the resolution.
        let playhead_position = Memo::new(|| 0.0);
        let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
        LibraryState::new(Sections::new(), CoreLink::new(tx), playhead_position, clock)
    });
    use_effect(move || {
        scenario(&state, &facts);
    });
    rsx! {
        div { "library-harness" }
    }
}

/// Run one scenario against a fresh store and return the facts it recorded
/// and the Library commands it sent. Bounded by construction: the effect runs
/// once and the poll loop stops when the document goes idle.
fn run(
    scenario: impl Fn(&LibraryState, &Facts) + 'static,
) -> (Vec<String>, mpsc::Receiver<CoreInput>) {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let facts: Facts = Arc::new(Mutex::new(Vec::new()));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            harness,
            (
                tx,
                Arc::clone(&facts),
                std::rc::Rc::new(move |state: &LibraryState, recorded: &Facts| {
                    scenario(state, recorded);
                }),
            ),
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let recorded = facts.lock().expect("facts").clone();
    (recorded, rx)
}

/// Poll the document until its effects have run and their re-renders landed.
fn poll_until_idle(doc: &mut DioxusDocument) {
    for _ in 0..8 {
        if !doc.poll(None) {
            return;
        }
    }
    panic!("document did not become idle");
}

/// The handle a driven harness hands its store out through: the store and the
/// window's list map, which the Reset UI State path writes beside it.
type StoreHandle = Rc<RefCell<Option<(LibraryState, ListStates)>>>;

/// The root of the driven harness: it creates the store once, hands the test
/// its handle, and paints nothing the test reads, so the test drives the store
/// and reads its facts in its own body.
fn driven_root((tx, handle): (mpsc::Sender<CoreInput>, StoreHandle)) -> Element {
    let state = use_hook(|| {
        let playhead_position = Memo::new(|| 0.0);
        let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
        LibraryState::new(Sections::new(), CoreLink::new(tx), playhead_position, clock)
    });
    let lists = use_hook(ListStates::new);
    handle.borrow_mut().replace((state, lists));
    rsx! {
        div { "library-store" }
    }
}

/// One mounted store a test drives from its own body: no effect reads it, so a
/// write cannot re-trigger a render and a read cannot subscribe.
struct Store {
    /// The document the store's runtime lives in.
    _doc: DioxusDocument,
    state: LibraryState,
    /// The window's list map, which Reset UI State writes beside the store.
    lists: ListStates,
    /// The mock core channel's receiver, held so the link's sends land.
    _core: mpsc::Receiver<CoreInput>,
}

impl Store {
    /// Mount one fresh store.
    fn built() -> Self {
        let (tx, rx) = mpsc::channel::<CoreInput>();
        let handle: StoreHandle = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(driven_root, (tx, Rc::clone(&handle))),
            DocumentConfig::default(),
        );
        doc.initial_build();
        let (state, lists) = handle
            .borrow_mut()
            .take()
            .expect("the root created the store");
        Self {
            _doc: doc,
            state,
            lists,
            _core: rx,
        }
    }

    /// Whether the Hero's overview paints in full for `item`.
    fn expanded(&self, item: Option<&GuiRowKey>) -> bool {
        self.state.hero_overview_expanded(item)
    }

    /// The navigation rail's set index the store holds.
    fn rail_set_index(&self) -> usize {
        self.state.ui.peek().rail_set_index
    }
}

/// Issue 1028: one close point. A popover that joins `close_popovers` is
/// closed by the root press and by a destination change, so none can stick.
/// The Search control is no popover: the same close leaves an expansion open
/// (user request 2026-11-30).
#[test]
fn close_popovers_closes_the_destination_dropdown_and_keeps_the_search_expanded() {
    let (facts, _rx) = run(|state, facts| {
        state.toggle_destinations_dropdown();
        state.expand_search();
        state.close_popovers();
        let ui = state.ui.peek();
        let mut facts = facts.lock().expect("facts");
        facts.push(format!("destinations={:?}", ui.destinations));
        facts.push(format!("search_expanded={}", ui.search_expanded));
    });
    assert_eq!(
        facts,
        ["destinations=DropdownState(None)", "search_expanded=true"]
    );
}

/// Contract (design D4 of `gui-library-first-layout`, task 2.7): the Hero's
/// overview control expands the overview of the item on show, and a second
/// press cuts it again — the expanded fact names no item while cut.
#[test]
fn the_overview_toggles_for_the_item_on_show() {
    let store = Store::built();
    let item = GuiRowKey::new("show:1");

    store.state.set_hero_overview(Some(&item), true);
    assert!(
        store.expanded(Some(&item)),
        "the press did not expand the overview"
    );

    store.state.set_hero_overview(Some(&item), false);
    assert!(
        !store.expanded(Some(&item)),
        "the second press did not cut the overview"
    );
}

/// Contract (design D4 of `gui-library-first-layout`, task 2.7): a new Hero
/// item key shows the new overview cut — the former item's expansion is
/// dropped, so a later pick of that item is cut too, and a Hero that names no
/// item never expands.
#[test]
fn a_new_hero_item_key_shows_the_cut_overview() {
    let store = Store::built();
    let first = GuiRowKey::new("show:1");
    let second = GuiRowKey::new("show:2");

    store.state.set_hero_overview(Some(&first), true);
    store.state.settle_hero_overview_item(Some(&second));
    assert!(
        !store.expanded(Some(&second)),
        "the new item inherited the former item's expansion"
    );

    store.state.settle_hero_overview_item(Some(&first));
    assert!(
        !store.expanded(Some(&first)),
        "a re-picked item kept its expansion"
    );

    store.state.set_hero_overview(None, true);
    assert!(
        !store.expanded(None),
        "a Hero that names no item expanded its overview"
    );
}

/// Contract (design D4 of `add-miniview-navigation-rail`): the rail's advance
/// wraps past the last set, so the first set follows it and the index never
/// leaves the set count the paint resolved.
#[test]
fn advancing_the_rail_set_wraps_past_the_last_set() {
    let store = Store::built();

    store.state.advance_rail_set(3);
    store.state.advance_rail_set(3);
    assert_eq!(store.rail_set_index(), 2, "the second advance left the set");

    store.state.advance_rail_set(3);
    assert_eq!(
        store.rail_set_index(),
        0,
        "the advance past the last set painted no first set"
    );
}

/// Contract (design D4 of `add-miniview-navigation-rail`): Reset UI State
/// returns the rail to its first set.
#[test]
fn resetting_the_ui_state_returns_the_rail_to_its_first_set() {
    let store = Store::built();
    store.state.advance_rail_set(3);
    store.state.advance_rail_set(3);

    reset_library_interaction(&store.state, &store.lists);

    assert_eq!(
        store.rail_set_index(),
        0,
        "the reset left the rail on another set"
    );
}

/// Contract (design D4 of `add-miniview-navigation-rail`): a pin change returns
/// the rail to its first set, so the sections the change made fill the set the
/// rail paints.
#[test]
fn a_pin_change_returns_the_rail_to_its_first_set() {
    let store = Store::built();
    store.state.advance_rail_set(3);
    store.state.advance_rail_set(3);

    store.state.reset_rail_set();

    assert_eq!(
        store.rail_set_index(),
        0,
        "the pin change left the rail on another set"
    );
}

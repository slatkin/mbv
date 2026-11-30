//! Headless tests of the Library interaction state (D16): the popover,
//! filter, and Narrow Hero overlay contracts the shared store owns. The
//! harness builds a `DioxusDocument` whose root creates the store and
//! runs the scenario in one effect, so no test opens a window or sleeps, and
//! the carried content is mock data: no IPC runs.

use std::sync::{Arc, Mutex, mpsc};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::library::state::LibraryState;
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

//! The "+N" menu's Escape and outside press (`gui-library-tab-bar`, *Esc closes
//! the menu*). The open fact lives in a `LibraryState`, which needs a runtime, so
//! each scenario runs in a mounted document, as the Search scope menu's tests do.

use std::sync::{Arc, Mutex};

use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::tabs_menu_step;
use crate::bridge::keys::{DomKey, DomModifiers};
use crate::core_thread::{CoreInputSender, test_input_channel};
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::library::state::LibraryState;
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;

/// The facts one scenario recorded, in its run order.
type Facts = Arc<Mutex<Vec<String>>>;

/// One scenario the harness runs against the built state.
type Scenario = fn(&LibraryState, &Facts);

/// The root: creates the state once and runs the scenario in one effect.
fn harness(props: (CoreInputSender, Facts, Scenario)) -> Element {
    let (sender, facts, scenario) = props;
    let state = use_hook(move || {
        let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
        LibraryState::new(
            Sections::new(),
            CoreLink::new(sender),
            Memo::new(|| 0.0),
            clock,
        )
    });
    use_effect(move || scenario(&state, &facts));
    rsx! {
        div { "tabs-menu-harness" }
    }
}

/// Run one scenario and return the facts it recorded.
fn run(scenario: Scenario) -> Vec<String> {
    let (sender, _receiver) = test_input_channel();
    let facts: Facts = Arc::new(Mutex::new(Vec::new()));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(harness, (sender, Arc::clone(&facts), scenario)),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    facts.lock().expect("facts").clone()
}

fn note(facts: &Facts, fact: String) {
    facts.lock().expect("facts").push(fact);
}

/// A bare Escape key, as the window receives it.
fn escape() -> DomKey {
    DomKey {
        key: "Escape".to_owned(),
        code: "Escape".to_owned(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers {
            shift_key: false,
            ctrl_key: false,
            alt_key: false,
        },
    }
}

/// Contract (`gui-library-tab-bar`, *Esc closes the menu*): the first Esc closes
/// an open "+N" card and takes the key; with the card closed, the next Esc passes
/// on to the rest of the router.
fn escape_closes_the_open_card_then_passes_on(library: &LibraryState, facts: &Facts) {
    library.set_tabs_menu_open(true);
    let first = tabs_menu_step(&escape(), library);
    note(
        facts,
        format!("first={first:?} open={}", library.tabs_menu_open()),
    );
    let second = tabs_menu_step(&escape(), library);
    note(facts, format!("second={second:?}"));
}

#[test]
fn esc_closes_the_tabs_menu_and_only_then_passes_on() {
    assert_eq!(
        run(escape_closes_the_open_card_then_passes_on),
        ["first=Some(Handled) open=false", "second=None"]
    );
}

/// Contract (`gui-library-tab-bar`, *An outside press closes the menu*): a press
/// outside the card closes it, through the same close the window's press handler
/// calls.
fn outside_press_closes_the_open_card(library: &LibraryState, facts: &Facts) {
    library.set_tabs_menu_open(true);
    library.close_tabs_menu();
    note(facts, format!("open={}", library.tabs_menu_open()));
}

#[test]
fn an_outside_press_closes_the_tabs_menu() {
    assert_eq!(run(outside_press_closes_the_open_card), ["open=false"]);
}

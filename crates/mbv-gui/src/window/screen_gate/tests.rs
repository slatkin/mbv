//! Headless tests of the window's screen gate for the rename dialog (change
//! `filesystem-item-rename-delete`, task 3.2, design D5): while the
//! `RenameFilesystem` overlay is open, a bare Escape routes to the core —
//! whose overlay rule cancels the dialog even when the focus has left the
//! input — and every other key is text, so native text editing in the field
//! works without triggering the core's shortcuts. The state the gate reads
//! needs a runtime, so each scenario runs in a mounted document, as the key
//! router's tests do.

use std::sync::{Arc, Mutex};

use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::route_screen_key;
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::keys::{DomKey, DomModifiers, KeyTarget};
use crate::core_thread::{CoreInputSender, test_input_channel};
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::input::KeyOutcome;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;

/// The facts one scenario recorded, in its run order.
type Facts = Arc<Mutex<Vec<String>>>;

/// One scenario the harness runs against the built state.
type Scenario = fn(&Sections, &LibraryState, &ListStates, MenuAnchor, &Facts);

/// The root: creates the state once and runs the scenario in one effect.
fn harness(props: (CoreInputSender, Facts, Scenario)) -> Element {
    let (sender, facts, scenario) = props;
    let sections = use_hook(Sections::new);
    let state = use_hook({
        let sections = sections.clone();
        move || {
            let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
            LibraryState::new(sections, CoreLink::new(sender), Memo::new(|| 0.0), clock)
        }
    });
    let lists = use_hook(ListStates::new);
    let anchor = use_hook(MenuAnchor::new);
    use_effect(move || scenario(&sections, &state, &lists, anchor, &facts));
    rsx! {
        div { "screen-gate-harness" }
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

/// A key as the window receives it.
fn key(value: &str, modifiers: DomModifiers) -> DomKey {
    DomKey {
        key: value.to_owned(),
        code: value.to_owned(),
        meta_key: false,
        repeat: false,
        modifiers,
    }
}

/// The rename dialog's overlay frame.
fn rename_overlay() -> GuiOverlayFrame {
    GuiOverlayFrame::RenameFilesystem {
        request_id: 1,
        heading: "Rename file".to_owned(),
        initial_name: "track".to_owned(),
        extension: Some(".flac".to_owned()),
    }
}

/// Run `route_screen_key` over the rename overlay for one key and return the
/// outcome.
fn route_over_rename(
    sections: &Sections,
    state: &LibraryState,
    lists: &ListStates,
    anchor: MenuAnchor,
    key: &DomKey,
) -> Option<KeyOutcome> {
    let mut overlay = sections.overlay;
    overlay.set(Some(rename_overlay()));
    route_screen_key(
        key,
        sections,
        state,
        None,
        None,
        lists,
        anchor,
        GuiArrangement::Wide,
        KeyTarget::None,
    )
}

/// Contract (design D5): while the rename dialog is open, a bare Escape routes
/// to the core, whose overlay rule cancels the dialog.
fn bare_escape_routes_to_the_core(
    sections: &Sections,
    state: &LibraryState,
    lists: &ListStates,
    anchor: MenuAnchor,
    facts: &Facts,
) {
    let outcome = route_over_rename(
        sections,
        state,
        lists,
        anchor,
        &key("Escape", DomModifiers::default()),
    );
    note(facts, format!("escape={outcome:?}"));
}

#[test]
fn bare_escape_routes_to_the_core_over_the_rename_dialog() {
    assert_eq!(
        run(bare_escape_routes_to_the_core),
        ["escape=Some(Core(None))"]
    );
}

/// Contract (design D5): while the rename dialog is open, every other key is
/// text, so the field's native text editing works and no core shortcut fires.
fn typing_keys_are_text(
    sections: &Sections,
    state: &LibraryState,
    lists: &ListStates,
    anchor: MenuAnchor,
    facts: &Facts,
) {
    for (name, key) in [
        ("a", key("a", DomModifiers::default())),
        ("enter", key("Enter", DomModifiers::default())),
        ("backspace", key("Backspace", DomModifiers::default())),
        ("arrow", key("ArrowLeft", DomModifiers::default())),
        ("space", key(" ", DomModifiers::default())),
        (
            "shift_escape",
            key(
                "Escape",
                DomModifiers {
                    shift_key: true,
                    ctrl_key: false,
                    alt_key: false,
                },
            ),
        ),
        (
            "ctrl_a",
            key(
                "a",
                DomModifiers {
                    shift_key: false,
                    ctrl_key: true,
                    alt_key: false,
                },
            ),
        ),
    ] {
        let outcome = route_over_rename(sections, state, lists, anchor, &key);
        note(facts, format!("{name}={outcome:?}"));
    }
}

#[test]
fn every_other_key_is_text_over_the_rename_dialog() {
    assert_eq!(
        run(typing_keys_are_text),
        [
            "a=Some(Text)",
            "enter=Some(Text)",
            "backspace=Some(Text)",
            "arrow=Some(Text)",
            "space=Some(Text)",
            "shift_escape=Some(Text)",
            "ctrl_a=Some(Text)",
        ]
    );
}

/// Contract (design D5): a different open overlay keeps the gate's existing
/// rule — every key routes to the core.
fn another_overlay_routes_every_key_to_the_core(
    sections: &Sections,
    state: &LibraryState,
    lists: &ListStates,
    anchor: MenuAnchor,
    facts: &Facts,
) {
    let mut overlay = sections.overlay;
    overlay.set(Some(GuiOverlayFrame::Confirm {
        message: "Sure?".to_owned(),
        buttons: Vec::new(),
    }));
    let escape = route_screen_key(
        &key("Escape", DomModifiers::default()),
        sections,
        state,
        None,
        None,
        lists,
        anchor,
        GuiArrangement::Wide,
        KeyTarget::None,
    );
    note(facts, format!("escape={escape:?}"));
    let a = route_screen_key(
        &key("a", DomModifiers::default()),
        sections,
        state,
        None,
        None,
        lists,
        anchor,
        GuiArrangement::Wide,
        KeyTarget::None,
    );
    note(facts, format!("a={a:?}"));
}

#[test]
fn another_overlay_still_routes_every_key_to_the_core() {
    assert_eq!(
        run(another_overlay_routes_every_key_to_the_core),
        ["escape=Some(Core(None))", "a=Some(Core(None))"]
    );
}

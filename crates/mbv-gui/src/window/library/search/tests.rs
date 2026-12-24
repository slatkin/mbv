//! Headless tests of the Search field (D16): the contracts of `search.test.ts`
//! — one debounced query per settled typing over the injected clock, the
//! emptied field's clear at once, the close's cancel and command, and the
//! highlight's id movement. The harness builds a `DioxusDocument` whose root
//! creates the store over a recording clock and core link, so no test opens a
//! window or sleeps, and no IPC runs.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_ui_model::search_sidebar::{SearchScope, SearchService};

use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::keys::{DomKey, DomModifiers};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::library::keys::route_search_hold_key;
use crate::window::library::search::initial_library_search;
use crate::window::library::state::LibraryState;
use crate::window::sections::Sections;

/// The facts one scenario recorded, in its run order.
type Facts = Arc<Mutex<Vec<String>>>;

/// One scenario the harness runs against the built store and the test's clock.
type Scenario = std::rc::Rc<dyn Fn(&LibraryState, &RecordingClock, &Facts)>;

/// The root: creates the store over the recording clock once and runs the
/// scenario in one effect.
fn harness(
    (tx, facts, clock, scenario): (
        mpsc::Sender<CoreInput>,
        Facts,
        Arc<RecordingClock>,
        Scenario,
    ),
) -> Element {
    let state = use_hook(|| {
        // The playhead position the Search state reads: none — the tests hold
        // it at 0.
        let playhead_position = Memo::new(|| 0.0);
        LibraryState::new(
            Sections::new(),
            CoreLink::new(tx),
            playhead_position,
            Arc::clone(&clock) as Arc<dyn Clock>,
        )
    });
    use_effect(move || {
        scenario(&state, &clock, &facts);
    });
    rsx! {
        div { "search-harness" }
    }
}

/// Run one scenario against a fresh store and clock, and return the facts it
/// recorded, the commands the core link received, and the clock. Bounded by
/// construction: the effect runs once and the poll loop stops when the
/// document goes idle.
fn run(
    scenario: impl Fn(&LibraryState, &RecordingClock, &Facts) + 'static,
) -> (Vec<String>, mpsc::Receiver<CoreInput>, Arc<RecordingClock>) {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let facts: Facts = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(RecordingClock::new());
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            harness,
            (
                tx,
                Arc::clone(&facts),
                Arc::clone(&clock),
                std::rc::Rc::new(
                    move |state: &LibraryState, clock: &RecordingClock, facts: &Facts| {
                        scenario(state, clock, facts);
                    },
                ),
            ),
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let recorded = facts.lock().expect("facts").clone();
    (recorded, rx, clock)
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

/// The Library commands the scenario sent, as the core thread receives them.
fn commands(rx: &mpsc::Receiver<CoreInput>) -> Vec<crate::gui_core::GuiLibraryCommand> {
    let mut commands = Vec::new();
    while let Ok(input) = rx.try_recv() {
        if let CoreInput::Library(command) = input {
            commands.push(command);
        }
    }
    commands
}

/// A deadline far past every timer the tests arm, so [`Clock::fire_due`]
/// fires them all.
fn fired_by() -> Instant {
    Instant::now() + Duration::from_secs(3_600)
}

/// Fire every timer the clock holds past its deadline, as the timer thread
/// would, and route each passed timer's id to the state that armed it. The
/// fired count is the replace fact's proof: a cancelled timer never fires.
fn fire(state: &LibraryState, clock: &RecordingClock, facts: &Facts) {
    let fired = clock.fire_due(fired_by());
    note(facts, &format!("fired={}", fired.len()));
    for timer in fired {
        // The debounce or another surface owns each id; this helper routes
        // every id and reads no answer.
        let _ = state.on_search_timer(timer);
    }
}

/// One fact the scenario recorded, in its run order.
fn note(facts: &Facts, fact: &str) {
    facts.lock().expect("facts").push(fact.to_owned());
}

/// The settled typing sends one debounced query, and a fresh keystroke
/// replaces the pending send, never stacks one: two keystrokes arm one send —
/// still one pending timer after the second — which answers the last query
/// and leaves no timer behind.
#[test]
fn the_settled_typing_sends_one_debounced_query() {
    let (facts, rx, clock) = run(|state, clock, facts| {
        state.set_search_query("ba".to_owned());
        note(facts, &format!("armed={}", clock.pending()));
        state.set_search_query("bat".to_owned());
        fire(state, clock, facts);
    });
    assert_eq!(facts, ["armed=1", "fired=1"]);
    assert_eq!(
        commands(&rx),
        [crate::gui_core::GuiLibraryCommand::SearchQuery {
            query: "bat".to_owned(),
            scope: SearchScope::All,
        }]
    );
    assert_eq!(clock.pending(), 0);
}

/// An emptied field clears the results at once, with no debounce: the empty
/// query sends now and arms no timer.
#[test]
fn an_emptied_field_clears_the_results_at_once_with_no_debounce() {
    let (facts, rx, clock) = run(|state, clock, facts| {
        state.set_search_query(String::new());
        note(facts, &format!("armed={}", clock.pending()));
    });
    assert_eq!(facts, ["armed=0"]);
    assert_eq!(
        commands(&rx),
        [crate::gui_core::GuiLibraryCommand::SearchQuery {
            query: String::new(),
            scope: SearchScope::All,
        }]
    );
    assert_eq!(clock.pending(), 0);
}

/// Esc closes the field, clears it, and sends the close command: the state
/// resets to the mounted one, behind the settled query's own send.
#[test]
fn esc_closes_the_field_clears_it_and_sends_the_close_command() {
    let (facts, rx, _clock) = run(|state, clock, facts| {
        state.focus_search_field();
        state.set_search_query("bat".to_owned());
        fire(state, clock, facts);
        state.close_library_search();
        note(facts, &format!("search={:?}", state.search.peek().clone()));
    });
    assert_eq!(
        commands(&rx),
        [
            crate::gui_core::GuiLibraryCommand::SearchQuery {
                query: "bat".to_owned(),
                scope: SearchScope::All,
            },
            crate::gui_core::GuiLibraryCommand::SearchClose,
        ]
    );
    assert_eq!(facts[1], format!("search={:?}", initial_library_search()));
}

/// A close cancels the pending send with it: the armed timer the close
/// cancelled never fires, and the close command is the only one the close
/// sends.
#[test]
fn a_close_cancels_the_pending_send_with_it() {
    let (facts, rx, _clock) = run(|state, clock, facts| {
        state.set_search_query("bat".to_owned());
        state.close_library_search();
        fire(state, clock, facts);
    });
    assert_eq!(facts, ["fired=0"]);
    assert_eq!(
        commands(&rx),
        [crate::gui_core::GuiLibraryCommand::SearchClose]
    );
}

/// A field blur retracts the keyboard without closing anything: the focus
/// fact goes, and the mount fact, the query text, and the highlight stay.
#[test]
fn a_field_blur_retracts_the_keyboard_without_closing_anything() {
    let (facts, rx, _clock) = run(|state, _clock, facts| {
        state.mount_search_field();
        state.focus_search_field();
        state.set_search_query("bat".to_owned());
        state.set_search_highlight(Some("r1".to_owned()));
        state.blur_search_field();
        let held = state.search.peek();
        note(
            facts,
            &format!(
                "focused={} mounted={} query={:?} highlight={:?}",
                held.focused, held.mounted, held.query, held.highlight
            ),
        );
    });
    assert_eq!(
        facts,
        ["focused=false mounted=true query=\"bat\" highlight=Some(\"r1\")"]
    );
    assert_eq!(commands(&rx), []);
}

/// The `Ctrl+K` keydown the chord routes.
fn ctrl_k() -> DomKey {
    DomKey {
        key: "k".to_owned(),
        code: "KeyK".to_owned(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers {
            shift_key: false,
            ctrl_key: true,
            alt_key: false,
        },
    }
}

/// `Ctrl+K` expands the Search control and arms its field (user request
/// 2026-11-30): the chord is handled, and both facts hold before the field
/// mounts on the next frame.
#[test]
fn ctrl_k_expands_the_control_and_arms_the_field() {
    let (facts, _rx, _clock) = run(|state, _clock, facts| {
        let handled = route_search_hold_key(&ctrl_k(), &Sections::new(), state).is_some();
        note(
            facts,
            &format!(
                "handled={handled} expanded={} focused={}",
                state.search_expanded(),
                state.search_field_focused()
            ),
        );
    });
    assert_eq!(facts, ["handled=true expanded=true focused=true"]);
}

/// A blur collapses the expansion only while the query is empty (user request
/// 2026-11-30): an empty field has no search to keep, and a held query keeps
/// the expansion open as the search context.
#[rstest]
#[case::empty_query("", false)]
#[case::held_query("bat", true)]
fn a_blur_keeps_the_expansion_only_while_the_query_is_held(
    #[case] query: &str,
    #[case] expanded: bool,
) {
    let query = query.to_owned();
    let (facts, _rx, _clock) = run(move |state, _clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        state.set_search_query(query.clone());
        state.blur_search_field();
        note(facts, &format!("expanded={}", state.search_expanded()));
    });
    assert_eq!(facts, [format!("expanded={expanded}")]);
}

/// Esc collapses the expansion with the field (user request 2026-11-30).
#[test]
fn esc_collapses_the_expansion_with_the_field() {
    let (facts, _rx, _clock) = run(|state, _clock, facts| {
        state.expand_search();
        state.focus_search_field();
        state.close_library_search();
        note(facts, &format!("expanded={}", state.search_expanded()));
    });
    assert_eq!(facts, ["expanded=false"]);
}

/// A result activation collapses the expansion to the icon (user request
/// 2026-11-30).
#[test]
fn activating_a_result_collapses_the_expansion() {
    let (facts, _rx, _clock) = run(|state, _clock, facts| {
        state.expand_search();
        state.activate_search_row(&GuiListId::new("search"), "r1");
        note(facts, &format!("expanded={}", state.search_expanded()));
    });
    assert_eq!(facts, ["expanded=false"]);
}

/// The `Escape` keydown the router answers.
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

/// One row of a Search results frame: its identity and the part it plays.
fn row(key: &str, role: GuiRowRole) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: key.to_owned(),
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

/// The results frame a scenario walks: the core's frame cut down to the rows
/// the highlight reads.
fn results_frame(rows: Vec<GuiListRowFrame>) -> GuiListFrame {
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
            refresh: GuiListRefreshFrame::Idle,
            view_switch: None,
        }),
        rows: Arc::from(rows),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// The highlight walk sees only the hits (design D5): the results group under
/// Service headings with spacers between the groups, so an arrow that counted
/// the frame's rows would land on one. Both ends and both directions skip them.
#[test]
fn the_highlight_walk_skips_group_headings_and_spacers() {
    let (facts, rx, _clock) = run(|state, _clock, facts| {
        let frame = results_frame(vec![
            row("heading:emby", GuiRowRole::Heading),
            row("emby:one", GuiRowRole::Leaf),
            row("spacer:feeds", GuiRowRole::Spacer),
            row("heading:feeds", GuiRowRole::Heading),
            row("feeds:two", GuiRowRole::Leaf),
        ]);
        state.move_search_highlight(1, Some(&frame));
        note(facts, &format!("down={:?}", state.search.peek().highlight));
        state.move_search_highlight(1, Some(&frame));
        note(
            facts,
            &format!("down-again={:?}", state.search.peek().highlight),
        );
        state.move_search_highlight(-1, Some(&frame));
        note(facts, &format!("up={:?}", state.search.peek().highlight));
        state.set_search_highlight(None);
        state.move_search_highlight(-1, Some(&frame));
        note(
            facts,
            &format!("up-from-none={:?}", state.search.peek().highlight),
        );
    });
    assert_eq!(
        facts,
        [
            "down=Some(\"emby:one\")",
            "down-again=Some(\"feeds:two\")",
            "up=Some(\"emby:one\")",
            "up-from-none=Some(\"feeds:two\")",
        ]
    );
    assert_eq!(commands(&rx), []);
}

/// A blur under the open scope menu leaves the combo expanded (design D5): the
/// trigger's press takes the keyboard off the input, and that press is not the
/// search's end.
#[test]
fn a_blur_keeps_the_combo_open_under_the_scope_menu() {
    let (facts, _rx, _clock) = run(|state, _clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        state.set_search_scope_menu_open(true);
        state.blur_search_field();
        note(
            facts,
            &format!(
                "expanded={} focused={} menu={}",
                state.search_expanded(),
                state.search_field_focused(),
                state.search_scope_menu_open()
            ),
        );
    });
    assert_eq!(facts, ["expanded=true focused=false menu=true"]);
}

/// A blur while the trigger's own press is under way leaves the combo expanded
/// (design D5): the press blurs the input before the menu opens, and the blur
/// consumes the guard so the next press arms its own.
#[test]
fn a_blur_during_the_trigger_press_keeps_the_combo_open() {
    let (facts, _rx, _clock) = run(|state, _clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        state.mark_search_scope_press();
        state.blur_search_field();
        note(
            facts,
            &format!(
                "expanded={} pressed={}",
                state.search_expanded(),
                *state.scope_press.peek()
            ),
        );
        state.toggle_search_scope_menu();
        note(facts, &format!("menu={}", state.search_scope_menu_open()));
    });
    assert_eq!(facts, ["expanded=true pressed=false", "menu=true"]);
}

/// Dismissing an empty Search field resets the scope (design D5, PR 1165
/// review): the pick the field never searched under would otherwise keep the
/// next search narrowed, and the `gui-client` spec's *Global Search state is
/// non-persistent* says a dismissal keeps nothing.
#[rstest]
#[case::blur("blur")]
#[case::outside_press("outside-press")]
fn dismissing_an_empty_field_returns_the_scope_to_all(#[case] how: &str) {
    let how = how.to_owned();
    let (facts, rx, _clock) = run(move |state, _clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        if how == "blur" {
            state.blur_search_field();
        } else {
            state.set_search_scope_menu_open(true);
            state.blur_search_field();
            state.close_search_scope_menu();
        }
        note(
            facts,
            &format!(
                "scope={:?} expanded={}",
                state.search_scope(),
                state.search_expanded()
            ),
        );
    });
    assert_eq!(facts, ["scope=All expanded=false"]);
    assert_eq!(commands(&rx), []);
}

/// The quiet scope reset re-asks the held query under `All` (design D5, PR 1165
/// review): the core paints what its own store holds, so a scope left on the
/// departed Service would keep painting that Service's hits. The pending
/// debounce send goes first, so the settled keystroke's timer never asks the
/// same query a second time.
#[test]
fn the_quiet_scope_reset_asks_the_held_query_under_all_once() {
    let (facts, rx, clock) = run(|state, clock, facts| {
        state.focus_search_field();
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        state.set_search_query("album".to_owned());
        note(facts, &format!("armed={}", clock.pending()));
        state.reset_search_scope_quietly();
        fire(state, clock, facts);
    });
    assert_eq!(facts, ["armed=1", "fired=0"]);
    assert_eq!(
        commands(&rx),
        [crate::gui_core::GuiLibraryCommand::SearchQuery {
            query: "album".to_owned(),
            scope: SearchScope::All,
        }]
    );
    assert_eq!(clock.pending(), 0);
}

/// An empty field has no query to re-ask, so a quiet scope reset writes the
/// scope alone (design D5): the window's departure answers with no request.
#[test]
fn the_quiet_scope_reset_asks_nothing_for_an_empty_field() {
    let (facts, rx, _clock) = run(|state, _clock, facts| {
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        state.reset_search_scope_quietly();
        note(facts, &format!("scope={:?}", state.search_scope()));
    });
    assert_eq!(facts, ["scope=All"]);
    assert_eq!(commands(&rx), []);
}

/// The Esc layering (design D5): the first Esc closes the scope menu and hands
/// the keyboard back to the field, whatever the field's focus was, and the
/// second Esc dismisses the search.
#[test]
fn the_first_esc_closes_the_scope_menu_and_the_second_dismisses_the_search() {
    let (facts, rx, _clock) = run(|state, _clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        state.toggle_search_scope_menu();
        // The trigger's press leaves the input blurred: the menu's Esc must
        // not depend on the field's focus.
        state.blur_search_field();
        let first = route_search_hold_key(&escape(), &Sections::new(), state).is_some();
        note(
            facts,
            &format!(
                "first={first} menu={} focused={} expanded={}",
                state.search_scope_menu_open(),
                state.search_field_focused(),
                state.search_expanded()
            ),
        );
        let second = route_search_hold_key(&escape(), &Sections::new(), state).is_some();
        note(
            facts,
            &format!(
                "second={second} expanded={} scope={:?}",
                state.search_expanded(),
                state.search_scope()
            ),
        );
    });
    assert_eq!(
        facts,
        [
            "first=true menu=false focused=true expanded=true",
            "second=true expanded=false scope=All",
        ]
    );
    assert_eq!(
        commands(&rx),
        [crate::gui_core::GuiLibraryCommand::SearchClose]
    );
}

/// A scope pick cancels the pending debounce before it asks (design D5): the
/// settled keystroke's timer would send the same query a second time, so the
/// pick cancels it and sends the one query the new scope asks.
#[test]
fn a_scope_pick_cancels_the_pending_send_and_asks_at_once() {
    let (facts, rx, clock) = run(|state, clock, facts| {
        state.focus_search_field();
        state.set_search_query("bat".to_owned());
        note(facts, &format!("armed={}", clock.pending()));
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        fire(state, clock, facts);
    });
    assert_eq!(facts, ["armed=1", "fired=0"]);
    assert_eq!(
        commands(&rx),
        [crate::gui_core::GuiLibraryCommand::SearchQuery {
            query: "bat".to_owned(),
            scope: SearchScope::Service(SearchService::Feeds),
        }]
    );
    assert_eq!(clock.pending(), 0);
}

/// The debounced send carries the scope the state holds when the timer passes
/// (design D5), not the one the keystroke was typed under.
#[test]
fn the_debounced_send_carries_the_live_scope() {
    let (facts, rx, _clock) = run(|state, clock, facts| {
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        state.set_search_query("news".to_owned());
        fire(state, clock, facts);
    });
    assert_eq!(facts, ["fired=1"]);
    assert_eq!(
        commands(&rx),
        [crate::gui_core::GuiLibraryCommand::SearchQuery {
            query: "news".to_owned(),
            scope: SearchScope::Service(SearchService::Feeds),
        }]
    );
}

/// An outside press closes the scope menu (design D5): an empty field it left
/// unfocused collapses the combo, and a held query keeps the expansion as the
/// search context.
#[rstest]
#[case::empty_query("", false)]
#[case::held_query("bat", true)]
fn an_outside_press_closes_the_scope_menu_and_keeps_a_live_search(
    #[case] query: &str,
    #[case] expanded: bool,
) {
    let query = query.to_owned();
    let (facts, rx, _clock) = run(move |state, _clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        if !query.is_empty() {
            state.set_search_query(query.clone());
        }
        state.set_search_scope_menu_open(true);
        state.blur_search_field();
        state.close_search_scope_menu();
        note(
            facts,
            &format!(
                "menu={} expanded={}",
                state.search_scope_menu_open(),
                state.search_expanded()
            ),
        );
    });
    assert_eq!(facts, [format!("menu=false expanded={expanded}")]);
    assert_eq!(commands(&rx), []);
}

/// An aborted press on the trigger leaves no guard behind (design D5): a press
/// that neither blurred the input nor toggled the menu would otherwise outlive
/// itself, and the outside press that closes the menu would swallow the next
/// blur's collapse. The close retracts the guard, so that blur collapses the
/// empty field as any blur does.
#[test]
fn an_aborted_trigger_press_leaves_no_guard_that_swallows_a_blur() {
    let (facts, rx, _clock) = run(|state, _clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        state.mark_search_scope_press();
        state.close_search_scope_menu();
        note(facts, &format!("pressed={}", *state.scope_press.peek()));
        state.blur_search_field();
        note(facts, &format!("expanded={}", state.search_expanded()));
    });
    assert_eq!(facts, ["pressed=false", "expanded=false"]);
    assert_eq!(commands(&rx), []);
}

/// Every dismissal resets the field (design D5): the close, the activation,
/// and the core's own activation answer cancel the pending send, clear the
/// query and the highlight, put the scope back to `All`, and collapse the
/// combo.
#[rstest]
#[case::close("close")]
#[case::activate("activate")]
#[case::core_reset("core-reset")]
fn every_dismissal_clears_the_field_and_the_scope(#[case] how: &str) {
    let how = how.to_owned();
    let (facts, rx, _clock) = run(move |state, clock, facts| {
        state.expand_search();
        state.mount_search_field();
        state.focus_search_field();
        state.set_search_scope(SearchScope::Service(SearchService::Feeds));
        state.set_search_highlight(Some("r1".to_owned()));
        state.set_search_query("bat".to_owned());
        match how.as_str() {
            "activate" => state.activate_search_row(&GuiListId::new("search"), "r1"),
            "core-reset" => state.reset_search_field(),
            _ => state.close_library_search(),
        }
        note(
            facts,
            &format!(
                "search={} expanded={}",
                *state.search.peek() == initial_library_search(),
                state.search_expanded()
            ),
        );
        // The pending send the dismissal cancelled never fires.
        fire(state, clock, facts);
    });
    assert_eq!(facts, ["search=true expanded=false", "fired=0"]);
    assert!(!commands(&rx).iter().any(|command| matches!(
        command,
        crate::gui_core::GuiLibraryCommand::SearchQuery { .. }
    )));
}

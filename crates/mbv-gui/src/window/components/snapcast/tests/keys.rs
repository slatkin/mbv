//! The Snapcast screen's window-local keys (`add-snapcast-service` design D8,
//! task 7.8): one `#[case]` table maps each key over the screen to the answer it
//! gives, the command it sends, and the window fact it changes. The harness
//! builds the screen's controls, the window's list states, and its menu anchor
//! in one `DioxusDocument` root and runs each scenario in one effect, so the
//! keys write the same stores a press writes and no test opens a window, types
//! into a field, or waits.

use crate::core_thread::test_input_channel;
use std::cell::RefCell;
use std::rc::Rc;

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_core::service_runtime::ServiceState;
use rstest::rstest;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame, GuiSnapcastStreamFrame,
};
use crate::bridge::keys::{DomKey, DomModifiers};
use crate::core_thread::{CoreInput, CoreInputSender, TestInputReceiver};
use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use crate::window::components::list::snapcast_list_id;
use crate::window::components::snapcast::{SnapcastControls, StreamPicker, route_snapcast_key};
use crate::window::input::KeyOutcome;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;

/// The rows the fixture screen carries, by the keys the pick names.
const GROUP: &str = "group:downstairs";
const CLIENT: &str = "client:kitchen";
const SECOND_CLIENT: &str = "client:bedroom";
const STREAM: &str = "stream:default";

/// What one key over the screen must leave behind (spec `gui-snapcast-screen`
/// *Every screen action is reachable from the keyboard*).
#[derive(Debug, Clone, PartialEq)]
enum Effect {
    /// The key sends this command and changes no other window fact.
    Command(GuiSnapcastCommand),
    /// The key sends nothing and moves the pick to this row.
    Pick(&'static str),
    /// The key marks these Snapclients, in mark order.
    Marked(Vec<&'static str>),
    /// The key opens this row's menu.
    Menu(&'static str),
    /// The key opens this group's stream pick.
    Picker(&'static str),
    /// The key opens this row's rename draft.
    Rename(&'static str),
    /// The key is the DOM's, so its default runs and no window fact moves.
    Text,
    /// The key is the core's, so no window fact moves.
    Core,
}

/// The window facts one routed key left behind.
#[derive(Debug, Default, PartialEq, Eq, Clone)]
struct Observed {
    pick: Option<String>,
    marked: Vec<String>,
    menu: Option<String>,
    picker: Option<String>,
    picker_selected: Option<usize>,
    rename: Option<String>,
}

/// What the routing left: its answer and the window facts.
#[derive(Debug, Clone)]
struct Routed {
    answer: Option<KeyOutcome>,
    facts: Observed,
}

/// The fixture screen: one group with two connected Snapclients and two
/// streams. A screen that is not Ready carries no rows, as the core builds it.
fn frame(state: ServiceState) -> GuiSnapcastFrame {
    let ready = state == ServiceState::Ready;
    GuiSnapcastFrame {
        state,
        state_label: if ready { "Ready" } else { "Not configured" },
        // Only a saved setup carries the address, as the core builds it.
        host: ready.then(|| "snapserver.local".to_owned()),
        groups: ready.then(group).into_iter().collect(),
        streams: if ready { streams() } else { Vec::new() },
        play_here: false,
        this_machine: None,
        screen_open: false,
    }
}

/// One group row over its connected Snapclients.
fn group() -> GuiSnapcastGroupFrame {
    GuiSnapcastGroupFrame {
        key: GuiRowKey::new(GROUP),
        id: "downstairs".to_owned(),
        name: "Downstairs".to_owned(),
        stream_id: Some("default".to_owned()),
        muted: false,
        volume: Some(50),
        clients: vec![
            client(CLIENT, "kitchen", "Kitchen"),
            client(SECOND_CLIENT, "bedroom", "Bedroom"),
        ],
    }
}

/// One connected Snapclient row.
fn client(key: &str, id: &str, name: &str) -> GuiSnapcastClientFrame {
    GuiSnapcastClientFrame {
        key: GuiRowKey::new(key),
        id: id.to_owned(),
        group_id: "downstairs".to_owned(),
        name: name.to_owned(),
        volume_percent: Some(50),
        muted: false,
        latency_ms: Some(25),
        this_machine: false,
    }
}

/// The Snapserver's two streams, in its order: the group plays the first, so
/// `s` moves it to the second.
fn streams() -> Vec<GuiSnapcastStreamFrame> {
    vec![stream("default"), stream("radio")]
}

/// One stream row with a play control, so its menu holds an entry.
fn stream(id: &str) -> GuiSnapcastStreamFrame {
    GuiSnapcastStreamFrame {
        key: GuiRowKey::new(format!("stream:{id}")),
        id: id.to_owned(),
        status: Some("playing".to_owned()),
        title: None,
        artist: None,
        album: None,
        art_url: None,
        controls: vec![mbv_client_core::StreamControlCommand::Next],
    }
}

/// One keydown as the DOM names it.
fn dom(key: &str) -> DomKey {
    DomKey {
        key: key.to_owned(),
        code: String::new(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers {
            shift_key: false,
            ctrl_key: false,
            alt_key: false,
        },
    }
}

/// What the harness's root builds for one scenario.
type Props = (
    CoreInputSender,
    Rc<RefCell<Option<Routed>>>,
    Option<&'static str>,
    GuiSnapcastFrame,
    &'static str,
    Option<StreamPicker>,
);

/// The root: it builds the screen's stores in its own scope, where their signals
/// and callbacks find their owner, then seeds the open stream pick, picks the
/// row, and routes the key once. The route runs in a hook and not in an effect:
/// a key writes the list map it reads, so an effect would subscribe to that
/// write and route again forever.
fn harness(props: Props) -> Element {
    let (sender, routed, picked, screen, name, stream_picker) = props;
    let link = use_hook(move || CoreLink::new(sender));
    let command = use_callback(move |command: GuiSnapcastCommand| link.snapcast(command));
    let mut controls = use_hook(move || SnapcastControls::new(command));
    let lists = use_hook(ListStates::new);
    let anchor = use_hook(MenuAnchor::new);
    let rout = use_hook(move || {
        if let Some(open) = stream_picker {
            controls.picker.set(Some(open));
        }
        let id = snapcast_list_id();
        lists.select(&id, picked.map(GuiRowKey::new));
        let answer = route_snapcast_key(&dom(name), &screen, &controls, &lists, anchor);
        Routed {
            answer,
            facts: observed(&controls, &lists),
        }
    });
    routed.borrow_mut().get_or_insert(rout);
    rsx! {}
}

/// The window facts the stores hold now.
fn observed(controls: &SnapcastControls, lists: &ListStates) -> Observed {
    let id = snapcast_list_id();
    Observed {
        pick: lists.state(&id).selected.map(|key| key.as_str().to_owned()),
        marked: controls.marked.peek().clone(),
        menu: controls
            .row_menu
            .peek()
            .clone()
            .map(|menu| menu.key.as_str().to_owned()),
        picker: controls.picker.peek().clone().map(|picker| picker.group_id),
        picker_selected: controls.picker.peek().clone().map(|picker| picker.selected),
        rename: controls
            .rename
            .peek()
            .clone()
            .map(|draft| draft.key.as_str().to_owned()),
    }
}

/// The facts an effect must leave, starting from `picked`.
fn expected(picked: Option<&str>, effect: &Effect) -> Observed {
    let mut facts = Observed {
        pick: picked.map(str::to_owned),
        ..Observed::default()
    };
    match effect {
        Effect::Pick(key) => facts.pick = Some((*key).to_owned()),
        Effect::Marked(ids) => facts.marked = ids.iter().map(|id| (*id).to_owned()).collect(),
        Effect::Menu(key) => facts.menu = Some((*key).to_owned()),
        Effect::Picker(group) => {
            facts.picker = Some((*group).to_owned());
            facts.picker_selected = Some(0);
        }
        Effect::Rename(key) => facts.rename = Some((*key).to_owned()),
        Effect::Command(_) | Effect::Text | Effect::Core => {}
    }
    facts
}

/// The answer the router must give for one effect.
fn answer(effect: &Effect) -> Option<KeyOutcome> {
    match effect {
        Effect::Text => Some(KeyOutcome::Text),
        Effect::Core => None,
        Effect::Command(_)
        | Effect::Pick(_)
        | Effect::Marked(_)
        | Effect::Menu(_)
        | Effect::Picker(_)
        | Effect::Rename(_) => Some(KeyOutcome::Handled),
    }
}

/// Contract (spec `gui-snapcast-screen` *Every screen action is reachable from
/// the keyboard*, design D8): each key over the screen sends its command or
/// changes its window fact, and a key the screen does not answer stays the
/// core's.
#[rstest]
#[case::group_mute(Some(GROUP), ServiceState::Ready, "m", Effect::Command(GuiSnapcastCommand::ToggleGroupMute { group_id: "downstairs".to_owned() }))]
#[case::client_mute(Some(CLIENT), ServiceState::Ready, "m", Effect::Command(GuiSnapcastCommand::ToggleClientMute { id: "kitchen".to_owned() }))]
#[case::group_stream_pick(Some(GROUP), ServiceState::Ready, "s", Effect::Picker("downstairs"))]
#[case::play_here_toggle(Some(GROUP), ServiceState::Ready, "p", Effect::Command(GuiSnapcastCommand::PlayHere { on: true }))]
#[case::play_here_toggle_without_a_pick(None, ServiceState::Ready, "p", Effect::Command(GuiSnapcastCommand::PlayHere { on: true }))]
#[case::play_here_toggle_needs_a_saved_setup(None, ServiceState::NotConfigured, "p", Effect::Core)]
#[case::down_moves_the_pick(Some(GROUP), ServiceState::Ready, "ArrowDown", Effect::Pick(CLIENT))]
#[case::up_from_no_pick_takes_the_last_row(
    None,
    ServiceState::Ready,
    "ArrowUp",
    Effect::Pick("stream:radio")
)]
#[case::rename_starts_on_a_group(Some(GROUP), ServiceState::Ready, "F2", Effect::Rename(GROUP))]
#[case::mark_marks_a_client(Some(CLIENT), ServiceState::Ready, " ", Effect::Marked(vec!["kitchen"]))]
#[case::enter_opens_a_client_menu(Some(CLIENT), ServiceState::Ready, "Enter", Effect::Menu(CLIENT))]
#[case::enter_opens_a_stream_menu(Some(STREAM), ServiceState::Ready, "Enter", Effect::Menu(STREAM))]
#[case::a_group_row_has_no_menu(Some(GROUP), ServiceState::Ready, "Enter", Effect::Core)]
#[case::tab_is_the_doms(Some(GROUP), ServiceState::Ready, "Tab", Effect::Text)]
#[case::enter_runs_the_setup_action(
    None,
    ServiceState::NotConfigured,
    "Enter",
    Effect::Command(GuiSnapcastCommand::OpenSetup)
)]
fn a_key_over_the_screen_does_its_work(
    #[case] picked: Option<&'static str>,
    #[case] state: ServiceState,
    #[case] key: &'static str,
    #[case] effect: Effect,
) {
    let mut fixture = fixture(picked, state, key);
    let effect_answer = answer(&effect);
    let expected_commands = match &effect {
        Effect::Command(command) => vec![command.clone()],
        _ => Vec::new(),
    };
    assert_eq!(fixture.routed.answer, effect_answer);
    assert_eq!(fixture.commands(), expected_commands);
    assert_eq!(fixture.routed.facts, expected(picked, &effect));
}

/// Contract (spec `gui-snapcast-screen` *A group's mute and stream are changed
/// in place* — *The stream choice SHALL show each stream's status*, by pointer
/// and by key): `s` over a group opens the stream pick at that group with its
/// cursor on the stream the group plays, and sends nothing until a stream is
/// picked.
#[test]
fn s_opens_the_stream_pick_on_the_groups_stream() {
    let mut screen = frame(ServiceState::Ready);
    screen.groups[0].stream_id = Some("radio".to_owned());

    let fixture = fixture_on(screen, Some(GROUP), "s", None);

    assert_eq!(fixture.routed.facts.picker.as_deref(), Some("downstairs"));
    assert_eq!(fixture.routed.facts.picker_selected, Some(1));
}

/// Contract (add-snapcast-service, key parity): `s` over a lone Snapclient's
/// row opens the stream pick of the group that row belongs to — the group
/// paints no head of its own, and its row carries its stream choice.
#[test]
fn s_opens_the_stream_pick_on_the_lone_clients_group() {
    let mut screen = frame(ServiceState::Ready);
    screen.groups[0].clients.remove(1);

    let fixture = fixture_on(screen, Some(CLIENT), "s", None);

    assert_eq!(fixture.routed.facts.picker.as_deref(), Some("downstairs"));
    assert_eq!(fixture.routed.facts.picker_selected, Some(0));
}

/// Contract (add-snapcast-service, key parity): `p` over a frame without a
/// saved setup sends nothing — the preference it flips does not exist.
#[test]
fn play_here_toggle_without_a_saved_setup_sends_nothing() {
    let screen = frame(ServiceState::NotConfigured);

    let mut fixture = fixture_on(screen, None, "p", None);

    assert_eq!(fixture.routed.answer, None);
    assert_eq!(fixture.commands(), Vec::new());
}

/// Contract (spec `gui-snapcast-screen` *A group's mute and stream are changed
/// in place* — *The stream choice SHALL show each stream's status*, by key):
/// Down moves the open stream pick's cursor one stream, held at the last one.
#[test]
fn down_moves_the_stream_picks_cursor() {
    let open = picker(0);

    let fixture = fixture_with_picker(Some(GROUP), ServiceState::Ready, "ArrowDown", Some(open));

    assert_eq!(fixture.routed.answer, Some(KeyOutcome::Handled));
    assert_eq!(fixture.routed.facts.picker_selected, Some(1));
}

/// Contract (spec `gui-snapcast-screen` *A group's mute and stream are changed
/// in place* — *The stream choice SHALL show each stream's status*, by key):
/// Enter picks the stream the open pick rests on, sends it to that group, and
/// closes the pick.
#[test]
fn enter_picks_the_stream_the_pick_rests_on() {
    let open = picker(1);

    let mut fixture = fixture_with_picker(Some(GROUP), ServiceState::Ready, "Enter", Some(open));

    assert_eq!(
        fixture.commands(),
        vec![GuiSnapcastCommand::SetGroupStream {
            group_id: "downstairs".to_owned(),
            stream_id: "radio".to_owned(),
        }]
    );
    assert_eq!(fixture.routed.facts.picker, None);
}

/// Contract (spec `gui-snapcast-screen` *A group's mute and stream are changed
/// in place*, by key): Esc closes the open stream pick and sends nothing.
#[test]
fn escape_closes_the_stream_pick() {
    let open = picker(0);

    let mut fixture = fixture_with_picker(Some(GROUP), ServiceState::Ready, "Escape", Some(open));

    assert_eq!(fixture.routed.answer, Some(KeyOutcome::Handled));
    assert_eq!(fixture.routed.facts.picker, None);
    assert_eq!(fixture.commands(), Vec::new());
}

/// The fixture's stream pick over the Downstairs group, its cursor on
/// `selected`.
fn picker(selected: usize) -> StreamPicker {
    StreamPicker {
        group_id: "downstairs".to_owned(),
        x: 0.0,
        y: 0.0,
        selected,
    }
}

/// One routed key over a fixture screen.
struct Fixture {
    /// The document that owns the runtime the stores belong to; it lives as
    /// long as the fixture.
    _doc: DioxusDocument,
    routed: Routed,
    receiver: TestInputReceiver,
}

impl Fixture {
    /// The Snapcast commands the core link received, in send order.
    fn commands(&mut self) -> Vec<GuiSnapcastCommand> {
        self.receiver
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::Snapcast(command) => Some(command),
                _ => None,
            })
            .collect()
    }
}

/// Route one key over the fixture screen with `picked` picked.
fn fixture(picked: Option<&'static str>, state: ServiceState, key: &'static str) -> Fixture {
    fixture_with_picker(picked, state, key, None)
}

/// Route one key over the fixture screen with `picked` picked and, while the
/// scenario needs one, the stream pick already open.
fn fixture_with_picker(
    picked: Option<&'static str>,
    state: ServiceState,
    key: &'static str,
    stream_picker: Option<StreamPicker>,
) -> Fixture {
    fixture_on(frame(state), picked, key, stream_picker)
}

/// Route one key over `screen` with `picked` picked and the stream pick open
/// when the scenario names one.
fn fixture_on(
    screen: GuiSnapcastFrame,
    picked: Option<&'static str>,
    key: &'static str,
    stream_picker: Option<StreamPicker>,
) -> Fixture {
    let (sender, receiver) = test_input_channel();
    let routed: Rc<RefCell<Option<Routed>>> = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            harness,
            (
                sender,
                Rc::clone(&routed),
                picked,
                screen,
                key,
                stream_picker,
            ),
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    for _ in 0..8 {
        if !doc.poll(None) {
            break;
        }
    }
    let routed = routed
        .borrow_mut()
        .take()
        .expect("the effect routed the key");
    Fixture {
        _doc: doc,
        routed,
        receiver,
    }
}

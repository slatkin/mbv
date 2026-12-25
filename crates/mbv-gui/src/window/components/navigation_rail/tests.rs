//! Headless tests of the navigation rail (`add-miniview-navigation-rail` design
//! D3, task 4.3): the sections a set paints in rail order, the pins that lead
//! them, the command a press sends, the one command a right press sends, and the
//! full name every button carries. The press contracts ride the handler
//! functions the rail's own buttons call one line each (a headless document
//! cannot fire a DOM click). The core channel is a mock pair; no test opens a
//! window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::{GuiRailPin, TabIdentity};
use mbv_queue::ServiceKind;
use rstest::rstest;

use super::{
    NavigationRail, OVERFLOW_LABEL, RailKey, RailPlacement, pin_section, press_section, section_pin,
};
use crate::bridge::frame::library::{GuiLibraryPinFrame, GuiLibraryTabFrame};
use crate::core_thread::CoreInput;
use crate::gui_core::{GuiLibraryCommand, GuiLibraryIcon, GuiPlaylistsCommand};
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::library::state::LibraryState;
use crate::window::sections::Sections;
use crate::window::test_fixture::{marked_values, poll_until_idle};

/// What the fixture's root hands the test: the Library store, the report the
/// rail's presses send to the root, and that report's own callback.
struct Harness {
    state: LibraryState,
    reports: Rc<RefCell<Vec<HeaderPress>>>,
    opened: Callback<HeaderPress>,
}

/// The harness's props: the mock core sender, the destinations the rail lists,
/// the pins it shows, and the handle the root hands back.
#[derive(Clone)]
struct FixtureProps {
    sender: Sender<CoreInput>,
    tabs: Vec<GuiLibraryTabFrame>,
    pins: Vec<GuiLibraryPinFrame>,
    /// Whether the Queue column shows behind the rail.
    queue_active: bool,
    /// The destination that shows behind the rail, `None` while no destination does.
    current_tab: Option<usize>,
    /// Where the rail mounts.
    placement: RailPlacement,
    handle: Rc<RefCell<Option<Harness>>>,
}

/// The root: creates the Library store and its report, provides the store, and
/// paints the rail over the destinations the fixture lists.
fn rail_app(props: FixtureProps) -> Element {
    let FixtureProps {
        sender,
        tabs,
        pins,
        queue_active,
        current_tab,
        placement,
        handle,
    } = props;
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let state = use_hook(move || {
        LibraryState::new(
            Sections::new(),
            CoreLink::new(sender),
            Memo::new(|| 0.0),
            Arc::clone(&clock),
        )
    });
    provide_context(state.clone());
    let reports = use_hook(|| Rc::new(RefCell::new(Vec::new())));
    let heard = Rc::clone(&reports);
    let opened =
        use_hook(move || Callback::new(move |press: HeaderPress| heard.borrow_mut().push(press)));
    handle.borrow_mut().replace(Harness {
        state,
        reports,
        opened,
    });
    rsx! {
        NavigationRail {
            tabs,
            pins,
            current_tab,
            queue_active,
            // Five slots of the Queue header bar's 48 px, and the divider's one
            // pixel: the sets the tests below count.
            height: 241.0,
            on_destination_opened: Some(opened),
            placement,
        }
    }
}

/// One mounted rail a test drives from its own body.
struct Fixture {
    doc: DioxusDocument,
    state: LibraryState,
    reports: Rc<RefCell<Vec<HeaderPress>>>,
    opened: Callback<HeaderPress>,
    receiver: Receiver<CoreInput>,
}

/// One input the rail's presses sent, as the neutral commands the core applies.
/// A press sends nothing else, so an input of another kind fails every
/// assertion below.
#[derive(Debug, PartialEq, Eq)]
enum Sent {
    /// A Library panel command.
    Library(GuiLibraryCommand),
    /// A Playlists screen command.
    Playlists(GuiPlaylistsCommand),
    /// Any other input, which no rail press sends.
    Other,
}

impl Fixture {
    /// The inputs the rail's presses sent, in send order.
    fn sent(&self) -> Vec<Sent> {
        self.receiver
            .try_iter()
            .map(|input| match input {
                CoreInput::Library(command) => Sent::Library(command),
                CoreInput::Playlists(command) => Sent::Playlists(command),
                _ => Sent::Other,
            })
            .collect()
    }

    /// The reports the root heard, in send order.
    fn heard(&self) -> Vec<HeaderPress> {
        self.reports.borrow().clone()
    }
}

/// The identity a fixture destination carries: its own Emby library.
fn identity(library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: library_id.to_owned(),
    }
}

/// The destination tab at `position`, keyed by its own library.
fn tab(position: usize, label: &str) -> GuiLibraryTabFrame {
    GuiLibraryTabFrame {
        position,
        label: label.to_owned(),
        service: "Emby".to_owned(),
        icon: GuiLibraryIcon::Movies,
        identity: identity(label),
    }
}

/// The four presented destinations the fixture lists, in catalog order.
fn tabs() -> Vec<GuiLibraryTabFrame> {
    vec![
        tab(1, "Movies"),
        tab(2, "Music"),
        tab(3, "Books"),
        tab(4, "Games"),
    ]
}

/// The five presented libraries the right rail's tests list, in catalog order:
/// as many as the fixture's height holds slots.
fn libraries() -> Vec<GuiLibraryTabFrame> {
    vec![
        tab(1, "Movies"),
        tab(2, "Shows"),
        tab(3, "Music"),
        tab(4, "Books"),
        tab(5, "Games"),
    ]
}

/// The six presented libraries the right rail's overflow test lists, in catalog
/// order: one more than the fixture's height holds.
fn six_libraries() -> Vec<GuiLibraryTabFrame> {
    let mut tabs = libraries();
    tabs.push(tab(6, "Feeds"));
    tabs
}

/// The resolved pin frame of a fixture destination, as the core mints it.
fn pinned(tab: &GuiLibraryTabFrame) -> GuiLibraryPinFrame {
    GuiLibraryPinFrame {
        pin: GuiRailPin::Destination {
            destination: tab.identity.clone(),
        },
        position: Some(tab.position),
    }
}

/// The Queue's own resolved pin frame.
fn pinned_queue() -> GuiLibraryPinFrame {
    GuiLibraryPinFrame {
        pin: GuiRailPin::Queue,
        position: None,
    }
}

/// The Playlists screen's own resolved pin frame.
fn pinned_playlists() -> GuiLibraryPinFrame {
    GuiLibraryPinFrame {
        pin: GuiRailPin::Playlists,
        position: None,
    }
}

/// Mount the rail over `tabs` with `pins` pinned and the Queue showing.
fn built(tabs: Vec<GuiLibraryTabFrame>, pins: Vec<GuiLibraryPinFrame>) -> Fixture {
    mount(tabs, pins, true, None, RailPlacement::Left)
}

/// Mount the rail while the destination at `position` shows.
fn built_on(tabs: Vec<GuiLibraryTabFrame>, position: usize) -> Fixture {
    mount(tabs, Vec::new(), false, Some(position), RailPlacement::Left)
}

/// Mount the right rail over `tabs` with `pins` pinned: the two-column window's
/// rail, which carries the Wide Hero's floor band while `hero_collapsed`.
fn built_right(
    tabs: Vec<GuiLibraryTabFrame>,
    pins: Vec<GuiLibraryPinFrame>,
    hero_collapsed: bool,
) -> Fixture {
    mount(
        tabs,
        pins,
        false,
        None,
        RailPlacement::Right { hero_collapsed },
    )
}

/// Mount the rail over the sections the arguments name.
fn mount(
    tabs: Vec<GuiLibraryTabFrame>,
    pins: Vec<GuiLibraryPinFrame>,
    queue_active: bool,
    current_tab: Option<usize>,
    placement: RailPlacement,
) -> Fixture {
    let (sender, receiver) = channel::<CoreInput>();
    let handle: Rc<RefCell<Option<Harness>>> = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            rail_app,
            FixtureProps {
                sender,
                tabs,
                pins,
                queue_active,
                current_tab,
                placement,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    let Harness {
        state,
        reports,
        opened,
    } = handle
        .borrow_mut()
        .take()
        .expect("the root handed the store over");
    Fixture {
        doc,
        state,
        reports,
        opened,
        receiver,
    }
}

/// The names the rail's buttons carry, in paint order.
fn rail_names(doc: &DioxusDocument) -> Vec<String> {
    marked_values(doc, "data-rail-button", "aria-label")
}

/// Contract (spec *The rail lists every section*): a set paints the Queue first,
/// then the destinations it holds, and the last slot is the overflow button while
/// the sections take more than one set.
#[test]
fn the_rail_lists_the_queue_first_and_the_overflow_button_last() {
    let fixture = built(tabs(), Vec::new());

    assert_eq!(
        rail_names(&fixture.doc),
        ["Queue", "Movies", "Music", "Books", OVERFLOW_LABEL],
        "the first set did not paint the Queue and the destinations it holds"
    );
}

/// Contract (spec *The user pins sections*): the pinned sections lead the rail in
/// the order the user pinned them, each carrying the pin mark, and the other
/// sections follow in section order.
#[test]
fn the_pinned_sections_lead_the_rail_in_pin_order() {
    let tabs = tabs();
    let pins = vec![pinned(&tabs[1]), pinned_queue()];
    let fixture = built(tabs, pins);

    assert_eq!(
        marked_values(&fixture.doc, "data-rail-pin", "aria-label"),
        ["Music", "Queue"],
        "the pinned run did not carry the pins in the order the user pinned them"
    );
    assert_eq!(
        rail_names(&fixture.doc),
        ["Music", "Queue", "Movies", "Books", OVERFLOW_LABEL],
        "the sections did not follow the pinned run in section order"
    );
}

/// Contract (spec *Overflow stays inside the rail*): the overflow press shows the
/// next set. The button's press is the store's `advance_rail_set` with the set
/// count the paint resolved, which the fixture calls here. A set is the six
/// sections in the five slots the fixture's height holds, so two sets exist and
/// the second holds the last two sections.
#[test]
fn the_overflow_press_shows_the_next_set() {
    let mut fixture = built(tabs(), Vec::new());

    fixture.state.advance_rail_set(2);
    poll_until_idle(&mut fixture.doc);

    assert_eq!(
        rail_names(&fixture.doc),
        ["Games", "Playlists", OVERFLOW_LABEL],
        "the overflow press left the rail on its first set"
    );
}

/// Contract (spec *The rail lists every section*): the rail's sets together hold
/// every section once — the Queue, every presented destination, and Playlists —
/// so a section that no single set fits still shows through the overflow button.
#[test]
fn the_rails_sets_hold_every_section() {
    let mut fixture = built(tabs(), Vec::new());
    let first = rail_names(&fixture.doc);

    fixture.state.advance_rail_set(2);
    poll_until_idle(&mut fixture.doc);
    let second = rail_names(&fixture.doc);

    assert_eq!(
        [first, second].concat(),
        [
            "Queue",
            "Movies",
            "Music",
            "Books",
            OVERFLOW_LABEL,
            "Games",
            "Playlists",
            OVERFLOW_LABEL
        ],
        "the rail's sets did not hold every section"
    );
}

/// Contract (spec *The rail lists every section*): a press shows its section —
/// the Queue column, the destination at the tab's own position, or the Playlists
/// screen — and reports it to the root as the top bar does.
#[rstest]
#[case::queue(
    RailKey::Queue,
    vec![Sent::Playlists(GuiPlaylistsCommand::Close)],
    HeaderPress::Queue
)]
#[case::destination(
    RailKey::Tab(2),
    vec![
        Sent::Playlists(GuiPlaylistsCommand::Close),
        Sent::Library(GuiLibraryCommand::OpenDestination { position: 2 }),
    ],
    HeaderPress::Destination(2)
)]
#[case::playlists(
    RailKey::Playlists,
    vec![Sent::Playlists(GuiPlaylistsCommand::Toggle)],
    HeaderPress::Playlists { screen_shows: false }
)]
fn a_press_shows_its_section(
    #[case] key: RailKey,
    #[case] sent: Vec<Sent>,
    #[case] heard: HeaderPress,
) {
    let fixture = built(tabs(), Vec::new());

    press_section(&fixture.state, key, false, Some(fixture.opened));

    assert_eq!(fixture.sent(), sent, "the press sent another command");
    assert_eq!(
        fixture.heard(),
        [heard],
        "the press reported another answer to the root"
    );
}

/// Contract (spec *The user pins sections*): a right press sends the one pin
/// command and never the section press, and it returns the rail to its first set.
#[test]
fn a_right_press_sends_only_the_pin_command() {
    let fixture = built(tabs(), Vec::new());
    fixture.state.advance_rail_set(2);

    pin_section(&fixture.state, GuiRailPin::Queue);

    assert_eq!(
        fixture.sent(),
        [Sent::Library(GuiLibraryCommand::ToggleRailPin {
            pin: GuiRailPin::Queue
        })],
        "the right press sent another command beside the pin"
    );
    assert_eq!(
        fixture.state.ui.peek().rail_set_index,
        0,
        "the pin change left the rail on another set"
    );
}

/// Contract (spec *Pins persist*): a destination section pins by the
/// destination's stable identity, so the pin the next launch restores names the
/// section the press named.
#[test]
fn a_destination_section_pins_the_destinations_identity() {
    let tabs = tabs();

    assert_eq!(
        section_pin(RailKey::Tab(2), &tabs),
        Some(GuiRailPin::Destination {
            destination: identity("Music")
        }),
        "the destination section pinned no stable identity"
    );
}

/// Contract (spec *The rail marks the shown section*): the button of the section
/// the pane shows carries the current mark, and no other button does.
#[test]
fn the_shown_section_carries_the_current_mark() {
    let fixture = built_on(tabs(), 2);

    assert_eq!(
        marked_values(&fixture.doc, "aria-current", "aria-label"),
        ["Music"],
        "the current mark did not land on the shown section alone"
    );
}

/// Contract (spec *The rail marks the shown section*, the out-of-view scenario):
/// while the shown section is in a set that is not on show, the overflow button
/// carries the mark and no section does.
#[test]
fn an_out_of_view_section_marks_the_overflow_button() {
    let fixture = built_on(tabs(), 4);

    assert_eq!(
        marked_values(&fixture.doc, "aria-current", "aria-label"),
        [OVERFLOW_LABEL],
        "the current mark did not move to the overflow button"
    );
}

/// Contract (spec *The rail lists every section*): every button carries its
/// section's full name as its accessible name and as its tooltip, so the pointer
/// resting on a mark names the section the glyph can only suggest.
#[test]
fn every_button_carries_its_sections_full_name() {
    let fixture = built(tabs(), Vec::new());
    let names = ["Queue", "Movies", "Music", "Books", OVERFLOW_LABEL];

    assert_eq!(
        marked_values(&fixture.doc, "data-rail-button", "aria-label"),
        names,
        "a button carried another accessible name"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-rail-button", "data-tooltip"),
        names,
        "a button carried another tooltip"
    );
}

/// Contract (spec *The rail lists every section*, the right-rail scenario): the
/// right rail lists the presented libraries alone, so the Queue and Playlists
/// sections its left placement carries never paint there.
#[test]
fn the_right_rail_lists_the_presented_libraries_alone() {
    let fixture = built_right(tabs(), Vec::new(), false);

    assert_eq!(
        rail_names(&fixture.doc),
        ["Movies", "Music", "Books", "Games"],
        "the right rail painted a section that is not a presented library"
    );
}

/// Contract (spec *Overflow stays inside the rail*, the saved-pin scenario): a
/// saved Queue or Playlists pin names no section of the right rail, so it adds
/// no section and takes no slot. Five libraries fit the five slots the fixture's
/// height holds, so all five show with no overflow button, and the library the
/// user pinned leads them.
#[test]
fn the_right_rail_ignores_saved_queue_and_playlists_pins() {
    let libraries = libraries();
    let pins = vec![pinned_queue(), pinned_playlists(), pinned(&libraries[2])];
    let fixture = built_right(libraries, pins, false);

    assert_eq!(
        marked_values(&fixture.doc, "data-rail-pin", "aria-label"),
        ["Music"],
        "a saved Queue or Playlists pin led the right rail"
    );
    assert_eq!(
        rail_names(&fixture.doc),
        ["Music", "Movies", "Shows", "Books", "Games"],
        "the ignored pins took the slots the libraries paint in"
    );
}

/// Contract (spec *Overflow stays inside the rail*, the saved-pin scenario): the
/// ignored pins consume no slot of a rail too short for its libraries either, so
/// its sets still reach every library and hold no section of their own.
#[test]
fn the_right_rails_sets_hold_every_library_alone() {
    let pins = vec![pinned_queue(), pinned_playlists()];
    let mut fixture = built_right(six_libraries(), pins, false);
    let first = rail_names(&fixture.doc);

    fixture.state.advance_rail_set(2);
    poll_until_idle(&mut fixture.doc);
    let second = rail_names(&fixture.doc);

    assert_eq!(
        [first, second].concat(),
        [
            "Movies",
            "Shows",
            "Music",
            "Books",
            OVERFLOW_LABEL,
            "Games",
            "Feeds",
            OVERFLOW_LABEL
        ],
        "the right rail's sets did not reach every library, and libraries alone"
    );
}

/// Contract (spec *The rail lists every section*, the collapsed-Hero scenario):
/// the collapsed Wide Hero's expand control sits on the right rail's floor, and
/// the slots the rail counts stop above that band, so the control covers no
/// library. An expanded Hero mounts no band, and its libraries keep the whole
/// rail.
#[rstest]
#[case::collapsed(
    true,
    &["Expand the Hero pane"],
    &["Movies", "Shows", "Music", OVERFLOW_LABEL]
)]
#[case::expanded(
    false,
    &[],
    &["Movies", "Shows", "Music", "Books", "Games"]
)]
fn the_right_rails_floor_follows_the_heros_collapse(
    #[case] hero_collapsed: bool,
    #[case] controls: &'static [&'static str],
    #[case] names: &'static [&'static str],
) {
    let fixture = built_right(libraries(), Vec::new(), hero_collapsed);

    assert_eq!(
        marked_values(&fixture.doc, "data-hero-footer-collapse", "aria-label"),
        controls,
        "the rail's floor control did not follow the Hero's collapse"
    );
    assert_eq!(
        rail_names(&fixture.doc),
        names,
        "the rail's slots did not follow the Hero's collapse"
    );
}

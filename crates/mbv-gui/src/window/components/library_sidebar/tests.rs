//! Headless tests of the Library sidebar (change
//! `gui-library-navigation-sidebar` design D2, D3): the blocks a catalog makes,
//! the headings and the separation the paint shows for them, the active
//! destination's mark, the destination a press opens, and the pin surface the
//! sidebar paints nowhere. The press contract rides the handler the sidebar's
//! own rows call, because a headless document cannot fire a DOM click. The core
//! channel is a mock pair; no test opens a window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::TabIdentity;
use mbv_queue::ServiceKind;
use rstest::rstest;

use super::{LibrarySidebar, SidebarGroup, press_entry, sidebar_groups};
use crate::bridge::frame::library::GuiLibraryTabFrame;
use crate::core_thread::CoreInput;
use crate::gui_core::{GuiLibraryCommand, GuiLibraryIcon};
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::library::state::LibraryState;
use crate::window::sections::Sections;
use crate::window::test_fixture::{attribute_values, marked_texts, marked_values};

/// What the fixture's root hands the test: the Library store, the report the
/// sidebar's presses send to the root, and that report's own callback.
struct Harness {
    state: LibraryState,
    reports: Rc<RefCell<Vec<HeaderPress>>>,
    opened: Callback<HeaderPress>,
}

/// The harness's props: the mock core sender, the destinations the sidebar
/// lists, the destination that shows, and the handle the root hands back.
#[derive(Clone)]
struct FixtureProps {
    sender: Sender<CoreInput>,
    tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position, `None` while no listed library is active.
    current_tab: Option<usize>,
    handle: Rc<RefCell<Option<Harness>>>,
}

/// The root: creates the Library store and its report, provides the store, and
/// paints the sidebar over the destinations the fixture lists.
fn sidebar_app(props: FixtureProps) -> Element {
    let FixtureProps {
        sender,
        tabs,
        current_tab,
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
        LibrarySidebar { tabs, current_tab, on_destination_opened: Some(opened) }
    }
}

/// One mounted sidebar a test drives from its own body.
struct Fixture {
    doc: DioxusDocument,
    state: LibraryState,
    reports: Rc<RefCell<Vec<HeaderPress>>>,
    opened: Callback<HeaderPress>,
    receiver: Receiver<CoreInput>,
}

impl Fixture {
    /// The reports the root heard, in send order.
    fn heard(&self) -> Vec<HeaderPress> {
        self.reports.borrow().clone()
    }
}

/// The destination tab at `position` under the Service `service`.
fn tab(position: usize, label: &str, service: &str) -> GuiLibraryTabFrame {
    GuiLibraryTabFrame {
        position,
        label: label.to_owned(),
        service: service.to_owned(),
        icon: GuiLibraryIcon::Movies,
        identity: TabIdentity::ServiceLibrary {
            kind: ServiceKind::Emby,
            library_id: label.to_owned(),
        },
    }
}

/// The two libraries the fixture's Emby Service presents, in catalog order.
fn movies_and_shows() -> Vec<GuiLibraryTabFrame> {
    vec![tab(1, "Movies", "Emby"), tab(2, "Shows", "Emby")]
}

/// The one library the fixture's OPDS Service presents.
fn books() -> GuiLibraryTabFrame {
    tab(3, "Books", "OPDS")
}

/// The one library the fixture's Feeds Service presents, at a position past its
/// place in the list so a press proves it takes the frame's position.
fn feeds() -> GuiLibraryTabFrame {
    tab(5, "Feeds", "Feeds")
}

/// The catalog the fixture presents, in catalog order: two Emby libraries, then
/// the one OPDS library, then the one Feeds library.
fn tabs() -> Vec<GuiLibraryTabFrame> {
    [movies_and_shows(), vec![books(), feeds()]].concat()
}

/// The headed block over `tabs`, as the sidebar builds it.
fn headed(heading: &str, tabs: &[GuiLibraryTabFrame]) -> SidebarGroup {
    SidebarGroup::Headed {
        heading: heading.to_owned(),
        tabs: tabs.to_vec(),
    }
}

/// The bare row over `tab`.
fn single(tab: &GuiLibraryTabFrame, separated: bool) -> SidebarGroup {
    SidebarGroup::Single {
        tab: tab.clone(),
        separated,
    }
}

/// Mount the sidebar over `tabs` with `current_tab` showing.
fn mounted(tabs: Vec<GuiLibraryTabFrame>, current_tab: Option<usize>) -> Fixture {
    let (sender, receiver) = channel::<CoreInput>();
    let handle: Rc<RefCell<Option<Harness>>> = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            sidebar_app,
            FixtureProps {
                sender,
                tabs,
                current_tab,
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

/// The Library commands a press sent, in send order. The Playlists close that
/// leads them is the Library's one section press, which the rail's own tests
/// own, so this reader keeps what a destination row adds.
fn library_commands(receiver: &Receiver<CoreInput>) -> Vec<GuiLibraryCommand> {
    receiver
        .try_iter()
        .filter_map(|input| match input {
            CoreInput::Library(command) => Some(command),
            _ => None,
        })
        .collect()
}

/// Contract (spec *The Library sidebar groups multi-library Services under
/// headings*): a Service that presents several libraries makes one headed block,
/// a Service that presents one makes a bare row, and that row is separated from
/// a headed group directly above it.
#[rstest]
#[case::headed_group(
    movies_and_shows(),
    vec![headed("Emby", &movies_and_shows())]
)]
#[case::lone_library(vec![books()], vec![single(&books(), false)])]
#[case::lone_library_after_a_headed_group(
    [movies_and_shows(), vec![books()]].concat(),
    vec![headed("Emby", &movies_and_shows()), single(&books(), true)]
)]
#[case::lone_library_after_a_lone_library(
    vec![books(), feeds()],
    vec![single(&books(), false), single(&feeds(), false)]
)]
fn the_sidebar_groups_a_catalog_by_its_services(
    #[case] tabs: Vec<GuiLibraryTabFrame>,
    #[case] groups: Vec<SidebarGroup>,
) {
    assert_eq!(
        sidebar_groups(&tabs),
        groups,
        "the sidebar grouped the catalog another way"
    );
}

/// Contract (spec *The Library sidebar groups multi-library Services under
/// headings*): the paint heads a Service's several libraries, leaves a Service's
/// one library unheaded, and rules off that library from the headed group above
/// it — so exactly one rule shows in the fixture's catalog.
#[test]
fn the_sidebar_paints_a_heading_over_a_group_and_separates_a_lone_library() {
    let fixture = mounted(tabs(), Some(2));

    assert_eq!(
        marked_texts(&fixture.doc, "data-library-sidebar-heading"),
        ["Emby"],
        "the sidebar headed another set of Services"
    );
    assert_eq!(
        attribute_values(&fixture.doc, "data-library-sidebar-divider").len(),
        1,
        "the sidebar did not separate the lone library from the headed group alone"
    );
}

/// Contract (spec *The Library sidebar lists every presented library in catalog
/// order*): every presented library paints once, in catalog order, whatever the
/// user pinned in the Navigation rail — the sidebar reads no pins at all.
#[test]
fn the_sidebar_lists_every_library_in_catalog_order() {
    let fixture = mounted(tabs(), Some(2));

    assert_eq!(
        attribute_values(&fixture.doc, "data-library-sidebar-entry"),
        ["Movies", "Shows", "Books", "Feeds"],
        "the sidebar listed another set of destinations"
    );
}

/// Contract (spec *The Library sidebar lists every presented library in catalog
/// order*): the active destination carries the current mark, and while no listed
/// library is active — on Home and on Snapcast — no entry does.
#[rstest]
#[case::active_destination(Some(2), &["Shows"])]
#[case::no_active_destination(None, &[])]
fn the_current_mark_lands_on_the_active_destination_alone(
    #[case] current_tab: Option<usize>,
    #[case] marked: &[&str],
) {
    let fixture = mounted(tabs(), current_tab);

    assert_eq!(
        marked_values(&fixture.doc, "aria-current", "data-library-sidebar-entry"),
        marked,
        "the current mark did not land on the active destination alone"
    );
}

/// Contract (spec *The Library sidebar lists every presented library in catalog
/// order*): a press opens the destination the row paints — the frame's own tab
/// position, never the row's place in the list — and reports it to the root.
#[test]
fn a_press_opens_the_rows_own_position() {
    let fixture = mounted(tabs(), Some(2));

    press_entry(&fixture.state, &feeds(), Some(fixture.opened));

    assert_eq!(
        library_commands(&fixture.receiver),
        [GuiLibraryCommand::OpenDestination { position: 5 }],
        "the press did not open the row's own position"
    );
    assert_eq!(
        fixture.heard(),
        [HeaderPress::Destination(5)],
        "the press reported another destination to the root"
    );
}

/// Contract (spec *The Library sidebar does not support pinning*): the sidebar
/// paints no pin surface — CONTROL BASE's row takes no right press — so a right
/// press on an entry has nothing to toggle.
#[test]
fn the_sidebar_paints_no_pin_surface() {
    let fixture = mounted(tabs(), Some(2));

    assert!(
        attribute_values(&fixture.doc, "data-rail-pin").is_empty(),
        "the sidebar painted a pin mark"
    );
    assert!(
        attribute_values(&fixture.doc, "data-rail-button").is_empty(),
        "the sidebar painted the rail's section buttons"
    );
}

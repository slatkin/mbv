//! The global header's window contracts (design D7, D8 of
//! `move-playback-header-into-queue-footer`): the root mounts the top bar above
//! the panel row, and the Settings screen shows no header. The fixture root
//! composes the window's own column the way `App` does — the header above the
//! panel row — and reads every derived fact through the root's own helpers
//! ([`queue_column_shows`], [`library_column_shows`], [`header_facts`],
//! [`destination_pressed`]). The panel row's two columns are stand-ins: this
//! suite owns which of them paints, not what they paint. No test opens a
//! window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::channel;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::super::{
    MiniView, ROOT_STYLE, destination_pressed, header_facts, library_column_shows, painted_view,
    queue_column_shows,
};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::core_thread::CoreInput;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::library_top_bar::LibraryTopBar;
use crate::window::layout::LayoutEpoch;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::{SectionRef, Sections};

/// The viewport the fixture paints at: a Wide window.
const WIDTH: u32 = 1200;
const HEIGHT: u32 = 900;

// The Playlists screen takes the Library panel's slot, and Mini paints that
// slot on the Library pick only: read through the mounted pick, the screen
// opened into a Mini Queue view that never painted it, so the Queue kept the
// window and the screen was unreachable there. The mounted pick is untouched,
// so closing the screen returns to the Queue.
#[test]
fn mini_paints_the_playlists_screen_in_the_library_slot() {
    let open = painted_view(MiniView::Queue, true);
    assert!(!queue_column_shows(true, GuiArrangement::Mini, open));
    assert!(library_column_shows(true, GuiArrangement::Mini, open));
    assert_eq!(painted_view(MiniView::Queue, false), MiniView::Queue);
}

/// The screen the fixture paints: the two panels behind the global header, or
/// the Settings screen in their place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Panels,
    Settings,
}

/// The fixture root's props: the screen, the arrangement, and the cell the
/// root hands its section store back through.
#[derive(Clone)]
struct RootProps {
    screen: Screen,
    arrangement: GuiArrangement,
    handle: Rc<RefCell<Option<Sections>>>,
}

/// The root over the window's real stylesheet: the window's one column — the
/// header above the panel row — with the Settings screen in the panel row's
/// place while its section is present.
fn root(props: RootProps) -> Element {
    let RootProps {
        screen,
        arrangement,
        handle,
    } = props;
    let (sender, _core) = channel::<CoreInput>();
    let link = CoreLink::new(sender);
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    provide_context(use_hook(LayoutEpoch::new));
    // The list levels paint through the window's list map (task 6.3), whose
    // context the tree lists consume wherever a Library list paints.
    provide_context(use_hook(ListStates::new));
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let library_sections = sections.clone();
    let library_link = CoreLink::clone(&link);
    let library = use_hook(move || {
        LibraryState::new(
            library_sections,
            library_link,
            Memo::new(|| 0.0),
            Arc::clone(&clock),
        )
    });
    provide_context(library);
    handle.borrow_mut().replace(sections.clone());

    let settings_open = screen == Screen::Settings;
    // The Mini view and the panel row's two columns (design D8), through the
    // root's own pick.
    let mini_view = use_signal(MiniView::default);
    let mini = mini_view.cloned();
    let panel_shows = true;
    let queue_visible = queue_column_shows(panel_shows, arrangement, mini);
    let library_visible = library_column_shows(panel_shows, arrangement, mini);
    // The header's facts and its press (design D7, D8).
    let header = header_facts(&sections);
    let header_current_tab = header.current_tab;
    let header_home_active = header.home_active;
    let mut opened = mini_view;
    let on_destination_opened = Callback::new(move |pressed: usize| {
        destination_pressed(
            arrangement,
            &mut opened,
            pressed,
            header_current_tab,
            header_home_active,
        );
    });

    let stylesheet = ROOT_STYLE.as_str();
    rsx! {
        style { "{stylesheet}" }
        main { class: "h-dvh w-full overflow-hidden",
            div { class: "flex h-full min-h-0 w-full min-w-0 flex-col",
                if !settings_open {
                    LibraryTopBar {
                        tabs: header.tabs.clone(),
                        current_tab: header.current_tab,
                        home_active: header.home_active,
                        on_destination_opened: Some(on_destination_opened),
                    }
                }
                div {
                    class: "relative flex min-h-0 flex-1 w-full min-w-0 overflow-hidden",
                    "data-panel-row": "",
                    if settings_open {
                        div { class: "flex flex-1", "data-settings-screen": "" }
                    } else {
                        if library_visible {
                            div { class: "flex flex-1", "data-library-column": "" }
                        }
                        if queue_visible {
                            div { class: "flex flex-1", "data-queue-column": "" }
                        }
                    }
                }
            }
        }
    }
}

struct Fixture {
    doc: DioxusDocument,
    sections: Sections,
}

impl Fixture {
    /// Build the screen's document over a `WIDTH` × `HEIGHT` viewport and the
    /// window's real stylesheet.
    fn built(screen: Screen, arrangement: GuiArrangement) -> Self {
        let handle = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                root,
                RootProps {
                    screen,
                    arrangement,
                    handle: Rc::clone(&handle),
                },
            ),
            DocumentConfig {
                viewport: Some(Viewport::new(WIDTH, HEIGHT, 1.0, ColorScheme::Light)),
                ua_stylesheets: vec![blitz_dom::UserAgentStylesheet::default_sheet()],
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        let sections = handle
            .borrow_mut()
            .take()
            .expect("the root handed its store over");
        let mut fixture = Self { doc, sections };
        fixture.settle();
        fixture
    }

    /// Poll the document until its effects have run, then resolve its style and
    /// layout, as the renderer's frame does before it paints.
    fn settle(&mut self) {
        for _ in 0..8 {
            if !self.doc.poll(None) {
                break;
            }
        }
        self.doc.inner.borrow_mut().resolve(0.0);
    }

    /// Write the Settings section's frame, as the core's batch would.
    fn carry_settings(&mut self) {
        let mut settings = self.sections.settings;
        self.doc.vdom.in_runtime(move || {
            settings.set(Some(SectionRef::new(GuiSettingsFrame {
                section: GuiSettingsSection::Services,
                sections: vec![GuiSettingsSection::Services],
                content: GuiSettingsContent::Rows { rows: Vec::new() },
            })));
        });
        self.settle();
    }

    /// Whether the selector names a node in the painted tree.
    fn presents(&self, selector: &str) -> bool {
        matches!(self.doc.inner().query_selector(selector), Ok(Some(_)))
    }
}

/// Contract (spec "The first GUI slice presents the player panel of the design
/// canvas", the scenario "The header spans both columns"): the header paints
/// and both columns paint. How wide the header is and where the columns sit
/// under it are design presentation, not a contract: no test asserts geometry
/// (a full-window-width assert broke on a presentation-only change; user
/// decision 2026-11-19).
#[test]
fn the_header_paints_with_both_columns() {
    let fixture = Fixture::built(Screen::Panels, GuiArrangement::Wide);

    assert!(
        fixture.presents("[data-library-region=\"topBar\"]"),
        "the header paints"
    );
    assert!(
        fixture.presents("[data-library-column]") && fixture.presents("[data-queue-column]"),
        "both columns paint"
    );
}

/// Contract (spec "The first GUI slice presents the player panel of the design
/// canvas", the scenario "The Settings screen shows"): no global header paints
/// while the Settings screen shows.
#[test]
fn the_settings_screen_paints_no_header() {
    let mut fixture = Fixture::built(Screen::Settings, GuiArrangement::Wide);
    fixture.carry_settings();

    assert!(
        fixture.presents("[data-settings-screen]"),
        "the Settings screen paints"
    );
    assert!(
        !fixture.presents("[data-library-region=\"topBar\"]"),
        "no header paints above it"
    );
}

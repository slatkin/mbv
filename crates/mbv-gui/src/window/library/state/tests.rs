//! Headless tests of the Library interaction state (D16): the popover,
//! filter, and Narrow Hero overlay contracts the shared store owns. The
//! harness builds a `DioxusDocument` whose root creates the store and
//! runs the scenario in one effect, so no test opens a window or sleeps, and
//! the carried content is mock data: no IPC runs.

use std::sync::{Arc, Mutex, mpsc};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::frame::library::{
    GuiDestinationList, GuiEmbyHeroFrame, GuiEmbyList, GuiEmbyRowFrame, GuiEmbyRowKindFrame,
    GuiFavouritesList, GuiLibraryDetail, GuiLibraryList, GuiLibraryTabFrame, GuiRowArtFrame,
    GuiRowMediaKindFrame,
};
use crate::bridge::frame::list::GuiHomeRowStateFrame;
use crate::bridge::sections::GuiSectionBatch;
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

/// The plain Emby library list section value with the destination's view
/// Favourites (emby-favourites design D6): the favourites rows ride the list
/// part and the library's own rows are empty, as the core sends it while that
/// view paints. A plain Emby library carries the fixture, because a Grouped
/// Music destination is excluded from favourites everywhere (design D11).
fn emby_favourites_list(rows: Vec<GuiEmbyRowFrame>) -> GuiLibraryList {
    GuiLibraryList {
        refreshing: false,
        tabs: vec![GuiLibraryTabFrame {
            position: 1,
            label: "Movies".to_owned(),
        }],
        current_tab: Some(1),
        destination: GuiDestinationList::Emby(GuiEmbyList {
            view: crate::gui_core::GuiLibraryView::Favourites,
            sort: None,
            lib_idx: 0,
            library_name: "Movies".to_owned(),
            collections: None,
            collection_names: Vec::new(),
            feed_group: false,
            loading: false,
            failed: false,
            rows: Vec::new(),
            favourites: Some(GuiFavouritesList {
                loading: false,
                rows,
                selected: None,
                hero: None,
            }),
        }),
    }
}

/// The plain Emby library list section value in the Favourites view with a
/// picked row's Hero on the list part (emby-favourites design D6): the
/// destination's detail part carries no Hero while that view paints.
fn emby_favourites_hero_list(hero: bool) -> GuiLibraryList {
    let row = favourite_row("m1", "Alien");
    let mut list = emby_favourites_list(vec![row.clone()]);
    let GuiDestinationList::Emby(emby) = &mut list.destination else {
        panic!("emby fixture");
    };
    emby.favourites = Some(GuiFavouritesList {
        loading: false,
        rows: vec![row],
        selected: Some("m1".to_owned()),
        hero: hero.then(|| GuiEmbyHeroFrame {
            title: "Alien".to_owned(),
            facts: crate::bridge::frame::hero::GuiHeroFactsFrame {
                pills: Vec::new(),
                rows: Vec::new(),
            },
            overview: None,
            art_shape: crate::bridge::frame::library::GuiArtShapeFrame::Landscape,
            art: None,
            cast: Vec::new(),
            heart: None,
        }),
    });
    list
}

/// One carried favourites row with no art and no played state.
fn favourite_row(id: &str, title: &str) -> GuiEmbyRowFrame {
    GuiEmbyRowFrame {
        id: id.to_owned(),
        title: title.to_owned(),
        subtitle: None,
        date: None,
        sort_letter: None,
        kind: GuiEmbyRowKindFrame::Media,
        state: GuiHomeRowStateFrame::Ordinary,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Video,
    }
}

/// The `panel` section value the batch carries: the expanded panel at the
/// first reset epoch.
fn panel() -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed: false,
        queue_folded: false,
        ui_reset_epoch: 0,
    }
}

/// A batch that carries the given Library sections at `revision`: a section
/// applies only a revision the store has not held, so a test that changes the
/// carried content twice moves the revision on.
fn library_batch_at(
    revision: u64,
    list: Option<GuiLibraryList>,
    detail: Option<GuiLibraryDetail>,
) -> GuiSectionBatch {
    let mut batch = GuiSectionBatch::default();
    if let Some(list) = list {
        batch.library_list = Some(crate::bridge::sections::GuiSection {
            revision,
            value: Some(list),
        });
    }
    if let Some(detail) = detail {
        batch.library_detail = Some(crate::bridge::sections::GuiSection {
            revision,
            value: Some(detail),
        });
    }
    batch.panel = Some(crate::bridge::sections::GuiSection {
        revision,
        value: panel(),
    });
    batch
}

/// Carry the given Library content into the store's sections.
fn carry(state: &LibraryState, list: Option<GuiLibraryList>, detail: Option<GuiLibraryDetail>) {
    carry_at(state, 1, list, detail);
}

/// Carry the given Library content at `revision`, so a second carry replaces
/// the content the store already holds.
fn carry_at(
    state: &LibraryState,
    revision: u64,
    list: Option<GuiLibraryList>,
    detail: Option<GuiLibraryDetail>,
) {
    let mut sections = state.sections.clone();
    sections.apply_batch(&library_batch_at(revision, list, detail));
}

/// Issue 1028: one close point. A popover that joins `close_popovers` is
/// closed by the root press and by a destination change, so none can stick.
#[test]
fn close_popovers_closes_every_dropdown_and_the_search_panel_and_clears_filters() {
    let (facts, _rx) = run(|state, facts| {
        state.set_search_collapsed(true);
        state.toggle_collections_dropdown();
        state.set_collections_filter("rock".to_owned());
        state.toggle_library_view_dropdown();
        state.toggle_shows_seasons_dropdown();
        state.set_shows_seasons_filter("s1".to_owned());
        state.open_search_panel();
        state.close_popovers();
        let ui = state.ui.peek();
        let mut facts = facts.lock().expect("facts");
        facts.push(format!("collections={:?}", ui.collections));
        facts.push(format!("view={:?}", ui.library_view));
        facts.push(format!("seasons={:?}", ui.shows_seasons));
        facts.push(format!("search_panel={}", ui.search_control.panel_open));
    });
    assert_eq!(
        facts,
        [
            "collections=DropdownState(None)",
            "view=DropdownState(None)",
            "seasons=DropdownState(None)",
            "search_panel=false",
        ]
    );
}

/// emby-favourites design D6, D7: the Narrow Hero overlay's fact reads the
/// Favourites list part's Hero, which the destination's detail part does not
/// carry while that view paints, so Esc closes the overlay the pane paints. A
/// Favourites view with no Hero opens no overlay.
#[test]
fn the_narrow_hero_overlay_opens_for_a_favourites_hero() {
    let with_hero = emby_favourites_hero_list(true);
    let without_hero = emby_favourites_hero_list(false);
    let (facts, _rx) = run(move |state, facts| {
        carry(state, Some(with_hero.clone()), None);
        state.view_library_detail();
        let ui = state.ui.peek().clone();
        let mut recorded = facts.lock().expect("facts");
        recorded.push(format!(
            "narrow={} wide={}",
            state.hero_overlay_open(&ui, crate::window::arrangement::GuiArrangement::Narrow),
            state.hero_overlay_open(&ui, crate::window::arrangement::GuiArrangement::Wide)
        ));
        drop(recorded);
        carry_at(state, 2, Some(without_hero.clone()), None);
        facts.lock().expect("facts").push(format!(
            "without hero={}",
            state.hero_overlay_open(&ui, crate::window::arrangement::GuiArrangement::Narrow)
        ));
    });
    assert_eq!(facts, ["narrow=true wide=false", "without hero=false"]);
}

/// A late filter write must not reopen a closed popover (review of #1028).
#[test]
fn a_filter_write_leaves_a_closed_dropdown_closed() {
    let (facts, _rx) = run(|state, facts| {
        state.set_collections_filter("late".to_owned());
        facts
            .lock()
            .expect("facts")
            .push(format!("open={}", state.collections_open()));
    });
    assert_eq!(facts, ["open=false"]);
}

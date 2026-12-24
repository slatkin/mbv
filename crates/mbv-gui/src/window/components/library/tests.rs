//! Headless test of the Library composite's painted structure (design D1 of
//! `gui-library-first-layout`): Wide paints the list region, its divider, then
//! the Hero region, and the section's own Hero fact decides whether the pane
//! paints at all. The regions' looks are the stylesheet's work, so no test
//! opens a window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::GuiPanelWidths;
use rstest::rstest;

use super::LibraryPanel;
use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiOpdsBandFrame, GuiOpdsModeFrame,
};
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape,
};
use crate::core_thread::CoreInput;
use crate::window::app::ROOT_STYLE;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::{SectionRef, Sections};
use crate::window::test_fixture::{
    MountedBoxes, attribute_values, marked_texts, marked_values, poll_until_idle,
};

/// The Hero pane's painted width, in pixels: a width the user dragged it to.
const HERO_WIDTH: f32 = 420.0;

/// The Library column the panel paints in, in pixels: wide enough for the Hero
/// pane and the list's minimum.
const LIBRARY_COLUMN: f32 = 900.0;

/// The one list the fixture's section carries: a flat list with no row, so the
/// test reads the panel's regions and never a row's own structure.
fn list() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title("Shows".to_owned()),
            sort: None,
            layout: None,
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            view_switch: None,
        }),
        rows: Vec::new().into(),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// The Hero the fixture's section carries: a title and nothing else, since the
/// test reads where the region paints, not what the Hero says.
fn hero() -> GuiHeroFrame {
    GuiHeroFrame {
        title: "The Show".to_owned(),
        title_link: false,
        title_caps: false,
        meta: Vec::new(),
        rows: Vec::new(),
        art_shape: GuiArtShapeFrame::Landscape,
        art: None,
        overview: None,
        cast: Vec::new(),
        actions: Vec::new(),
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::None,
    }
}

/// The section the fixture's panel paints, carrying a Hero only with `hero`.
fn section(hero: bool) -> GuiLibrarySection {
    GuiLibrarySection {
        list: list(),
        hero: hero.then(self::hero),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        summary: None,
        reveal_panel: 0,
        searchable_services: Vec::new(),
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
        opds: None,
    }
}

/// The fixture root's props: the arrangement to paint in, and the cells the
/// root hands its section, Library, and list stores back through.
#[derive(Clone)]
struct FixtureProps {
    arrangement: GuiArrangement,
    sections: Rc<RefCell<Option<Sections>>>,
    library: Rc<RefCell<Option<LibraryState>>>,
    lists: Rc<RefCell<Option<ListStates>>>,
    shown: Rc<RefCell<Option<Signal<bool>>>>,
}

/// The root: the contexts `App` provides the panel, then the panel itself while
/// the window shows it.
fn panel(props: FixtureProps) -> Element {
    let FixtureProps {
        arrangement,
        sections: handle,
        library: library_handle,
        lists: lists_handle,
        shown: shown_handle,
    } = props;
    let (sender, _core) = mpsc::channel::<CoreInput>();
    let link = CoreLink::new(sender);
    provide_context(CoreLink::clone(&link));
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    handle.borrow_mut().replace(sections.clone());
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(Arc::clone(&clock));
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    let lists = use_hook(ListStates::new);
    provide_context(lists.clone());
    lists_handle.borrow_mut().replace(lists);
    provide_context(use_hook(MenuAnchor::new));
    provide_context(use_hook(|| {
        PanelWidthsStore::new(GuiPanelWidths::default(), Arc::new(|_| {}))
    }));
    let library = use_hook(|| {
        LibraryState::new(
            sections.clone(),
            link,
            Memo::new(|| 0.0),
            Arc::clone(&clock),
        )
    });
    provide_context(library.clone());
    library_handle.borrow_mut().replace(library);
    // The window's mount condition for the panel: another surface in the
    // Library column's slot unmounts the panel, so a test can bump the section
    // while no panel reads it, as the Mini view, the Playlists and Snapcast
    // screens, and Settings do.
    let shown = use_signal(|| true);
    shown_handle.borrow_mut().replace(shown);
    // The pane's own floor is what the footer test measures, so the fixture
    // lays the panel out over the window's stylesheet, inside a definite
    // height: only a bounded column puts its footer band on the floor.
    let style = ROOT_STYLE.as_str();
    rsx! {
        style { "{style}" }
        main {
            style: "display: flex; flex-direction: column; height: 800px;",
            div { class: "flex h-full min-h-0 w-full min-w-0 flex-col",
                if shown() {
                    LibraryPanel {
                        arrangement,
                        hero_width: HERO_WIDTH,
                        library_column: LIBRARY_COLUMN,
                        mini_browse: false,
                    }
                }
            }
        }
    }
}

/// One mounted Library panel, with the stores the test writes its section and
/// its list state through.
struct Fixture {
    doc: DioxusDocument,
    sections: Sections,
    library: LibraryState,
    lists: ListStates,
    shown: Signal<bool>,
    _core: Receiver<CoreInput>,
}

impl Fixture {
    /// Build the panel in `arrangement` over a section that carries a Hero
    /// only with `hero`.
    fn built(arrangement: GuiArrangement, hero: bool) -> Self {
        let (sender, core) = mpsc::channel();
        let handle = Rc::new(RefCell::new(None));
        let library = Rc::new(RefCell::new(None));
        let lists = Rc::new(RefCell::new(None));
        let shown = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                panel,
                FixtureProps {
                    arrangement,
                    sections: Rc::clone(&handle),
                    library: Rc::clone(&library),
                    lists: Rc::clone(&lists),
                    shown: Rc::clone(&shown),
                },
            ),
            DocumentConfig {
                viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        let _ = sender;
        let sections = handle
            .borrow_mut()
            .take()
            .expect("the root handed its section store over");
        let library = library
            .borrow_mut()
            .take()
            .expect("the root handed its Library store over");
        let lists = lists
            .borrow_mut()
            .take()
            .expect("the root handed its list store over");
        let shown = shown
            .borrow_mut()
            .take()
            .expect("the root handed its mount fact over");
        let mut fixture = Self {
            doc,
            sections,
            library,
            lists,
            shown,
            _core: core,
        };
        fixture.write(hero);
        fixture
    }

    /// Press the Hero footer's collapse control, as the painted control's
    /// callback does: the toggle is the Library panel's own state, so the
    /// test runs it directly.
    fn toggle_hero(&mut self) {
        let library = self.library.clone();
        self.doc.vdom.in_runtime(move || {
            library.toggle_library_hero_collapse();
        });
        poll_until_idle(&mut self.doc);
    }

    /// Unmount the panel, as the window does when another surface takes the
    /// Library column's slot.
    fn unmount(&mut self) {
        let mut shown = self.shown;
        self.doc.vdom.in_runtime(move || shown.set(false));
        poll_until_idle(&mut self.doc);
    }

    /// Mount the panel again, as the window does when its slot shows it.
    fn mount(&mut self) {
        let mut shown = self.shown;
        self.doc.vdom.in_runtime(move || shown.set(true));
        poll_until_idle(&mut self.doc);
    }

    /// Write the panel's section, as the core's batch would.
    fn write(&mut self, hero: bool) {
        self.write_section(section(hero));
    }

    /// Write `section`, as the core's batch would.
    fn write_section(&mut self, section: GuiLibrarySection) {
        let mut sections = self.sections.clone();
        self.doc.vdom.in_runtime(move || {
            sections.library.set(Some(SectionRef::new(section)));
        });
        poll_until_idle(&mut self.doc);
    }

    /// The `attribute` values the painted panel carries, in paint order.
    fn values(&self, attribute: &str) -> Vec<String> {
        attribute_values(&self.doc, attribute)
    }
}

/// Contract (user request 2026-12-15): the Wide Library panel paints the list
/// region, the Hero divider, then the Hero region on the right; a section that
/// carries no Hero paints the list alone, with no pane and no divider.
#[rstest]
#[case::a_hero_paints_its_pane_after_the_list(true, &["list", "hero"], &["hero"])]
#[case::no_hero_leaves_the_list_alone(false, &["list"], &[])]
fn the_wide_library_paints_the_hero_pane_after_the_list(
    #[case] hero: bool,
    #[case] regions: &'static [&'static str],
    #[case] dividers: &'static [&'static str],
) {
    let fixture = Fixture::built(GuiArrangement::Wide, hero);

    assert_eq!(fixture.values("data-library-region"), regions);
    assert_eq!(fixture.values("data-divider"), dividers);
}

/// Contract (user request 2026-12-08): the Wide Hero pane carries its own
/// footer band, whose chevron collapses the pane to its rail — the footer
/// alone, no Hero frame, no divider — and expands it again, its glyph
/// reversed. The control sits in the band's floor in both states, so its
/// press target keeps its height and edge.
#[test]
fn the_hero_footer_collapses_the_pane_to_its_rail() {
    let mut fixture = Fixture::built(GuiArrangement::Wide, true);
    assert_eq!(
        marked_values(&fixture.doc, "data-hero-footer-collapse", "aria-label"),
        ["Collapse the Hero pane"],
        "the expanded pane's control did not name the collapse"
    );

    fixture.doc.lay_out();
    let expanded = fixture.doc.box_rect("data-hero-footer");

    fixture.toggle_hero();
    fixture.doc.lay_out();
    let collapsed = fixture.doc.box_rect("data-hero-footer");
    assert_eq!(
        collapsed.1, expanded.1,
        "the collapsed rail moved the footer band off the pane's floor"
    );
    assert_eq!(
        collapsed.3, expanded.3,
        "the collapsed rail changed the footer band's height"
    );
    assert_eq!(
        fixture.values("data-library-hero-collapsed"),
        [String::new()],
        "the pane did not paint its collapsed rail"
    );
    assert_eq!(
        fixture.values("data-hero"),
        Vec::<String>::new(),
        "the collapsed rail did not drop the Hero frame"
    );
    assert_eq!(
        fixture.values("data-divider"),
        Vec::<String>::new(),
        "the collapsed rail did not drop the divider"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-hero-footer-collapse", "aria-label"),
        ["Expand the Hero pane"],
        "the rail's control did not reverse"
    );

    fixture.toggle_hero();
    assert_eq!(
        fixture.values("data-library-hero-collapsed"),
        Vec::<String>::new(),
        "the expanded pane did not drop the collapsed rail"
    );
    assert_eq!(
        fixture.values("data-divider"),
        ["hero"],
        "the expanded pane did not mount its divider again"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-hero-footer-collapse", "aria-label"),
        ["Collapse the Hero pane"],
        "the expanded control did not name the collapse again"
    );
}

/// Contract (change `expand-global-search-services` design D5): a Find in
/// Library that settles naming no row to reveal bumps the section's clear id,
/// and the panel then closes the shown list's `/` filter — the text goes with it
/// — so the destination the request landed on paints its rows instead of
/// narrowing them away.
#[test]
fn the_find_clear_filter_id_clears_the_shown_lists_filter() {
    let mut fixture = Fixture::built(GuiArrangement::Wide, false);
    let list = GuiListId::new("library");

    let lists = fixture.lists.clone();
    let filter_list = list.clone();
    fixture.doc.vdom.in_runtime(move || {
        lists.set_filter(&filter_list, "bea".to_owned());
        lists.open_filter(&filter_list);
    });
    poll_until_idle(&mut fixture.doc);
    assert_eq!(
        fixture.lists.peek_state(&list).filter,
        "bea",
        "the list holds the filter the test typed"
    );

    let mut cleared = section(false);
    cleared.find_clear_filter_id = 1;
    let mut sections = fixture.sections.clone();
    fixture.doc.vdom.in_runtime(move || {
        sections.library.set(Some(SectionRef::new(cleared)));
    });
    poll_until_idle(&mut fixture.doc);

    let held = fixture.lists.peek_state(&list);
    assert!(held.filter.is_empty(), "the clear empties the filter text");
    assert!(!held.filter_open, "the clear closes the filter field");
}

/// Contract (change `expand-global-search-services` design D5, PR 1165 review):
/// the clear id the panel last answered lives in the root's Library state, so a
/// Find in Library that settles while another surface covers the panel — the
/// Mini view, the Playlists and Snapcast screens, Settings — still clears the
/// `/` filter when the panel mounts again. The filter lives in the root's list
/// state, so the unmount that hid the panel did not clear it either.
#[test]
fn a_clear_id_bumped_while_the_panel_was_unmounted_clears_the_filter() {
    let mut fixture = Fixture::built(GuiArrangement::Wide, false);
    let list = GuiListId::new("library");

    let lists = fixture.lists.clone();
    let filter_list = list.clone();
    fixture.doc.vdom.in_runtime(move || {
        lists.set_filter(&filter_list, "bea".to_owned());
    });
    poll_until_idle(&mut fixture.doc);
    assert_eq!(
        fixture.lists.peek_state(&list).filter,
        "bea",
        "the list holds the filter the test typed"
    );

    fixture.unmount();
    let mut bumped = section(false);
    bumped.find_clear_filter_id = 1;
    fixture.write_section(bumped);
    fixture.mount();

    assert!(
        fixture.lists.peek_state(&list).filter.is_empty(),
        "the bump the unmounted panel never saw clears the filter it mounts over"
    );
}

/// The section a Books destination mints (change `add-opds-ebook-reader`,
/// design D4): the fixture's list under `band`.
fn banded_section(band: GuiOpdsBandFrame) -> GuiLibrarySection {
    GuiLibrarySection {
        opds: Some(band),
        ..section(false)
    }
}

/// One mode pill of a band, as the core mints it.
fn pill(index: usize, label: &str, active: bool) -> GuiOpdsModeFrame {
    GuiOpdsModeFrame {
        index,
        label: label.to_owned(),
        active,
    }
}

/// Contract (design D4, *Root feed -> browse modes*): the Books destination
/// paints one pill per root entry and marks exactly the mode the browse sits on,
/// so the band is the selector the design names.
#[test]
fn the_books_band_paints_a_pill_per_mode_with_the_active_one_marked() {
    let mut fixture = Fixture::built(GuiArrangement::Wide, false);
    fixture.write_section(banded_section(GuiOpdsBandFrame {
        modes: vec![pill(0, "New", true), pill(1, "All Books", false)],
        back: None,
        placeholder: None,
    }));

    assert_eq!(
        fixture.values("data-opds-mode"),
        ["New", "All Books"],
        "the band paints one pill per root entry, in root order"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-opds-mode-active", "data-opds-mode"),
        ["New"],
        "exactly the mode the browse sits on is marked"
    );
    assert!(
        fixture.values("data-opds-back").is_empty(),
        "a browse at its mode's own root paints no Back control"
    );
    assert!(
        fixture.values("data-opds-placeholder").is_empty(),
        "a catalog that can present paints no placeholder"
    );
}

/// Contract (design D4, *Root feed -> browse modes*): a drilled-down browse
/// paints the Back control naming the feed it restores, so one press pops the
/// breadcrumb the band's own frame carries.
#[test]
fn the_books_band_paints_a_back_control_over_a_breadcrumb() {
    let mut fixture = Fixture::built(GuiArrangement::Wide, false);
    fixture.write_section(banded_section(GuiOpdsBandFrame {
        modes: vec![pill(0, "New", true)],
        back: Some("Authors".to_owned()),
        placeholder: None,
    }));

    assert_eq!(
        marked_texts(&fixture.doc, "data-opds-back"),
        ["Authors"],
        "the Back control names the feed it restores"
    );
    assert_eq!(
        marked_values(&fixture.doc, "data-opds-mode-active", "data-opds-mode"),
        ["New"],
        "the band keeps its pills beside the Back control"
    );
}

/// Contract (design D4): a catalog that cannot present paints its placeholder in
/// the band, in the place the book list would stand.
#[test]
fn the_books_band_paints_a_placeholder_for_a_catalog_that_cannot_present() {
    let mut fixture = Fixture::built(GuiArrangement::Wide, false);
    fixture.write_section(banded_section(GuiOpdsBandFrame {
        modes: vec![pill(0, "New", false)],
        back: None,
        placeholder: Some("OPDS is not configured".to_owned()),
    }));

    assert_eq!(
        marked_texts(&fixture.doc, "data-opds-placeholder"),
        ["OPDS is not configured"],
        "the band names what the catalog is missing"
    );
    assert!(
        marked_values(&fixture.doc, "data-opds-mode-active", "data-opds-mode").is_empty(),
        "no pill marks itself while the catalog cannot present"
    );
}

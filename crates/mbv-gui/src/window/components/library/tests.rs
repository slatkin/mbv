//! Headless test of the Library composite's painted structure (design D1 of
//! `gui-library-first-layout`): Wide paints the Hero region, its divider, then
//! the list region, and the section's own Hero fact decides whether the pane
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
use crate::bridge::frame::hero::{
    GuiHeroBodyFrame, GuiHeroDetailFrame, GuiHeroFrame, GuiHeroHeaderFrame,
};
use crate::bridge::frame::library::{GuiArtShapeFrame, GuiLibrarySection};
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape,
};
use crate::core_thread::CoreInput;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::{SectionRef, Sections};
use crate::window::test_fixture::{attribute_values, poll_until_idle};

/// The Hero pane's painted width, in pixels.
const HERO_WIDTH: f32 = 260.0;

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
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            expand_all: false,
            collapse_all: false,
        }),
        rows: Vec::new().into(),
        letters: None,
        notice: None,
    }
}

/// The Hero the fixture's section carries: a title and nothing else, since the
/// test reads where the region paints, not what the Hero says.
fn hero() -> GuiHeroFrame {
    GuiHeroFrame {
        header: GuiHeroHeaderFrame {
            title: "The Show".to_owned(),
            title_link: false,
            pills: Vec::new(),
        },
        detail: GuiHeroDetailFrame {
            label: String::new(),
            eyebrow: None,
            name: None,
            name_episode: false,
            pills: Vec::new(),
            rows: Vec::new(),
        },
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
        location: Vec::new(),
    }
}

/// The fixture root's props: the arrangement to paint in, and the cell the root
/// hands its section store back through.
#[derive(Clone)]
struct FixtureProps {
    arrangement: GuiArrangement,
    sections: Rc<RefCell<Option<Sections>>>,
}

/// The root: the contexts `App` provides the panel, then the panel itself.
fn panel(props: FixtureProps) -> Element {
    let FixtureProps {
        arrangement,
        sections: handle,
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
    provide_context(use_hook(ListStates::new));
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
    provide_context(library);
    rsx! {
        div { class: "flex h-full min-h-0 w-full min-w-0 flex-col",
            LibraryPanel {
                arrangement,
                hero_width: HERO_WIDTH,
                library_column: LIBRARY_COLUMN,
            }
        }
    }
}

/// One mounted Library panel, with the store the test writes its section
/// through.
struct Fixture {
    doc: DioxusDocument,
    sections: Sections,
    _core: Receiver<CoreInput>,
}

impl Fixture {
    /// Build the panel in `arrangement` over a section that carries a Hero
    /// only with `hero`.
    fn built(arrangement: GuiArrangement, hero: bool) -> Self {
        let (sender, core) = mpsc::channel();
        let handle = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                panel,
                FixtureProps {
                    arrangement,
                    sections: Rc::clone(&handle),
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
        let mut fixture = Self {
            doc,
            sections,
            _core: core,
        };
        fixture.write(hero);
        fixture
    }

    /// Write the panel's section, as the core's batch would.
    fn write(&mut self, hero: bool) {
        let mut sections = self.sections.clone();
        self.doc.vdom.in_runtime(move || {
            sections.library.set(Some(SectionRef::new(section(hero))));
        });
        poll_until_idle(&mut self.doc);
    }

    /// The `attribute` values the painted panel carries, in paint order.
    fn values(&self, attribute: &str) -> Vec<String> {
        attribute_values(&self.doc, attribute)
    }
}

/// Contract (design D1 of `gui-library-first-layout`): the Wide Library panel
/// paints the Hero region, the Hero pane's divider, then the list region; a
/// section that carries no Hero paints the list alone, with no pane and no
/// divider.
#[rstest]
#[case::a_hero_paints_its_pane_before_the_list(true, &["hero", "list"], &["hero"])]
#[case::no_hero_leaves_the_list_alone(false, &["list"], &[])]
fn the_wide_library_paints_the_hero_pane_before_the_list(
    #[case] hero: bool,
    #[case] regions: &'static [&'static str],
    #[case] dividers: &'static [&'static str],
) {
    let fixture = Fixture::built(GuiArrangement::Wide, hero);

    assert_eq!(fixture.values("data-library-region"), regions);
    assert_eq!(fixture.values("data-divider"), dividers);
}

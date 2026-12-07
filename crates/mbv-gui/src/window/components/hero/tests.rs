//! Headless tests of HERO BASE's painted contract (`gui-library-first-layout`
//! design D3, D6): the Hero's parts paint as one stacked column in the order
//! the `gui-client` requirement names, the meta line's place entry sends the
//! act that opens the item's library place, and an action press names the
//! action's own id (design D7 of `gui-component-architecture`). The parts'
//! looks are the stylesheet's work, so no test opens a window, sleeps, or
//! reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::actions::action_press;
use super::meta::entry_press;
use crate::art::GuiArtRef;
use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroFactLabelFrame,
    GuiHeroFactRowFrame, GuiHeroFrame, GuiHeroMetaFrame,
};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowKey,
};
use crate::bridge::intent::GuiHeroAct;
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::hero::HeroView;
use crate::window::components::library_attr::library_attr;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;

/// The Hero's item key: the picked row the fixture's Hero shows.
const ITEM: &str = "show:1";

/// The Hero acts one scenario sends.
type SentActs = Rc<RefCell<Vec<GuiHeroAct>>>;

/// The external URLs one scenario opens.
type OpenedUrls = Rc<RefCell<Vec<String>>>;

/// The Hero's own parts, top to bottom, as their hooks name them.
const PARTS: [&str; 8] = [
    "art", "title", "meta", "actions", "overview", "rows", "cast", "list",
];

/// The body band the fixture's Hero carries: one flat list under its heading,
/// so the last part of the stack paints.
fn body() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("chapters"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title("Chapters".to_owned()),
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

/// One meta entry of plain text.
fn fact(text: &str) -> GuiHeroMetaFrame {
    GuiHeroMetaFrame {
        segments: vec![GuiMetaSegmentFrame {
            text: text.to_owned(),
            kind: GuiMetaKindFrame::Plain,
        }],
        link: None,
        place: false,
    }
}

/// A Hero carrying every part the stack can paint.
fn hero() -> GuiHeroFrame {
    GuiHeroFrame {
        title: "The Show".to_owned(),
        title_link: false,
        meta: vec![fact("2024")],
        rows: vec![GuiHeroFactRowFrame {
            label: GuiHeroFactLabelFrame::Director,
            value: vec![GuiMetaSegmentFrame {
                text: "A Director".to_owned(),
                kind: GuiMetaKindFrame::Plain,
            }],
        }],
        art_shape: GuiArtShapeFrame::Landscape,
        art: Some(GuiArtRef::Loading),
        overview: Some("A film about a long climb.".to_owned()),
        cast: vec!["An Actor".to_owned()],
        actions: vec![GuiHeroActionFrame {
            id: GuiHeroActionId::new("play"),
            label: "Play".to_owned(),
        }],
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::Workspace(body()),
    }
}

/// The root's props: the Hero's frame.
#[derive(Clone)]
struct FixtureProps {
    frame: GuiHeroFrame,
}

/// The root: the contexts the Hero reads, then the Hero itself.
fn painted(props: FixtureProps) -> Element {
    let FixtureProps { frame } = props;
    let (sender, _core) = mpsc::channel::<CoreInput>();
    let link = CoreLink::new(sender);
    provide_context(CoreLink::clone(&link));
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(Arc::clone(&clock));
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    provide_context(use_hook(ListStates::new));
    let library = use_hook(|| {
        LibraryState::new(Sections::new(), link, Memo::new(|| 0.0), Arc::clone(&clock))
    });
    provide_context(library);
    rsx! {
        HeroView {
            frame,
            list: GuiListId::new("library"),
            item: Some(GuiRowKey::new(ITEM)),
        }
    }
}

/// One mounted Hero.
struct Fixture {
    doc: DioxusDocument,
    _core: Receiver<CoreInput>,
}

impl Fixture {
    /// Mount the Hero over `frame`.
    fn built(frame: GuiHeroFrame) -> Self {
        let (sender, core) = mpsc::channel();
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(painted, FixtureProps { frame }),
            DocumentConfig {
                viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        let _ = sender;
        poll_until_idle(&mut doc);
        Self { doc, _core: core }
    }

    /// The Hero's painted parts, top to bottom: each part's own hook, read in
    /// document order.
    fn parts(&self) -> Vec<String> {
        let selector = PARTS
            .map(|part| format!("[{}]", library_attr("hero", part)))
            .join(", ");
        let dom = self.doc.inner();
        let Ok(nodes) = dom.query_selector_all(&selector) else {
            return Vec::new();
        };
        nodes
            .into_iter()
            .filter_map(|id| {
                let node = dom.get_node(id)?;
                PARTS
                    .iter()
                    .copied()
                    .find(|part| node.attr(library_attr("hero", part).into()).is_some())
            })
            .map(str::to_owned)
            .collect()
    }
}

/// Contract (design D3 of `gui-library-first-layout`): the Hero paints its
/// parts as one stacked column, in the `gui-client` requirement's order, so no
/// part sits beside another.
#[test]
fn the_hero_paints_its_parts_in_one_stack() {
    let fixture = Fixture::built(hero());

    assert_eq!(fixture.parts(), PARTS);
}

/// Contract (design D3, D6 of `gui-library-first-layout`): a press on the meta
/// line's place entry sends `GuiHeroAct::Title`, so the core opens the item's
/// place in its library, and the entry opens no external URL.
#[test]
fn a_place_meta_entry_sends_the_title_act() {
    let acts = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let mut vdom = VirtualDom::new_with_props(
        |(acts, opened): (SentActs, OpenedUrls)| {
            let send = Callback::new(move |act: GuiHeroAct| acts.borrow_mut().push(act));
            let open_url = Callback::new(move |url: String| opened.borrow_mut().push(url));
            let place = GuiHeroMetaFrame {
                place: true,
                ..fact("The Series")
            };
            entry_press(&place, open_url, send)
                .expect("the place entry is pressable")
                .call(());
            rsx! {}
        },
        (Rc::clone(&acts), Rc::clone(&opened)),
    );
    vdom.rebuild_in_place();

    assert_eq!(*acts.borrow(), vec![GuiHeroAct::Title]);
    assert!(
        opened.borrow().is_empty(),
        "the place entry opened an external URL"
    );
}

/// Contract (design D7 of `gui-component-architecture`): a press on one of the
/// Hero's actions sends the act that names that action's own id, so the core
/// resolves the action the user pressed.
#[rstest]
#[case::play("play")]
#[case::shuffle("shuffle")]
#[case::enqueue("enqueue")]
fn an_action_press_sends_its_action_id(#[case] action: &'static str) {
    let acts = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&acts);
    let mut vdom = VirtualDom::new_with_props(
        |(action, captured): (&'static str, Rc<RefCell<Vec<GuiHeroAct>>>)| {
            let frame = GuiHeroActionFrame {
                id: GuiHeroActionId::new(action),
                label: String::new(),
            };
            let send = Callback::new(move |act: GuiHeroAct| {
                captured.borrow_mut().push(act);
            });
            action_press(&frame, send).call(());
            rsx! {}
        },
        (action, captured),
    );
    vdom.rebuild_in_place();

    assert_eq!(
        *acts.borrow(),
        vec![GuiHeroAct::Action(GuiHeroActionId::new(action))],
        "the press sent an act other than the action's own id"
    );
}

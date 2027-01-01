//! Headless tests of HERO BASE's painted contract (`gui-library-first-layout`
//! design D3, D6): the Hero's parts paint as one stacked column in the order
//! the `gui-client` requirement names, the meta line's place entry sends the
//! act that opens the item's library place, and an action press names the
//! action's own id (design D7 of `gui-component-architecture`). The parts'
//! looks are the stylesheet's work, so no test opens a window, sleeps, or
//! reaches the core.

use crate::core_thread::test_input_channel;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::actions::action_press;
use super::art::ART_MAX_HEIGHT_PX;
use super::meta::press_entry;
use crate::art::GuiArtRef;
use crate::bridge::frame::hero::{
    GuiCastMemberFrame, GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame,
    GuiHeroFactLabelFrame, GuiHeroFactRowFrame, GuiHeroFrame, GuiHeroMetaFrame,
    GuiSectionRowsFrame,
};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::GuiHeroAct;
use crate::core_thread::{CoreInput, CoreInputSender, TestInputReceiver};
use crate::window::app::ROOT_STYLE;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::hero::HeroView;
use crate::window::components::library_attr::library_attr;
use crate::window::input::f32_from_f64;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::Sections;
use crate::window::test_fixture::{
    MountedBoxes, PointerKind, attribute_values, marked_texts, marked_values, pointer,
    poll_until_idle,
};

/// The Hero's item key: the picked row the fixture's Hero shows.
const ITEM: &str = "show:1";

/// The Hero acts one scenario sends.
type SentActs = Rc<RefCell<Vec<GuiHeroAct>>>;

/// The external URLs one scenario opens.
type OpenedUrls = Rc<RefCell<Vec<String>>>;

/// The artist page's album sections (change `artist-page-album-sections`
/// design D4): the body's rows, the seeded open section, and the header
/// press's toggle.
mod artist_page;

/// The section a Hero body's frame seeds (change `shows-hero-season-sections`
/// design D9): a tree season press opens its season's section once.
mod season_seed;

/// The look a Hero body's sections paint (change `shows-hero-season-sections`
/// design D4, D6): the frame's own `section_rows` names it.
mod series_body;

/// The Hero's own parts, top to bottom, as their hooks name them.
const PARTS: [&str; 8] = [
    "art", "title", "meta", "actions", "overview", "rows", "cast", "list",
];

/// The body band the fixture's Hero carries: one flat list under its heading,
/// so the last part of the stack paints.
fn body() -> GuiListFrame {
    body_with(GuiListHeadingFrame::Title("Chapters".to_owned()))
}

/// The body band under `heading`: a titled band paints the section header over
/// the list, and an untitled one paints the list bare.
fn body_with(heading: GuiListHeadingFrame) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("chapters"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading,
            sort: None,
            layout: None,
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
        }),
        rows: Vec::new().into(),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// One row of a sectioned body, with every field the sections' rule reads left
/// at its plain value.
fn plain_row(key: GuiRowKey, role: GuiRowRole, title: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key,
        role,
        expandable: false,
        art: None,
        cells: GuiRowCellsFrame {
            facts: Vec::new(),
            number: None,
            subtitle: None,
            title: title.to_owned(),
            trailing: None,
        },
        columns: Vec::new(),
        depth: 0,
        description: None,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
        play: None,
        playing: false,
        span: None,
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
        title_caps: false,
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
        cast: vec![GuiCastMemberFrame {
            name: "An Actor".to_owned(),
            role: None,
        }],
        actions: vec![GuiHeroActionFrame {
            id: GuiHeroActionId::new("play"),
            label: "Play".to_owned(),
            active: false,
            disabled: false,
        }],
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::Workspace(body()),
    }
}

/// A Hero taller than any pane: a portrait poster capped by the pinned header,
/// an overview, a page of fact rows, and a cast list longer than the body. The
/// layout test needs a Hero whose body overflows, which the short fixture's
/// does not.
fn long_hero() -> GuiHeroFrame {
    GuiHeroFrame {
        art_shape: GuiArtShapeFrame::Portrait,
        overview: Some("A film about a long climb. ".repeat(12)),
        rows: (0..8)
            .map(|index| GuiHeroFactRowFrame {
                label: GuiHeroFactLabelFrame::Director,
                value: vec![GuiMetaSegmentFrame {
                    text: format!("A Director {index}"),
                    kind: GuiMetaKindFrame::Plain,
                }],
            })
            .collect(),
        cast: (0..12)
            .map(|index| GuiCastMemberFrame {
                name: format!("An Actor {index}"),
                role: None,
            })
            .collect(),
        ..hero()
    }
}

/// The handles the root hands the test: the Library store, the window's list
/// store, and the Hero's own props, which a pick changes.
type FixtureHandles = (
    LibraryState,
    ListStates,
    Signal<GuiHeroFrame>,
    Signal<Option<GuiRowKey>>,
);

/// The root's props: the Hero's first frame, the handle the test drives the
/// pick through, the pane the Hero mounts in, and the core channel sender.
#[derive(Clone)]
struct FixtureProps {
    frame: GuiHeroFrame,
    handle: Rc<RefCell<Option<FixtureHandles>>>,
    pane: Option<Pane>,
    sender: CoreInputSender,
}

/// The box a geometry test mounts the Hero in, in CSS pixels: the Wide Hero
/// pane's own column, which is the definite height the scroller needs.
#[derive(Clone, Copy)]
struct Pane {
    width: f32,
    height: f32,
}

/// The root: the contexts the Hero reads, then the Hero itself.
fn painted(props: FixtureProps) -> Element {
    let FixtureProps {
        frame,
        handle,
        pane,
        sender,
    } = props;
    let link = CoreLink::new(sender);
    provide_context(CoreLink::clone(&link));
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(Arc::clone(&clock));
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    let lists = use_hook(ListStates::new);
    provide_context(lists.clone());
    let library = use_hook(|| {
        LibraryState::new(Sections::new(), link, Memo::new(|| 0.0), Arc::clone(&clock))
    });
    provide_context(library.clone());
    // The Hero's own props as the core's next section carries them: a pick
    // changes the frame and the item key together.
    let held_frame = use_signal(|| frame);
    let held_item = use_signal(|| Some(GuiRowKey::new(ITEM)));
    handle
        .borrow_mut()
        .replace((library, lists, held_frame, held_item));
    let hero = rsx! {
        HeroView {
            frame: held_frame.cloned(),
            list: GuiListId::new("library"),
            item: held_item.cloned(),
        }
    };
    let Some(pane) = pane else {
        return hero;
    };
    // The pane's own column (the Library panel's Hero region), at a definite
    // height, over the window's stylesheet: only a bounded body has a scroll
    // range, so a layout test needs both.
    let style = ROOT_STYLE.as_str();
    let (width, height) = (pane.width, pane.height);
    rsx! {
        style { "{style}" }
        div {
            style: "display: flex; flex-direction: column; width: {width}px; height: {height}px;",
            div { class: "flex min-h-0 flex-1 flex-col", {hero} }
        }
    }
}

/// One mounted Hero.
struct Fixture {
    doc: DioxusDocument,
    /// The Library store the Hero settles the overview's expanded fact in.
    library: LibraryState,
    /// The window's list store: the album sections the Hero seeds live here.
    lists: ListStates,
    frame: Signal<GuiHeroFrame>,
    item: Signal<Option<GuiRowKey>>,
    core: TestInputReceiver,
}

impl Fixture {
    /// Mount the Hero over `frame`, unbounded: the painted structure, not the
    /// boxes.
    fn built(frame: GuiHeroFrame) -> Self {
        Self::mounted(frame, None)
    }

    /// Mount the Hero over `frame` in `pane`, over the window's stylesheet, and
    /// lay the document out: the mounted boxes the layout test reads.
    fn in_pane(frame: GuiHeroFrame, pane: Pane) -> Self {
        let mut fixture = Self::mounted(frame, Some(pane));
        fixture.doc.lay_out();
        fixture
    }

    /// Mount the Hero over `frame`, in `pane` while one is named.
    fn mounted(frame: GuiHeroFrame, pane: Option<Pane>) -> Self {
        let (sender, core) = test_input_channel();
        let handle = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                painted,
                FixtureProps {
                    frame,
                    handle: Rc::clone(&handle),
                    pane,
                    sender,
                },
            ),
            DocumentConfig {
                viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        poll_until_idle(&mut doc);
        let (library, lists, frame, item) = handle
            .borrow_mut()
            .take()
            .expect("the root handed its handles over");
        Self {
            doc,
            library,
            lists,
            frame,
            item,
            core,
        }
    }

    /// Run `f` inside the virtual dom's runtime, so its writes mark their
    /// subscribers, and let the re-render land.
    fn in_runtime(&mut self, f: impl FnOnce() + 'static) {
        self.doc.vdom.in_runtime(f);
        poll_until_idle(&mut self.doc);
    }

    /// Pick another item: the Hero paints `frame` for `item`, and the change's
    /// effects run to their re-renders.
    fn pick(&mut self, frame: GuiHeroFrame, item: Option<GuiRowKey>) {
        let mut hero = self.frame;
        let mut key = self.item;
        self.in_runtime(move || {
            hero.set(frame);
            key.set(item);
        });
    }

    /// The Hero's painted parts, top to bottom: each part's own hook, read in
    /// document order, and only those under a node carrying `scope` while one
    /// is named.
    fn parts_under(&self, scope: Option<&str>) -> Vec<String> {
        let selector = PARTS
            .map(|part| match scope {
                Some(scope) => format!("[{scope}] [{}]", library_attr("hero", part)),
                None => format!("[{}]", library_attr("hero", part)),
            })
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

    /// The Hero's painted parts, top to bottom, wherever they paint.
    fn parts(&self) -> Vec<String> {
        self.parts_under(None)
    }
}

/// Contract (design D3 of `gui-library-first-layout`, task 8.3, user direction
/// 2026-12-07): the Hero paints its parts as one stacked column, in the
/// `gui-client` requirement's order, so no part sits beside another. The
/// artwork and the title are pinned — they paint outside the column's scroll
/// container — and every part below them, from the meta line through the body,
/// paints inside it, so the parts scroll under the art and the title. The
/// pinned header is bounded: the art box carries the height cap, so an
/// over-tall artwork never takes the scrolling body's room away.
#[test]
fn the_hero_paints_its_parts_in_one_stack() {
    let fixture = Fixture::built(hero());
    let pinned = library_attr("hero", "pinned");
    let scroll = library_attr("hero", "scroll");

    assert_eq!(fixture.parts(), PARTS);
    assert_eq!(
        fixture.parts_under(Some(pinned)),
        ["art", "title"],
        "the pinned header did not hold exactly the art and the title"
    );
    assert_eq!(
        fixture.parts_under(Some(scroll)),
        ["meta", "actions", "overview", "rows", "cast", "list"],
        "the scroll container did not hold every part below the title"
    );

    let art_style = marked_values(&fixture.doc, library_attr("hero", "art"), "style");
    assert_eq!(art_style.len(), 1, "the Hero painted no one art box");
    assert!(
        art_style[0].contains(&format!("max-height: {ART_MAX_HEIGHT_PX}px")),
        "the art box has no height cap, so the pinned header can starve the body: {:?}",
        art_style[0]
    );

    let pinned_style = marked_values(&fixture.doc, pinned, "style");
    assert_eq!(
        pinned_style.len(),
        1,
        "the Hero painted no one pinned header"
    );
    assert!(
        !pinned_style[0].contains("overflow"),
        "the pinned header scrolls its art and title: {:?}",
        pinned_style[0]
    );

    let scroll_style = marked_values(&fixture.doc, scroll, "style");
    assert_eq!(
        scroll_style.len(),
        1,
        "the Hero painted no one scroll container"
    );
    assert!(
        scroll_style[0].contains("overflow-y: auto"),
        "the body's parts do not scroll: {:?}",
        scroll_style[0]
    );
}

/// Contract (user request 2026-12-10): a Hero whose frame asks for capitals
/// paints its title in capitals, and every other Hero's title keeps the item's
/// case — the artist page's Hero alone sets the fact. The transform is the
/// paint's: the title's string keeps the item's own case, so a screen reader
/// or a copy reads the name as the item names it.
#[test]
fn only_a_frame_that_asks_paints_its_title_in_capitals() {
    let title_attr = library_attr("hero", "title");

    let fixture = Fixture::built(hero());
    let plain = marked_values(&fixture.doc, title_attr, "style");
    assert_eq!(plain.len(), 1, "the Hero painted no one title");
    assert!(
        !plain[0].contains("text-transform"),
        "a Hero whose frame asks no capitals painted them: {:?}",
        plain[0]
    );
    assert_eq!(
        marked_texts(&fixture.doc, title_attr),
        ["The Show"],
        "the title's string lost the item's case"
    );

    let mut caps_frame = hero();
    caps_frame.title_caps = true;
    let caps = Fixture::built(caps_frame);
    let upper = marked_values(&caps.doc, title_attr, "style");
    assert_eq!(upper.len(), 1, "the Hero painted no one title");
    assert!(
        upper[0].contains("text-transform: uppercase"),
        "a frame that asked for capitals painted none: {:?}",
        upper[0]
    );
    assert_eq!(
        marked_texts(&caps.doc, title_attr),
        ["The Show"],
        "the caps title's string lost the item's case"
    );
}

/// Contract (user report 2026-12-10): a Hero taller than its pane scrolls, and
/// the artwork and the title stay pinned at the pane's top while the parts
/// below them scroll under it. The scroller's content is one column whose
/// height follows its parts, so every part keeps its own height. When the parts
/// were the scroller's own flex items they shrank to fit its definite height: a
/// long Hero's cast card reached zero height, and the scroller had no overflow
/// left to scroll.
#[test]
fn a_long_hero_scrolls_under_its_pinned_header() {
    let mut fixture = Fixture::in_pane(
        long_hero(),
        Pane {
            width: 320.0,
            height: 560.0,
        },
    );
    let pinned = library_attr("hero", "pinned");
    let scroll = library_attr("hero", "scroll");
    let cast = library_attr("hero", "cast");

    assert!(
        fixture.doc.box_rect(cast).3 > 0.0,
        "the Hero squeezed its cast card to no height"
    );
    let (_, body_top, _, body_height) = fixture.doc.box_rect(scroll);
    assert!(
        fixture.doc.box_content_height(scroll) > body_height,
        "the Hero's body carries no overflow to scroll: {} px of content in {} px",
        fixture.doc.box_content_height(scroll),
        body_height
    );

    let (_, pinned_top, _, _) = fixture.doc.box_rect(pinned);
    fixture.doc.wheel_over(scroll, -3.0);
    assert!(
        fixture.doc.box_scroll_offset(scroll) > 0.0,
        "the wheel did not scroll the Hero's body"
    );
    assert_eq!(
        fixture.doc.box_rect(pinned).1,
        pinned_top,
        "the pinned artwork and title scrolled away with the body"
    );
    assert!(
        fixture.doc.box_rect(scroll).1 < body_top,
        "the body's parts did not scroll under the pinned header"
    );
}

/// Contract (design D3 of `gui-library-first-layout`): the artwork part paints
/// for every Hero — the frame's `art` promises the window's own placeholder
/// while the item obtains no art from the image cache, so an item without art
/// keeps the column's first part instead of starting the stack at the title.
#[test]
fn a_hero_without_art_still_paints_the_art_part() {
    let fixture = Fixture::built(GuiHeroFrame {
        art: None,
        ..hero()
    });

    assert_eq!(fixture.parts(), PARTS);
    assert_eq!(
        attribute_values(&fixture.doc, library_attr("hero", "art")),
        ["none".to_owned()],
        "the art box painted the placeholder reserve"
    );
}

/// Contract (design D6 of `gui-library-first-layout`, user direction
/// 2026-12-07; user request 2026-12-08): the cast paints one bordered, rounded
/// card, a row per member — the name, then the member's role at the row's
/// right end when the item credits one — the rows alternating the artboard's
/// two opaque fills, and no photo or initials.
#[test]
fn the_cast_paints_one_card_of_members_that_alternate_its_fills() {
    let members = [
        ("An Actor", None),
        ("A Second Actor", Some("Second Lead")),
        ("A Third Actor", Some("Cameo")),
    ];
    let fixture = Fixture::built(GuiHeroFrame {
        cast: members
            .iter()
            .map(|(name, role)| GuiCastMemberFrame {
                name: (*name).to_owned(),
                role: role.map(str::to_owned),
            })
            .collect(),
        ..hero()
    });

    let card = library_attr("hero", "cast");
    let card_style = marked_values(&fixture.doc, card, "style");
    assert_eq!(
        card_style.len(),
        1,
        "the cast painted no one card: {card_style:?}"
    );
    assert!(
        card_style[0].contains("border: 1px solid var(--canvas-border)")
            && card_style[0].contains("border-radius: 10px")
            && card_style[0].contains("overflow: hidden"),
        "the cast card is not the old bordered, rounded card: {:?}",
        card_style[0]
    );

    assert_eq!(
        marked_values(&fixture.doc, library_attr("hero", "cast-member"), "style"),
        [
            "background: #2e383c; padding: 8px 12px;".to_owned(),
            "background: #232a2e; padding: 8px 12px;".to_owned(),
            "background: #2e383c; padding: 8px 12px;".to_owned(),
        ],
        "the cast rows did not alternate the card's two fills"
    );

    assert_eq!(
        marked_texts(&fixture.doc, library_attr("hero", "cast-name")),
        ["An Actor", "A Second Actor", "A Third Actor"],
        "the cast did not paint its members' names"
    );
    assert_eq!(
        marked_texts(&fixture.doc, library_attr("hero", "cast-role")),
        ["Second Lead", "Cameo"],
        "the cast did not paint the roles beside their members' names"
    );

    for part in ["cast-photo", "cast-initials"] {
        assert!(
            marked_values(&fixture.doc, library_attr("hero", part), "style").is_empty(),
            "the cast painted a {part}, which the card's design forbids"
        );
    }
}

/// Contract (design D3 of `gui-library-first-layout`, user direction
/// 2026-12-07): a body whose heading carries no title paints bare — the
/// WORKSPACE list alone, with no section header and no label rule — so the
/// Shows Hero paints no "Episodes" band above its table, as the Music track
/// band paints none.
#[test]
fn an_untitled_body_paints_bare() {
    let fixture = Fixture::built(GuiHeroFrame {
        body: GuiHeroBodyFrame::Workspace(body_with(GuiListHeadingFrame::Title(String::new()))),
        ..hero()
    });

    assert!(
        !fixture.parts().iter().any(|part| part == "list"),
        "an untitled body painted the section header band"
    );
    assert!(
        !attribute_values(&fixture.doc, "data-workspace-list").is_empty(),
        "the untitled body painted no WORKSPACE list"
    );
}

/// Contract (design D4 of `gui-library-first-layout`): a new pick shows the new
/// overview cut even when the item between two picks carries no overview. The
/// Hero settles the expanded fact, not the overview part — an item without an
/// overview paints no overview part — so the former item is cut when it is
/// picked again.
#[test]
fn an_item_without_an_overview_settles_the_expanded_overview() {
    let mut fixture = Fixture::built(hero());
    let series = GuiRowKey::new(ITEM);
    let episode = GuiRowKey::new("episode:1");
    let library = fixture.library.clone();
    let expanded_item = series.clone();
    fixture.in_runtime(move || library.set_hero_overview(Some(&expanded_item), true));
    assert!(
        fixture.library.hero_overview_expanded(Some(&series)),
        "the press did not expand the overview"
    );

    let overviewless = GuiHeroFrame {
        overview: None,
        ..hero()
    };
    fixture.pick(overviewless, Some(episode));
    assert!(
        !fixture.parts().iter().any(|part| part == "overview"),
        "the item without an overview painted an overview part"
    );

    fixture.pick(hero(), Some(GuiRowKey::new(ITEM)));
    assert!(
        !fixture.library.hero_overview_expanded(Some(&series)),
        "a re-picked item kept the expansion the Hero did not settle"
    );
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
            press_entry(&place, open_url, send);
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

/// Contract (user report 2026-12-19, the pinned art covered the Hero actions
/// row): the clipped art reserve takes no pointer input, so a click on a Hero
/// action pill sends the act naming that pill's action id.
#[test]
fn a_click_on_the_hero_action_pill_sends_its_action_id() {
    let mut fixture = Fixture::in_pane(
        hero(),
        Pane {
            width: 1200.0,
            height: 800.0,
        },
    );
    let button = fixture
        .doc
        .inner()
        .query_selector("button[data-control=\"pill\"][data-control-kind=\"action\"]")
        .expect("the selector is valid")
        .expect("the Hero painted its action pill");
    let rect = fixture
        .doc
        .inner()
        .get_client_bounding_rect(button)
        .expect("the action pill is laid out");
    let x = f32_from_f64(rect.x + rect.width / 2.0);
    let y = f32_from_f64(rect.y + rect.height / 2.0);
    fixture
        .doc
        .handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
    fixture
        .doc
        .handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
    fixture
        .doc
        .handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
    poll_until_idle(&mut fixture.doc);

    let inputs: Vec<_> = fixture.core.try_iter().collect();
    assert!(
        inputs.iter().any(|input| matches!(
            input,
            CoreInput::Hero(intent)
                if intent.act == GuiHeroAct::Action(GuiHeroActionId::new("play"))
        )),
        "the click sent no Hero action act: {inputs:?}"
    );
}

/// Contract (design D7 of `gui-component-architecture`): a press on one of the
/// Hero's actions sends the act naming that action's own id.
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
                active: false,
                disabled: false,
            };
            let send = Callback::new(move |act: GuiHeroAct| captured.borrow_mut().push(act));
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

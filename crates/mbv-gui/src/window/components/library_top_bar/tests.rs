//! The header's Connect-to-Snapserver shortcut and Pin control
//! (`add-snapcast-service` task 7.4, `gui-pin-window` task 4.1): the Snapcast
//! shortcut sits immediately left of Settings; the Pin control shows only with
//! a panel host in context, and its press asks for the opposite of the pin
//! state. The tests read the painted trail's child order. No test opens a
//! window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use blitz_dom::Document as _;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use mbv_config::TabIdentity;
use mbv_queue::ServiceKind;
use mbv_ui_model::search_sidebar::SearchService;

use super::{
    BarSlot, HeaderScreen, LibraryTopBar, close_available, press_pins, settings_press,
    snapcast_toggle_icon,
};
use crate::bridge::frame::library::{GuiLibrarySection, GuiLibraryTabFrame};
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape,
};
use crate::bridge::settings::GuiSettingsCommand;
use crate::core_thread::CoreInput;
use crate::gui_core::{GuiLibraryCommand, GuiLibraryIcon};
use crate::window::app::views::MiniView;
use crate::window::app::{ROOT_STYLE, SnapcastToggleFacts};
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::input::f32_from_f64;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::pin::host::{
    Edge, Gutters, PanelError, PanelHost, PanelOptions, PinAvailability, Reserve,
};
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::sections::{SectionRef, Sections};
use crate::window::test_fixture::{
    MountedBoxes, PointerKind, attribute_values, pointer, poll_until_idle,
};

/// A panel host that accepts every control call. The header test reads only
/// whether the control paints, never the calls.
struct IdleHost;

impl PanelHost for IdleHost {
    fn open_panel(&self, _options: &PanelOptions) -> Result<(), PanelError> {
        Ok(())
    }

    fn toggle(&self) -> Result<(), PanelError> {
        Ok(())
    }

    fn release_panel(&self) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_size(
        &self,
        _px: u32,
        _reserve: Reserve,
        _tween_ms: Option<u32>,
    ) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_edge(&self, _edge: Edge) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_gutters(&self, _gutters: Gutters) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_reserve(&self, _reserve: Reserve) -> Result<(), PanelError> {
        Ok(())
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        None
    }
}

/// The Search control's state the fixture starts in. `ScopedOpen` also gives the
/// Library two searchable Services, so the expanded control paints its scope
/// trigger.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchFact {
    Closed,
    ScopedOpen,
}

/// The harness's props: the mock core sender, whether a panel host is in
/// context, and the screen the bar's routes show.
#[derive(Clone)]
struct FixtureProps {
    sender: mpsc::Sender<CoreInput>,
    panel_host: bool,
    screen: Option<HeaderScreen>,
    /// The Connect-to-Snapserver shortcut's facts.
    snapcast: SnapcastToggleFacts,
    /// Whether the Mini arrangement holds.
    mini: bool,
    /// Whether the Queue view shows in Mini.
    queue_active: bool,
    /// The active tab's position, or `None` while no tab is active.
    current_tab: Option<usize>,
    /// The destination tabs the full bar's strip paints.
    tabs: Vec<GuiLibraryTabFrame>,
    /// The Search control's state at mount.
    search: SearchFact,
    /// The window's pin state: a pinned window shows the Close control.
    pin: PinState,
    /// Whether the "+N" menu is open at mount.
    menu: TabsMenuFact,
    /// When set, the open fact each render of the bar reads, once per change.
    menu_seen: Option<Rc<RefCell<Vec<bool>>>>,
}

/// Whether the "+N" menu is open at mount, for the Mini close contract.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TabsMenuFact {
    Closed,
    Open,
}

/// The Library section the scoped Search needs: two searchable Services, and
/// nothing else the bar reads.
fn scoped_section() -> GuiLibrarySection {
    GuiLibrarySection {
        list: GuiListFrame {
            id: GuiListId::new("library"),
            shape: GuiListShape::Flat,
            selected: None,
            header: Box::new(GuiListHeaderFrame {
                heading: GuiListHeadingFrame::Title("Music".to_owned()),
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
        },
        hero: None,
        summary: None,
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        reveal_panel: 0,
        searchable_services: vec![SearchService::Emby, SearchService::Feeds],
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
        opds: None,
    }
}

/// The root: provides the contexts the header reads, then paints the header.
fn header_app(props: FixtureProps) -> Element {
    let FixtureProps {
        sender,
        panel_host,
        screen,
        snapcast,
        mini,
        queue_active,
        current_tab,
        tabs,
        search,
        pin: pin_state,
        menu,
        menu_seen,
    } = props;
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let list_sender = sender.clone();
    provide_context(CoreLink::new(list_sender));
    provide_context(use_hook(ListStates::new));
    let sections = use_hook(Sections::new);
    let state = use_hook({
        let sections = sections.clone();
        move || {
            LibraryState::new(
                sections,
                CoreLink::new(sender),
                Memo::new(|| 0.0),
                Arc::clone(&clock),
            )
        }
    });
    // The Library section and the expansion are written once the document
    // polls, as the core's batch and the Search control's own key write them.
    use_effect({
        let state = state.clone();
        move || {
            if search == SearchFact::ScopedOpen {
                let mut sections = sections.clone();
                sections
                    .library
                    .set(Some(SectionRef::new(scoped_section())));
            }
            if search != SearchFact::Closed {
                state.expand_search();
            }
        }
    });
    // The menu opens before the bar mounts, so the Mini effect is what closes it.
    let menu_state = state.clone();
    use_hook(move || {
        if menu == TabsMenuFact::Open {
            menu_state.set_tabs_menu_open(true);
        }
    });
    if let Some(seen) = &menu_seen {
        // `read`, not `peek`: the render must follow the signal for the log.
        let open_now = *state.tabs_menu_open.read();
        let mut seen = seen.borrow_mut();
        if seen.last() != Some(&open_now) {
            seen.push(open_now);
        }
    }
    provide_context(state);
    let availability = use_hook(move || {
        Rc::new(if panel_host {
            PinAvailability::Available(Box::new(IdleHost))
        } else {
            PinAvailability::Unavailable
        })
    });
    provide_context(availability);
    let pin = use_signal(move || pin_state);
    provide_context(pin);
    rsx! {
        LibraryTopBar {
            tabs,
            current_tab,
            home_active: false,
            screen,
            snapcast,
            mini,
            queue_active,
        }
    }
}

/// The header under the window's own stylesheet, so the strip is measured as the
/// app measures it: its room is the bar's laid-out width.
fn styled_header_app(props: FixtureProps) -> Element {
    let stylesheet = ROOT_STYLE.as_str();
    rsx! {
        style { "{stylesheet}" }
        {header_app(props)}
    }
}

/// Build the header over a panel host or none. The receiver is returned so the
/// link's sends stay open for the life of the document.
fn built(panel_host: bool) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    built_over(panel_host, None)
}

/// Build the header over a panel host and the screen that shows in place of
/// the Library panel.
fn built_over(
    panel_host: bool,
    screen: Option<HeaderScreen>,
) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    built_with_snapcast_facts(
        panel_host,
        screen,
        SnapcastToggleFacts {
            enabled: true,
            configured: false,
            play_here: false,
        },
        Vec::new(),
    )
}

/// Build the header over a panel host and the screen that shows, with the
/// Connect-to-Snapserver shortcut's facts carried and `tabs` in the strip.
fn built_with_snapcast_facts(
    panel_host: bool,
    screen: Option<HeaderScreen>,
    snapcast: SnapcastToggleFacts,
    tabs: Vec<GuiLibraryTabFrame>,
) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    let (sender, receiver) = mpsc::channel::<CoreInput>();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            header_app,
            FixtureProps {
                sender,
                panel_host,
                screen,
                snapcast,
                mini: false,
                queue_active: false,
                current_tab: None,
                tabs,
                search: SearchFact::Closed,
                menu: TabsMenuFact::Closed,
                menu_seen: None,
                pin: PinState::Unpinned,
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    (doc, receiver)
}

/// The identity a fixture tab carries: its own Emby library.
fn tab_identity(library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: library_id.to_owned(),
    }
}

/// Build the header with `tabs` in the full bar's strip.
fn built_with_tabs(tabs: Vec<GuiLibraryTabFrame>) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    built_with_snapcast_facts(
        false,
        None,
        SnapcastToggleFacts {
            enabled: true,
            configured: false,
            play_here: false,
        },
        tabs,
    )
}

/// Whether the selector names a node in the painted header.
fn presents(doc: &DioxusDocument, selector: &str) -> bool {
    matches!(doc.inner().query_selector(selector), Ok(Some(_)))
}

/// The position of the trail control carrying the `marker` attribute, in the
/// bar's trail.
fn trail_position(doc: &DioxusDocument, marker: &str) -> Option<usize> {
    let dom = doc.inner();
    let trail = dom.query_selector("[data-bar-trail]").ok()??;
    let children = &dom.get_node(trail)?.children;
    children.iter().position(|id| {
        dom.get_node(*id).is_some_and(|node| {
            node.attrs().is_some_and(|attrs| {
                attrs
                    .iter()
                    .any(|attr| attr.name.local.as_ref() as &str == marker)
            })
        })
    })
}

/// Contract (the spec's *The header offers Pin and Unpin*, the no-host half):
/// with no panel host, the header paints no Pin control.
#[test]
fn the_header_paints_no_pin_control_without_a_panel_host() {
    let (doc, _receiver) = built(false);
    assert!(!presents(&doc, "[data-library-pin]"));
}

/// Contract (task 7.4): the Snapcast route sits immediately left of the
/// Settings control it shares the trail with.
#[test]
fn the_snapcast_route_sits_immediately_left_of_settings() {
    let (doc, _receiver) = built(false);
    let snapcast = trail_position(&doc, "data-library-snapcast");
    let settings = trail_position(&doc, "data-library-settings");
    assert_eq!(
        snapcast.map(|position| position + 1),
        settings,
        "the Snapcast route is not the control immediately left of Settings"
    );
}

/// Build the header with the Connect-to-Snapserver shortcut's facts only: the
/// default screen, no panel host.
fn built_with_snapcast(facts: (bool, bool)) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    let (enabled, configured) = facts;
    built_with_snapcast_facts(
        false,
        None,
        SnapcastToggleFacts {
            enabled,
            configured,
            play_here: false,
        },
        Vec::new(),
    )
}

/// Contract (the user decision 2026-12-02; change `per-source-settings-pages`
/// design D8): the Connect-to-Snapserver shortcut paints disabled while
/// Snapcast has no saved setup or its Service is disabled, and enabled only
/// with an enabled Service that has a saved setup.
#[rstest]
#[case::not_configured((true, false), true)]
#[case::disabled_with_a_setup((false, true), true)]
#[case::enabled_with_a_setup((true, true), false)]
fn the_snapcast_shortcut_paints_disabled_without_an_enabled_configured_service(
    #[case] facts: (bool, bool),
    #[case] disabled: bool,
) {
    let (doc, _receiver) = built_with_snapcast(facts);
    assert_eq!(presents(&doc, "[data-library-snapcast]:disabled"), disabled);
}

/// Whether the shortcut's icon takes a right press of its own. The shortcut
/// builds its callbacks, so the test asks from a component of its own inside a
/// running Dioxus runtime and sends the answer back.
fn shortcut_takes_right_click(facts: (bool, bool)) -> bool {
    let (tx, rx) = mpsc::channel::<bool>();
    let mut vdom = VirtualDom::new_with_props(
        |(facts, tx): ((bool, bool), mpsc::Sender<bool>)| {
            let (enabled, configured) = facts;
            let slot = snapcast_toggle_icon(
                SnapcastToggleFacts {
                    enabled,
                    configured,
                    play_here: false,
                },
                Callback::new(|()| {}),
                Callback::new(|()| {}),
            );
            let answers = matches!(slot, BarSlot::Icon(icon) if icon.onsecondary.is_some());
            let _ = tx.send(answers);
            rsx! {}
        },
        (facts, tx),
    );
    vdom.rebuild_in_place();
    rx.try_recv().unwrap_or(false)
}

/// Contract (design D1 of `gui-tooltips`, PR 1142 review): the shortcut's icon
/// takes its right press even while the shortcut does not act. The press then
/// stops at the icon, so it never reaches the window root's handler, which
/// closes an open popup. `IconButton` runs no callback for the disabled control;
/// its own test holds that half.
#[test]
fn a_disabled_snapcast_shortcut_stops_its_right_click() {
    assert!(
        shortcut_takes_right_click((true, false)),
        "the disabled shortcut let its right press reach the window root"
    );
}

/// Contract (the spec's *The header offers Pin and Unpin*, the host half): with
/// a panel host in context, the header paints the Pin control beside Settings.
#[test]
fn the_header_paints_the_pin_control_with_a_panel_host() {
    let (doc, _receiver) = built(true);
    assert!(presents(&doc, "[data-library-pin]"));
}

/// Contract (design D5): a Pin press asks for the pinned state, and an Unpin
/// press asks for the unpinned one.
#[rstest]
#[case::pin_while_unpinned(PinState::Unpinned, true)]
#[case::unpin_while_pinned(
    PinState::Pinned {
        view: PinnedView::Full,
        pick: MiniView::Queue
    },
    false
)]
fn a_press_asks_for_the_opposite_of_the_pin_state(#[case] state: PinState, #[case] pinned: bool) {
    assert_eq!(press_pins(state), pinned);
}

/// Contract (the spec's *The top bar stays above the Settings screen*): the
/// header's Settings control enters the screen while it is closed, and leaves
/// it while it shows, because the control stays painted above it.
#[rstest]
#[case::closed_opens(false, GuiSettingsCommand::Open)]
#[case::shown_closes(true, GuiSettingsCommand::Close)]
fn a_settings_press_enters_the_screen_and_leaves_it(
    #[case] active: bool,
    #[case] command: GuiSettingsCommand,
) {
    assert_eq!(settings_press(active), command);
}

/// Contract (the spec's *The top bar stays above the Settings screen*): the
/// header's Settings control marks itself current while the screen shows, and
/// the header mounts no Search control there, whose field could take no key of
/// its own.
#[test]
fn the_settings_control_marks_itself_current_and_drops_the_search_control() {
    let (showing, _receiver) = built_over(false, Some(HeaderScreen::Settings));
    assert!(presents(
        &showing,
        "[data-library-settings][aria-current=\"page\"]"
    ));
    assert!(!presents(&showing, "[data-library-search-control]"));

    let (closed, _receiver) = built(false);
    assert!(presents(&closed, "[data-library-search-control]"));
    assert!(!presents(&closed, "[data-library-settings][aria-current]"));
}

/// Contract (the spec's *A pinned window can be closed*): the header shows its
/// Close control only while the window is pinned, in either view.
#[rstest]
#[case::unpinned(PinState::Unpinned, false)]
#[case::pinned_queue_view(
    PinState::Pinned {
        view: PinnedView::Queue,
        pick: MiniView::Queue
    },
    true
)]
#[case::pinned_full_view(
    PinState::Pinned {
        view: PinnedView::Full,
        pick: MiniView::Queue
    },
    true
)]
fn the_close_control_shows_only_while_pinned(#[case] state: PinState, #[case] shown: bool) {
    assert_eq!(close_available(state), shown);
}

/// Build the Mini header over `tabs`, with `current_tab` active and the Queue
/// column or `screen` in the strip's place.
fn built_mini(
    tabs: Vec<GuiLibraryTabFrame>,
    current_tab: Option<usize>,
    queue_active: bool,
    screen: Option<HeaderScreen>,
) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    let (sender, receiver) = mpsc::channel::<CoreInput>();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            header_app,
            FixtureProps {
                sender,
                panel_host: false,
                screen,
                snapcast: SnapcastToggleFacts {
                    enabled: true,
                    configured: false,
                    play_here: false,
                },
                mini: true,
                queue_active,
                current_tab,
                tabs,
                search: SearchFact::Closed,
                menu: TabsMenuFact::Closed,
                menu_seen: None,
                pin: PinState::Unpinned,
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    (doc, receiver)
}

/// The one presented destination the Mini title names: Shows, at its position.
fn shows_tab() -> Vec<GuiLibraryTabFrame> {
    vec![GuiLibraryTabFrame {
        position: 1,
        label: "Shows".to_owned(),
        icon: GuiLibraryIcon::Tv,
        identity: tab_identity("lib-shows"),
    }]
}

/// Contract (the spec's *The top bar shows the sections and Search*; design D3):
/// the Mini top bar paints the Home icon and the title in the strip's place,
/// and no tab strip, dropdown, Playlists route, or Search control beside them.
#[test]
fn the_mini_top_bar_paints_the_home_icon_and_the_title_alone() {
    let (doc, _receiver) = built_mini(Vec::new(), None, false, None);

    assert!(
        presents(&doc, "[data-library-home]"),
        "the Mini bar painted no Home icon"
    );
    assert!(
        presents(&doc, "[data-bar-title]"),
        "the Mini bar painted no title"
    );
    assert!(
        !presents(&doc, "[data-library-tabs]"),
        "the Mini bar painted a tab strip"
    );
    assert!(
        !presents(&doc, "[data-library-playlists]"),
        "the Mini bar painted the Playlists route"
    );
    assert!(
        !presents(&doc, "[data-library-search-control]"),
        "the Mini bar painted the Search control"
    );
}

/// Contract (the spec's *The top bar shows the sections and Search*, its Mini
/// scenarios; design D3): the Mini title names the section the pane behind the
/// rail shows — Queue while the Queue column shows, the Playlists screen while
/// it shows, the active destination, and `Libraries` while none of them does.
#[rstest]
#[case::queue(true, None, None, "Queue")]
#[case::destination(false, None, Some(1), "Shows")]
#[case::playlists(false, Some(HeaderScreen::Playlists), None, "Playlists")]
#[case::no_section(false, None, None, "Libraries")]
fn the_mini_title_names_the_shown_section(
    #[case] queue_active: bool,
    #[case] screen: Option<HeaderScreen>,
    #[case] current_tab: Option<usize>,
    #[case] title: &str,
) {
    let (doc, _receiver) = built_mini(shows_tab(), current_tab, queue_active, screen);

    assert_eq!(text_of(&doc, "[data-bar-title]").as_deref(), Some(title));
}

/// The text the first node matching `selector` paints, if any.
fn text_of(doc: &DioxusDocument, selector: &str) -> Option<String> {
    let dom = doc.inner();
    let id = dom
        .query_selector(selector)
        .expect("the selector is valid")?;
    dom.get_node(id).map(blitz_dom::Node::text_content)
}

/// The `attribute` an element matching `selector` paints, if it paints one.
fn attribute_of(doc: &DioxusDocument, selector: &str, attribute: &str) -> Option<String> {
    let dom = doc.inner();
    let id = dom
        .query_selector(selector)
        .expect("the selector is valid")?;
    dom.get_node(id)?
        .attr(blitz_dom::LocalName::from(attribute))
        .map(str::to_owned)
}

/// Contract (design D5 of `gui-tooltips`): every clickable icon the header
/// paints carries its short one-to-two-word action label, and none of them
/// carries a keybind hint.
#[rstest]
#[case::home("[data-library-home]", "Home")]
#[case::playlists("[data-library-playlists]", "Playlists")]
#[case::snapcast("[data-library-snapcast]", "Snapcast")]
#[case::search("[data-library-search-control]", "Search")]
#[case::settings("[data-library-settings]", "Settings")]
#[case::pin("[data-library-pin]", "Pin")]
fn a_header_icon_carries_its_short_action_tooltip(#[case] selector: &str, #[case] tooltip: &str) {
    let (doc, _receiver) = built(true);
    assert_eq!(
        attribute_of(&doc, selector, "data-tooltip").as_deref(),
        Some(tooltip)
    );
}

/// Contract (design D5 of `gui-tooltips`): the retired bespoke tooltip leaves
/// no `data-tip` bubble and no dead HTML `title` behind in the header.
#[test]
fn the_header_retires_the_bespoke_tooltip_and_the_dead_title() {
    let (doc, _receiver) = built(true);
    let bubble = doc
        .inner()
        .query_selector("[data-tip]")
        .expect("the selector is valid");
    assert!(bubble.is_none(), "the bespoke tooltip bubble still paints");
    assert_eq!(attribute_of(&doc, "[data-library-settings]", "title"), None);
}

/// Contract (design D1 of `add-miniview-navigation-rail`; spec *The rail and
/// the tab bar show the same icon*): the Playlists route paints `list-music`,
/// so that icon means the one section and the Queue keeps `list-video`.
#[test]
fn the_playlists_route_paints_the_playlists_icon() {
    let (doc, _receiver) = built(true);
    assert!(
        presents(&doc, "[data-library-playlists] svg.lucide-list-music"),
        "the Playlists route painted another icon"
    );
}

/// Contract (design D2 of `add-miniview-navigation-rail`; spec *The rail and
/// the tab bar show the same icon*): a destination tab paints its section's
/// icon before its name, and the name stays painted.
#[test]
fn a_destination_tab_paints_its_icon_before_its_name() {
    let tabs = vec![GuiLibraryTabFrame {
        position: 1,
        label: "Music".to_owned(),
        icon: GuiLibraryIcon::Music,
        identity: tab_identity("lib-music"),
    }];
    let (mut doc, _receiver) = built_with_tabs(tabs);
    // The strip takes its room from the laid-out bar, so the names paint only
    // after a layout has measured it.
    doc.lay_out();
    assert!(
        presents(
            &doc,
            "[data-library-tab=\"1\"] > [data-control-glyph] + [data-control-run]"
        ),
        "the tab painted no glyph before its name"
    );
    assert!(
        presents(
            &doc,
            "[data-library-tab=\"1\"] > [data-control-glyph] svg.lucide-eighth-notes"
        ),
        "the tab painted another icon than its section's"
    );
    assert_eq!(
        text_of(&doc, "[data-library-tab=\"1\"] [data-control-run]").as_deref(),
        Some("Music"),
        "the tab painted no name"
    );
}

mod strip;

/// Contract (`gui-library-tab-bar`, Mini arrangement): when the bar turns Mini
/// while its "+N" menu is open, the menu's open fact goes false, so the menu
/// does not reopen when the bar returns to full width. The fixture cannot change
/// `mini` after mount, so the bar mounts Mini with the fact already open; the log
/// must show the fact open at the first render and closed after the effect.
#[test]
fn turning_mini_closes_an_open_tabs_menu() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (sender, _receiver) = mpsc::channel::<CoreInput>();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            header_app,
            FixtureProps {
                sender,
                panel_host: false,
                screen: None,
                snapcast: SnapcastToggleFacts {
                    enabled: true,
                    configured: false,
                    play_here: false,
                },
                mini: true,
                queue_active: false,
                current_tab: None,
                tabs: Vec::new(),
                search: SearchFact::Closed,
                pin: PinState::Unpinned,
                menu: TabsMenuFact::Open,
                menu_seen: Some(Rc::clone(&seen)),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    assert_eq!(
        *seen.borrow(),
        [true, false],
        "the menu must open at mount, then the Mini effect must close it"
    );
}

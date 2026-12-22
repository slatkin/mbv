//! The header's Connect-to-Snapserver shortcut and Pin control
//! (`add-snapcast-service` task 7.4, `gui-pin-window` task 4.1): the Snapcast
//! shortcut sits immediately left of Settings; the Pin control shows only with
//! a panel host in context, and its press asks for the opposite of the pin
//! state. The tests read the painted trail's child order. No test opens a
//! window, sleeps, or reaches the core.

use std::rc::Rc;
use std::sync::{Arc, mpsc};

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use mbv_config::TabIdentity;
use mbv_queue::ServiceKind;

use super::{
    BarSlot, HeaderPress, HeaderScreen, LibraryTopBar, PLAYLISTS_DROPDOWN_KEY, QUEUE_DROPDOWN_KEY,
    close_available, destination_rows, press_pins, settings_press, snapcast_toggle_icon,
};
use crate::bridge::frame::library::GuiLibraryTabFrame;
use crate::bridge::settings::GuiSettingsCommand;
use crate::core_thread::CoreInput;
use crate::gui_core::GuiLibraryIcon;
use crate::window::app::SnapcastToggleFacts;
use crate::window::app::views::MiniView;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::pin::host::{
    Edge, Gutters, PanelError, PanelHost, PanelOptions, PinAvailability, Reserve,
};
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::sections::Sections;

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
    /// The destination tabs the full bar's strip paints.
    tabs: Vec<GuiLibraryTabFrame>,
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
        tabs,
    } = props;
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let list_sender = sender.clone();
    provide_context(CoreLink::new(list_sender));
    provide_context(use_hook(ListStates::new));
    let state = use_hook(move || {
        LibraryState::new(
            Sections::new(),
            CoreLink::new(sender),
            Memo::new(|| 0.0),
            Arc::clone(&clock),
        )
    });
    provide_context(state);
    let availability = use_hook(move || {
        Rc::new(if panel_host {
            PinAvailability::Available(Box::new(IdleHost))
        } else {
            PinAvailability::Unavailable
        })
    });
    provide_context(availability);
    let pin = use_signal(|| PinState::Unpinned);
    provide_context(pin);
    rsx! {
        LibraryTopBar {
            tabs,
            current_tab: None,
            home_active: false,
            screen,
            snapcast,
            mini,
            queue_active,
        }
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
                tabs,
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

/// Contract (user request 2026-12-15): in Mini view the Playlists button and
/// global Search control are hidden from the bar, and Playlists appears as an
/// entry in the destinations dropdown instead.
#[test]
fn mini_view_moves_playlists_into_dropdown_and_omits_search() {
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
                tabs: Vec::new(),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    assert!(!presents(&doc, "[data-library-playlists]"));
    assert!(!presents(&doc, "[data-library-search-control]"));
    assert!(presents(&doc, "[data-library-destinations-trigger]"));

    let rows = destination_rows(&[], None, false, true);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].label, "Queue");
    assert_eq!(rows[0].key.as_deref(), Some(QUEUE_DROPDOWN_KEY));
    assert_eq!(rows[0].mark, Some(super::MenuMark::Radio(false)));
    assert_eq!(rows[1].label, "Playlists");
    assert_eq!(rows[1].key.as_deref(), Some(PLAYLISTS_DROPDOWN_KEY));
    assert_eq!(rows[1].mark, Some(super::MenuMark::Radio(true)));
}

/// Contract (user request 2026-12-19): the Mini destination dropdown lists
/// QUEUE first, marks it while the Queue view shows, and names it in the
/// trigger.
#[test]
fn mini_dropdown_marks_queue_first_and_names_it_while_the_queue_shows() {
    let tabs = vec![
        GuiLibraryTabFrame {
            position: 1,
            label: "Music".to_owned(),
            icon: GuiLibraryIcon::Music,
            identity: tab_identity("lib-music"),
        },
        GuiLibraryTabFrame {
            position: 2,
            label: "Movies".to_owned(),
            icon: GuiLibraryIcon::Movies,
            identity: tab_identity("lib-movies"),
        },
    ];
    let rows = destination_rows(&tabs, Some(1), true, true);
    let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(labels, ["Queue", "Music", "Movies", "Playlists"]);
    let selected: Vec<bool> = rows
        .iter()
        .map(|row| row.mark == Some(super::MenuMark::Radio(true)))
        .collect();
    assert_eq!(selected, [true, false, false, false]);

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
                queue_active: true,
                tabs: Vec::new(),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    assert_eq!(
        text_of(
            &doc,
            "[data-library-destinations-trigger] [data-control-label]"
        )
        .as_deref(),
        Some("Queue")
    );
}

/// The text the first node matching `selector` paints, if any.
fn text_of(doc: &DioxusDocument, selector: &str) -> Option<String> {
    let dom = doc.inner();
    let id = dom
        .query_selector(selector)
        .expect("the selector is valid")?;
    dom.get_node(id).map(blitz_dom::Node::text_content)
}

/// The props of the destination-row selection harness.
#[derive(Clone)]
struct SelectProps {
    key: &'static str,
    press: mpsc::Sender<HeaderPress>,
    facts: mpsc::Sender<(bool, Vec<CoreInput>)>,
}

/// One mounted dropdown selector: select `key` and report the header press, the
/// closed state, and the core inputs it sent.
fn select_app(props: SelectProps) -> Element {
    let SelectProps { key, press, facts } = props;
    let (core_tx, core_rx) = mpsc::channel::<CoreInput>();
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let state = use_hook(move || {
        let state = LibraryState::new(
            Sections::new(),
            CoreLink::new(core_tx),
            Memo::new(|| 0.0),
            clock,
        );
        state.toggle_destinations_dropdown();
        state
    });
    let state_after = state.clone();
    use_hook(move || {
        let press_for_cb = press.clone();
        let on_press = Callback::new(move |value: HeaderPress| {
            let _ = press_for_cb.send(value);
        });
        let menu = super::destinations_dropdown(&state, &[], None, false, false, Some(on_press));
        (menu.dropdown.on_select)(key.to_owned());
        let closed = !state_after.ui.peek().destinations.is_open();
        let sent: Vec<CoreInput> = core_rx.try_iter().collect();
        let _ = facts.send((closed, sent));
    });
    rsx! {
        div { "selector" }
    }
}

/// Contract (user request 2026-12-19): a QUEUE row press closes the destination
/// dropdown, closes the Playlists screen, and reports the Queue press.
#[test]
fn the_queue_row_closes_the_dropdown_and_reports_the_queue_press() {
    let (press_tx, press_rx) = mpsc::channel();
    let (facts_tx, facts_rx) = mpsc::channel();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            select_app,
            SelectProps {
                key: QUEUE_DROPDOWN_KEY,
                press: press_tx,
                facts: facts_tx,
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    assert_eq!(press_rx.try_recv().ok(), Some(HeaderPress::Queue));
    let (closed, sent) = facts_rx.try_recv().expect("the selector ran");
    assert!(closed, "the destination dropdown stayed open");
    assert!(
        matches!(
            sent.as_slice(),
            [CoreInput::Playlists(
                crate::gui_core::GuiPlaylistsCommand::Close
            )]
        ),
        "the QUEUE press sent no Playlists close: {sent:?}"
    );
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
    let (doc, _receiver) = built_with_tabs(tabs);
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

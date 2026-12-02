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

use super::{HeaderScreen, LibraryTopBar, close_available, press_pins};
use crate::core_thread::CoreInput;
use crate::window::app::SnapcastToggleFacts;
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
    screen: HeaderScreen,
    /// The Connect-to-Snapserver shortcut's facts.
    snapcast: SnapcastToggleFacts,
}

/// The root: provides the contexts the header reads, then paints the header.
fn header_app(props: FixtureProps) -> Element {
    let FixtureProps {
        sender,
        panel_host,
        screen,
        snapcast,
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
            tabs: Vec::new(),
            current_tab: None,
            home_active: false,
            screen,
            snapcast,
        }
    }
}

/// Build the header over a panel host or none, with `screen` showing. The
/// receiver is returned so the link's sends stay open for the life of the
/// document.
fn built_with(
    panel_host: bool,
    screen: HeaderScreen,
) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    built_with_snapcast_facts(
        panel_host,
        screen,
        SnapcastToggleFacts {
            configured: false,
            play_here: false,
        },
    )
}

/// Build the header over a panel host or none, with `screen` showing and the
/// Connect-to-Snapserver shortcut's facts carried.
fn built_with_snapcast_facts(
    panel_host: bool,
    screen: HeaderScreen,
    snapcast: SnapcastToggleFacts,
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

/// Build the header with no screen showing.
fn built(panel_host: bool) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    built_with(panel_host, HeaderScreen::Destination)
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
fn built_with_snapcast(configured: bool) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    built_with_snapcast_facts(
        false,
        HeaderScreen::Destination,
        SnapcastToggleFacts {
            configured,
            play_here: false,
        },
    )
}

/// Contract (the user decision 2026-12-02): the Connect-to-Snapserver shortcut
/// paints disabled while Snapcast has no saved setup, and enabled otherwise.
#[rstest]
#[case::not_configured(false, true)]
#[case::configured(true, false)]
fn the_snapcast_shortcut_is_disabled_only_without_a_saved_setup(
    #[case] configured: bool,
    #[case] disabled: bool,
) {
    let (doc, _receiver) = built_with_snapcast(configured);
    assert_eq!(presents(&doc, "[data-library-snapcast]:disabled"), disabled);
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
#[case::unpin_while_pinned(PinState::Pinned { view: PinnedView::Full }, false)]
fn a_press_asks_for_the_opposite_of_the_pin_state(#[case] state: PinState, #[case] pinned: bool) {
    assert_eq!(press_pins(state), pinned);
}

/// Contract (the spec's *A pinned window can be closed*): the header shows its
/// Close control only while the window is pinned, in either view.
#[rstest]
#[case::unpinned(PinState::Unpinned, false)]
#[case::pinned_queue_view(PinState::Pinned { view: PinnedView::Queue }, true)]
#[case::pinned_full_view(PinState::Pinned { view: PinnedView::Full }, true)]
fn the_close_control_shows_only_while_pinned(#[case] state: PinState, #[case] shown: bool) {
    assert_eq!(close_available(state), shown);
}

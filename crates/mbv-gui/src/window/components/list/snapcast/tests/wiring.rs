//! The Snapcast screen's painted wiring (plan
//! `2026-12-03-pr1091-review-fixes-and-wiring-hardening.md`, task 6): the
//! window's screen gate routes the keys, the real Settings screen paints the
//! Snapcast section's card, and the section drives the row drag its row build
//! armed. The level's other fixtures mount the view over hand-built controls,
//! so a wiring bug of the PR 1091 class — right logic, dead paint/input
//! wiring — paints none. These tests drive the real chain headlessly: a
//! keydown meets the gate and the keys' store, and a pointer drag runs from
//! the painted row through the section's driver to the core link, whose
//! receiver answers. Every key is a real `KeyDown` the document delivers to
//! the focused root; every drag step is a real Blitz pointer event. No test
//! opens a window, sleeps, or addresses a row by a measured coordinate: the
//! press and drop points are read from the laid-out rows at run time.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use blitz_dom::Document as _;
use blitz_traits::events::{BlitzKeyEvent, KeyState, MouseEventButtons, UiEvent};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::SnapcastMoveTarget;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::settings::{
    GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection, GuiSettingsSectionSlot,
};
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::keys::{DomKey, KeyTarget};
use crate::bridge::layout::LayoutSize;
use crate::core_thread::CoreInput;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::RowLayout;
use crate::window::components::settings_screen::SettingsScreen;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::input::KeyOutcome;
use crate::window::layout::ViewportSize;
use crate::window::library::keys::core_target;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::playhead::{Playhead, SystemTimes, Times};
use crate::window::pointer_target::PointerTarget;
use crate::window::screen_gate::route_screen_key;
use crate::window::sections::{SectionRef, Sections};
use crate::window::settings::state::SettingsState;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

use super::{frame, marked_texts, name_cell_point, presents};
use crate::window::components::list::snapcast::view::snapcast_list_id;

/// The keydown the shell builds for `name`, with no modifier held and no text.
fn key_down(name: NamedKey) -> UiEvent {
    UiEvent::KeyDown(BlitzKeyEvent {
        key: Key::Named(name),
        code: Code::Unidentified,
        modifiers: Modifiers::empty(),
        location: Location::Standard,
        is_auto_repeating: false,
        is_composing: false,
        state: KeyState::Pressed,
        text: None,
    })
}

/// The Settings frame the section card paints under: the Snapcast page shown,
/// its one sidebar slot, and the Snapcast content.
fn settings_frame() -> GuiSettingsFrame {
    GuiSettingsFrame {
        section: GuiSettingsSection::ServiceSnapcast,
        sections: vec![GuiSettingsSectionSlot {
            section: GuiSettingsSection::ServiceSnapcast,
            enabled: true,
            parent: Some(GuiSettingsSection::Services),
        }],
        content: GuiSettingsContent::ServiceSnapcast {
            snapcast: Box::default(),
        },
    }
}

/// What the root's test reads back: the section stores, the list states, and
/// the core link's sender.
type Out = (
    Rc<RefCell<Option<Sections>>>,
    Rc<RefCell<Option<ListStates>>>,
    Sender<CoreInput>,
);

/// The wired window's properties.
#[derive(Clone)]
struct Props {
    out: Out,
}

/// The wired root: the contexts the window root provides, the window's key
/// handler over the screen gate — the same route App's root runs — and the
/// real Settings screen over the Snapcast section.
fn wiring_root(props: Props) -> Element {
    let Props {
        out: (sections_out, lists_out, sender),
    } = props;
    let link = use_hook(move || CoreLink::new(sender));
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    sections_out.borrow_mut().replace(sections.clone());
    let lists = use_hook(ListStates::new);
    provide_context(lists.clone());
    lists_out.borrow_mut().replace(lists.clone());
    let anchor = use_hook(MenuAnchor::new);
    provide_context(anchor);
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(Arc::clone(&clock));
    let times: Arc<dyn Times> = Arc::new(SystemTimes::new());
    let playhead_clock = Arc::clone(&clock);
    let playhead = use_hook(move || Playhead::new(playhead_clock, times));
    provide_context(playhead.clone());
    let library = use_hook(|| {
        LibraryState::new(
            sections.clone(),
            CoreLink::clone(&link),
            playhead.position,
            Arc::clone(&clock),
        )
    });
    provide_context(library.clone());
    let settings = use_hook(|| SettingsState::new(CoreLink::clone(&link)));
    provide_context(settings.clone());
    provide_context(use_hook(DragGesture::new));
    let command_link = CoreLink::clone(&link);
    let command = use_callback(move |command: GuiSnapcastCommand| command_link.snapcast(command));
    let snapcast = use_hook(move || SnapcastControls::new(command));
    provide_context(snapcast.clone());
    let pointer_target = use_signal(PointerTarget::default);
    // The window size the card's measure reads (D9), as the launch copy holds
    // it for the root.
    let viewport = use_hook(ViewportSize::new);
    let size = use_signal(|| LayoutSize {
        width: 1200.0,
        height: 800.0,
    });
    let handover = viewport.clone();
    use_hook(move || handover.provide(size));
    provide_context(viewport);

    // The key handler the window root runs (D8): the screen gate answers
    // first, and a key it leaves runs to the core. The Snapcast rows take
    // their keys here, because the screen gate's facts say so.
    let key_sections = sections.clone();
    let key_library = library.clone();
    let key_settings = settings.clone();
    let key_snapcast = snapcast.clone();
    let key_lists = lists.clone();
    let key_anchor = anchor;
    let key_link = CoreLink::clone(&link);

    rsx! {
        div {
            class: "relative flex h-full min-h-0 w-full",
            "data-wiring-root": "",
            tabindex: 0,
            onkeydown: move |event: KeyboardEvent| {
                // The route owns its copies, as the window root's router does,
                // so it outlives the handler body the forwarder runs it in.
                let route = {
                    let sections = key_sections.clone();
                    let library = key_library.clone();
                    let settings = key_settings.clone();
                    let snapcast = key_snapcast.clone();
                    let lists = key_lists.clone();
                    move |key: &DomKey| {
                        route_screen_key(
                            key,
                            &sections,
                            &library,
                            Some(&settings),
                            Some(&snapcast),
                            &lists,
                            key_anchor,
                            core_target(&pointer_target.peek()),
                        )
                        .unwrap_or(KeyOutcome::Core(KeyTarget::None))
                    }
                };
                crate::window::input::on_keydown(&event, &route, &key_link);
            },
            SettingsScreen { arrangement: crate::window::arrangement::GuiArrangement::Wide }
        }
    }
}

/// A wired window: the document, and the receiver the core link's commands
/// land on.
struct Wired {
    doc: DioxusDocument,
    receiver: Receiver<CoreInput>,
}

impl Wired {
    /// The Snapcast commands the core link received, in send order.
    fn commands(&mut self) -> Vec<GuiSnapcastCommand> {
        self.receiver
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::Snapcast(command) => Some(command),
                _ => None,
            })
            .collect()
    }

    /// One keydown through the window's key handler, and the repaint it arms.
    fn key(&mut self, name: NamedKey) {
        self.doc.handle_ui_event(key_down(name));
        poll_until_idle(&mut self.doc);
    }

    /// The pointer's hover motion to `at`, with no button held.
    fn move_to(&mut self, at: (f32, f32)) {
        self.doc.handle_ui_event(pointer(
            PointerKind::Move,
            at.0,
            at.1,
            MouseEventButtons::None,
        ));
        poll_until_idle(&mut self.doc);
    }

    /// The press with the primary button at `at`.
    fn press(&mut self, at: (f32, f32)) {
        self.doc.handle_ui_event(pointer(
            PointerKind::Down,
            at.0,
            at.1,
            MouseEventButtons::Primary,
        ));
        poll_until_idle(&mut self.doc);
    }

    /// The pointer's motion to `at` with the primary button held.
    fn drag_to(&mut self, at: (f32, f32)) {
        self.doc.handle_ui_event(pointer(
            PointerKind::Move,
            at.0,
            at.1,
            MouseEventButtons::Primary,
        ));
        poll_until_idle(&mut self.doc);
    }

    /// The release at `at`.
    fn release(&mut self, at: (f32, f32)) {
        self.doc.handle_ui_event(pointer(
            PointerKind::Up,
            at.0,
            at.1,
            MouseEventButtons::None,
        ));
        poll_until_idle(&mut self.doc);
    }

    /// The point the row `selector` names covers at its name cell's centre,
    /// read from the laid-out document.
    fn row_point(&self, selector: &str) -> (f32, f32) {
        name_cell_point(&self.doc, selector)
    }
}

/// Build the wired window over `snapcast`: the section stores written, the
/// card's list viewport measured, the layout resolved twice so the scroller's
/// box and its rows settle, and the root focused so a keydown reaches the
/// window's key handler.
fn wired(snapcast: GuiSnapcastFrame) -> Wired {
    let (sender, receiver) = channel::<CoreInput>();
    let sections_out: Rc<RefCell<Option<Sections>>> = Rc::new(RefCell::new(None));
    let lists_out: Rc<RefCell<Option<ListStates>>> = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            wiring_root,
            Props {
                out: (Rc::clone(&sections_out), Rc::clone(&lists_out), sender),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Dark)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    // The core's first batch: the Settings screen's frame and the Snapcast
    // section's rows, as the drain would write them.
    let mut sections = sections_out
        .borrow_mut()
        .take()
        .expect("the root handed the section stores over");
    doc.vdom.in_runtime(move || {
        sections
            .settings
            .set(Some(SectionRef::new(settings_frame())));
        sections.snapcast.set(SectionRef::new(snapcast));
    });
    poll_until_idle(&mut doc);
    // The card's list viewport, as the shell's resize would measure it.
    let lists = lists_out
        .borrow_mut()
        .take()
        .expect("the root handed the list states over");
    lists.measure(
        &snapcast_list_id(),
        &[] as &[ListRow<GuiRowKey, ()>],
        &RowLayout::default(),
        None,
        900.0,
    );
    poll_until_idle(&mut doc);
    // Two resolves so the scroller's onresize chain settles: the box and the
    // rows' rects the press reads are the laid-out ones.
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    // The root takes the keyboard, as the launch copy restores it after a
    // press takes it away.
    let root = doc
        .inner()
        .query_selector("[data-wiring-root]")
        .expect("the selector is valid")
        .expect("the wired root paints");
    doc.inner.borrow_mut().set_focus_to(root);
    Wired { doc, receiver }
}

/// Contract (PR 1091 review finding 1, "the row menu repaints on keyboard
/// open"): pressing Enter on the picked Snapclient row paints that row's menu
/// — the card subscribes to the menu's signal, so a key's open repaints the
/// painted screen.
#[test]
fn enter_on_a_picked_row_paints_its_menu() {
    let mut window = wired(frame());
    window.key(NamedKey::ArrowDown);
    window.key(NamedKey::ArrowDown);
    window.key(NamedKey::Enter);
    // The picked row is the first Snapclient's, so its menu names its group,
    // the other group, and a group of its own.
    assert_eq!(
        marked_texts(&window.doc, "data-menu-label-text"),
        vec!["Downstairs", "Office", "A group of its own"],
        "the keyboard's open paints the picked row's menu"
    );
}

/// Contract (the keys' open card owns its close, spec `gui-snapcast-screen`
/// *Every screen action is reachable from the keyboard*): Esc over the painted
/// menu closes it, and the close sends nothing.
#[test]
fn escape_closes_the_painted_menu() {
    let mut window = wired(frame());
    window.key(NamedKey::ArrowDown);
    window.key(NamedKey::ArrowDown);
    window.key(NamedKey::Enter);
    assert!(
        presents(&window.doc, "[data-row-menu]"),
        "the menu paints before Esc"
    );

    window.key(NamedKey::Escape);

    assert!(
        !presents(&window.doc, "[data-row-menu]"),
        "Esc closes the painted menu"
    );
    assert_eq!(window.commands(), Vec::new(), "the close sends nothing");
}

/// Contract (PR 1091 review finding 2, "the drag is armed from the painted
/// window"): a painted press, drag, and release on a Snapclient row fires the
/// move — the row build's sink arms the drag, the section drives it, and the
/// drop sends the move to the group the drop landed in.
#[test]
fn a_painted_drag_moves_the_snapclient() {
    let mut window = wired(frame());
    let press = window.row_point("[data-pointer-row=\"client:kitchen\"]");
    let drop = window.row_point("[data-pointer-row=\"client:desk\"]");

    window.move_to(press);
    window.press(press);
    window.drag_to(drop);
    window.release(drop);

    assert_eq!(
        window.commands(),
        vec![GuiSnapcastCommand::MoveClients {
            ids: vec!["kitchen".to_owned()],
            target: SnapcastMoveTarget::Group("office".to_owned()),
        }],
        "the painted drag sends the drop's move"
    );
}

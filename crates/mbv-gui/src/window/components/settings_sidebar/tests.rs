//! Headless tests of the Settings sidebar (D16): the contracts of
//! `SettingsSidebar.test.ts` — a press on a section entry sends
//! `selectSection`, moves the sidebar cursor onto it, and hands the keyboard
//! to the content; a press on Back closes the screen. The press contracts
//! ride the handler functions the sidebar's own handlers call one line each
//! (a headless document cannot fire a DOM click). The core channel is a mock
//! pair; no test opens a window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::{SettingsSidebar, back, press_section};
use crate::bridge::frame::settings::{
    GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection, GuiSettingsSectionSlot,
};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::sections::{SectionRef, Sections};
use crate::window::settings::state::{SettingsPane, SettingsState};
use crate::window::test_fixture::attribute_values;

/// What the root hands the test: the section stores and the Settings store.
type FixtureHandles = (Sections, SettingsState);

#[derive(Clone)]
struct FixtureProps {
    sender: Sender<CoreInput>,
    handle: Rc<RefCell<Option<FixtureHandles>>>,
}

/// The root: creates the stores once, provides them, and paints the sidebar.
fn sidebar_app(props: FixtureProps) -> Element {
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    let state = use_hook(|| SettingsState::new(CoreLink::new(props.sender)));
    provide_context(state.clone());
    props.handle.borrow_mut().replace((sections, state));
    rsx! {
        SettingsSidebar {}
    }
}

struct Fixture {
    doc: DioxusDocument,
    sections: Sections,
    state: SettingsState,
    receiver: Receiver<CoreInput>,
}

impl Fixture {
    /// Write the Settings section's frame and fold it into the interaction
    /// state, as the drain task and the root's sync do.
    fn open(&mut self, frame: GuiSettingsFrame) {
        let mut settings = self.sections.settings;
        let carried = frame.clone();
        self.doc
            .vdom
            .in_runtime(move || settings.set(Some(SectionRef::new(carried))));
        let state = self.state.clone();
        self.doc
            .vdom
            .in_runtime(move || state.sync_settings_frame(Some(&frame)));
        self.poll_until_idle();
    }

    /// The Settings commands the core link received, in send order.
    fn settings_commands(&self) -> Vec<crate::gui_core::GuiSettingsCommand> {
        self.receiver
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::Settings(command) => Some(command),
                _ => None,
            })
            .collect()
    }

    /// Poll the document until the effects have run and their re-renders
    /// landed (a fixed poll count with a tripwire: never an unbounded wait).
    fn poll_until_idle(&mut self) {
        for _ in 0..8 {
            if !self.doc.poll(None) {
                return;
            }
        }
        panic!("document did not become idle");
    }
}

/// A settings frame over the Services section, with three sections listed.
/// The enabled slots the frame's sidebar lists, each with the section it
/// nests under.
fn slots(sections: &[GuiSettingsSection]) -> Vec<GuiSettingsSectionSlot> {
    sections
        .iter()
        .copied()
        .map(|section| GuiSettingsSectionSlot {
            section,
            enabled: true,
            parent: crate::gui_core::GuiSettingsSection::from(section)
                .parent_section()
                .map(GuiSettingsSection::from),
        })
        .collect()
}

/// A settings frame over the Services group's Emby page: the four Service
/// pages, and one top-level row after them (change `per-source-settings-pages`,
/// design D3). The Services header is not a slot; the sidebar paints it over
/// the pages.
fn frame() -> GuiSettingsFrame {
    GuiSettingsFrame {
        section: GuiSettingsSection::ServiceEmby,
        sections: slots(&[
            GuiSettingsSection::ServiceEmby,
            GuiSettingsSection::ServiceAudiobookshelf,
            GuiSettingsSection::ServiceFeeds,
            GuiSettingsSection::ServiceSnapcast,
            GuiSettingsSection::Keys,
        ]),
        content: GuiSettingsContent::Rows { rows: Vec::new() },
    }
}

/// The built sidebar over the open frame.
fn built() -> Fixture {
    let (sender, receiver) = channel();
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            sidebar_app,
            FixtureProps {
                sender,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    let (sections, state) = handle
        .borrow_mut()
        .take()
        .expect("the root handed the stores over");
    let mut fixture = Fixture {
        doc,
        sections,
        state,
        receiver,
    };
    fixture.open(frame());
    fixture
}

/// Contract (`SettingsSidebar.test.ts`): a press on a section entry sends
/// `selectSection`, moves the sidebar cursor onto it, and hands the keyboard
/// to the content — the same effect Enter on the cursor row has. The press
/// rides the handler the entry's `onclick` calls.
#[rstest]
#[case(GuiSettingsSection::ServiceEmby, 0)]
#[case(GuiSettingsSection::ServiceFeeds, 2)]
#[case(GuiSettingsSection::Keys, 4)]
fn a_press_on_a_section_entry_selects_it(
    #[case] section: GuiSettingsSection,
    #[case] index: usize,
) {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture
        .doc
        .vdom
        .in_runtime(move || press_section(&state, index, section, true));
    fixture.poll_until_idle();

    assert_eq!(
        fixture.settings_commands(),
        vec![crate::gui_core::GuiSettingsCommand::SelectSection {
            section: crate::gui_core::GuiSettingsSection::from(section),
        }],
        "the press sent the section's open command"
    );
    let ui = fixture.state.ui.peek();
    assert_eq!(ui.sidebar_cursor, index, "the cursor takes the row");
    assert_eq!(
        ui.pane,
        SettingsPane::Content,
        "the keyboard hands to the content"
    );
}

/// Contract (`SettingsSidebar.test.ts`): a press on Back closes the screen.
/// The press rides the handler the Back control's `onclick` calls.
#[test]
fn a_press_on_back_closes_the_screen() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || back(&state));
    fixture.poll_until_idle();

    assert_eq!(
        fixture.settings_commands(),
        vec![crate::gui_core::GuiSettingsCommand::Close],
        "the back press closed the screen"
    );
}

/// Contract (spec `gui-settings-screen` *The sidebar groups the Service pages
/// under Services*): the cursor rests on a Service page's child row, so
/// selection and the cursor walk one list whose children paint indented under
/// the heading.
#[test]
fn the_sidebar_paints_the_cursor_on_a_service_page_child() {
    let mut fixture = built();
    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || {
        press_section(&state, 2, GuiSettingsSection::ServiceFeeds, true);
        state.switch_settings_pane();
        state.show_settings_cursor();
    });
    fixture.poll_until_idle();

    assert_eq!(
        attribute_values(&fixture.doc, "data-settings-cursor").len(),
        1,
        "one row paints the cursor"
    );
    let dom = fixture.doc.inner();
    assert!(
        dom.query_selector("[data-settings-section=\"service-feeds\"][data-settings-cursor]")
            .expect("the selector is valid")
            .is_some(),
        "the cursor rests on the child row the press moved it to"
    );
}

/// Contract (spec `gui-settings-screen` *The sidebar groups the Service pages
/// under Services*, change `per-source-settings-pages` design D3): the Services
/// heading paints once over the four Service pages, as a heading that takes no
/// press and carries no cursor — it is not a section row.
#[test]
fn the_sidebar_paints_the_services_header_over_the_service_pages() {
    let mut fixture = built();
    let state = fixture.state.clone();
    fixture.doc.vdom.in_runtime(move || {
        press_section(&state, 2, GuiSettingsSection::ServiceFeeds, true);
        state.switch_settings_pane();
        state.show_settings_cursor();
    });
    fixture.poll_until_idle();

    let dom = fixture.doc.inner();
    assert_eq!(
        attribute_values(&fixture.doc, "data-settings-group-header").len(),
        1,
        "the Services heading paints once"
    );
    assert_eq!(
        dom.query_selector("[data-settings-group-header]")
            .expect("the selector is valid")
            .and_then(|header| dom.get_node(header))
            .map(|header| header.text_content().trim().to_owned()),
        Some("Services".to_owned()),
        "the heading labels the group Services"
    );
    assert!(
        dom.query_selector("[data-settings-group-header][data-settings-cursor]")
            .expect("the selector is valid")
            .is_none(),
        "the heading carries no cursor"
    );
    let children = dom
        .query_selector_all("[data-settings-section-parent=\"services\"]")
        .expect("the selector is valid");
    assert_eq!(
        children.len(),
        4,
        "the four Service pages paint indented under the heading"
    );
}

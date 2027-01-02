//! Headless painted-structure and press tests of the window-modal Filesystem
//! rename dialog (change `filesystem-item-rename-delete`, task 3.2, design
//! D5): the heading, the field with its extension suffix, and the Rename and
//! Cancel choices paint in DIALOG's confirm look; a press on the scrim cancels
//! the dialog, a press inside the card keeps it open, and the buttons emit the
//! commit and cancel intents the core link carries. The fixture mounts the
//! dialog over a mock core channel; no test opens a window or reaches disk.

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::RenameOverlay;
use crate::core_thread::{CoreInput, CoreInputSender, TestInputReceiver, test_input_channel};
use crate::window::channel::CoreLink;
use crate::window::input::f32_from_f64;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

/// The fixture stylesheet: the popup, dialog, field, and button tokens the
/// components' inline styles read, set at the overlay root so they inherit
/// down. The scrim covers the viewport and centers the card, so a press at
/// the scrim's edge lands outside the card and a press at the card's centre
/// lands inside it.
const FIXTURE_CSS: &str = concat!(
    "[data-rename-overlay] {",
    "  --popup-position: absolute; --popup-top: 0; --popup-left: 0;",
    "  --popup-right: auto; --popup-bottom: auto;",
    "  --popup-width: 900px; --popup-height: 700px;",
    "  --popup-min-width: 0; --popup-max-width: none; --popup-max-height: none;",
    "  --popup-margin-top: 0; --popup-direction: column;",
    "  --popup-align: center; --popup-justify: center;",
    "  --popup-padding: 0; --popup-gap: 0;",
    "  --popup-fill: rgba(0,0,0,0.5); --popup-border: none;",
    "  --popup-radius: 0; --popup-shadow: none; --popup-veil: none; --popup-z: 1000;",
    "  --dialog-card-width: 300px; --dialog-card-height: auto;",
    "  --dialog-card-padding: 16px; --dialog-card-gap: 12px;",
    "  --dialog-card-max-width: none; --dialog-card-align: stretch;",
    "  --dialog-card-justify: flex-start; --dialog-card-fill: white;",
    "  --dialog-card-border: none; --dialog-card-radius: 8px; --dialog-card-shadow: none;",
    "  --dialog-actions-justify: flex-end; --dialog-actions-gap: 8px;",
    "  --dialog-button-width: auto; --dialog-button-height: 30px;",
    "  --dialog-button-padding: 0 12px; --dialog-button-gap: 4px;",
    "  --dialog-button-border: none; --dialog-button-radius: 4px;",
    "  --dialog-button-fill: #eee; --dialog-button-ink: black;",
    "  --dialog-button-font-family: sans-serif; --dialog-button-font-size: 14px;",
    "  --dialog-button-font-weight: 400;",
    "  --dialog-body-gap: 8px;",
    "  --dialog-line-secondary-ink: #666; --dialog-line-font-size: 14px;",
    "  --field-direction: column; --field-align: stretch;",
    "  --field-width: 100%; --field-min-width: 0; --field-height: auto;",
    "  --field-padding: 0; --field-gap: 4px; --field-fill: white;",
    "  --field-border: 1px solid #ccc; --field-border-bottom: 1px solid #ccc;",
    "  --field-radius: 4px; --field-ink: black; --field-font-size: 14px; --field-flex: none;",
    "  --field-input-width: 100%; --field-input-min-width: 0; --field-input-height: 30px;",
    "  --field-input-padding: 0 8px; --field-input-flex: 1 1 auto;",
    "  --field-input-fill: white; --field-input-border: 1px solid #ccc;",
    "  --field-input-radius: 4px; --field-input-ink: black;",
    "  --field-input-font-family: sans-serif; --field-input-font-size: 14px;",
    "  --field-placeholder-display: none; --field-placeholder-inset: 8px;",
    "  --field-placeholder-top: 0; --field-placeholder-bottom: 0;",
    "  --field-placeholder-height: auto; --field-placeholder-ink: #999;",
    "  --field-clear-position: absolute; --field-clear-right: 4px;",
    "  --field-clear-top: 50%; --field-clear-transform: translateY(-50%);",
    "  --field-required-ink: red; --field-invalid-ink: red;",
    "  --field-invalid-border: 1px solid red; --field-error-font-size: 12px;",
    "  --field-secret-font-family: sans-serif;",
    "}",
    "button { padding: 0; border: 0; }",
    "input { padding: 0; border: 0; }",
    "p { margin: 0; }",
);

/// The fixture root's props: the mock core pair's sender and the dialog's
/// frame facts.
#[derive(Clone)]
struct FixtureProps {
    sender: CoreInputSender,
    request_id: u64,
    heading: String,
    initial_name: String,
    extension: Option<String>,
}

/// The root: the core link as the context value, around the dialog.
fn overlay_app(props: FixtureProps) -> Element {
    let FixtureProps {
        sender,
        request_id,
        heading,
        initial_name,
        extension,
    } = props;
    let link = CoreLink::new(sender);
    provide_context(link);
    rsx! {
        RenameOverlay {
            request_id,
            heading,
            initial_name,
            extension,
        }
    }
}

/// A mounted rename dialog over the mock core.
struct Fixture {
    doc: DioxusDocument,
    /// What the dialog's presses sent through the core link.
    receiver: TestInputReceiver,
}

impl Fixture {
    /// The mounted dialog for a file target (a stem and a `.flac` suffix).
    fn for_file() -> Self {
        Self::build(1, "Rename file", "track", Some(".flac"))
    }

    /// The mounted dialog for a folder target (a full name, no suffix).
    fn for_folder() -> Self {
        Self::build(2, "Rename folder", "albums", None)
    }

    fn build(request_id: u64, heading: &str, initial_name: &str, extension: Option<&str>) -> Self {
        let (sender, receiver) = test_input_channel();
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                overlay_app,
                FixtureProps {
                    sender,
                    request_id,
                    heading: heading.to_owned(),
                    initial_name: initial_name.to_owned(),
                    extension: extension.map(str::to_owned),
                },
            ),
            DocumentConfig {
                viewport: Some(Viewport::new(900, 700, 1.0, ColorScheme::Light)),
                ua_stylesheets: vec![
                    UserAgentStylesheet::default_sheet(),
                    UserAgentStylesheet::parse(FIXTURE_CSS),
                ],
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        doc.inner.borrow_mut().resolve(0.0);
        let mut fixture = Self { doc, receiver };
        fixture.poll();
        fixture.doc.inner.borrow_mut().resolve(0.0);
        fixture.poll();
        fixture
    }

    /// Poll the document until its renders land, as the fixture's one wait.
    fn poll(&mut self) {
        poll_until_idle(&mut self.doc);
    }

    /// Whether the selector names a painted node.
    fn presents(&self, selector: &str) -> bool {
        let dom = self.doc.inner();
        matches!(dom.query_selector(selector), Ok(Some(_)))
    }

    /// The text of the first node the selector names.
    fn text_of(&self, selector: &str) -> String {
        let dom = self.doc.inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")
            .unwrap_or_else(|| panic!("{selector} paints"));
        dom.get_node(id)
            .expect("the node is in the document")
            .text_content()
    }

    /// The attribute of the first node the selector names.
    fn attr_of(&self, selector: &str, attribute: &str) -> Option<String> {
        let dom = self.doc.inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")?;
        dom.get_node(id)?
            .attr(blitz_dom::LocalName::from(attribute))
            .map(str::to_owned)
    }

    /// Dispatch one primary press at `x`/`y`, as the window's pointer delivers
    /// one.
    fn press_at(&mut self, x: f32, y: f32) {
        self.doc.handle_ui_event(pointer(
            PointerKind::Down,
            x,
            y,
            PointerKind::Down.buttons(),
        ));
        self.poll();
    }

    /// Dispatch one primary press at the centre of the first node the selector
    /// names, as the window's pointer delivers one.
    fn press_on(&mut self, selector: &str) {
        self.doc.inner.borrow_mut().resolve(0.0);
        self.poll();
        self.doc.inner.borrow_mut().resolve(0.0);
        let (x, y) = {
            let dom = self.doc.inner();
            let id = dom
                .query_selector(selector)
                .expect("the selector is valid")
                .unwrap_or_else(|| panic!("{selector} paints"));
            let rect = dom
                .get_client_bounding_rect(id)
                .expect("the node is laid out");
            (
                f32_from_f64(rect.x + rect.width / 2.0),
                f32_from_f64(rect.y + rect.height / 2.0),
            )
        };
        self.press_at(x, y);
    }

    /// Every input the mock core received, in arrival order.
    fn sent(&self) -> Vec<CoreInput> {
        self.receiver.try_iter().collect()
    }

    /// The commit intents the mock core received, as `(request_id, name)`.
    fn commits(&self) -> Vec<(u64, String)> {
        self.sent()
            .into_iter()
            .filter_map(|input| match input {
                CoreInput::CommitFilesystemRename { request_id, name } => Some((request_id, name)),
                _ => None,
            })
            .collect()
    }

    /// The cancel intents the mock core received, as request ids.
    fn cancels(&self) -> Vec<u64> {
        self.sent()
            .into_iter()
            .filter_map(|input| match input {
                CoreInput::CancelFilesystemRename { request_id } => Some(request_id),
                _ => None,
            })
            .collect()
    }
}

/// Contract (design D5): the dialog paints the heading line, the field with
/// the initial name, and the read-only extension suffix beside it.
#[test]
fn the_dialog_paints_the_heading_field_and_extension_suffix() {
    let fixture = Fixture::for_file();

    assert!(
        fixture.presents("[data-rename-overlay]"),
        "the dialog paints its overlay frame"
    );
    assert_eq!(
        fixture
            .attr_of("[data-rename-overlay]", "data-popup")
            .as_deref(),
        Some("modal"),
        "the frame paints the modal scrim look"
    );
    assert_eq!(
        fixture
            .attr_of("[data-rename-overlay]", "data-dialog")
            .as_deref(),
        Some("confirm"),
        "the frame paints the confirm dialog look"
    );
    assert_eq!(
        fixture.text_of("[data-dialog-line='heading']"),
        "Rename file",
        "the heading line paints the frame's heading"
    );
    assert_eq!(
        fixture.attr_of("[data-field-input]", "value").as_deref(),
        Some("track"),
        "the field opens with the initial name"
    );
    assert_eq!(
        fixture.text_of("[data-rename-extension]"),
        ".flac",
        "the extension suffix paints beside the field"
    );
}

/// Contract (design D5): a folder target paints no extension suffix.
#[test]
fn a_folder_target_paints_no_extension_suffix() {
    let fixture = Fixture::for_folder();

    assert_eq!(
        fixture.text_of("[data-dialog-line='heading']"),
        "Rename folder",
        "the heading line paints the folder heading"
    );
    assert!(
        !fixture.presents("[data-rename-extension]"),
        "a folder target paints no extension suffix"
    );
}

/// Contract (design D5): a press on the scrim cancels the dialog, sending the
/// cancel intent named by the frame's request id. The press lands at the
/// scrim's own box, outside the card the fixture places inside it.
#[test]
fn a_press_on_the_scrim_cancels_the_dialog() {
    let mut fixture = Fixture::for_file();

    // The scrim covers (0,0)..(900,700); the card sits at (300,200)..(600,500).
    // A press at (100, 100) lands on the scrim alone.
    fixture.press_at(100.0, 100.0);

    assert_eq!(
        fixture.cancels(),
        [1],
        "the scrim press sent the cancel intent for the dialog's request id"
    );
    assert!(
        fixture.commits().is_empty(),
        "the scrim press sent no commit intent"
    );
}

/// Contract (design D5): a press inside the card keeps the dialog open — the
/// card stops the press, so no cancel intent reaches the core.
#[test]
fn a_press_inside_the_card_keeps_the_dialog_open() {
    let mut fixture = Fixture::for_file();

    fixture.press_on("[data-dialog-card]");

    assert!(
        fixture.cancels().is_empty(),
        "the card press sent no cancel intent"
    );
    assert!(
        fixture.commits().is_empty(),
        "the card press sent no commit intent"
    );
}

/// Contract (design D5): a press in the field keeps the dialog open — the
/// field sits inside the card, whose stop keeps the press from the window
/// root's outside press.
#[test]
fn a_press_in_the_field_keeps_the_dialog_open() {
    let mut fixture = Fixture::for_file();

    fixture.press_on("[data-field-input]");

    assert!(
        fixture.cancels().is_empty(),
        "the field press sent no cancel intent"
    );
}

/// Contract (design D5): the Rename button emits the commit intent with the
/// field's draft and the dialog's request id.
#[test]
fn the_rename_button_emits_the_commit_intent() {
    let mut fixture = Fixture::for_file();

    fixture.press_on("[data-rename-commit]");

    assert_eq!(
        fixture.commits(),
        [(1, "track".to_owned())],
        "the Rename button sent the commit intent with the draft and request id"
    );
    assert!(
        fixture.cancels().is_empty(),
        "the Rename button sent no cancel intent"
    );
}

/// Contract (design D5): the Cancel button emits the cancel intent with the
/// dialog's request id.
#[test]
fn the_cancel_button_emits_the_cancel_intent() {
    let mut fixture = Fixture::for_file();

    fixture.press_on("[data-rename-cancel]");

    assert_eq!(
        fixture.cancels(),
        [1],
        "the Cancel button sent the cancel intent for the dialog's request id"
    );
    assert!(
        fixture.commits().is_empty(),
        "the Cancel button sent no commit intent"
    );
}

/// Contract (design D5): the buttons paint in the dialog's button chrome, the
/// affirmative Rename and the cancel Cancel.
#[test]
fn the_buttons_paint_in_the_dialog_chrome() {
    let fixture = Fixture::for_file();

    assert_eq!(
        fixture
            .attr_of("[data-rename-commit]", "data-dialog-tone")
            .as_deref(),
        Some("affirmative"),
        "the Rename button paints the affirmative tone"
    );
    assert_eq!(
        fixture
            .attr_of("[data-rename-cancel]", "data-dialog-tone")
            .as_deref(),
        Some("cancel"),
        "the Cancel button paints the cancel tone"
    );
    assert_eq!(
        fixture.text_of("[data-rename-commit] [data-dialog-label]"),
        "Rename",
        "the affirmative button reads Rename"
    );
    assert_eq!(
        fixture.text_of("[data-rename-cancel] [data-dialog-label]"),
        "Cancel",
        "the cancel button reads Cancel"
    );
}

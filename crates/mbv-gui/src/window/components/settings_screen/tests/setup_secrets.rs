//! A Service setup form's secret field (change `unify-service-setup-lifecycle`,
//! design D6): a saved credential paints as an empty field with the
//! saved-credential hint, and the field's show/hide control flips the input's
//! `type`. Each test builds the screen over a carried frame and reads the tree
//! Blitz holds; no window opens, and nothing reaches the core.

use blitz_dom::Document as _;

use crate::bridge::frame::settings::services::{GuiSettingsSetup, SavedSetup};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsSection};
use crate::window::arrangement::GuiArrangement;
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::SetupCard;

use super::services::{ancestor_with, field_name_in, marked_fields};
use super::{Fixture, built, emby_frame};

/// The `attr` the input of the field named `name` paints.
fn field_attr(fixture: &Fixture, name: &str, attr: &str) -> String {
    let dom = fixture.doc.inner();
    let inputs = dom
        .query_selector_all(&format!("[data-settings-field=\"{name}\"]"))
        .expect("the selector is valid");
    assert_eq!(inputs.len(), 1, "the page paints the field once");
    dom.get_node(inputs[0])
        .and_then(|node| node.attr(attr.into()))
        .map(str::to_owned)
        .unwrap_or_default()
}

/// The painted value of the one input named `name`.
fn field_value(fixture: &Fixture, name: &str) -> String {
    field_attr(fixture, name, "value")
}

/// The `data-settings-field` name of the field the node `id` paints inside.
fn field_name_at(dom: &blitz_dom::BaseDocument, id: blitz_dom::NodeId) -> Option<String> {
    ancestor_with(dom, id, "data-field").and_then(|frame| field_name_in(dom, frame))
}

/// The hint the field named `name` paints, where it paints one.
fn field_hint(fixture: &Fixture, name: &str) -> Option<String> {
    let dom = fixture.doc.inner();
    dom.query_selector_all("[data-field-placeholder]")
        .expect("the selector is valid")
        .into_iter()
        .find(|&node| field_name_at(&dom, node).as_deref() == Some(name))
        .and_then(|node| dom.get_node(node))
        .map(blitz_dom::Node::text_content)
}

/// Press the control the entry `id` names, as a press on it does, and let the
/// paint land.
fn press(fixture: &mut Fixture, content: &GuiSettingsContent, id: &str) {
    let state = fixture.state.clone();
    let content = content.clone();
    let id = id.to_owned();
    fixture.doc.vdom.in_runtime(move || {
        state.press_settings_entry(&settings_entries(&content, &[], None), &id, &content);
    });
    fixture.poll_until_idle();
}

/// Contract (spec `gui-settings-screen` *A saved password paints an empty
/// field*, change `unify-service-setup-lifecycle` design D6): the credential
/// field over a saved credential paints no value and says that the empty field
/// keeps the credential, while the same field over a changed connection paints
/// no value and its label's own hint, so nothing claims a credential it would
/// not keep.
#[test]
fn a_saved_credential_paints_an_empty_field_with_its_hint() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = emby_frame(GuiSettingsSetup {
        saved_setup: SavedSetup::WithCredential,
        committed_server_url: "https://emby.example".to_owned(),
        committed_username: "ada".to_owned(),
        ..GuiSettingsSetup::default()
    });
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let state = fixture.state.clone();

    assert_eq!(
        field_value(&fixture, "password"),
        "",
        "a saved credential paints no value"
    );
    assert_eq!(
        field_hint(&fixture, "password").as_deref(),
        Some("Saved – leave empty to keep"),
        "the field says that an empty field keeps the saved credential"
    );
    assert_eq!(
        marked_fields(&fixture, "data-field-saved"),
        ["password"],
        "the settings look shows the hint over the field a credential covers, \
         which its label alone would hide"
    );

    fixture.doc.vdom.in_runtime(move || {
        state.edit_setup_field(
            SetupCard::Emby,
            "serverUrl",
            None,
            "https://emby.example:8920".to_owned(),
        );
    });
    fixture.poll_until_idle();

    assert_eq!(
        field_value(&fixture, "password"),
        "",
        "a changed connection paints no value either"
    );
    assert_eq!(
        field_hint(&fixture, "password").as_deref(),
        Some("Password"),
        "the changed connection paints the label's hint, not the saved-credential one"
    );
    assert_eq!(
        marked_fields(&fixture, "data-field-saved"),
        Vec::<String>::new(),
        "the changed connection shows no saved-credential hint"
    );
}

/// Contract (spec `gui-settings-screen` *Each password or API-key field has a
/// show control*, change `unify-service-setup-lifecycle` design D6): the secret
/// field starts hidden, and activating its show/hide control's entry paints the
/// typed text, while a second activation masks it again.
#[test]
fn the_show_control_flips_the_input_type() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = emby_frame(GuiSettingsSetup::default());
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let reveal = entry_id::service_reveal(SetupCard::Emby, "password");

    assert_eq!(
        field_attr(&fixture, "password", "type"),
        "password",
        "the field starts hidden"
    );
    press(&mut fixture, &carried.content, &reveal);
    assert_eq!(
        field_attr(&fixture, "password", "type"),
        "text",
        "the control shows the typed text"
    );
    press(&mut fixture, &carried.content, &reveal);
    assert_eq!(
        field_attr(&fixture, "password", "type"),
        "password",
        "the control masks the typed text again"
    );
}

/// Contract (spec `gui-settings-screen` *The field returns to hidden when the
/// form shows the saved values again*, change `unify-service-setup-lifecycle`
/// design D6, D4): a fill drops the shown fact, so the field that a save refills
/// masks its text again even though the user had shown it.
#[test]
fn a_fill_masks_the_shown_field_again() {
    let mut fixture = built(GuiSettingsSection::ServiceEmby, GuiArrangement::Wide);
    let carried = emby_frame(GuiSettingsSetup::default());
    fixture.set_frame(carried.clone());
    fixture.sync_frame(&carried);
    let reveal = entry_id::service_reveal(SetupCard::Emby, "password");
    press(&mut fixture, &carried.content, &reveal);
    assert_eq!(
        field_attr(&fixture, "password", "type"),
        "text",
        "the control shows the typed text"
    );

    let saved = emby_frame(GuiSettingsSetup {
        saved: 1,
        ..GuiSettingsSetup::default()
    });
    fixture.set_frame(saved.clone());
    fixture.sync_frame(&saved);

    assert_eq!(
        field_attr(&fixture, "password", "type"),
        "password",
        "the fill puts the field back to hidden"
    );
}

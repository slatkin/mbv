//! The Filesystem Service page's core half (change `add-filesystem-service`,
//! task 7.5): the page a disabled Filesystem paints. The page carries no
//! connection form, so the contract is its folder list's controls: a disabled
//! Service offers no Add, no Remove, and no layout pick, and its Enable row
//! stays the one stop that turns it back on.

use super::*;
use crate::bridge::frame::settings::services::GuiServiceEntry;
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame};
use crate::window::settings::entries::{SettingsEntry, entry_id, settings_entries};

/// The page a Filesystem test opens.
fn filesystem_core() -> crate::gui_core::GuiCore {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());
    core.open_gui_settings_at(GuiSettingsSection::ServiceFilesystem);
    core
}

/// The shown page's content, `None` while no Filesystem page shows.
fn page(core: &crate::gui_core::GuiCore) -> Option<GuiSettingsContent> {
    let frame = GuiSettingsFrame::build(core)?;
    match frame.content {
        content @ GuiSettingsContent::ServiceFilesystem { .. } => Some(content),
        _ => None,
    }
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's settings*, scenario *Disabled Filesystem page*): a disabled
/// Filesystem paints its page inactive — the folder list and the Library
/// layout change nothing because the page offers no Add, no Remove, and no
/// pick, and its Enable row stays a stop.
#[test]
fn a_disabled_filesystem_page_offers_no_add() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = filesystem_core();
    core.apply_gui_settings_command(GuiSettingsCommand::SetServiceEnabled {
        service: mbv_config::Service::Filesystem,
        enabled: false,
    });

    let content = page(&core).expect("the Filesystem page shows");
    let GuiSettingsContent::ServiceFilesystem { enabled, .. } = &content else {
        panic!("the Filesystem page shows");
    };
    assert!(!enabled, "the page paints inactive");

    let entries = settings_entries(&content, &[], None, None);
    assert_eq!(
        entries
            .iter()
            .map(crate::window::settings::state::entry_id_string)
            .collect::<Vec<_>>(),
        vec![entry_id::service_toggle(GuiServiceEntry::Filesystem)],
        "a disabled page offers no Add, no Remove, and no pick, and keeps its Enable row"
    );
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry, SettingsEntry::ServiceToggle { .. })),
        "the Enable row stays a stop"
    );
}

//! Public-API tests of the Settings screen's Service projections (change
//! `per-source-settings-pages`, design D5): each Service's facts carry its
//! `[services]` enabled flag, and a disabled Service carries the `Disabled`
//! state label its page paints.

use mbv_config::{Service, TestStateDirGuard};
use mbv_gui::gui_core::GuiCore;
use mbv_ui_model::settings::ServiceEntry;

/// Contract: the Service projection answers one row per Service with the
/// `[services]` flag, and a disabled Service reports `Disabled` rather than
/// its configured state.
#[test]
fn the_service_facts_carry_the_enabled_flag_and_the_disabled_label() {
    let _guard = TestStateDirGuard::new();
    let mut app = mbv_client_core::stub_app_with_queue(0);
    app.set_service_enabled(Service::Emby, false);
    let core = GuiCore::new(app);

    let emby = core.gui_settings_service(ServiceEntry::Emby);
    assert!(!emby.enabled);
    assert_eq!(emby.state, "Disabled");
    let audiobookshelf = core.gui_settings_service(ServiceEntry::Audiobookshelf);
    assert!(audiobookshelf.enabled);
}

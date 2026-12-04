//! Public-API tests of the Settings screen's Service projections (change
//! `per-source-settings-pages`, design D5): each Service row carries its
//! `[services]` enabled flag, and a disabled Service carries the `Disabled`
//! state label the overview paints.

use mbv_config::{Service, TestStateDirGuard};
use mbv_gui::gui_core::GuiCore;
use mbv_ui_model::settings::ServiceEntry;

/// Contract: the Services projection answers one row per Service with the
/// `[services]` flag, and a disabled Service reports `Disabled` rather than
/// its configured state.
#[test]
fn the_service_rows_carry_the_enabled_flag_and_the_disabled_label() {
    let _guard = TestStateDirGuard::new();
    let mut app = mbv_client_core::stub_app_with_queue(0);
    app.set_service_enabled(Service::Emby, false);
    let core = GuiCore::new(app);

    let services = core.gui_settings_services();

    let emby = services
        .services
        .iter()
        .find(|row| row.entry == ServiceEntry::Emby)
        .expect("the projection carries the Emby row");
    assert!(!emby.enabled);
    assert_eq!(emby.state, "Disabled");
    let audiobookshelf = services
        .services
        .iter()
        .find(|row| row.entry == ServiceEntry::Audiobookshelf)
        .expect("the projection carries the Audiobookshelf row");
    assert!(audiobookshelf.enabled);
}

//! Panel-row save contract: `set_panel_config` stores the window's accepted
//! candidate whole and arms the deferred save without a toast.

use super::*;
use crate::app::tests::make_app_stub;
use mbv_config::{PanelConfig, PanelSide};

/// A candidate layout whose every layout value differs from the default, so a
/// saved value is recognisable.
fn candidate() -> PanelConfig {
    PanelConfig {
        side: PanelSide::Right,
        width: 480,
        width_expanded: 1200,
        gutter_top: 4,
        gutter_bottom: -8,
        gutter_left: 2,
        gutter_right: 6,
        ..PanelConfig::default()
    }
}

/// The window's save (design D9 step 4): `set_panel_config` stores the whole
/// candidate and arms the deferred save, and flashes nothing because the
/// window owns its toasts.
#[test]
fn set_panel_config_saves_the_candidate_without_a_toast() {
    let mut app = make_app_stub();

    app.set_panel_config(SettingKey::PanelGutterTop, candidate());

    assert_eq!(app.config.lock().unwrap().panel, candidate());
    assert!(app.settings_save_at.is_some(), "the save is armed");
    assert!(app.newest_toast_text().is_empty(), "no toast is flashed");
}

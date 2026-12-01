//! The pinned Panel-setting interception (`gui-pin-window` design D9). While
//! the window is pinned, a Side, Reserve space, gutter, or Accent step passes
//! through here before the core saves it. The helper computes the candidate
//! `[panel]` value, applies the host call that step needs, and reports what
//! the caller sends next. It holds no `SettingsState` and shows no toast.

use mbv_config::PanelConfig;
use mbv_ui_model::settings::{
    SettingKey, accent_color_outside_cycle, changed_panel_config, is_panel_accent_row,
};

use super::host::{PanelError, PanelHost};
use super::size_effect::PinnedSizeSettings;
use super::state::{PinnedView, pinned_reserve};

/// What a pinned Panel step becomes. Each variant maps to one later send:
/// `Accepted` and `AccentDeferred` save the candidate, and `AccentDeferred`
/// also flashes the next-pin toast. `Refused` saves nothing and carries the
/// host's reason text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelSettingOutcome {
    /// The host accepted the step, or the step needs no host call. The
    /// candidate is saved.
    Accepted(PanelConfig),
    /// An Accent step. The candidate is saved; the change applies on the next
    /// pin, so no host call was made.
    AccentDeferred(PanelConfig),
    /// The host refused the step. Nothing is saved.
    Refused { reason: String },
}

/// Applies one Panel step to a pinned window (design D9, steps 1 to 3).
///
/// `key` and `delta` are the step the user took, `config` is the projected
/// `[panel]` value, and `view` is the pinned view the step happens in. Returns
/// `None` for keys that are not GUI Panel rows: the two width rows and every
/// non-Panel row. The caller passes the host it holds, so a refusal never
/// marks the candidate accepted.
#[must_use]
pub fn pinned_panel_setting(
    key: SettingKey,
    config: &PanelConfig,
    delta: i32,
    view: PinnedView,
    host: &dyn PanelHost,
) -> Option<PanelSettingOutcome> {
    if matches!(key, SettingKey::PanelWidth | SettingKey::PanelWidthExpanded) {
        return None;
    }
    let accent_custom = accent_color_outside_cycle(config.accent_color);
    let candidate = changed_panel_config(key, config.clone(), delta, accent_custom)?;
    if is_panel_accent_row(key) {
        return Some(PanelSettingOutcome::AccentDeferred(candidate));
    }
    Some(match host_control(key, &candidate, view, host) {
        Ok(()) => PanelSettingOutcome::Accepted(candidate),
        Err(error) => PanelSettingOutcome::Refused {
            reason: error.reason().to_owned(),
        },
    })
}

/// The host call a step needs (design D9, step 3). A Reserve space step in the
/// Full view makes no call: the reserve applies at the next Queue view.
fn host_control(
    key: SettingKey,
    candidate: &PanelConfig,
    view: PinnedView,
    host: &dyn PanelHost,
) -> Result<(), PanelError> {
    let settings = PinnedSizeSettings::from_panel(candidate);
    match key {
        SettingKey::PanelSide => host.set_edge(settings.edge),
        SettingKey::PanelGutterTop
        | SettingKey::PanelGutterBottom
        | SettingKey::PanelGutterLeft
        | SettingKey::PanelGutterRight => host.set_gutters(settings.gutters),
        SettingKey::PanelReserve => match view {
            PinnedView::Queue => host.set_reserve(pinned_reserve(view, candidate.reserve)),
            PinnedView::Full => Ok(()),
        },
        _ => Ok(()),
    }
}

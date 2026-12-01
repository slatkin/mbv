//! The pinned Panel-step contracts (`gui-pin-window` design D9, row 7.3): a
//! Reserve step on a pinned Queue view saves through `panelSet` when the host
//! accepts, and a refusal sends only the host's reason to the core.

use std::rc::Rc;

use dioxus_native::prelude::WritableExt;
use mbv_config::PanelConfig;
use mbv_ui_model::settings::SettingKey;

use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsSection};
use crate::core_thread::CoreInput;
use crate::gui_core::{GuiPinCommand, GuiSettingsCommand};
use crate::window::pin::host::{
    Edge, Gutters, PanelError, PanelHost, PanelOptions, PinAvailability, Reserve,
};
use crate::window::pin::state::PinnedView;
use crate::window::settings::state::{SettingsPane, SettingsState};

use super::{Facts, PinnedFixture, frame, press, run_pinned, settings_commands, toggle_row};

/// A panel host whose every control answers with one fixed outcome: `None`
/// accepts, `Some(reason)` refuses with that reason.
struct FixedHost(Option<&'static str>);

impl FixedHost {
    fn answer(&self) -> Result<(), PanelError> {
        self.0.map_or(Ok(()), |reason| Err(PanelError::new(reason)))
    }
}

impl PanelHost for FixedHost {
    fn open_panel(&self, _options: &PanelOptions) -> Result<(), PanelError> {
        self.answer()
    }

    fn toggle(&self) -> Result<(), PanelError> {
        Ok(())
    }

    fn release_panel(&self) -> Result<(), PanelError> {
        self.answer()
    }

    fn set_size(
        &self,
        _px: u32,
        _reserve: Reserve,
        _tween_ms: Option<u32>,
    ) -> Result<(), PanelError> {
        self.answer()
    }

    fn set_edge(&self, _edge: Edge) -> Result<(), PanelError> {
        self.answer()
    }

    fn set_gutters(&self, _gutters: Gutters) -> Result<(), PanelError> {
        self.answer()
    }

    fn set_reserve(&self, _reserve: Reserve) -> Result<(), PanelError> {
        self.answer()
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        None
    }
}

/// A pinned Queue view whose `[panel]` reserve is on, over a host that
/// answers `answer`.
fn pinned_queue(answer: Option<&'static str>) -> PinnedFixture {
    PinnedFixture {
        view: PinnedView::Queue,
        panel: PanelConfig {
            reserve: true,
            ..PanelConfig::default()
        },
        host: Rc::new(PinAvailability::Available(Box::new(FixedHost(answer)))),
    }
}

/// The Panel section with its one Reserve toggle, the cursor on it.
fn reserve_frame() -> crate::bridge::frame::settings::GuiSettingsFrame {
    frame(
        GuiSettingsSection::Queue,
        &[GuiSettingsSection::Queue],
        GuiSettingsContent::Rows {
            rows: vec![toggle_row("panelReserve", "Reserve", true)],
        },
    )
}

/// Put the keyboard on the first content entry, as the rows contracts do.
fn cursor_on_first_entry(state: &SettingsState) {
    let mut ui = state.ui;
    ui.with_mut(|ui| {
        ui.pane = SettingsPane::Content;
        ui.content_cursor = 0;
        ui.section = Some(GuiSettingsSection::Queue);
    });
}

/// Space on the Reserve toggle, the pinned Panel step under test.
fn space_on_reserve(state: &SettingsState, facts: &Facts) {
    cursor_on_first_entry(state);
    press(state, facts, "space", " ", &reserve_frame());
}

/// Contract (design D9, step 4): a pinned Panel step the host accepts saves
/// its candidate through `panelSet`, and sends no `panelStep`.
#[test]
fn a_pinned_panel_step_saves_through_panel_set_when_the_host_accepts() {
    let (_facts, rx) = run_pinned(pinned_queue(None), space_on_reserve);
    assert_eq!(
        settings_commands(&rx),
        vec![GuiSettingsCommand::PanelSet {
            setting: SettingKey::from_name("panelReserve").expect("a declared setting"),
            config: PanelConfig {
                reserve: false,
                ..PanelConfig::default()
            },
        }],
    );
}

/// Contract (design D9, step 3): a refused pinned Panel step sends only the
/// host's reason, as a refusal command: no candidate is saved and no
/// `panelStep` is sent.
#[test]
fn a_refused_pinned_panel_step_sends_only_the_refusal() {
    let (_facts, rx) = run_pinned(
        pinned_queue(Some("the panel host refused")),
        space_on_reserve,
    );
    let inputs: Vec<CoreInput> = rx.try_iter().collect();
    let refusals: Vec<GuiPinCommand> = inputs
        .iter()
        .filter_map(|input| match input {
            CoreInput::Pin(command) => Some(command.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        refusals,
        vec![GuiPinCommand::Refused {
            reason: "the panel host refused".to_owned(),
        }],
    );
    assert_eq!(inputs.len(), refusals.len());
}

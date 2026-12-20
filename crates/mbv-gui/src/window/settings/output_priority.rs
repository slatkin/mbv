//! The Output priority card's window-local key acts (the spec's *The card ranks,
//! reorders, and removes devices by pointer and key*): what Enter, Alt+K, and
//! Alt+J send over the card row the content cursor rests on.
//!
//! These keys are not rebindable — no keybind action carries them — and they
//! read the ranking the shown frame paints, not a copy of it: the position an
//! act carries is the rank a move lands on, and every act names the row's
//! device. A move changes the row's place, so its index in the entry list
//! changes too: the act leaves the row's entry id as the cursor's follow, and
//! the next frame lands the cursor on that id, so the cursor keeps the device
//! rather than the index.

use dioxus_native::prelude::*;
use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard};

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::settings::GuiSettingsCommand;

use super::state::{PendingCursor, SettingsState};

impl SettingsState {
    /// Enter on a card row: a device no entry ranks is ranked last, and a
    /// ranked device leaves the ranking. The cursor follows the device.
    pub fn activate_output_priority_row(
        &self,
        id: &str,
        device: &OutputDeviceId,
        content: &GuiSettingsContent,
    ) {
        let Some(card) = card(content) else {
            return;
        };
        self.send_output_priority_act(id, card, Some(enter_act(card, device)));
    }

    /// Alt+K (`step` -1) or Alt+J (`step` 1) on a card row: the row moves
    /// one place, and the cursor follows the device.
    pub fn step_output_priority_row(
        &self,
        id: &str,
        device: &OutputDeviceId,
        content: &GuiSettingsContent,
        step: isize,
    ) {
        let Some(card) = card(content) else {
            return;
        };
        self.send_output_priority_act(id, card, step_act(card, device, step));
    }

    /// Send one card act, and keep the cursor on the row's device while the act
    /// holds no place: the frame it brings reorders the card, so the cursor
    /// follows the row's own entry id. An act that changes nothing leaves
    /// the cursor where it is and sends nothing.
    ///
    /// While an act waits for its frame the card shows the ranking that act was
    /// sent over, so a second press would name the same position again: the
    /// waiting follow takes no second act.
    fn send_output_priority_act(
        &self,
        id: &str,
        card: &OutputPriorityCard,
        act: Option<GuiSettingsCommand>,
    ) {
        if self.ui.peek().pending_cursor.is_some() {
            return;
        }
        let Some(act) = act else {
            return;
        };
        self.link.settings(act);
        let pending = PendingCursor::new(id, card);
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.pending_cursor = Some(pending));
    }
}

/// The card the shown section paints, `None` while another section shows.
#[must_use]
pub(super) fn card(content: &GuiSettingsContent) -> Option<&OutputPriorityCard> {
    match content {
        GuiSettingsContent::Playback {
            output_priority, ..
        } => Some(output_priority),
        _ => None,
    }
}

/// The act Enter sends over the row of `device`: a ranked device
/// leaves the ranking, and a device no entry ranks is ranked last — past the end
/// of the ranked group, the one position that is last whatever the group holds.
#[must_use]
fn enter_act(card: &OutputPriorityCard, device: &OutputDeviceId) -> GuiSettingsCommand {
    match ranked_index(card, device) {
        Some(_) => GuiSettingsCommand::RemoveOutputDevice {
            device: device.clone(),
        },
        None => GuiSettingsCommand::RankOutputDevice {
            device: device.clone(),
            position: card.ranked.len(),
        },
    }
}

/// The act Alt+K (`step` -1) or Alt+J (`step` 1) sends over the row of
/// `device`. A ranked device moves one place, and past the group's end it
/// leaves the ranking. The first not-ranked row is ranked last on a step up; the
/// not-ranked group keeps no order of its own, so every other row stays.
#[must_use]
fn step_act(
    card: &OutputPriorityCard,
    device: &OutputDeviceId,
    step: isize,
) -> Option<GuiSettingsCommand> {
    if let Some(own) = ranked_index(card, device) {
        let target = own.saturating_add_signed(step);
        if target == own {
            return None;
        }
        if target >= card.ranked.len() {
            return Some(GuiSettingsCommand::RemoveOutputDevice {
                device: device.clone(),
            });
        }
        return Some(GuiSettingsCommand::MoveOutputDevice {
            device: device.clone(),
            position: target,
        });
    }
    let first = card
        .not_ranked
        .first()
        .is_some_and(|row| &row.device == device);
    (step < 0 && first).then(|| GuiSettingsCommand::RankOutputDevice {
        device: device.clone(),
        position: card.ranked.len(),
    })
}

/// The index of `device` in the ranked group, `None` while no saved entry ranks
/// it.
#[must_use]
fn ranked_index(card: &OutputPriorityCard, device: &OutputDeviceId) -> Option<usize> {
    card.ranked.iter().position(|row| &row.device == device)
}

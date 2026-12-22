//! The pinned window's navigation-rail pins (change
//! `add-miniview-navigation-rail` design D5): the sections the user pinned, in
//! the order the rail paints them.
//!
//! A pin is the Queue, the Playlists screen, or a destination's stable identity
//! ([`GuiRailPin`]) — never a tab or a library position — so a pin the launched
//! catalog does not present stays in the store and paints nothing. The store
//! holds no resolution: the Library section resolves the pins the catalog does
//! present, and the window paints the frame's list.
//!
//! The launch restore runs more than once, because the catalog lands after the
//! first one, so it installs a saved pin only while the session has not changed
//! the pins: an unpin the user made between the two restores stays unpinned,
//! and an emptied list counts as a change.

use mbv_config::GuiRailPin;

/// The pinned window's navigation-rail pins, in rail order: the order the user
/// pinned them, so an unpinned section that is pinned again goes to the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GuiRailPins {
    /// The pinned sections, in the order the user pinned them.
    entries: Vec<GuiRailPin>,
    /// Whether the session changed the pins, so a launch restore installs them
    /// only until the first one: the user's own pin and unpin win over the
    /// saved file, including an emptied list.
    session_changed: bool,
}

impl GuiRailPins {
    /// The pinned sections, in rail order: what the launch file saves.
    #[must_use]
    pub(crate) fn saved(&self) -> &[GuiRailPin] {
        &self.entries
    }

    /// Pin `pin`, or unpin it when it is already pinned (spec
    /// `gui-navigation-rail`, "The user pins sections"): an absent pin appends,
    /// so the rail shows the pins in the order the user made them, and a
    /// present one leaves, so its section shows among the unpinned ones again.
    pub(crate) fn toggle(&mut self, pin: GuiRailPin) {
        match self.entries.iter().position(|pinned| pinned == &pin) {
            Some(index) => {
                self.entries.remove(index);
            }
            None => self.entries.push(pin),
        }
        self.session_changed = true;
    }

    /// Install the saved pins in their order unless the session already changed
    /// them (spec `gui-navigation-rail`, "Pins persist"; design D5): the launch
    /// restore, where the user's own pin and unpin win, and where a pin of a
    /// library this session does not present stays for the next save.
    pub(crate) fn seed(&mut self, saved: &[GuiRailPin]) {
        if self.session_changed {
            return;
        }
        self.entries = saved.to_vec();
    }

    /// Drop every pin (spec `gui-navigation-rail`, "Pins persist": Reset UI
    /// State removes the pins).
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.session_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::GuiRailPins;
    use crate::gui_core::GuiCore;
    use mbv_client_core::make_app_stub;
    use mbv_config::{GuiRailPin, TabIdentity};

    /// The destination pin every test toggles: one presented tab's stable
    /// identity.
    fn feeds() -> GuiRailPin {
        GuiRailPin::Destination {
            destination: TabIdentity::Feeds,
        }
    }

    /// Contract (spec `gui-navigation-rail`, "The user pins sections"): a right
    /// press on a section that is not pinned appends it, so the rail shows the
    /// pins in the order the user made them.
    #[test]
    fn a_pin_that_is_absent_appends() {
        let mut pins = GuiRailPins::default();

        pins.toggle(GuiRailPin::Queue);
        pins.toggle(feeds());

        assert_eq!(pins.entries, vec![GuiRailPin::Queue, feeds()]);
    }

    /// Contract (spec `gui-navigation-rail`, "The user pins sections"): a right
    /// press on a pinned section unpins it and leaves the pins after it in
    /// their order.
    #[test]
    fn a_pin_that_is_present_is_removed() {
        let mut pins = GuiRailPins::default();
        pins.toggle(GuiRailPin::Queue);
        pins.toggle(feeds());
        pins.toggle(GuiRailPin::Playlists);

        pins.toggle(feeds());

        assert_eq!(pins.entries, vec![GuiRailPin::Queue, GuiRailPin::Playlists]);
    }

    /// Contract (spec `gui-navigation-rail`, "Pins persist"): Reset UI State
    /// empties the store, so the rail shows no pin after the reset.
    #[test]
    fn the_ui_state_reset_clears_the_pins() {
        let mut core = GuiCore::new(make_app_stub());
        core.gui.rail_pins.toggle(GuiRailPin::Queue);

        core.reset_gui_ui_state();

        assert_eq!(core.gui.rail_pins.saved(), [], "no pin is left");
    }
}

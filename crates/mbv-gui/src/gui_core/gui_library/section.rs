//! The Library's one section and its neutral act resolution (design D6 and D7
//! of `gui-component-architecture`, design D1 of `library-summary-panel`): the
//! core mints the shown destination's list, Hero, and summary panel frames and
//! the top bar's tabs, and it resolves every list, Hero, and summary act back
//! into the command the destination runs today, or the panel state it holds.
//!
//! This module is the one place that names the presented destinations: the
//! window paints what the section carries and never reads a destination, so
//! the difference between destinations lives here and in each destination's
//! own projection module.

use crate::bridge::frame::library::{GuiLibraryPinFrame, GuiLibrarySection, GuiLibraryTabFrame};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiSummaryAct};
use mbv_config::GuiRailPin;

use super::launch::destinations::destination_identity;
use super::neutral_common::window_choice;
use super::{
    GuiDestinationKind, GuiLibraryCommand, GuiLibraryTab, audiobooks_projection, emby_projection,
    feeds_projection, home, music, opds_projection, podcasts_projection, shows_projection,
};
use crate::gui_core::GuiCore;

impl GuiCore {
    /// The Library section the window paints (design D6): the active
    /// destination's list and Hero frames and the presented destination tabs.
    /// `None` while no presented destination is active, which the batch carries
    /// as the section's `null`.
    ///
    /// The destination's own load pass runs first, so the section the window
    /// receives is the content the destination started this tick.
    #[must_use]
    pub fn gui_library_section(&mut self) -> Option<GuiLibrarySection> {
        let destination = self.ensure_gui_active_destination()?;
        let tabs = self.gui_library_tabs();
        let label = tabs
            .tabs
            .iter()
            .find(|tab| Some(tab.position) == tabs.current)
            .map(|tab| tab.label.clone());
        let rail_pins = self.rail_pin_frames(&tabs.tabs);
        let mut frames = self.destination_section(destination, label.as_deref());
        frames.list.reveal = self.active_list_reveal(destination);
        Some(GuiLibrarySection {
            tabs: tabs
                .tabs
                .into_iter()
                .map(GuiLibraryTabFrame::from)
                .collect(),
            current_tab: tabs.current,
            home_active: destination == GuiDestinationKind::Home,
            reveal_panel: self.gui.find_panel_reveal,
            searchable_services: self.app.searchable_services(),
            search_reset_epoch: self.gui.search_reset_epoch,
            find_clear_filter_id: self.gui.find_clear_filter_id,
            list: frames.list,
            hero: frames.hero,
            summary: frames.summary,
            opds: frames.opds,
            rail_pins,
        })
    }

    /// The rail's pinned sections the frame carries (design D5 of
    /// `add-miniview-navigation-rail`): the store's pins in pin order, each
    /// destination pin resolved to the presented tab it names. A pin that
    /// resolves to no presented destination is left out of the frame and stays
    /// in the store, as a saved sort does.
    fn rail_pin_frames(&self, tabs: &[GuiLibraryTab]) -> Vec<GuiLibraryPinFrame> {
        self.gui
            .rail_pins
            .saved()
            .iter()
            .filter_map(|pin| Self::rail_pin_frame(pin, tabs))
            .collect()
    }

    /// One saved pin's entry, `None` while its destination is not presented: the
    /// one read that turns a saved pin's stable identity into the tab the rail
    /// opens. The tab the section carries holds the identity the pin is keyed
    /// by, so the two resolve against one value.
    fn rail_pin_frame(pin: &GuiRailPin, tabs: &[GuiLibraryTab]) -> Option<GuiLibraryPinFrame> {
        let position = match pin {
            GuiRailPin::Queue | GuiRailPin::Playlists => None,
            GuiRailPin::Destination { destination } => Some(
                tabs.iter()
                    .find(|tab| tab.identity == *destination)?
                    .position,
            ),
        };
        Some(GuiLibraryPinFrame {
            pin: pin.clone(),
            position,
        })
    }

    /// The active destination's frames (design D6): the destination's own
    /// projection mints them, so no frame type names a destination. The
    /// destination's one pick is placed on the list frame here, so every entry
    /// that mints a section hands the window the same fact (design D7 of
    /// `library-summary-panel`): the summary panel's pick while the panel paints
    /// it, and the list's own otherwise. The window fills that key and paints no
    /// row of a panel card's, so the clicked surface is the one that highlights,
    /// and the Hero's item reads this one field.
    fn destination_section(
        &mut self,
        destination: GuiDestinationKind,
        label: Option<&str>,
    ) -> GuiLibrarySection {
        let mut frames = match destination {
            GuiDestinationKind::Home => home::neutral::section(self),
            GuiDestinationKind::Music { dest } => music::neutral::section(self, dest, label),
            GuiDestinationKind::Shows { lib_idx } => {
                shows_projection::neutral::section(self, lib_idx, label)
            }
            GuiDestinationKind::Library { lib_idx } => {
                emby_projection::neutral::section(self, lib_idx, label)
            }
            GuiDestinationKind::Audiobooks { lib_idx } => {
                audiobooks_projection::neutral::section(self, lib_idx, label)
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                podcasts_projection::neutral::section(self, lib_idx, label)
            }
            GuiDestinationKind::Books => opds_projection::section(self),
            GuiDestinationKind::Feeds => feeds_projection::neutral::section(self),
        };
        frames.list.selected = frames
            .summary
            .as_ref()
            .and_then(|summary| summary.selected.clone())
            .or(frames.list.selected);
        frames
    }

    /// The command one neutral list act runs for the active destination
    /// (design D7): the destination's own resolver maps the act, keyed by the
    /// row's stable identity, to the command the window's press, key, hover,
    /// and header paths send today. A row the active destination no longer
    /// carries resolves to nothing.
    pub(crate) fn resolve_library_list(&mut self, act: &GuiListAct) -> Option<GuiLibraryCommand> {
        let destination = self.ensure_gui_active_destination()?;
        match destination {
            GuiDestinationKind::Home => home::resolve::resolve(self, act),
            GuiDestinationKind::Music { dest } => music::resolve::resolve(self, dest, act),
            GuiDestinationKind::Shows { lib_idx } => {
                shows_projection::resolve::resolve(self, lib_idx, act)
            }
            GuiDestinationKind::Library { lib_idx } => {
                emby_projection::resolve::resolve(self, lib_idx, act)
            }
            GuiDestinationKind::Audiobooks { lib_idx } => {
                audiobooks_projection::resolve::resolve(self, lib_idx, act)
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                podcasts_projection::resolve::resolve(self, lib_idx, act)
            }
            GuiDestinationKind::Books => opds_projection::resolve(self, act),
            GuiDestinationKind::Feeds => feeds_projection::resolve::resolve(self, act),
        }
    }

    /// The command one neutral Hero act runs for the active destination
    /// (design D7): the destination's own resolver maps the action id, the
    /// favourite toggle, the menu entry, and the body acts.
    pub(crate) fn resolve_library_hero(&mut self, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
        let destination = self.ensure_gui_active_destination()?;
        match destination {
            GuiDestinationKind::Home => home::resolve::resolve_hero(self, act),
            GuiDestinationKind::Music { dest } => music::resolve::resolve_hero(self, dest, act),
            GuiDestinationKind::Shows { lib_idx } => {
                shows_projection::resolve::resolve_hero(self, lib_idx, act)
            }
            GuiDestinationKind::Library { lib_idx } => {
                emby_projection::resolve::resolve_hero(self, lib_idx, act)
            }
            GuiDestinationKind::Audiobooks { lib_idx } => {
                audiobooks_projection::resolve::resolve_hero(self, lib_idx, act)
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                podcasts_projection::resolve::resolve_hero(self, lib_idx, act)
            }
            // The Books destination paints no Hero yet (change
            // `add-opds-ebook-reader`, task 6.2b), so no Hero act resolves.
            GuiDestinationKind::Books => None,
            GuiDestinationKind::Feeds => feeds_projection::resolve::resolve_hero(self, act),
        }
    }

    /// Apply one neutral summary-panel act for the active destination (design
    /// D1 of `library-summary-panel`): the panel's tab, mode, Hide played, and
    /// rolling-window stores key by the destination's stable identity, so the
    /// act resolves the identity the launch surface resolves and writes that
    /// destination's own panel state.
    pub(crate) fn resolve_library_summary(&mut self, act: &GuiSummaryAct) {
        let Some(kind) = self.ensure_gui_active_destination() else {
            return;
        };
        let Some(destination) = destination_identity(&self.app, kind) else {
            return;
        };
        match act {
            GuiSummaryAct::SelectTab(tab) => self.gui.set_summary_tab(destination, *tab),
            GuiSummaryAct::SetMode(mode) => self.gui.set_summary_mode(destination, *mode),
            GuiSummaryAct::SetHidePlayed(hide_played) => {
                self.gui.set_summary_hide_played(destination, *hide_played);
            }
            // A key no window switch paints names no window, so it changes
            // nothing.
            GuiSummaryAct::SetWindow(key) => {
                if let Some(window) = window_choice(key.as_str()) {
                    self.gui.set_incoming_window(destination, window);
                }
            }
        }
    }
}

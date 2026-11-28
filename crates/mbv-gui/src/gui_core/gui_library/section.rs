//! The Library's one section and its neutral act resolution (design D6 and D7
//! of `gui-component-architecture`): the core mints the shown destination's
//! list and Hero frames, the top bar's tabs, and the Status bar's location,
//! and it resolves every list and Hero act back into the command the
//! destination runs today.
//!
//! This module is the one place that names the presented destinations: the
//! window paints what the section carries and never reads a destination, so
//! the difference between destinations lives here and in each destination's
//! own projection module.

use crate::bridge::frame::library::{GuiLibrarySection, GuiLibraryTabFrame};
use crate::bridge::intent::{GuiHeroAct, GuiListAct};

use super::{
    GuiCore, GuiDestinationKind, GuiLibraryCommand, audiobooks_projection, emby_projection,
    feeds_projection, home, music, podcasts_projection, shows_projection,
};

impl GuiCore {
    /// The Library section the window paints (design D6): the active
    /// destination's list and Hero frames, the presented destination tabs, and
    /// the Status bar's location segments. `None` while no presented
    /// destination is active, which the batch carries as the section's `null`.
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
        let frames = self.destination_section(destination, label.as_deref())?;
        Some(GuiLibrarySection {
            tabs: tabs
                .tabs
                .into_iter()
                .map(GuiLibraryTabFrame::from)
                .collect(),
            current_tab: tabs.current,
            home_active: destination == GuiDestinationKind::Home,
            list: frames.list,
            hero: frames.hero,
            location: frames.location,
        })
    }

    /// The active destination's frames (design D6): the destination's own
    /// projection mints them, so no frame type names a destination. `None`
    /// while the destination presents no list at all.
    fn destination_section(
        &mut self,
        destination: GuiDestinationKind,
        label: Option<&str>,
    ) -> Option<GuiLibrarySection> {
        match destination {
            GuiDestinationKind::Home => Some(home::neutral::section(self)),
            GuiDestinationKind::Music { lib_idx } => {
                Some(music::neutral::section(self, lib_idx, label))
            }
            GuiDestinationKind::Shows { lib_idx } => {
                shows_projection::neutral::section(self, lib_idx, label)
            }
            GuiDestinationKind::Library { lib_idx } => {
                emby_projection::neutral::section(self, lib_idx, label)
            }
            GuiDestinationKind::Audiobooks { lib_idx } => Some(
                audiobooks_projection::neutral::section(self, lib_idx, label),
            ),
            GuiDestinationKind::Podcasts { lib_idx } => {
                Some(podcasts_projection::neutral::section(self, lib_idx, label))
            }
            GuiDestinationKind::Feeds => Some(feeds_projection::neutral::section(self, label)),
        }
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
            GuiDestinationKind::Music { lib_idx } => music::resolve::resolve(self, lib_idx, act),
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
            GuiDestinationKind::Music { lib_idx } => {
                music::resolve::resolve_hero(self, lib_idx, act)
            }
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
            GuiDestinationKind::Feeds => feeds_projection::resolve::resolve_hero(self, act),
        }
    }
}

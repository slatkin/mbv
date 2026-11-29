//! The `playlists` command's wire form: the Playlists screen's window content
//! sends one semantic request, and the neutral [`crate::gui_core::GuiPlaylistsCommand`]
//! this module builds from it is what the Client core applies. Identities are
//! stable playlist and item ids, never row positions.
//!
//! Every row act, tree act, Hero act, and list-header act crosses as a
//! [`GuiListIntent`](crate::bridge::intent::GuiListIntent) instead, so this enum
//! holds only the acts that name no row: the screen's route, its close, and its
//! per-row reload.

/// One request from the Playlists screen's window content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiPlaylistsCommand {
    /// Open the screen, and close it while it shows (the top bar's route icon,
    /// which is the bar's control and not a list act).
    Toggle,
    /// Close the screen: a destination opens over it (the top bar's tab and
    /// Home presses), so no list paints the screen the press belongs to.
    Close,
    /// Reload the playlist `id` names: the Hero's Refresh control, whose row
    /// no neutral act carries.
    Refresh { id: Option<String> },
}

/// Translate the wire form into the neutral command.
#[must_use]
pub fn neutral(command: GuiPlaylistsCommand) -> crate::gui_core::GuiPlaylistsCommand {
    match command {
        GuiPlaylistsCommand::Toggle => crate::gui_core::GuiPlaylistsCommand::Toggle,
        GuiPlaylistsCommand::Close => crate::gui_core::GuiPlaylistsCommand::Close,
        GuiPlaylistsCommand::Refresh { id } => crate::gui_core::GuiPlaylistsCommand::Refresh { id },
    }
}

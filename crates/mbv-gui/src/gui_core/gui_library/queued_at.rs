//! The anchor a resolved enqueue is re-pointed at (`gui-native-drag-and-drop`
//! design D11): a Library List drop resolves the row's own Enqueue, exactly as
//! its hover control does, and then names the slot the drop painted. The
//! commands that carry an anchor are the ones that enqueue; every other
//! command answers `None`, because a command that replaces the queue or edits
//! a list has no insertion point to re-point.

use mbv_ui_msg::QueueInsertAt;

use super::command::{GuiLibraryCommand, GuiRowVerb};

impl GuiLibraryCommand {
    /// Re-point this command's enqueue at `at` (design D11): `Some` with the
    /// anchor replaced for the five commands that enqueue — `AddToQueue`,
    /// `AddArtistToQueue`, `EnqueueMusic`, and the `HomeRow` and `Row` acts
    /// whose verb is `Queue` — and `None` for every other command, so a drop
    /// that resolved to a play or a list edit resolves to nothing.
    #[must_use]
    pub fn queued_at(self, at: QueueInsertAt) -> Option<Self> {
        match self {
            GuiLibraryCommand::AddToQueue { item_id, .. } => {
                Some(GuiLibraryCommand::AddToQueue { item_id, at })
            }
            GuiLibraryCommand::AddArtistToQueue {
                dest, album_ids, ..
            } => Some(GuiLibraryCommand::AddArtistToQueue {
                dest,
                album_ids,
                at,
            }),
            GuiLibraryCommand::EnqueueMusic { dest, target, .. } => {
                Some(GuiLibraryCommand::EnqueueMusic { dest, target, at })
            }
            GuiLibraryCommand::HomeRow { verb, row } => match verb {
                GuiRowVerb::Queue(_) => Some(GuiLibraryCommand::HomeRow {
                    verb: GuiRowVerb::Queue(at),
                    row,
                }),
                GuiRowVerb::Select | GuiRowVerb::Play => None,
            },
            GuiLibraryCommand::Row { dest, verb, id } => match verb {
                GuiRowVerb::Queue(_) => Some(GuiLibraryCommand::Row {
                    dest,
                    verb: GuiRowVerb::Queue(at),
                    id,
                }),
                GuiRowVerb::Select | GuiRowVerb::Play => None,
            },
            GuiLibraryCommand::OpenDestination { .. }
            | GuiLibraryCommand::CollectionToggle { .. }
            | GuiLibraryCommand::CollectionAll { .. }
            | GuiLibraryCommand::ListSort { .. }
            | GuiLibraryCommand::ListLayout { .. }
            | GuiLibraryCommand::MoviesSetViewMode { .. }
            | GuiLibraryCommand::SetFavourite { .. }
            | GuiLibraryCommand::ShowDetail { .. }
            | GuiLibraryCommand::ShowAlbum { .. }
            | GuiLibraryCommand::ShowTrack { .. }
            | GuiLibraryCommand::OpenAlbum { .. }
            | GuiLibraryCommand::Play { .. }
            | GuiLibraryCommand::PlayMusic { .. }
            | GuiLibraryCommand::ShuffleArtist { .. }
            | GuiLibraryCommand::ShowArtist { .. }
            | GuiLibraryCommand::PlayArtist { .. }
            | GuiLibraryCommand::PlayArtistTrack { .. }
            | GuiLibraryCommand::MenuEntry { .. }
            | GuiLibraryCommand::HeroMenuEntry { .. }
            | GuiLibraryCommand::RowMenu { .. }
            | GuiLibraryCommand::RowMenuClose
            | GuiLibraryCommand::Shuffle { .. }
            | GuiLibraryCommand::ShowsOpenInView { .. }
            | GuiLibraryCommand::MusicOpenInView { .. }
            | GuiLibraryCommand::Refresh { .. }
            | GuiLibraryCommand::AbsPlayChapter { .. }
            | GuiLibraryCommand::SearchQuery { .. }
            | GuiLibraryCommand::SearchActivate { .. }
            | GuiLibraryCommand::SearchClose
            | GuiLibraryCommand::FindInLibrary(_)
            | GuiLibraryCommand::RowsInView { .. }
            | GuiLibraryCommand::OpdsMode { .. }
            | GuiLibraryCommand::OpdsBack
            | GuiLibraryCommand::OpdsNavigateInto { .. }
            | GuiLibraryCommand::OpdsNextPage
            | GuiLibraryCommand::OpdsSearch { .. }
            | GuiLibraryCommand::OpdsClearSearch
            | GuiLibraryCommand::OpdsReadBook { .. }
            | GuiLibraryCommand::OpenUrl { .. }
            // A group's enqueue is always at the tail.
            | GuiLibraryCommand::Group { .. }
            | GuiLibraryCommand::ToggleRailPin { .. } => None,
        }
    }
}

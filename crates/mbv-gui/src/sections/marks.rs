//! The origin mark table (design D6 of `event-driven-core-mailbox`): which
//! gated sections each landed event origin marks. One exhaustive `match`
//! holds the table, so the compiler forces a row for every origin.

use mbv_client_core::EventOrigin;

use super::{GATED_SECTIONS, Section};

/// The gated sections one landed origin marks (design D6). An empty slice is a
/// documented no-op: the origin changes no gated source.
pub(crate) fn marks_for_origin(origin: EventOrigin) -> &'static [Section] {
    match origin {
        EventOrigin::StartupWorkers | EventOrigin::HomeLink => GATED_SECTIONS,
        EventOrigin::Library => &[
            Section::Library,
            Section::Settings,
            Section::Playlists,
            Section::Snapcast,
            Section::Reader,
        ],
        EventOrigin::ClientLibraryFetch
        | EventOrigin::AudiobookshelfSetup
        | EventOrigin::OwnerEvent
        | EventOrigin::FeedTab
        | EventOrigin::FeedAdd
        | EventOrigin::EmbySocket
        | EventOrigin::AudiobookshelfSocket => {
            &[Section::Library, Section::Settings, Section::Playlists]
        }
        EventOrigin::Search => &[Section::Search],
        EventOrigin::CardImages => &[Section::Library],
        EventOrigin::Snapcast => &[Section::Snapcast, Section::Settings],
        EventOrigin::OwnerStatus
        | EventOrigin::QueueTransfer
        | EventOrigin::NotifActions
        | EventOrigin::Sessions
        | EventOrigin::Cast => &[],
    }
}

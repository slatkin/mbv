//! The Music destination's collection sources (design D3; change
//! `add-subsonic-service` design D13): every collection of one Music
//! destination as the album store keys it, in catalog order, one mapping per
//! Service. The ensure pass's selection step, the install's failed-mark
//! clearing, the header refresh, and the projection's per-collection artist
//! lists read the one mapping here, so every album-fetch site fans out the same
//! way. A Music destination asks for every collection's albums when it opens
//! (change `tree-accordion-library-roots` design D6): its collection rows paint
//! every collection, so no checked set narrows the fan-out.

use mbv_client_core::App;
use mbv_queue::ServiceKind;

use super::super::tabs::MusicDestination;

/// One collection of a Music destination as the album store keys it (design
/// D3): the destination whose `music_albums` entry holds the list, the group or
/// member key inside it, and the display name the collection row and a failure
/// line paint. A single library reads its own entry under each group id; an
/// aggregate reads each member's own entry under that member's library id,
/// which is the member's implicit group id once it is album-only. The key and
/// the label are owned, because a Subsonic group row comes from the Service's
/// own listing rather than from the core's browse state.
pub(super) struct MusicSource {
    pub(super) store: MusicDestination,
    pub(super) key: String,
    pub(super) label: String,
}

/// Every collection of a Music destination in catalog order (design D1, D2, D3;
/// change `add-subsonic-service` design D13; change
/// `tree-accordion-library-roots` design D6): a single library's groups, or an
/// aggregate destination's member libraries, whose album-only shape makes each
/// library its own implicit group. A group list that has not landed yields no
/// source, so the frame path starts no fetch until the list lands, and the
/// album-only shape's one group — the library itself — is the single source.
/// The Service decides what a group is, so an Emby library and a Subsonic
/// folder never name each other's collections.
pub(super) fn music_sources(app: &App, dest: MusicDestination) -> Vec<MusicSource> {
    match dest.service {
        ServiceKind::Emby => emby_music_sources(app, dest),
        ServiceKind::Subsonic => subsonic_music_sources(app, dest),
        ServiceKind::Filesystem => filesystem_music_sources(app, dest),
        // The Audiobookshelf Service holds books and podcasts and never a
        // Music library, so it names no collection.
        ServiceKind::Audiobookshelf => Vec::new(),
    }
}

/// The Emby destination's collections (change `aggregate-libraries` design D3):
/// each member of an aggregate under the member's own library id, else the
/// library's own group rows.
fn emby_music_sources(app: &App, dest: MusicDestination) -> Vec<MusicSource> {
    let Some(lib_idx) = dest.emby_library_index() else {
        return Vec::new();
    };
    if let Some(members) = super::super::aggregate::aggregate_members(app, lib_idx) {
        return members
            .into_iter()
            .filter_map(|member| {
                let id = app.emby_library_id(member)?;
                Some(MusicSource {
                    store: dest.with_library_index(member),
                    key: id.to_string(),
                    label: mbv_text::capitalize_first(app.emby_library_name(member).unwrap_or(id)),
                })
            })
            .collect();
    }
    let Some(group_level) = super::super::launch::destinations::music_group_level(app, lib_idx)
    else {
        return Vec::new();
    };
    group_level
        .items
        .iter()
        .map(|group| MusicSource {
            store: dest,
            key: group.id.clone(),
            label: group.name.clone(),
        })
        .collect()
}

/// The Filesystem destination's collections (change `add-filesystem-service`,
/// design D4): each member folder of an aggregate under the folder's own id,
/// else the folder's own group rows, which are the folder itself in the
/// album-only shape. A group read that has not landed yields no source, so the
/// ensure pass starts its read first.
fn filesystem_music_sources(app: &App, dest: MusicDestination) -> Vec<MusicSource> {
    if let Some(members) = super::super::aggregate::music_aggregate_members(app, dest) {
        return members
            .into_iter()
            .filter_map(|member| {
                let library = member.library_ref(app)?;
                Some(MusicSource {
                    store: member,
                    key: library.library_id.clone(),
                    label: super::super::aggregate::filesystem_folder_label(app, member.lib_idx),
                })
            })
            .collect();
    }
    let Some(library) = dest.library_ref(app) else {
        return Vec::new();
    };
    app.music_groups(&library)
        .into_iter()
        .map(|group| MusicSource {
            store: dest,
            key: group.id,
            label: group.name,
        })
        .collect()
}

/// The Subsonic destination's collections (change `add-subsonic-service` design
/// D13): each member folder of an aggregate under the folder's own id, else the
/// folder's own group rows, which are the folder itself in the album-only
/// shape. A group list that has not landed yields no source, so the ensure pass
/// starts its fetch first.
fn subsonic_music_sources(app: &App, dest: MusicDestination) -> Vec<MusicSource> {
    if let Some(members) = super::super::aggregate::music_aggregate_members(app, dest) {
        return members
            .into_iter()
            .filter_map(|member| {
                let folder_id = app.subsonic_music_folder_id(member.lib_idx)?;
                Some(MusicSource {
                    store: member,
                    key: folder_id.to_string(),
                    label: super::super::aggregate::subsonic_folder_label(app, member.lib_idx),
                })
            })
            .collect();
    }
    let Some(library) = dest.library_ref(app) else {
        return Vec::new();
    };
    app.music_groups(&library)
        .into_iter()
        .map(|group| MusicSource {
            store: dest,
            key: group.id,
            label: group.name,
        })
        .collect()
}

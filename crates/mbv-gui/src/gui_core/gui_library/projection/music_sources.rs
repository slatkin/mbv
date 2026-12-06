//! The Music destination's collection sources (design D3; change
//! `add-subsonic-service` design D13): the selected collections of one Music
//! destination as the album store keys them, one mapping per Service. The
//! ensure pass's selection step, the install's failed-mark clearing, and the
//! header refresh read the one mapping here, so the three album-fetch sites
//! fan out the same way.

use mbv_client_core::App;
use mbv_queue::ServiceKind;

use super::super::collection::GuiCollectionSet;
use super::super::tabs::MusicDestination;

/// One selected collection of a Music destination as the album store keys it
/// (design D3): the destination whose `music_albums` entry holds the list, the
/// group or member key inside it, and the display name a failure line paints.
/// A single library reads its own entry under each group id; an aggregate
/// reads each member's own entry under that member's library id, which is the
/// member's implicit group id once it is album-only. The key and the label are
/// owned, because a Subsonic group row comes from the Service's own listing
/// rather than from the core's browse state.
pub(super) struct MusicSource {
    pub(super) store: MusicDestination,
    pub(super) key: String,
    pub(super) label: String,
}

/// The selected collections of a Music destination in pill order (design D1,
/// D2, D3; change `add-subsonic-service` design D13): a single library's
/// groups, or an aggregate destination's member libraries, whose album-only
/// shape makes each library its own implicit group. All selects every
/// collection and a checked set narrows the list to its keys. `None`'s case
/// for a single library — the group list has not landed or the library holds
/// no group — selects nothing, so the frame path starts no fetch until the
/// list lands. The Service decides what a group is, so an Emby library and a
/// Subsonic folder never name each other's collections.
pub(super) fn music_sources(
    app: &App,
    dest: MusicDestination,
    set: &GuiCollectionSet,
) -> Vec<MusicSource> {
    match dest.service {
        ServiceKind::Emby => emby_music_sources(app, dest, set),
        ServiceKind::Subsonic => subsonic_music_sources(app, dest, set),
        // The Audiobookshelf Service holds books and podcasts and never a
        // Music library, so it selects nothing.
        ServiceKind::Audiobookshelf => Vec::new(),
    }
}

/// The Emby destination's selected collections (change `aggregate-libraries`
/// design D3): each checked member of an aggregate under the member's own
/// library id, else the library's own group rows.
fn emby_music_sources(
    app: &App,
    dest: MusicDestination,
    set: &GuiCollectionSet,
) -> Vec<MusicSource> {
    let Some(lib_idx) = dest.emby_library_index() else {
        return Vec::new();
    };
    if let Some(members) = super::super::aggregate::aggregate_members(app, lib_idx) {
        return members
            .into_iter()
            .filter_map(|member| {
                let id = app.emby_library_id(member)?;
                let selected = match set {
                    GuiCollectionSet::All => true,
                    GuiCollectionSet::Checked(keys) => keys.iter().any(|key| key == id),
                };
                selected.then(|| MusicSource {
                    store: dest.with_library_index(member),
                    key: id.to_string(),
                    label: app.emby_library_name(member).unwrap_or(id).to_string(),
                })
            })
            .collect();
    }
    let Some(group_level) = super::super::launch::music_group_level(app, lib_idx) else {
        return Vec::new();
    };
    group_level
        .items
        .iter()
        .filter(|group| match set {
            GuiCollectionSet::All => true,
            GuiCollectionSet::Checked(keys) => keys.contains(&group.id),
        })
        .map(|group| MusicSource {
            store: dest,
            key: group.id.clone(),
            label: group.name.clone(),
        })
        .collect()
}

/// The Subsonic destination's selected collections (change
/// `add-subsonic-service` design D13): each checked member folder of an
/// aggregate under the folder's own id, else the folder's own group rows,
/// which are the folder itself in the album-only shape. A group list that has
/// not landed selects nothing, so the ensure pass starts its fetch first.
fn subsonic_music_sources(
    app: &App,
    dest: MusicDestination,
    set: &GuiCollectionSet,
) -> Vec<MusicSource> {
    if let Some(members) = super::super::aggregate::music_aggregate_members(app, dest) {
        return members
            .into_iter()
            .filter_map(|member| {
                let folder_id = app.subsonic_music_folder_id(member.lib_idx)?;
                let selected = match set {
                    GuiCollectionSet::All => true,
                    GuiCollectionSet::Checked(keys) => keys.iter().any(|key| key == folder_id),
                };
                selected.then(|| MusicSource {
                    store: member,
                    key: folder_id.to_string(),
                    label: app
                        .subsonic_music_folder_name(member.lib_idx)
                        .unwrap_or_default()
                        .to_string(),
                })
            })
            .collect();
    }
    let Some(library) = dest.library_ref(app) else {
        return Vec::new();
    };
    app.music_groups(&library)
        .into_iter()
        .filter(|group| match set {
            GuiCollectionSet::All => true,
            GuiCollectionSet::Checked(keys) => keys.contains(&group.id),
        })
        .map(|group| MusicSource {
            store: dest,
            key: group.id,
            label: group.name,
        })
        .collect()
}

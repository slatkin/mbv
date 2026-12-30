//! The GUI's destination mappings (change `aggregate-libraries` design D1,
//! D2; change `add-subsonic-service` design D13): one destination per visible
//! Emby library, or one aggregate destination per collection type whose
//! eligible libraries aggregate, and one Music destination per Subsonic Music
//! folder or per aggregate of them. It reads the core's library catalog and
//! the config only, so the top bar, the Mini dropdown, the launch restore, and
//! the collection sites can share one answer.
//!
//! The mapping is the GUI's alone. The core keeps one tab per library and its
//! tab count and positions do not change, so `GuiDestinationKind` stays
//! lead-index based and a non-lead member has no destination of its own.
//!
//! A Music destination never mixes Services (design D13; change
//! `add-filesystem-service` design D4): the Emby mapping reads
//! `library_aggregation`, the Subsonic mapping reads `[subsonic.music]`, the
//! Filesystem mapping reads `[filesystem.music]`, and none joins a library of
//! another Service.
//!
//! The module also reconciles a runtime membership change (design D2): the
//! frame path compares the mapping with the member sets it last observed and
//! clears a destination's per-destination state when its members change.

use mbv_client_core::App;
use mbv_client_core::forms::layout_for_levels;
use std::collections::{BTreeMap, HashSet};

use mbv_config::{Config, LibraryAggregation};
use mbv_queue::ServiceKind;

use super::store::GuiGroupAlbums;
use super::tabs::MusicDestination;
use crate::gui_core::gui_client_state::GuiClientState;

/// One Emby destination the GUI presents: a single library, or an aggregate
/// of two or more member libraries of one collection type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuiEmbyDestination {
    /// The lead library index: the destination's position, identity, and
    /// `GuiDestinationKind` index.
    pub lead: usize,
    /// The tab label: the aggregate's configured name or collection type for
    /// an aggregate, the library's display name for a single library.
    pub label: String,
    /// The member library indexes in catalog order; one element for a single
    /// library.
    pub members: Vec<usize>,
}

/// The Emby destinations the GUI presents, in catalog order (design D1, D2).
/// Libraries group by collection type after `hidden_libraries`; a type whose
/// eligible visible members number two or more and whose
/// `aggregate_libraries` setting is on forms one aggregate destination at its
/// first member's position, and every other library keeps its own
/// destination. A library named in `feed_view_libraries` and a library with no
/// collection type are never eligible.
#[must_use]
pub(crate) fn emby_destinations(app: &App) -> Vec<GuiEmbyDestination> {
    app.with_config(|config| {
        let count = app.emby_library_count();
        let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for lib_idx in 0..count {
            if let Some(collection_type) = aggregate_type(app, config, lib_idx) {
                groups.entry(collection_type).or_default().push(lib_idx);
            }
        }
        let aggregates: BTreeMap<&str, LibraryAggregation> = groups
            .iter()
            .filter(|(_, members)| members.len() >= 2)
            .map(|(collection_type, _)| (*collection_type, config.aggregation_for(collection_type)))
            .filter(|(_, settings)| settings.aggregate_libraries)
            .collect();

        let mut destinations = Vec::new();
        for lib_idx in 0..count {
            let Some(name) = app.emby_library_name(lib_idx) else {
                continue;
            };
            if config.is_hidden_library(name) {
                continue;
            }
            let aggregate = aggregate_type(app, config, lib_idx).and_then(|collection_type| {
                let settings = aggregates.get(collection_type)?;
                Some((collection_type, settings, groups.get(collection_type)?))
            });
            match aggregate {
                Some((collection_type, settings, members)) => {
                    if members.first() == Some(&lib_idx) {
                        destinations.push(GuiEmbyDestination {
                            lead: lib_idx,
                            label: mbv_text::capitalize_first(
                                settings
                                    .aggregate_name
                                    .as_deref()
                                    .unwrap_or(collection_type),
                            ),
                            members: members.clone(),
                        });
                    }
                }
                None => destinations.push(single_destination(lib_idx, name)),
            }
        }
        destinations
    })
}

/// The lead library index of the destination that holds `lib_idx` (design
/// D1): the index itself for a single library, the lead for an aggregate
/// member, and `None` for a hidden or unknown library.
#[must_use]
pub(crate) fn destination_of(app: &App, lib_idx: usize) -> Option<usize> {
    emby_destinations(app)
        .into_iter()
        .find(|destination| destination.members.contains(&lib_idx))
        .map(|destination| destination.lead)
}

/// The member library indexes of the destination whose lead is `lead` (design
/// D1), in catalog order. Empty when no destination has that lead. The member
/// selector reads it; the union projection reads it when it lands.
#[must_use]
pub(crate) fn members(app: &App, lead: usize) -> Vec<usize> {
    emby_destinations(app)
        .into_iter()
        .find(|destination| destination.lead == lead)
        .map_or_else(Vec::new, |destination| destination.members)
}

/// The member library indexes of the aggregate destination at `lead`, or
/// `None` when `lead` is a single library. An aggregate has two or more
/// members; a single library's destination holds only itself.
#[must_use]
pub(crate) fn aggregate_members(app: &App, lead: usize) -> Option<Vec<usize>> {
    let members = members(app, lead);
    (members.len() > 1).then_some(members)
}

/// The member libraries' stable ids and display names, in catalog order
/// (design D4, D6): the selector's entries. A member with no id or name is
/// skipped.
#[must_use]
pub(crate) fn member_scopes(app: &App, lead: usize) -> Vec<(String, String)> {
    members(app, lead)
        .into_iter()
        .filter_map(|member| {
            let id = app.emby_library_id(member)?;
            let name = app.emby_library_name(member)?;
            Some((id.to_string(), mbv_text::capitalize_first(name)))
        })
        .collect()
}

/// Reconcile the destinations the catalog maps now against the member sets
/// the GUI last observed (design D2): a destination whose member set changed,
/// or whose lead left the mapping, clears its per-destination state, and the
/// observation takes the current mapping. The frame path calls it once per
/// pass, so a runtime settings edit or a home-fetch catalog rebuild that
/// changed an aggregate's members reverts the destination to its single
/// library without a manual refresh, and no lead-keyed member selector, kept
/// album, or artist page leaks into the reverted destination.
///
/// The comparison is by member set, never by tab position: an aggregate and
/// its single-library form share the lead's position, so only the members
/// tell them apart. Both mappings reconcile, each over its own observation, so
/// a Subsonic folder that leaves an aggregate keeps its configured shape as an
/// Emby library does (change `add-subsonic-service` design D13).
pub(crate) fn sync_destination_members(app: &mut App, gui: &mut GuiClientState) {
    sync_emby_destination_members(app, gui);
    sync_subsonic_destination_members(app, gui);
    sync_subsonic_layout(app, gui);
}

/// Reconcile the Emby destinations: one entry per destination, by lead library
/// index, with its members in catalog order.
fn sync_emby_destination_members(app: &mut App, gui: &mut GuiClientState) {
    let current: Vec<(usize, Vec<usize>)> = emby_destinations(app)
        .into_iter()
        .map(|destination| (destination.lead, destination.members))
        .collect();
    if gui.destination_members == current {
        return;
    }
    // The library ids the live aggregate destinations still hold (design D2,
    // D3): a former member whose id is not among them keeps no album-only
    // override, so a library the aggregation left keeps its configured shape.
    let live_members: HashSet<String> = current
        .iter()
        .filter(|(_, members)| members.len() > 1)
        .flat_map(|(_, members)| {
            members
                .iter()
                .filter_map(|member| app.emby_library_id(*member).map(str::to_string))
        })
        .collect();
    for (lead, members) in std::mem::take(&mut gui.destination_members) {
        let unchanged = current.iter().any(|(current_lead, current_members)| {
            *current_lead == lead && *current_members == members
        });
        if !unchanged {
            let member_ids: Vec<String> = members
                .iter()
                .filter_map(|member| app.emby_library_id(*member).map(str::to_string))
                .collect();
            clear_destination_state(
                app,
                gui,
                MusicDestination::emby(lead),
                &member_ids,
                &live_members,
            );
        }
    }
    gui.destination_members = current;
}

/// Reconcile the Subsonic destinations the same way, by lead folder index and
/// the folder ids its members carry (change `add-subsonic-service` design
/// D13): a folder that leaves an aggregate keeps no album-only override, so
/// its own destination paints the configured shape again.
fn sync_subsonic_destination_members(app: &mut App, gui: &mut GuiClientState) {
    let current: Vec<(usize, Vec<usize>)> = subsonic_destinations(app)
        .into_iter()
        .map(|destination| (destination.lead, destination.members))
        .collect();
    if gui.subsonic_destination_members == current {
        return;
    }
    let live_members: HashSet<String> = current
        .iter()
        .filter(|(_, members)| members.len() > 1)
        .flat_map(|(_, members)| {
            members
                .iter()
                .filter_map(|member| app.subsonic_music_folder_id(*member).map(str::to_string))
        })
        .collect();
    for (lead, members) in std::mem::take(&mut gui.subsonic_destination_members) {
        let unchanged = current.iter().any(|(current_lead, current_members)| {
            *current_lead == lead && *current_members == members
        });
        if !unchanged {
            let member_ids: Vec<String> = members
                .iter()
                .filter_map(|member| app.subsonic_music_folder_id(*member).map(str::to_string))
                .collect();
            clear_destination_state(
                app,
                gui,
                MusicDestination::subsonic(lead),
                &member_ids,
                &live_members,
            );
        }
    }
    gui.subsonic_destination_members = current;
}

/// Drop the Subsonic Music destinations' album rows when the Library layout in
/// force changed (change `unify-service-setup-lifecycle`, design D9; spec
/// `subsonic-music-library`): the commit cleared the core's folders' listings
/// and the artist levels, so the rows one shape loaded are not the rows of the
/// other. The clear names every member's own destination, because an
/// aggregate's member keeps its list under the member's destination (change
/// `add-subsonic-service` design D3), and it rides the same reconcile the
/// membership change does, so no frame paints a row the commit cleared.
///
/// The observation takes the layout the configuration names, so the drop runs
/// once per change and a session's first pass drops nothing: a fresh store
/// holds no row.
///
/// The drop also marks the fetches it found in flight, so their landing drops
/// the rows it carries instead of painting a row the commit cleared: a first
/// load's `Loading` mark and a refresh's in-flight mark each name one, and the
/// landing takes its mark (change `unify-service-setup-lifecycle`, unit review
/// P2).
fn sync_subsonic_layout(app: &mut App, gui: &mut GuiClientState) {
    let layout = app.with_config(|config| layout_for_levels(&config.subsonic_music.levels));
    let changed = gui
        .subsonic_layout
        .is_some_and(|previous| previous != layout);
    gui.subsonic_layout = Some(layout);
    if !changed {
        return;
    }
    let members: Vec<usize> = subsonic_destinations(app)
        .into_iter()
        .flat_map(|destination| destination.members)
        .collect();
    for member in members {
        let dest = MusicDestination::subsonic(member);
        let mut in_flight: Vec<(MusicDestination, String)> = gui
            .music_albums_refreshing
            .iter()
            .filter(|(key, _)| *key == dest)
            .cloned()
            .collect();
        gui.music_albums_refreshing.retain(|(key, _)| *key != dest);
        if let Some(groups) = gui.music_albums.remove(&dest) {
            in_flight.extend(
                groups
                    .into_iter()
                    .filter(|(_, mark)| matches!(mark, GuiGroupAlbums::Loading))
                    .map(|(group, _)| (dest, group)),
            );
        }
        gui.music_albums_stale_landings.extend(in_flight);
    }
}

/// Clear one destination's per-destination GUI state, by its Music destination
/// — the lead and the Service whose mapping named it (design D2) — and end the
/// album-only shape its former members took (change `aggregate-libraries`
/// design D3): the member libraries' content caches stay, because a landed
/// album or root list is still the library's own content; only the state that
/// names a destination's selection goes, and a library no aggregate holds any
/// more keeps its configured shape again. The clear is Service-qualified, so a
/// Subsonic membership change leaves every Emby destination's selection alone
/// at an equal index, and the reverse. `member_ids` are the former members'
/// library ids, whichever Service's catalog named them.
fn clear_destination_state(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    member_ids: &[String],
    live_members: &HashSet<String>,
) {
    gui.clear_destination_selections(dest);
    for member_id in member_ids {
        if !live_members.contains(member_id) {
            app.clear_library_music_album_only(member_id);
        }
    }
}

/// The collection type that makes `lib_idx` eligible for aggregation, or
/// `None` when it is hidden, in `feed_view_libraries`, typeless, or unknown.
fn aggregate_type<'a>(app: &'a App, config: &Config, lib_idx: usize) -> Option<&'a str> {
    let name = app.emby_library_name(lib_idx)?;
    if config.is_hidden_library(name) || config.is_feed_view_library(name) {
        return None;
    }
    let collection_type = app.emby_library_collection_type(lib_idx)?;
    (!collection_type.is_empty()).then_some(collection_type)
}

/// One single-library destination: its own lead, name, and member.
fn single_destination(lib_idx: usize, name: &str) -> GuiEmbyDestination {
    GuiEmbyDestination {
        lead: lib_idx,
        label: mbv_text::capitalize_first(name),
        members: vec![lib_idx],
    }
}

/// One Subsonic Music destination the GUI presents (design D13): one music
/// folder, or an aggregate of two or more of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuiSubsonicDestination {
    /// The lead folder's index in the server's folder list: the destination's
    /// position and its `MusicDestination` index.
    pub lead: usize,
    /// The tab label: the aggregate's configured name, or the folder's display
    /// name.
    pub label: String,
    /// The member folder indexes in the server's folder order; one element for
    /// a single folder.
    pub members: Vec<usize>,
}

/// The Subsonic destinations the GUI presents, in the server's folder order
/// (design D13): `[subsonic.music]`'s `aggregate_libraries` on and two or more
/// listed folders form one destination at the first folder's index, labelled
/// with `aggregate_name`; otherwise every folder keeps its own destination
/// under its own name. A Subsonic folder never joins an Emby library, because
/// this mapping reads the server's folder list alone.
/// The label a Subsonic Music folder shows: the name the server listed, or a
/// fixed fallback when it listed the folder without one (`MusicFolder.name`
/// is optional). The fallback matches `[subsonic.music]`'s default
/// `aggregate_name`, so an unnamed folder labels like the aggregate.
#[must_use]
pub(crate) fn subsonic_folder_label(app: &App, index: usize) -> String {
    mbv_text::capitalize_first(app.subsonic_music_folder_name(index).unwrap_or("Subsonic"))
}

#[must_use]
pub(crate) fn subsonic_destinations(app: &App) -> Vec<GuiSubsonicDestination> {
    let (aggregate_libraries, aggregate_name) = app.with_config(|config| {
        (
            config.subsonic_music.aggregate_libraries,
            config.subsonic_music.aggregate_name.clone(),
        )
    });
    let count = app.subsonic_music_folder_count();
    if aggregate_libraries && count >= 2 {
        return vec![GuiSubsonicDestination {
            lead: 0,
            label: mbv_text::capitalize_first(&aggregate_name),
            members: (0..count).collect(),
        }];
    }
    (0..count)
        .map(|lead| GuiSubsonicDestination {
            lead,
            label: subsonic_folder_label(app, lead),
            members: vec![lead],
        })
        .collect()
}

/// One Filesystem Music destination the GUI presents (change
/// `add-filesystem-service`, design D4): one readable folder, or an aggregate of
/// two or more of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuiFilesystemDestination {
    /// The lead folder's index in the readable folders: the destination's
    /// position and its `MusicDestination` index.
    pub lead: usize,
    /// The tab label: the aggregate's configured name, or the folder's own name.
    pub label: String,
    /// The member folder indexes in the order the folders were added; one
    /// element for a single folder.
    pub members: Vec<usize>,
}

/// The label a Filesystem Music folder shows: its own name, the folder path's
/// last component, or a fixed fallback when the path names none. The fallback
/// matches `[filesystem.music]`'s default `aggregate_name`, so a folder without
/// a name labels like the aggregate.
#[must_use]
pub(crate) fn filesystem_folder_label(app: &App, index: usize) -> String {
    app.filesystem_music_folder_name(index)
        .unwrap_or("Filesystem")
        .to_owned()
}

/// The Filesystem destinations the GUI presents, in the order the folders were
/// added (change `add-filesystem-service`, design D4): `[filesystem.music]`'s
/// `aggregate_libraries` on and two or more readable folders form one
/// destination at the first folder's index, labelled with `aggregate_name`;
/// otherwise every folder keeps its own destination under its own name. A
/// Filesystem folder never joins an Emby or Subsonic library, because this
/// mapping reads the added folders alone.
#[must_use]
pub(crate) fn filesystem_destinations(app: &App) -> Vec<GuiFilesystemDestination> {
    let (aggregate_libraries, aggregate_name) = app.with_config(|config| {
        (
            config.filesystem.music.aggregate_libraries,
            config.filesystem.music.aggregate_name.clone(),
        )
    });
    let count = app.filesystem_music_folder_count();
    if aggregate_libraries && count >= 2 {
        return vec![GuiFilesystemDestination {
            lead: 0,
            label: mbv_text::capitalize_first(&aggregate_name),
            members: (0..count).collect(),
        }];
    }
    (0..count)
        .map(|lead| GuiFilesystemDestination {
            lead,
            label: filesystem_folder_label(app, lead),
            members: vec![lead],
        })
        .collect()
}

/// The member libraries of the Music destination `dest`, in its Service's
/// catalog order (design D13): an aggregate's members, or the destination
/// alone. Each member keeps its own Service's library index, so an Emby
/// member and a Subsonic member never share a store entry.
#[must_use]
pub(crate) fn music_members(app: &App, dest: MusicDestination) -> Vec<MusicDestination> {
    match dest.service {
        ServiceKind::Emby => members(app, dest.lib_idx)
            .into_iter()
            .map(MusicDestination::emby)
            .collect(),
        ServiceKind::Subsonic => subsonic_destinations(app)
            .into_iter()
            .find(|destination| destination.members.contains(&dest.lib_idx))
            .map_or_else(
                || vec![dest],
                |destination| {
                    destination
                        .members
                        .into_iter()
                        .map(MusicDestination::subsonic)
                        .collect()
                },
            ),
        // Audiobookshelf holds books and podcasts and never a Music library,
        // so it has no members. A Filesystem destination's members are its
        // own `[filesystem.music]` mapping's, so no member of another Service
        // joins it.
        ServiceKind::Audiobookshelf => Vec::new(),
        ServiceKind::Filesystem => filesystem_destinations(app)
            .into_iter()
            .find(|destination| destination.members.contains(&dest.lib_idx))
            .map_or_else(
                || vec![dest],
                |destination| {
                    destination
                        .members
                        .into_iter()
                        .map(MusicDestination::filesystem)
                        .collect()
                },
            ),
    }
}

/// The member libraries of an aggregate Music destination, or `None` when
/// `dest` names a single library (design D13).
#[must_use]
pub(crate) fn music_aggregate_members(
    app: &App,
    dest: MusicDestination,
) -> Option<Vec<MusicDestination>> {
    let members = music_members(app, dest);
    (members.len() > 1).then_some(members)
}

/// The lead Music destination that holds `dest` (design D13): the index itself
/// for a single library, the aggregate's lead for a member.
#[must_use]
pub(crate) fn music_destination_of(app: &App, dest: MusicDestination) -> MusicDestination {
    match dest.service {
        ServiceKind::Emby => destination_of(app, dest.lib_idx).map_or(dest, MusicDestination::emby),
        ServiceKind::Subsonic => {
            let lead = subsonic_destinations(app)
                .into_iter()
                .find(|destination| destination.members.contains(&dest.lib_idx))
                .map_or(dest.lib_idx, |destination| destination.lead);
            MusicDestination::subsonic(lead)
        }
        // A Filesystem destination is its own lead until its folders
        // aggregate, and then the aggregate's lead folder holds it.
        ServiceKind::Audiobookshelf => dest,
        ServiceKind::Filesystem => {
            let lead = filesystem_destinations(app)
                .into_iter()
                .find(|destination| destination.members.contains(&dest.lib_idx))
                .map_or(dest.lib_idx, |destination| destination.lead);
            MusicDestination::filesystem(lead)
        }
    }
}

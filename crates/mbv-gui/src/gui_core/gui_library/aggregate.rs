//! The GUI's Emby destination mapping (change `aggregate-libraries` design D1,
//! D2): one destination per visible library, or one aggregate destination per
//! collection type whose eligible libraries aggregate. It reads the core's
//! library catalog and the config only, so the top bar, the Mini dropdown, the
//! launch restore, and the collection sites can share one answer.
//!
//! The mapping is the GUI's alone. The core keeps one tab per library and its
//! tab count and positions do not change, so `GuiDestinationKind` stays
//! lead-index based and a non-lead member has no destination of its own.
//!
//! The module also reconciles a runtime membership change (design D2): the
//! frame path compares the mapping with the member sets it last observed and
//! clears a destination's per-destination state when its members change.

use mbv_client_core::App;
use mbv_config::Config;
use mbv_ui_model::tab_selection::TabSelection;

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
    let config = app.config_snapshot();
    let count = app.emby_library_count();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut group_of: Vec<Option<usize>> = vec![None; count];
    for lib_idx in 0..count {
        let Some(collection_type) = aggregate_type(app, &config, lib_idx) else {
            continue;
        };
        let group_idx = if let Some(group_idx) = groups
            .iter()
            .position(|(group_type, _)| group_type == collection_type)
        {
            group_idx
        } else {
            let group_idx = groups.len();
            groups.push((collection_type.to_string(), Vec::new()));
            group_idx
        };
        if let Some((_, members)) = groups.get_mut(group_idx) {
            members.push(lib_idx);
            if let Some(slot) = group_of.get_mut(lib_idx) {
                *slot = Some(group_idx);
            }
        }
    }

    let mut destinations = Vec::new();
    for lib_idx in 0..count {
        let Some(name) = app.emby_library_name(lib_idx) else {
            continue;
        };
        if is_hidden(&config, name) {
            continue;
        }
        let Some(group_idx) = group_of.get(lib_idx).copied().flatten() else {
            destinations.push(single_destination(lib_idx, name));
            continue;
        };
        let Some((collection_type, members)) = groups.get(group_idx) else {
            continue;
        };
        let settings = config.aggregation_for(collection_type);
        if members.len() >= 2 && settings.aggregate_libraries {
            if members.first() == Some(&lib_idx) {
                destinations.push(GuiEmbyDestination {
                    lead: lib_idx,
                    label: settings
                        .aggregate_name
                        .unwrap_or_else(|| collection_type.clone()),
                    members: members.clone(),
                });
            }
        } else {
            destinations.push(single_destination(lib_idx, name));
        }
    }
    destinations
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
            Some((id.to_string(), name.to_string()))
        })
        .collect()
}

/// Check the item's own member in the aggregate Music destination a core
/// navigation landed in (design D6, task 4.2).
///
/// The core lands a navigation on the item's own library tab, so the active
/// tab can name a non-lead member. A non-lead member has no destination frame
/// of its own (design D1), so a raw non-lead member can only mean an
/// item-targeted navigation: the GUI presents the aggregate destination that
/// member maps to and installs that member as the destination's only checked
/// selection. The landing is observed once — the last applied member is
/// remembered — so a user's later selection change is kept, and an aggregate
/// opened normally (the lead's tab) never collapses its selection.
///
/// Only a Grouped Music destination has a member selector (design D3); every
/// other destination is presented through `destination_of` alone.
pub(crate) fn check_navigated_member(app: &mut App, gui: &mut GuiClientState) {
    let member = match app.active_tab() {
        TabSelection::EmbyLibrary(lib_idx) => Some(lib_idx),
        _ => None,
    }
    .filter(|lib_idx| {
        destination_of(app, *lib_idx)
            .is_some_and(|lead| lead != *lib_idx && app.is_grouped_music_library(lead))
    });
    if gui.member_navigation == member {
        return;
    }
    gui.member_navigation = member;
    let Some(member) = member else {
        return;
    };
    let Some(lead) = destination_of(app, member) else {
        return;
    };
    let Some(member_id) = app.emby_library_id(member).map(str::to_string) else {
        return;
    };
    super::store::install_library_collection(
        app,
        gui,
        lead,
        super::collection::GuiCollectionSet::Checked(vec![member_id]),
    );
}

/// Reconcile the destinations the catalog maps now against the member sets
/// the GUI last observed (design D2): a destination whose member set changed,
/// or whose lead left the mapping, clears its per-destination state, and the
/// observation takes the current mapping. The frame path calls it once per
/// pass, so a runtime settings edit or a home-fetch catalog rebuild that
/// changed an aggregate's members reverts the destination to its single
/// library without a manual refresh, and no lead-keyed member selector, pick,
/// union pick, or artist page leaks into the reverted destination.
///
/// The comparison is by member set, never by tab position: an aggregate and
/// its single-library form share the lead's position, so only the members
/// tell them apart.
pub(crate) fn sync_destination_members(app: &mut App, gui: &mut GuiClientState) {
    let current: Vec<(usize, Vec<usize>)> = emby_destinations(app)
        .into_iter()
        .map(|destination| (destination.lead, destination.members))
        .collect();
    // The library ids the live aggregate destinations still hold (design D2,
    // D3): a former member whose id is not among them keeps no album-only
    // override, so a library the aggregation left keeps its configured shape.
    let live_members: std::collections::HashSet<String> = current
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
            clear_destination_state(app, gui, lead, &members, &live_members);
        }
    }
    gui.destination_members = current;
}

/// Clear one destination's per-destination GUI state, by its lead library
/// index (design D2), and end the album-only shape its former members took
/// (change `aggregate-libraries` design D3): the member libraries' content
/// caches stay, because a landed album or root list is still the library's own
/// content; only the state that names a destination's selection goes, and a
/// library no aggregate holds any more keeps its configured shape again.
fn clear_destination_state(
    app: &mut App,
    gui: &mut GuiClientState,
    lead: usize,
    members: &[usize],
    live_members: &std::collections::HashSet<String>,
) {
    gui.library_groups.remove(&lead);
    gui.emby_library_sets.remove(&lead);
    gui.library_picks.retain(|(lib_idx, _), _| *lib_idx != lead);
    gui.music_union_picks.remove(&lead);
    gui.music_artist_pages.remove(&lead);
    for member in members {
        if let Some(id) = app.emby_library_id(*member).map(str::to_string)
            && !live_members.contains(&id)
        {
            app.clear_library_music_album_only(&id);
        }
    }
}

/// The collection type that makes `lib_idx` eligible for aggregation, or
/// `None` when it is hidden, in `feed_view_libraries`, typeless, or unknown.
fn aggregate_type<'a>(app: &'a App, config: &Config, lib_idx: usize) -> Option<&'a str> {
    let name = app.emby_library_name(lib_idx)?;
    let lowered = name.to_lowercase();
    if config.hidden_libraries.contains(&lowered) || config.feed_view_libraries.contains(&lowered) {
        return None;
    }
    let collection_type = app.emby_library_collection_type(lib_idx)?;
    (!collection_type.is_empty()).then_some(collection_type)
}

/// Whether the library `name` is named in `hidden_libraries` (design D2).
fn is_hidden(config: &Config, name: &str) -> bool {
    config.hidden_libraries.contains(&name.to_lowercase())
}

/// One single-library destination: its own lead, name, and member.
fn single_destination(lib_idx: usize, name: &str) -> GuiEmbyDestination {
    GuiEmbyDestination {
        lead: lib_idx,
        label: name.to_string(),
        members: vec![lib_idx],
    }
}

//! The GUI's Emby destination mapping (change `aggregate-libraries` design D1,
//! D2): one destination per visible library, or one aggregate destination per
//! collection type whose eligible libraries aggregate. It reads the core's
//! library catalog and the config only, so the top bar, the Mini dropdown, the
//! launch restore, and the collection sites can share one answer.
//!
//! The mapping is the GUI's alone. The core keeps one tab per library and its
//! tab count and positions do not change, so `GuiDestinationKind` stays
//! lead-index based and a non-lead member has no destination of its own.

use mbv_client_core::App;
use mbv_config::Config;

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
/// D1), in catalog order. Empty when no destination has that lead. The
/// member selector and the union projection read it; until they land, only the
/// mapping's tests do.
#[cfg(test)]
#[must_use]
pub(crate) fn members(app: &App, lead: usize) -> Vec<usize> {
    emby_destinations(app)
        .into_iter()
        .find(|destination| destination.lead == lead)
        .map_or_else(Vec::new, |destination| destination.members)
}

/// The collection type that makes `lib_idx` eligible for aggregation, or
/// `None` when it is hidden, in `feed_view_libraries`, typeless, or unknown.
fn aggregate_type<'a>(app: &'a App, config: &Config, lib_idx: usize) -> Option<&'a str> {
    let name = app.emby_library_name(lib_idx)?;
    if is_hidden(config, name) || is_feed_view(config, name) {
        return None;
    }
    let collection_type = app.emby_library_collection_type(lib_idx)?;
    (!collection_type.is_empty()).then_some(collection_type)
}

/// Whether the library `name` is named in `hidden_libraries` (design D2).
fn is_hidden(config: &Config, name: &str) -> bool {
    config.hidden_libraries.contains(&name.to_lowercase())
}

/// Whether the library `name` is named in `feed_view_libraries` (design D2).
fn is_feed_view(config: &Config, name: &str) -> bool {
    config.feed_view_libraries.contains(&name.to_lowercase())
}

/// One single-library destination: its own lead, name, and member.
fn single_destination(lib_idx: usize, name: &str) -> GuiEmbyDestination {
    GuiEmbyDestination {
        lead: lib_idx,
        label: name.to_string(),
        members: vec![lib_idx],
    }
}

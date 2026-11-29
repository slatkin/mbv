//! The GUI's non-Music aggregate collection site (change `aggregate-libraries`
//! design D4): a Movies, TV shows, or home-videos aggregate destination's
//! member libraries take the role of the destination's groups. The dropdown
//! lists the members and All, and the checked set is the libraries the
//! destination narrows to.
//!
//! The site reads the core's destination mapping for its member catalog and
//! the GUI's own state for the stored set, so it adds no cache of its own.

use mbv_client_core::App;

use super::aggregate;
use super::collection::{GuiCollectionNoun, GuiCollectionSelection, GuiCollectionSet};
use super::collection_command::{CollectionRejection, GuiCollectionSite};
use crate::gui_core::gui_client_state::GuiClientState;

/// A non-Music aggregate destination's collection site, at its lead library
/// index (design D4): the member-library guard, the member catalog, and the
/// selection install the shared collection path calls.
pub(in crate::gui_core::gui_library) struct GuiEmbyAggregateCollectionSite(
    pub(in crate::gui_core::gui_library) usize,
);

impl GuiCollectionSite for GuiEmbyAggregateCollectionSite {
    fn noun(&self) -> GuiCollectionNoun {
        GuiCollectionNoun::Libraries
    }

    fn present(&self, app: &App) -> Option<impl Fn(&str) -> bool> {
        let members = aggregate::members(app, self.0);
        Some(move |key: &str| {
            members
                .iter()
                .filter_map(|member| app.emby_library_id(*member))
                .any(|id| id == key)
        })
    }

    fn scopes(&self, app: &App) -> impl IntoIterator<Item = (String, String)> {
        member_scopes(app, self.0)
    }

    fn stored_set<'a>(&self, gui: &'a GuiClientState) -> &'a GuiCollectionSet {
        gui.emby_library_sets
            .get(&self.0)
            .map_or(&GuiCollectionSet::ALL, |stored| &stored.set)
    }

    fn has_stored_selection(&self, gui: &GuiClientState) -> bool {
        gui.emby_library_sets.contains_key(&self.0)
    }

    fn reject_destination(&self, app: &App) -> Option<CollectionRejection> {
        if is_member_aggregate(app, self.0) {
            None
        } else {
            Some(CollectionRejection::Ignored(format!(
                "library {}: not an aggregate of member libraries",
                self.0
            )))
        }
    }

    fn reject_key(&self, app: &App, key: &str) -> Option<CollectionRejection> {
        if member_ids(app, self.0).iter().any(|id| id == key) {
            None
        } else {
            Some(CollectionRejection::Stale(key.to_string()))
        }
    }

    fn install_set(&self, _app: &mut App, gui: &mut GuiClientState, set: GuiCollectionSet) {
        gui.emby_library_sets
            .insert(self.0, GuiCollectionSelection { set });
    }
}

/// Whether the destination at `lead` is a non-Music aggregate of two or more
/// member libraries (design D4): the only destination the member selector
/// serves. A Grouped Music aggregate keeps its own target, and a single
/// library has no members to select.
#[must_use]
pub(in crate::gui_core::gui_library) fn is_member_aggregate(app: &App, lead: usize) -> bool {
    aggregate::members(app, lead).len() > 1
        && app.emby_library_collection_type(lead) != Some("music")
}

/// The member libraries' stable ids, in catalog order (design D4): the keys
/// the selector's entries and the retention read.
fn member_ids(app: &App, lead: usize) -> Vec<String> {
    aggregate::members(app, lead)
        .into_iter()
        .filter_map(|member| app.emby_library_id(member).map(str::to_string))
        .collect()
}

/// The member libraries' stable ids and display names, in catalog order
/// (design D4, D6): the selector's entries.
fn member_scopes(app: &App, lead: usize) -> Vec<(String, String)> {
    aggregate::members(app, lead)
        .into_iter()
        .filter_map(|member| {
            let id = app.emby_library_id(member)?;
            let name = app.emby_library_name(member)?;
            Some((id.to_string(), name.to_string()))
        })
        .collect()
}

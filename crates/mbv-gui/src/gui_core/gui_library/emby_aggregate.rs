//! The GUI's non-Music aggregate collection site (change `aggregate-libraries`
//! design D4): a Movies, TV shows, or home-videos aggregate destination's
//! member libraries take the role of the destination's groups. The dropdown
//! lists the members and All, and the checked set is the libraries the
//! destination narrows to.
//!
//! The site reads the core's destination mapping for its member catalog and
//! the GUI's own state for the stored set, so it adds no cache of its own.

use std::collections::HashSet;

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::sort_filter::effective_sort_str;

use super::aggregate;
use super::collection::{
    GuiCollectionNoun, GuiCollectionSelection, GuiCollectionSet, GuiCollectionTarget,
};
use super::collection_command::{CollectionRejection, GuiCollectionSite};
use super::emby::GuiEmbyRootItems;
use super::emby_projection::rows::plain_row;
use super::list_layout::{GuiLayoutList, list_layout};
use super::list_sort::gui_title_sort_key;
use super::{GuiEmbyProjection, GuiEmbyRow, GuiSortTarget};
use crate::gui_core::GuiCore;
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
        let keys = member_keys(app, self.0);
        Some(move |key: &str| keys.contains(&key))
    }

    fn scopes(&self, app: &App) -> impl IntoIterator<Item = (String, String)> {
        aggregate::member_scopes(app, self.0)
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
        if member_keys(app, self.0).contains(&key) {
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

/// Install `lead`'s one checked member (design D4, D6): the shared site's own
/// install, so a navigated landing and a user's toggle write the same store.
pub(in crate::gui_core::gui_library) fn install_checked_member(
    app: &mut App,
    gui: &mut GuiClientState,
    lead: usize,
    member_id: String,
) {
    GuiEmbyAggregateCollectionSite(lead).install_set(
        app,
        gui,
        GuiCollectionSet::Checked(vec![member_id]),
    );
}

/// The stable ids of the destination's member libraries, in catalog order
/// (design D3, D4): the member selector's key catalog, the Grouped Music
/// site's aggregate keys, and every member-key test read this one list, so a
/// painted key and the command's stale-key rule cannot disagree.
pub(in crate::gui_core::gui_library) fn member_keys(app: &App, lead: usize) -> Vec<&str> {
    aggregate::members(app, lead)
        .into_iter()
        .filter_map(|member| app.emby_library_id(member))
        .collect()
}

/// Whether the destination at `lead` is a non-Music aggregate of two or more
/// member libraries (design D4): the only destination the member selector
/// serves. A Grouped Music aggregate keeps its own target, and a single
/// library has no members to select.
#[must_use]
pub(in crate::gui_core::gui_library) fn is_member_aggregate(app: &App, lead: usize) -> bool {
    aggregate::aggregate_members(app, lead).is_some()
        && app.emby_library_collection_type(lead) != Some("music")
}

/// The member libraries the destination currently selects, in catalog order
/// (design D3, D4): every member under All, else the members whose stable id
/// the effective set checks. The projection merges these members' root lists.
pub(in crate::gui_core::gui_library) fn checked_members(
    app: &App,
    gui: &GuiClientState,
    lead: usize,
) -> Vec<usize> {
    let set = GuiEmbyAggregateCollectionSite(lead).effective_set(app, gui);
    let members = aggregate::members(app, lead);
    match set.as_ref() {
        GuiCollectionSet::All => members,
        GuiCollectionSet::Checked(keys) => members
            .into_iter()
            .filter(|member| {
                app.emby_library_id(*member)
                    .is_some_and(|id| keys.iter().any(|key| key == id))
            })
            .collect(),
    }
}

/// The libraries the destination at `lead` reads (design D4): the checked
/// members of an aggregate, else the destination's own library.
pub(in crate::gui_core::gui_library) fn scope_members(
    app: &App,
    gui: &GuiClientState,
    lead: usize,
) -> Vec<usize> {
    if is_member_aggregate(app, lead) {
        checked_members(app, gui, lead)
    } else {
        vec![lead]
    }
}

/// The item a union command names, with the member library that holds it
/// (design D3, D4, D7): the first checked member's loaded root list that
/// carries `item_id`. The member is the route origin a play or add resolves
/// (`aggregate-libraries` "Playback routes follow the item's own library").
/// `None` when no checked member holds the row, so a stale command plays
/// nothing.
pub(in crate::gui_core::gui_library) fn union_item(
    app: &App,
    gui: &GuiClientState,
    lead: usize,
    item_id: &str,
) -> Option<(usize, mbv_emby_model::EmbyItem)> {
    checked_members(app, gui, lead)
        .into_iter()
        .find_map(|member| {
            super::emby::stored_emby_root_items(gui, member)
                .find(|item| item.id == item_id)
                .cloned()
                .map(|item| (member, item))
        })
}

/// Whether the union list can still name `item_id` (design D3, D4): a checked
/// member's loaded root list holds it, or a checked member's list has not
/// landed — that list is what would name the row stale. A member whose fetch
/// failed names nothing.
pub(in crate::gui_core::gui_library) fn union_row_known(
    app: &App,
    gui: &GuiClientState,
    lead: usize,
    item_id: &str,
) -> bool {
    let mut landing = false;
    for member in checked_members(app, gui, lead) {
        match gui.emby_roots.get(&member) {
            Some(GuiEmbyRootItems::Loaded(items)) => {
                if items.iter().any(|item| item.id == item_id) {
                    return true;
                }
            }
            Some(GuiEmbyRootItems::Loading) | None => landing = true,
            Some(GuiEmbyRootItems::Failed) => {}
        }
    }
    landing
}

/// Open one checked member whose nav stack holds no level (design D4, task
/// 5.2): the destination opens its members through the core's own activation,
/// one member per pass, so each open's own root load starts alone. All opens
/// every member and a checked set only its members. Returns whether a member
/// opened.
pub(in crate::gui_core::gui_library) fn open_checked_member(
    app: &mut App,
    gui: &GuiClientState,
    lead: usize,
) -> bool {
    let Some(member) = checked_members(app, gui, lead)
        .into_iter()
        .find(|member| app.emby_library_level(*member).is_none())
    else {
        return false;
    };
    app.activate_library_position(member);
    true
}

/// Start the next checked member's root-list fetch (design D4, task 5.2): the
/// union list reads every checked member's own root store, so each member gets
/// its own completion fetch, one per pass, in catalog order. A member whose
/// fetch is in flight holds the next member back, so two member roots never
/// load in parallel, and a member whose store is loaded or failed is never
/// asked again by a repaint. Returns whether a fetch started.
pub(in crate::gui_core::gui_library) fn ensure_checked_member_root(
    app: &mut App,
    gui: &mut GuiClientState,
    lead: usize,
) -> bool {
    let members = checked_members(app, gui, lead);
    if members
        .iter()
        .any(|member| matches!(gui.emby_roots.get(member), Some(GuiEmbyRootItems::Loading)))
    {
        return false;
    }
    let Some(member) = members
        .into_iter()
        .find(|member| !gui.emby_roots.contains_key(member))
    else {
        return false;
    };
    super::emby::fetch_emby_root_items(app, gui, member);
    gui.emby_roots.contains_key(&member)
}

/// Order a union list by display name, ties by id (design D4): the order the
/// Shows union and the name-sorted Emby union share.
pub(in crate::gui_core::gui_library) fn sort_union_by_name(items: &mut [&EmbyItem]) {
    items.sort_by_cached_key(|item| {
        (
            gui_title_sort_key(effective_sort_str(item)),
            item.id.clone(),
        )
    });
}

impl GuiCore {
    /// A non-Music aggregate destination's union list (design D3, D4): the
    /// checked members' loaded root items in one list, ordered by the
    /// destination's current sort, with the member selector in the header. A
    /// member whose list has not landed contributes no row and keeps the list
    /// loading; a failed member contributes no row either. The sort, the rail,
    /// and the row shape are the single library's own rules over the union.
    pub(in crate::gui_core::gui_library) fn emby_aggregate_projection(
        &mut self,
        lead: usize,
    ) -> GuiEmbyProjection {
        let RootUnion {
            mut items,
            loading,
            any_failed: failed,
            ..
        } = root_union(&self.app, &self.gui, lead);
        let sort_frame =
            super::list_sort::list_sort_frame(&self.app, &self.gui, GuiSortTarget::Library(lead));
        let sort = sort_frame.active;
        if sort.is_name_sort() {
            sort_union_by_name(&mut items);
        } else {
            sort.sort_by_added(&mut items);
        }
        let app = &self.app;
        let layout = list_layout(app, &self.gui, GuiLayoutList::Library(lead));
        let rows: Vec<GuiEmbyRow> = items
            .into_iter()
            .map(|item| {
                plain_row(
                    app,
                    layout,
                    item,
                    sort.rail_letter(effective_sort_str(item)),
                )
            })
            .collect();
        let collections = super::collection_command::collections(
            &self.app,
            &self.gui,
            GuiCollectionTarget::EmbyLibraries(lead),
        );
        let collection_names = collections.selected_names();
        let selected = self.emby_selected(lead, &rows);
        let hero = self.emby_hero_for(lead, selected.as_deref());
        GuiEmbyProjection {
            library_name: self
                .app
                .emby_library_name(lead)
                .map(str::to_string)
                .unwrap_or_default(),
            collections: Some(collections),
            collection_names,
            view: super::library_view::library_view(&self.gui, lead),
            loading,
            failed,
            rows,
            sort: Some(sort_frame),
            selected,
            hero,
            favourites: None,
        }
    }
}

/// The checked members' root stores gathered into one union (design D3, D4):
/// the loaded items de-duplicated by id, the first occurrence kept, in member
/// order and unsorted, plus what the stores that did not load say.
pub(in crate::gui_core::gui_library) struct RootUnion<'a> {
    /// The loaded items, de-duplicated.
    pub(in crate::gui_core::gui_library) items: Vec<&'a EmbyItem>,
    /// Whether a checked member's list has not landed.
    pub(in crate::gui_core::gui_library) loading: bool,
    /// Whether a checked member's fetch failed.
    pub(in crate::gui_core::gui_library) any_failed: bool,
    /// Whether a checked member's list landed.
    pub(in crate::gui_core::gui_library) any_loaded: bool,
}

/// Gather the checked members' root stores of the aggregate led by `lead`.
pub(in crate::gui_core::gui_library) fn root_union<'a>(
    app: &App,
    gui: &'a GuiClientState,
    lead: usize,
) -> RootUnion<'a> {
    let mut union = RootUnion {
        items: Vec::new(),
        loading: false,
        any_failed: false,
        any_loaded: false,
    };
    let mut seen: HashSet<&str> = HashSet::new();
    for member in checked_members(app, gui, lead) {
        match gui.emby_roots.get(&member) {
            Some(GuiEmbyRootItems::Loaded(member_items)) => {
                union.any_loaded = true;
                for item in member_items {
                    if seen.insert(item.id.as_str()) {
                        union.items.push(item);
                    }
                }
            }
            Some(GuiEmbyRootItems::Loading) | None => union.loading = true,
            Some(GuiEmbyRootItems::Failed) => union.any_failed = true,
        }
    }
    union
}

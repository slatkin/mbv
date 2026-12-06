//! The GUI Library's Music collection store (add-gui-library-panel design D5):
//! per Grouped Music library, the selected collection set and the album list
//! each group loaded. The fetch itself is the core's group album intent
//! (add-subsonic-service design D2), which lands its neutral rows in the store
//! rather than in `nav_stack`, so the TUI's navigation state and fetches do not
//! change. The selection is All or a set of checked groups
//! (gui-collection-dropdown design D1, D2, D11).

use mbv_config::GuiGroupPick;
use mbv_music_model::MusicAlbum;

use super::aggregate::{aggregate_members, member_scopes};
use super::collection::{GuiCollectionNoun, GuiCollectionSelection, GuiCollectionSet};
use super::collection_command::{CollectionRejection, GuiCollectionSite};
use super::emby_aggregate::member_keys;
use super::tabs::{GuiDestinationKind, MusicDestination};
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// One group's album list in the store (design D5): a group's first selection
/// starts its fetch, a loaded list lives for the session, and a failed list
/// stays failed until a selection change puts the group back in the selection
/// ([`GuiCore::install_gui_library_collection`] drops the failed marks, so the
/// ensure step starts the fetch again).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GuiGroupAlbums {
    /// The group's album fetch is in flight.
    Loading,
    /// The whole album list, paged to completion, as the Service's neutral
    /// rows (add-subsonic-service design D2, D3).
    Loaded(Vec<MusicAlbum>),
    /// The group's fetch failed.
    Failed,
}

/// Install the collection set of the Grouped Music library `lib_idx` over the
/// `App` the GUI core owns (gui-collection-dropdown design D2, D11): the one
/// entry every selection change goes through, so the Hero's album carries
/// across the change. While the new selection is All or several groups, the
/// session union pick takes the album the Hero showed under the previous
/// selection, so the Hero keeps it while the new union holds it; one checked
/// group resolves through its kept pick instead, so nothing carries. The
/// checked groups' album fetches start through the ensure step, one at a time.
pub(crate) fn install_library_collection(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    set: GuiCollectionSet,
) {
    // The previous selection as the projection paints it: the effective set,
    // not the raw stored entry, so a set the catalog trimmed (one of two
    // checked groups dropped) carries through the one group's kept pick.
    let previous = super::projection::effective_music_set(app, gui, dest);
    let next_single = matches!(&set, GuiCollectionSet::Checked(keys) if keys.len() == 1);
    if !next_single && let Some(album_id) = hero_album_under(app, gui, dest, &previous) {
        gui.music_union_picks.insert(dest, album_id);
    }
    gui.library_groups
        .insert(dest, GuiCollectionSelection { set });
    clear_failed_music_groups(app, gui, dest);
    run_destination_open(app, gui, GuiDestinationKind::Music { dest });
}

/// Run one destination's ordered load pass (gui-one-destination-ensure design
/// D1): the pass is the GUI core's, so the collection install reaches it by
/// handing the core the App it holds.
fn run_destination_open(app: &mut App, gui: &mut GuiClientState, kind: GuiDestinationKind) {
    let mut core =
        crate::gui_core::GuiCore::new(std::mem::replace(app, mbv_client_core::handoff_app()));
    // The caller's own state moves into the core and back, so the pass sees
    // the selection it just installed and the caller keeps the state.
    *core.gui_state_mut() = std::mem::take(gui);
    core.ensure_gui_destination(kind);
    // The core's two halves take back separately: the pass kept none of them.
    *gui = std::mem::take(core.gui_state_mut());
    *app = core.into_app();
}

/// Drop the failed album marks of `lib_idx`'s selected collections (design
/// D5): a selection change is the one refetch trigger, so a hard failure never
/// retries on every frame. The ensure step then starts the cleared
/// collections' fetches again, one at a time. A single library's collections
/// are its groups under the library's index; an aggregate's are its selected
/// members under each member's own index (change `aggregate-libraries`
/// design D3).
fn clear_failed_music_groups(app: &App, gui: &mut GuiClientState, dest: MusicDestination) {
    for (store, key) in super::projection::music_source_keys(app, gui, dest) {
        let Some(groups) = gui.music_albums.get_mut(&store) else {
            continue;
        };
        if matches!(groups.get(&key), Some(GuiGroupAlbums::Failed)) {
            groups.remove(&key);
        }
    }
}

/// The album the Hero showed under `set` (gui-collection-dropdown design D11),
/// from the kept picks and the loaded store lists alone: one checked
/// collection's kept pick, else that collection's first loaded album; All or
/// several collections' union pick, and nothing else — a carry must never seed
/// an album the Hero did not show, so a several-checked selection with no union
/// pick carries none and resolution falls through to the union's first album.
/// The one checked collection's list is read from its own store slot: a single
/// library's group under the library's index, an aggregate member's list under
/// the member's own index (change `aggregate-libraries` design D3). `None`
/// while no album is known.
fn hero_album_under(
    app: &App,
    gui: &GuiClientState,
    dest: MusicDestination,
    set: &GuiCollectionSet,
) -> Option<String> {
    match set {
        GuiCollectionSet::Checked(keys) if keys.len() == 1 => {
            if let Some(pick) = gui.library_picks.get(&(dest, keys[0].clone())) {
                return Some(pick.clone());
            }
            let (store, key) = super::projection::music_source_keys(app, gui, dest)
                .into_iter()
                .find(|(_, key)| key == &keys[0])?;
            match gui
                .music_albums
                .get(&store)
                .and_then(|groups| groups.get(&key))
            {
                Some(GuiGroupAlbums::Loaded(albums)) => {
                    albums.first().map(|album| album.id.clone())
                }
                Some(GuiGroupAlbums::Loading | GuiGroupAlbums::Failed) | None => None,
            }
        }
        _ => gui.music_union_picks.get(&dest).cloned(),
    }
}

/// Why a collection command cannot apply to `lib_idx` at all (design D5, D6):
/// the library index names no tab, or the destination is not a Grouped Music
/// library. The key-level rule is [`collection_reject_reason`]'s own.
fn library_collection_target_reject_reason(app: &App, lib_idx: usize) -> Option<&'static str> {
    if lib_idx >= app.emby_library_count() {
        return Some("the library index names no tab");
    }
    if !app.is_grouped_music_library(lib_idx) {
        return Some("the destination is not a Grouped Music library");
    }
    None
}

/// Why the collection key `group_id` cannot apply to `lib_idx` (design D5,
/// D6): the library itself cannot serve a collection command, or the catalog
/// holds no collection `group_id` (a stale frame's key). For an aggregate the
/// key is a member library id; for a single library it is a group id. A group
/// list that has not landed yet admits the key, because the list is what would
/// name it stale.
fn collection_reject_reason(app: &App, lib_idx: usize, group_id: &str) -> Option<&'static str> {
    if let Some(reason) = library_collection_target_reject_reason(app, lib_idx) {
        return Some(reason);
    }
    if aggregate_members(app, lib_idx).is_some() {
        return if member_keys(app, lib_idx).contains(&group_id) {
            None
        } else {
            Some("the library is not one of the aggregate's members")
        };
    }
    let level = super::launch::music_group_level(app, lib_idx)?;
    if level.items.iter().any(|group| group.id == group_id) {
        None
    } else {
        Some("the group is not one of the library's collections")
    }
}

/// Start `group_id`'s album fetch when the store holds no list for it over the
/// `App` the GUI core owns (design D5): the Client core thread never fetches,
/// and the completion lands in the store outside `nav_stack`. The fetch itself
/// is the core's group album intent, which names the library it reads
/// (add-subsonic-service design D2).
pub(crate) fn fetch_group_albums(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    group_id: &str,
) {
    if matches!(
        gui.music_albums
            .get(&dest)
            .and_then(|groups| groups.get(group_id)),
        Some(GuiGroupAlbums::Loading | GuiGroupAlbums::Loaded(_))
    ) {
        return;
    }
    let Some(library) = dest.library_ref(app) else {
        // The destination names no library the Service still holds
        // (add-subsonic-service design D3), so there is no library to read and
        // the store takes no mark.
        return;
    };
    if app.emby_snapshot().is_none() {
        // The no-client condition is not a fetch failure (design D5): the
        // group stays un-fetched, with no store mark, and a later frame's
        // ensure starts the fetch once the client exists. A mark here would
        // leave the fetch terminal with no retry but a user press, and a
        // synchronous store change inside the Library section's build would
        // change the built content between collects with no mark.
        return;
    }
    gui.music_albums
        .entry(dest)
        .or_default()
        .insert(group_id.to_string(), GuiGroupAlbums::Loading);
    app.music_fetch_group_albums(&library, group_id);
}

/// Refetch `group_id`'s album list over the `App` the GUI core owns (design
/// D8): with no loaded list the refetch clears the group's failed mark and
/// takes the first-load path, and with a loaded list it keeps that list in
/// place and starts the fetch, recording the group in the in-flight set so a
/// second refetch while that fetch runs starts nothing. No Emby client starts
/// nothing at all.
pub(crate) fn refetch_group_albums(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    group_id: &str,
) {
    if app.emby_snapshot().is_none() {
        // The no-client condition is not a fetch failure (design D5, D8): the
        // refetch stores no mark and starts nothing.
        return;
    }
    let loaded = matches!(
        gui.music_albums
            .get(&dest)
            .and_then(|groups| groups.get(group_id)),
        Some(GuiGroupAlbums::Loaded(_))
    );
    if !loaded {
        clear_failed_group_albums(gui, dest, group_id);
        fetch_group_albums(app, gui, dest, group_id);
        return;
    }
    let Some(library) = dest.library_ref(app) else {
        // The destination names no library the Service still holds
        // (add-subsonic-service design D3), so nothing refreshes and the
        // in-flight set takes no entry.
        return;
    };
    if !gui
        .music_albums_refreshing
        .insert((dest.lib_idx, group_id.to_string()))
    {
        return;
    }
    app.music_fetch_group_albums(&library, group_id);
}

/// Clear one group's failed mark (design D8): a refetch of a store with no
/// loaded list is the user's retry, so the first-load path starts the group
/// again.
fn clear_failed_group_albums(gui: &mut GuiClientState, dest: MusicDestination, group_id: &str) {
    let Some(groups) = gui.music_albums.get_mut(&dest) else {
        return;
    };
    if matches!(groups.get(group_id), Some(GuiGroupAlbums::Failed)) {
        groups.remove(group_id);
    }
}

/// The Music destination's collection-command site
/// (gui-collection-dropdown design D5): the destination-level and stale-key
/// rejects, the group or member catalog, and the one selection install the
/// shared collection path calls. An aggregate destination's members replace
/// its groups (change `aggregate-libraries` design D3). The selection stores
/// key by the destination itself; the catalog reads beside them are Emby's,
/// and only an Emby Music destination reaches them today (add-subsonic-service
/// design D13).
pub(super) struct GuiMusicCollectionSite(pub(super) MusicDestination);

impl GuiCollectionSite for GuiMusicCollectionSite {
    fn noun(&self) -> GuiCollectionNoun {
        GuiCollectionNoun::Groups
    }

    fn noun_for(&self, app: &App) -> GuiCollectionNoun {
        if aggregate_members(app, self.0.lib_idx).is_some() {
            GuiCollectionNoun::Libraries
        } else {
            GuiCollectionNoun::Groups
        }
    }

    fn present(&self, app: &App) -> Option<impl Fn(&str) -> bool> {
        // A single library's groups, or an aggregate destination's member
        // libraries (design D3): the keys a group id or a member library id.
        let keys: Vec<&str> = if aggregate_members(app, self.0.lib_idx).is_some() {
            member_keys(app, self.0.lib_idx)
        } else {
            let level = super::launch::music_group_level(app, self.0.lib_idx)?;
            if level.loading {
                return None;
            }
            level.items.iter().map(|group| group.id.as_str()).collect()
        };
        Some(move |key: &str| keys.contains(&key))
    }

    fn scopes(&self, app: &App) -> impl IntoIterator<Item = (String, String)> {
        if aggregate_members(app, self.0.lib_idx).is_some() {
            return member_scopes(app, self.0.lib_idx);
        }
        super::projection::music_groups(app, self.0)
    }

    fn stored_set<'a>(&self, gui: &'a GuiClientState) -> &'a GuiCollectionSet {
        gui.library_groups
            .get(&self.0)
            .map_or(&GuiCollectionSet::ALL, |stored| &stored.set)
    }

    fn has_stored_selection(&self, gui: &GuiClientState) -> bool {
        gui.library_groups.contains_key(&self.0)
            || gui
                .library_picks
                .keys()
                .any(|(pick_dest, _)| *pick_dest == self.0)
    }

    fn saved_picks(&self, gui: &GuiClientState) -> Vec<GuiGroupPick> {
        let mut picks: Vec<GuiGroupPick> = gui
            .library_picks
            .iter()
            .filter(|((pick_dest, _), _)| *pick_dest == self.0)
            .map(|((_, group_id), album_id)| GuiGroupPick {
                group_id: group_id.clone(),
                album_id: album_id.clone(),
            })
            .collect();
        picks.sort_by(|a, b| a.group_id.cmp(&b.group_id));
        picks
    }

    fn install_picks(&self, _app: &mut App, gui: &mut GuiClientState, picks: &[GuiGroupPick]) {
        for pick in picks {
            gui.library_picks
                .entry((self.0, pick.group_id.clone()))
                .or_insert_with(|| pick.album_id.clone());
        }
    }

    fn reject_destination(&self, app: &App) -> Option<CollectionRejection> {
        library_collection_target_reject_reason(app, self.0.lib_idx).map(|reason| {
            CollectionRejection::Ignored(format!("library {}: {reason}", self.0.lib_idx))
        })
    }

    fn reject_key(&self, app: &App, key: &str) -> Option<CollectionRejection> {
        // A group list that has not landed admits the key: the list is what
        // would name it stale.
        collection_reject_reason(app, self.0.lib_idx, key).map(|reason| {
            CollectionRejection::Ignored(format!("library {}: {reason}", self.0.lib_idx))
        })
    }

    fn log_toggle(&self, key: &str) {
        tracing::info!(
            name: "gui_library.collections.toggle",
            target: "gui_library",
            library_index = self.0.lib_idx,
            group = %key,
            "the selected collection changed"
        );
    }

    fn install_set(&self, app: &mut App, gui: &mut GuiClientState, set: GuiCollectionSet) {
        // The one install every selection change takes, aggregate or single:
        // the Hero carry and the failed-mark clearing read the set through the
        // destination's own source mapping, and the install's open pass opens
        // the aggregate's selected members and starts their fetches (change
        // `aggregate-libraries` design D3).
        install_library_collection(app, gui, self.0, set);
    }
}

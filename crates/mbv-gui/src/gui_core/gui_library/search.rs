//! The GUI Library's Search data path (add-gui-library-panel design D12, row
//! 12.1; change `expand-global-search-services` design D2): the store the core
//! owns — the live query, its fence, the scope it searches, and one slot per
//! Service — and the query, close, activate, and drain actions the GUI's
//! top-bar field and tick host run.
//!
//! Global Search asks every Service the scope names at once, one independent
//! worker per Service, and every answer carries the id of the query that asked.
//! A Service's answer fills that Service's own slot, so a frame paints what has
//! arrived and a slow server never holds a fast one's hits back. Feeds answers
//! on the calling thread from what the Feeds tab already holds, so its hits
//! reach the store on the tick that asked instead of flashing a spinner for a
//! frame that had the hits all along.
//!
//! Each Client owns its own `App` and therefore its own channel pair, so one
//! host is the only drainer of its channel: the GUI tick host drains it into
//! this store, and the TUI's shell drains it into the mounted
//! `SearchSidebarComponent`. Neither can starve the other, and the TUI never
//! reads this store.

pub(super) mod neutral;
pub(super) mod resolve;

use std::collections::BTreeMap;

use mbv_ui_model::search_sidebar::{
    GlobalSearchHit, GlobalSearchResponse, SearchScope, SearchService,
};

use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// One Service's slot in the Search store (design D2): its worker is out, it
/// answered with the hits it found, or it failed with the reason it reported.
#[derive(Clone, Debug, PartialEq)]
pub enum ServiceSearchState {
    /// The query is out: the worker has not answered yet.
    Loading,
    /// The Service answered, holding the hits it found — possibly none, which
    /// paints no Service Group heading.
    Loaded(Vec<GlobalSearchHit>),
    /// The Service failed, holding the reason it reported.
    Failed(String),
}

/// The GUI Library's Search store (design D2).
///
/// The live query, the fence every answer carries, the scope the query
/// searches, and one slot per Service it asked. The core owns it, so the frame
/// carries it back; the GUI mounts no search surface to hold this state, as the
/// TUI's `SearchSidebarComponent` does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuiSearchStore {
    /// The fence every answer carries: bumped on every query text change and
    /// never on a scope change, so an answer to a superseded query is discarded
    /// while the answers to the live one apply.
    pub(crate) query_id: u64,
    /// The live query text, empty while no query is open.
    pub(crate) query: String,
    /// The Services the query searches. `All` until the user narrows it, and
    /// `All` again once a close or an activation ends the search.
    pub(crate) scope: SearchScope,
    /// One slot per Service the query asked, in the canonical order
    /// `SearchService::ALL` lists them in. A Service the scope left behind keeps
    /// its slot, so widening the scope back reuses what already landed instead
    /// of asking again. A failed slot is the exception: it is asked again, so
    /// one timeout does not stay painted while the query text is unchanged.
    pub(crate) services: BTreeMap<SearchService, ServiceSearchState>,
}

impl GuiSearchStore {
    /// The hit `key` names, across the Service slots whether or not the live
    /// scope paints them: the row a Search results press opened the row menu
    /// for, whose menu outlives a later scope change.
    #[must_use]
    pub(crate) fn hit_by_key(&self, key: &str) -> Option<&GlobalSearchHit> {
        self.services.values().find_map(|state| match state {
            ServiceSearchState::Loaded(hits) => hits.iter().find(|hit| hit.key == key),
            ServiceSearchState::Loading | ServiceSearchState::Failed(_) => None,
        })
    }
}

/// One Service's Group of hits (design D2): the heading the frame paints and
/// the rows under it, in the order the Service answered them.
#[derive(Clone, Debug, PartialEq)]
pub struct GuiSearchGroup {
    /// The Service that answered, and the heading the group paints.
    pub service: SearchService,
    /// The hits the Service found, in its own order.
    pub rows: Vec<GlobalSearchHit>,
}

/// The Search projection the GUI Library panel paints (design D2): the live
/// query and the Service Groups that hold a hit, in the canonical Service
/// order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuiSearchProjection {
    /// The query the field shows: the store's live query, empty when no query
    /// is open.
    pub query: String,
    /// The Service Groups that hold at least one hit, in the canonical order.
    /// A Service that answered with no hit paints no heading, so the frame
    /// never shows a heading over nothing.
    pub groups: Vec<GuiSearchGroup>,
    /// Whether the results are still out with nothing to paint: true only while
    /// a scoped Service is loading and no scoped Service has a hit, so the
    /// loading notice never covers rows that already arrived.
    pub loading: bool,
    /// Whether every scoped Service failed — the one case the failure notice
    /// paints, so one Service's failure never hides another's hits.
    pub failed: bool,
}

impl GuiSearchProjection {
    /// The hit `key` names, or `None` for a key no group holds. A Service
    /// heading's key and a spacer's key name no hit, so they press nothing.
    #[must_use]
    pub fn row_by_key(&self, key: &str) -> Option<&GlobalSearchHit> {
        self.groups
            .iter()
            .flat_map(|group| &group.rows)
            .find(|hit| hit.key == key)
    }
}

impl GuiCore {
    /// Send a query from the GUI's Search field (design D2), or clear the
    /// results on an empty one.
    ///
    /// A non-empty query asks every Service the scope names; each answer lands
    /// on the App's search channel and the tick host applies it through
    /// [`GuiCore::drain_gui_search_results`]. A Client whose Services hold no
    /// content has nothing to ask, so the frame paints the empty landing rather
    /// than a spinner that never settles.
    pub fn gui_search_query(&mut self, query: String, scope: SearchScope) {
        search_query(&mut self.app, &mut self.gui, query, scope);
    }

    /// Close the GUI's Search results (row 12.1): Esc in the field.
    pub fn gui_search_close(&mut self) {
        search_close(&mut self.gui);
    }

    /// Activate a result (design D2): Enter on the row, a press, or the
    /// double-click a window sends with this same command.
    ///
    /// The activation hands the hit's own target to `App::find_in_library`, so
    /// the destination settles the landing and paints it (Invariant 45), and
    /// the results close as the TUI's sidebar dismiss unmounts them. The GUI
    /// takes no overlay request: `pending_overlay` stays as it was, because no
    /// Client-side overlay mounts from this command (design D2, the GUI fronts
    /// its own results). A key no stored hit carries is a stale frame's row and
    /// navigates nowhere.
    pub fn gui_search_activate(&mut self, key: &str) {
        search_activate(&mut self.app, &mut self.gui, key);
    }

    /// Apply the landed search answers to the store (design D2): the GUI tick
    /// host's drain, in place of the TUI shell's `Model::drain_search_results`.
    ///
    /// The TUI's drain stays the TUI's: it downcasts the mounted component and
    /// pushes the results there. This entry is the App-side half the GUI host
    /// runs instead, because no component is mounted in that Client.
    /// Returns whether an answer applied — a stale one changes nothing.
    pub fn drain_gui_search_results(&mut self) -> bool {
        drain_search_results(&mut self.app, &mut self.gui)
    }

    /// The Search projection the GUI Library panel paints (design D2), or
    /// `None` at once while the store holds no query and no Service slot: a
    /// closed field projects nothing, so the frame rides it as `null`.
    #[must_use]
    pub fn gui_search_projection(&self) -> Option<GuiSearchProjection> {
        search_projection(&self.gui)
    }

    /// The Search results' neutral list frame, `None` while the field is
    /// closed: the one section the window's results paint.
    #[must_use]
    pub fn gui_search_list_frame(&self) -> Option<crate::bridge::frame::list::GuiListFrame> {
        self.gui_search_projection()
            .map(|projection| self::neutral::list_frame(&projection))
    }

    /// The Search results' list identity: the id a result's `GuiListAct` names.
    #[must_use]
    pub(crate) fn gui_search_list_id() -> crate::bridge::frame::list::GuiListId {
        self::neutral::list_id()
    }

    /// The command one Search results act runs: a plain press and the
    /// double-click open the item the row names, and a right press runs none of
    /// that (`press`).
    pub(crate) fn resolve_search_list(
        &self,
        press: crate::bridge::intent::GuiPressMode,
        act: &crate::bridge::intent::GuiListAct,
    ) -> Option<super::GuiLibraryCommand> {
        let projection = self.gui_search_projection()?;
        self::resolve::resolve(&projection, press, act)
    }
}

/// Send a query from the GUI's Search field over the `App` the GUI core owns
/// (design D2). An empty query clears the results and keeps the scope a close
/// would reset, and a non-empty one asks the Services the scope names.
pub(crate) fn search_query(
    app: &mut App,
    gui: &mut GuiClientState,
    query: String,
    scope: SearchScope,
) {
    if query.trim().is_empty() {
        gui.search.query.clear();
        gui.search.services.clear();
        return;
    }
    let targets = target_services(app, scope);
    if query != gui.search.query {
        gui.search.query_id = gui.search.query_id.saturating_add(1);
        gui.search.services.clear();
        gui.search.query = query;
    }
    gui.search.scope = scope;
    for service in targets {
        dispatch(app, &mut gui.search, service);
    }
}

/// The Services `scope` asks, in the canonical order: every searchable Service
/// for `All`, else the one Service when it is searchable — and none while the
/// Client's Services hold no content to search.
fn target_services(app: &App, scope: SearchScope) -> Vec<SearchService> {
    let searchable = app.searchable_services();
    match scope {
        SearchScope::All => searchable,
        SearchScope::Service(service) => searchable
            .into_iter()
            .filter(|searchable| *searchable == service)
            .collect(),
    }
}

/// Put `service`'s answer in its slot, asking it only while it is out or has
/// landed: a Service that answered or is still out runs no request (design D2),
/// so a scope change asks only the Services it adds. A Service that failed is
/// asked again — the user picking the scope back is the retry — because its
/// slot goes back to loading under the live query's own fence, so the retry's
/// answer is the live query's and lands (PR 1165 review). Feeds answers here on
/// the calling thread, so its hits are in the store before this tick ends.
fn dispatch(app: &App, store: &mut GuiSearchStore, service: SearchService) {
    if matches!(
        store.services.get(&service),
        Some(ServiceSearchState::Loading | ServiceSearchState::Loaded(_))
    ) {
        return;
    }
    if service == SearchService::Feeds {
        let hits = app.search_feeds_in_memory(&store.query);
        store
            .services
            .insert(service, ServiceSearchState::Loaded(hits));
        return;
    }
    store.services.insert(service, ServiceSearchState::Loading);
    app.spawn_global_search_for_service(store.query_id, service, store.query.clone());
}

/// Close the GUI's Search results (row 12.1): the live query, its slots, and
/// its scope go, so the next query starts clean and searches every Service.
pub(crate) fn search_close(gui: &mut GuiClientState) {
    reset(&mut gui.search);
}

/// Activate a result over the `App` the GUI core owns (design D2): a stored hit
/// navigates to its own target, and a key no scoped hit carries is a stale
/// frame's row.
pub(crate) fn search_activate(app: &mut App, gui: &mut GuiClientState, key: &str) {
    let Some(target) = search_projection(gui)
        .and_then(|projection| projection.row_by_key(key).map(|hit| hit.target.clone()))
    else {
        super::log_stale_library_item("searchActivate", key);
        return;
    };
    reset(&mut gui.search);
    gui.search_reset_epoch = gui.search_reset_epoch.saturating_add(1);
    app.find_in_library(target);
}

/// Apply the landed answers to the store over the `App` the GUI core owns
/// (design D2): every answer the channel holds, oldest first. Returns whether
/// one applied.
pub(crate) fn drain_search_results(app: &mut App, gui: &mut GuiClientState) -> bool {
    let mut applied = false;
    while let Some(response) = app.try_recv_search_result() {
        applied |= apply_search_response(gui, response);
    }
    applied
}

/// The Search projection over the `App` the GUI core owns (design D2), or
/// `None` while the store holds no query and no slot.
#[must_use]
pub(crate) fn search_projection(gui: &GuiClientState) -> Option<GuiSearchProjection> {
    let store = &gui.search;
    if store.query.trim().is_empty() && store.services.is_empty() {
        return None;
    }
    let mut groups: Vec<GuiSearchGroup> = Vec::new();
    let mut any_loading = false;
    let mut scoped = 0_usize;
    let mut failed = 0_usize;
    for service in SearchService::ALL {
        if !in_scope(store.scope, service) {
            continue;
        }
        let Some(state) = store.services.get(&service) else {
            continue;
        };
        scoped += 1;
        match state {
            ServiceSearchState::Loading => any_loading = true,
            ServiceSearchState::Loaded(hits) if !hits.is_empty() => {
                groups.push(GuiSearchGroup {
                    service,
                    rows: hits.clone(),
                });
            }
            ServiceSearchState::Loaded(_) => {}
            ServiceSearchState::Failed(_) => failed += 1,
        }
    }
    Some(GuiSearchProjection {
        query: store.query.clone(),
        loading: any_loading && groups.is_empty(),
        failed: scoped > 0 && failed == scoped,
        groups,
    })
}

/// Apply one landed answer (design D2). An answer to a superseded query changes
/// nothing — keystrokes can dispatch a newer query while an older one is still
/// out, so responses race on arrival order — and neither does an answer that
/// arrives after a close or an activation emptied the store. An answer to the
/// live query fills its Service's slot, or records the failure and logs it.
fn apply_search_response(gui: &mut GuiClientState, response: GlobalSearchResponse) -> bool {
    let store = &mut gui.search;
    if store.query.trim().is_empty() || response.query_id != store.query_id {
        return false;
    }
    let service = response.service;
    let state = match response.result {
        Ok(hits) => ServiceSearchState::Loaded(hits),
        Err(error) => {
            tracing::info!(
                name: "search.service.failed",
                target: "gui_library",
                query = %store.query,
                service = service.display_name(),
                error = %error,
                "the GUI Global Search Service failed"
            );
            ServiceSearchState::Failed(error)
        }
    };
    store.services.insert(service, state);
    true
}

/// Close or activation's reset (design D2): the live query, its slots, and its
/// scope all go, while the fence stays monotonic so an answer to the closed
/// query is still discarded.
fn reset(store: &mut GuiSearchStore) {
    *store = GuiSearchStore {
        query_id: store.query_id,
        ..GuiSearchStore::default()
    };
}

/// Whether `service` is one the live scope searches.
fn in_scope(scope: SearchScope, service: SearchService) -> bool {
    match scope {
        SearchScope::All => true,
        SearchScope::Service(scoped) => scoped == service,
    }
}

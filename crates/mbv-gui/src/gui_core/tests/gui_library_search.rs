//! Tests of the GUI Library's Search data path (add-gui-library-panel design
//! D12, row 12.1; change `expand-global-search-services` design D2): each
//! Service's answer lands in its own slot, the groups paint in the canonical
//! Service order, an answer to a superseded query changes nothing, a scope
//! change asks only the Services it adds, a failed Service is asked again, and
//! an activation ends the search on `All` scope with the window's reset
//! counter bumped.
//!
//! The answer boundary is the App's own search channel, so a test owns every
//! hit it asserts and no worker thread or network runs behind it. Feeds is the
//! one Service a test drives through the real dispatch, because it answers on
//! the calling thread from what the Feeds tab already holds.

use super::*;
use crate::gui_core::gui_library::ServiceSearchState;
use mbv_config::FeedSubscription;
use mbv_queue::FeedKind;
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::search_sidebar::{GlobalSearchHit, SearchScope, SearchService};

/// One hit of `service`, keyed by its own Service-qualified key. The target is
/// the Emby item the key names: the tests assert the key a row carries and the
/// navigation it runs, not the landing a target kind settles.
fn hit(service: SearchService, key: &str, title: &str) -> GlobalSearchHit {
    GlobalSearchHit {
        key: key.to_owned(),
        title: title.to_owned(),
        subtitle: service.display_name().to_owned(),
        target: FindInLibraryRequest::Emby {
            item_id: key.to_owned(),
            item_type: "Movie".to_owned(),
        },
        menu_item: None,
    }
}

/// A subscription whose name matches the tests' `news` query, so a Feeds query
/// answers with one hit.
fn news() -> FeedSubscription {
    FeedSubscription {
        name: "News".to_owned(),
        url: "https://example.test/news".to_owned(),
        kind: FeedKind::Audio,
    }
}

/// A second subscription the `news` query matches too, so a Feeds answer that
/// ran again would hold two hits instead of one.
fn news_daily() -> FeedSubscription {
    FeedSubscription {
        name: "News Daily".to_owned(),
        url: "https://example.test/news-daily".to_owned(),
        kind: FeedKind::Audio,
    }
}

/// A stub `GuiCore` whose Search field has sent `query` on `scope`. The stub
/// holds no Service content, so the query asks nothing and every test owns the
/// answers it lands.
fn queried(scope: SearchScope) -> GuiCore {
    let mut core = GuiCore::new(make_app_stub());
    core.gui_search_query("blue".to_owned(), scope);
    core
}

/// A stub `GuiCore` whose Feeds Service holds `subscriptions`, seeded after the
/// core exists so the construction's launch load sees no Service.
fn feeds_core(subscriptions: Vec<FeedSubscription>) -> GuiCore {
    let mut core = GuiCore::new(make_app_stub());
    core.app_mut()
        .seed_feeds_tab_for_test(subscriptions, Vec::new());
    core
}

/// Make Audiobookshelf a searchable Service whose worker answers on the calling
/// thread: it holds a Ready state and a library, and no setup in the guarded
/// configuration, so its spawn reports the failure instead of running a request.
fn seed_searchable_audiobookshelf(core: &mut GuiCore) {
    core.app_mut().seed_audiobookshelf_libraries_for_test(vec![
        mbv_audiobookshelf::AudiobookshelfLibrary {
            id: "lib-abs-books".to_owned(),
            name: "Audiobooks".to_owned(),
            media_type: "book".to_owned(),
        },
    ]);
    core.app_mut()
        .seed_audiobookshelf_service_state_for_test(mbv_core::service_runtime::ServiceState::Ready);
}

/// The projection of a store that holds a query or a slot. An empty store
/// projects nothing, so a test that expects a projection reads it through here.
fn projected(core: &GuiCore) -> GuiSearchProjection {
    core.gui_search_projection()
        .expect("the store holds a query or a slot")
}

/// The Service each painted Group belongs to, in paint order.
fn group_services(core: &GuiCore) -> Vec<SearchService> {
    projected(core)
        .groups
        .iter()
        .map(|group| group.service)
        .collect()
}

/// Contract (design D2): the drain fills the answering Service's own slot, and
/// the projection paints its hits under that Service's group.
#[test]
fn a_landed_answer_projects_its_hits_under_its_service_group() {
    let mut core = queried(SearchScope::All);
    let query_id = core.gui.search.query_id;
    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Emby,
        vec![
            hit(SearchService::Emby, "emby:1", "Blue Train"),
            hit(SearchService::Emby, "emby:2", "Blue"),
        ],
    );

    assert!(core.drain_gui_search_results(), "the answer applied");

    let projection = projected(&core);
    assert_eq!(projection.query, "blue");
    assert!(!projection.loading);
    assert!(!projection.failed);
    assert_eq!(projection.groups.len(), 1);
    assert_eq!(projection.groups[0].service, SearchService::Emby);
    assert_eq!(
        projection.groups[0]
            .rows
            .iter()
            .map(|hit| (hit.key.as_str(), hit.title.as_str()))
            .collect::<Vec<_>>(),
        [("emby:1", "Blue Train"), ("emby:2", "Blue")]
    );
}

/// Contract (design D2): every Service's answer lands on its own arrival, and
/// the groups paint in the canonical Service order rather than the order the
/// answers arrived in.
#[test]
fn answers_merge_progressively_in_the_canonical_service_order() {
    let mut core = queried(SearchScope::All);
    let query_id = core.gui.search.query_id;

    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Subsonic,
        vec![hit(SearchService::Subsonic, "sub:album:f:1", "Blue")],
    );
    assert!(core.drain_gui_search_results());
    assert_eq!(
        group_services(&core),
        [SearchService::Subsonic],
        "the first answer paints at once"
    );

    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Emby,
        vec![hit(SearchService::Emby, "emby:1", "Blue Train")],
    );
    assert!(core.drain_gui_search_results());
    assert_eq!(
        group_services(&core),
        [SearchService::Emby, SearchService::Subsonic],
        "the second answer merges ahead of the first's Service"
    );

    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Audiobookshelf,
        vec![hit(
            SearchService::Audiobookshelf,
            "abs:book:1",
            "Blue Book",
        )],
    );
    assert!(core.drain_gui_search_results());
    assert_eq!(
        group_services(&core),
        [
            SearchService::Emby,
            SearchService::Audiobookshelf,
            SearchService::Subsonic
        ]
    );
}

/// Contract (design D2): a Service that answered with no hit paints no group,
/// so the frame never shows a heading over nothing.
#[test]
fn a_service_that_found_nothing_paints_no_group() {
    let mut core = queried(SearchScope::All);
    let query_id = core.gui.search.query_id;
    core.app_mut()
        .send_gui_search_result_for_test(query_id, SearchService::Emby, Vec::new());

    assert!(core.drain_gui_search_results());

    let projection = projected(&core);
    assert_eq!(projection.groups, Vec::new());
    assert!(
        !projection.loading,
        "the answer settled every query it asked"
    );
    assert!(!projection.failed, "an empty answer is no failure");
}

/// Contract (design D2): an answer carrying an older query's id changes
/// nothing, and the live query's own answer still applies.
#[test]
fn an_answer_to_a_superseded_query_is_discarded() {
    let mut core = queried(SearchScope::All);
    let superseded = core.gui.search.query_id;
    core.gui_search_query("jazz".to_owned(), SearchScope::All);
    let live = core.gui.search.query_id;
    assert_eq!(live, superseded + 1, "a new query text bumps the fence");

    core.app_mut().send_gui_search_result_for_test(
        superseded,
        SearchService::Emby,
        vec![hit(SearchService::Emby, "emby:9", "Rocks")],
    );
    assert!(
        !core.drain_gui_search_results(),
        "the superseded answer applied"
    );
    assert_eq!(projected(&core).groups, Vec::new());

    core.app_mut().send_gui_search_result_for_test(
        live,
        SearchService::Emby,
        vec![hit(SearchService::Emby, "emby:1", "Kind of Blue")],
    );
    assert!(core.drain_gui_search_results(), "the live answer applied");
    assert_eq!(group_services(&core), [SearchService::Emby]);
}

/// Contract (design D2): Feeds answers on the tick that asked, so its hits are
/// in the store before the drain runs and no loading line paints over them.
#[test]
fn a_feeds_query_lands_its_hits_on_the_same_tick() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);

    core.gui_search_query("news".to_owned(), SearchScope::All);

    assert!(
        matches!(
            core.gui.search.services.get(&SearchService::Feeds),
            Some(ServiceSearchState::Loaded(hits)) if hits.len() == 1
        ),
        "the slot holds Feeds' answer before the tick ends: {:?}",
        core.gui.search.services
    );
    let projection = projected(&core);
    assert_eq!(group_services(&core), [SearchService::Feeds]);
    assert!(
        !projection.loading,
        "Feeds' hits never paint behind a spinner"
    );
    assert!(
        !core.drain_gui_search_results(),
        "Feeds answers on this thread, so it posts nothing to drain"
    );
}

/// Contract (design D2): the loading line paints while a scoped Service is out
/// and no scoped Service has a hit, and never once a hit has arrived.
#[test]
fn the_loading_line_paints_only_while_no_service_has_a_hit() {
    let mut core = queried(SearchScope::All);
    let query_id = core.gui.search.query_id;
    core.gui
        .search
        .services
        .insert(SearchService::Emby, ServiceSearchState::Loading);

    let projection = projected(&core);
    assert!(projection.loading, "nothing landed, so the line paints");
    assert_eq!(projection.groups, Vec::new());
    assert!(!projection.failed);

    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Subsonic,
        vec![hit(SearchService::Subsonic, "sub:album:f:1", "Blue")],
    );
    assert!(core.drain_gui_search_results());

    let projection = projected(&core);
    assert!(
        !projection.loading,
        "a hit that arrived is never covered by the loading line"
    );
    assert_eq!(group_services(&core), [SearchService::Subsonic]);
}

/// Contract (design D2): one Service's failure keeps the other Services' hits
/// and paints no failure line.
#[test]
fn one_service_failing_keeps_the_other_services_hits() {
    let mut core = queried(SearchScope::All);
    let query_id = core.gui.search.query_id;
    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Emby,
        vec![hit(SearchService::Emby, "emby:1", "Blue Train")],
    );
    core.app_mut().send_gui_search_failure_for_test(
        query_id,
        SearchService::Subsonic,
        "Subsonic is not connected".to_owned(),
    );

    assert!(core.drain_gui_search_results(), "both answers applied");

    let projection = projected(&core);
    assert!(!projection.failed, "one failure is not every failure");
    assert_eq!(projection.groups.len(), 1);
    assert_eq!(projection.groups[0].service, SearchService::Emby);
    assert_eq!(
        core.gui.search.services.get(&SearchService::Subsonic),
        Some(&ServiceSearchState::Failed(
            "Subsonic is not connected".to_owned()
        )),
        "the failed slot records the reason the Service reported"
    );
}

/// Contract (design D2): the failure line paints only when every queried
/// Service failed, and it replaces the loading line a pending slot painted.
#[test]
fn every_queried_service_failing_paints_the_failure() {
    let mut core = queried(SearchScope::All);
    let query_id = core.gui.search.query_id;
    core.gui
        .search
        .services
        .insert(SearchService::Emby, ServiceSearchState::Loading);
    assert!(projected(&core).loading);

    core.app_mut().send_gui_search_failure_for_test(
        query_id,
        SearchService::Emby,
        "Emby is not connected".to_owned(),
    );
    core.app_mut().send_gui_search_failure_for_test(
        query_id,
        SearchService::Subsonic,
        "Subsonic is not connected".to_owned(),
    );
    assert!(core.drain_gui_search_results());

    let projection = projected(&core);
    assert!(projection.failed, "every queried Service failed");
    assert!(!projection.loading, "no worker is out any more");
    assert_eq!(projection.groups, Vec::new());
}

/// Contract (design D2): narrowing the scope to a Service that already answered
/// asks it nothing — its group is reused exactly as it landed.
#[test]
fn narrowing_the_scope_to_a_landed_service_asks_it_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    core.gui_search_query("news".to_owned(), SearchScope::All);
    let landed = projected(&core).groups;
    assert_eq!(landed.len(), 1, "Feeds answered with its subscription");
    let query_id = core.gui.search.query_id;

    // A subscription the live query matches arrives after Feeds answered: a
    // Service asked again would answer with two hits.
    core.app_mut()
        .seed_feeds_tab_for_test(vec![news(), news_daily()], Vec::new());
    core.gui_search_query(
        "news".to_owned(),
        SearchScope::Service(SearchService::Feeds),
    );

    assert_eq!(
        core.gui.search.query_id, query_id,
        "a scope change bumps no fence"
    );
    assert_eq!(
        core.gui.search.scope,
        SearchScope::Service(SearchService::Feeds)
    );
    assert_eq!(
        projected(&core).groups,
        landed,
        "the landed group is reused instead of asked again"
    );
}

/// Contract (design D2): widening the scope asks only the Services it adds, and
/// the answers that already landed stay as they are.
#[test]
fn widening_the_scope_asks_only_the_services_it_adds() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    seed_searchable_audiobookshelf(&mut core);

    core.gui_search_query(
        "news".to_owned(),
        SearchScope::Service(SearchService::Feeds),
    );
    assert_eq!(
        core.gui.search.services.keys().copied().collect::<Vec<_>>(),
        [SearchService::Feeds],
        "the narrowed scope asked Feeds alone"
    );
    let feeds = core.gui.search.services.get(&SearchService::Feeds).cloned();
    let query_id = core.gui.search.query_id;

    core.gui_search_query("news".to_owned(), SearchScope::All);

    assert_eq!(
        core.gui.search.services.get(&SearchService::Audiobookshelf),
        Some(&ServiceSearchState::Loading),
        "the widened scope asked the Service it added"
    );
    assert_eq!(
        core.gui.search.services.get(&SearchService::Feeds).cloned(),
        feeds,
        "Feeds kept its landed answer"
    );
    assert_eq!(
        core.gui.search.query_id, query_id,
        "a scope change keeps the live query's fence"
    );
    assert_eq!(group_services(&core), [SearchService::Feeds]);
}

/// Contract (design D2, PR 1165 review): a Service whose slot failed is asked
/// again when the user picks its scope again, so one timeout does not leave the
/// failure painted while the query text stays as it is. Feeds answers on the
/// calling thread, so the retry's answer is the store's before the test reads
/// it, and a subscription that arrived after the failure proves the answer is
/// the retry's own rather than the failed slot's.
#[test]
fn a_failed_service_is_asked_again_when_its_scope_is_picked_again() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    let scope = SearchScope::Service(SearchService::Feeds);
    core.gui_search_query("news".to_owned(), scope);
    core.gui.search.services.insert(
        SearchService::Feeds,
        ServiceSearchState::Failed("the Service timed out".to_owned()),
    );
    core.app_mut()
        .seed_feeds_tab_for_test(vec![news(), news_daily()], Vec::new());

    core.gui_search_query("news".to_owned(), scope);

    assert!(
        matches!(
            core.gui.search.services.get(&SearchService::Feeds),
            Some(ServiceSearchState::Loaded(hits)) if hits.len() == 2
        ),
        "picking the same scope again asks the failed Service again: {:?}",
        core.gui.search.services
    );
    assert!(
        !projected(&core).failed,
        "the retry replaces the failure the slot painted"
    );
}

/// Contract (design D2): an empty query closes the results and keeps the scope
/// a close or an activation resets.
#[test]
fn an_empty_query_closes_the_results_and_keeps_the_scope() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    core.gui_search_query(
        "news".to_owned(),
        SearchScope::Service(SearchService::Feeds),
    );
    assert!(core.gui_search_projection().is_some());

    core.gui_search_query(String::new(), SearchScope::All);

    assert_eq!(core.gui_search_projection(), None);
    assert!(core.gui.search.services.is_empty());
    assert_eq!(
        core.gui.search.scope,
        SearchScope::Service(SearchService::Feeds),
        "an empty query is no close: the scope stays"
    );
}

/// Contract (design D2, PR 1165 review): a Service that leaves the searchable
/// set hands its slot back when the window re-asks the held query, so its hits
/// stop painting under the `All` the departure reset the window to.
#[test]
fn a_departed_service_hands_its_slot_back() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    core.gui_search_query("news".to_owned(), SearchScope::All);
    assert_eq!(group_services(&core), [SearchService::Feeds]);
    // Feeds loses its last subscription, so the Service is no longer searchable.
    core.app_mut()
        .seed_feeds_tab_for_test(Vec::new(), Vec::new());

    core.gui_search_query("news".to_owned(), SearchScope::All);

    assert!(
        core.gui.search.services.is_empty(),
        "the departed Service's slot is gone: {:?}",
        core.gui.search.services
    );
    assert_eq!(
        projected(&core).groups,
        Vec::new(),
        "no row paints a Service the Client no longer searches"
    );
}

/// Contract (design D2): a close clears the query, its slots, and its scope,
/// and leaves the reset counter to the activation that is the window's cue.
#[test]
fn a_close_resets_the_scope_and_leaves_the_reset_epoch_alone() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    core.gui_search_query(
        "news".to_owned(),
        SearchScope::Service(SearchService::Feeds),
    );
    let epoch = core.gui.search_reset_epoch;
    let query_id = core.gui.search.query_id;

    core.gui_search_close();

    assert_eq!(core.gui_search_projection(), None);
    assert!(core.gui.search.services.is_empty());
    assert_eq!(core.gui.search.scope, SearchScope::All);
    assert_eq!(
        core.gui.search.query_id, query_id,
        "the fence stays monotonic"
    );
    assert_eq!(
        core.gui.search_reset_epoch, epoch,
        "a close is no activation"
    );
}

/// Contract (design D2): an answer to the closed query is discarded, because the
/// fence stays monotonic across the close.
#[test]
fn an_answer_to_a_closed_query_is_discarded() {
    let mut core = queried(SearchScope::All);
    let query_id = core.gui.search.query_id;
    core.gui_search_close();

    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Emby,
        vec![hit(SearchService::Emby, "emby:1", "Blue Train")],
    );

    assert!(
        !core.drain_gui_search_results(),
        "the closed query's answer applied"
    );
    assert_eq!(core.gui_search_projection(), None);
}

/// Contract (design D2): an activation navigates from the landed hit, closes
/// the results on `All` scope, and bumps the window's reset counter so its own
/// field empties with them. It leaves no overlay request, because the GUI
/// fronts its own results (design D2).
#[test]
fn activating_a_result_navigates_and_resets_the_search() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    core.gui_search_query(
        "news".to_owned(),
        SearchScope::Service(SearchService::Feeds),
    );
    let key = projected(&core).groups[0].rows[0].key.clone();
    let epoch = core.gui.search_reset_epoch;
    assert!(
        core.app().pending_overlay_is_none_for_test(),
        "no overlay request before"
    );

    core.gui_search_activate(&key);

    assert!(
        core.app().pending_overlay_is_none_for_test(),
        "no overlay request after"
    );
    assert_eq!(
        core.gui_search_projection(),
        None,
        "the results close, as the TUI's dismiss unmounts them"
    );
    assert_eq!(
        core.gui.search.scope,
        SearchScope::All,
        "the search ends on All scope"
    );
    assert_eq!(
        core.gui.search_reset_epoch,
        epoch + 1,
        "the window resets its own field on the next section"
    );
}

/// Contract (design D2): a key no landed hit carries is a stale frame's row — it
/// navigates nowhere and leaves the results and the reset counter alone.
#[test]
fn activating_an_unknown_key_changes_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = feeds_core(vec![news()]);
    core.gui_search_query("news".to_owned(), SearchScope::All);
    let landed = projected(&core).groups;
    let epoch = core.gui.search_reset_epoch;

    core.gui_search_activate("feed:sub:gone");

    assert!(
        core.app().pending_overlay_is_none_for_test(),
        "no overlay request"
    );
    assert_eq!(projected(&core).groups, landed, "the results stay");
    assert_eq!(core.gui.search_reset_epoch, epoch, "nothing activated");
}

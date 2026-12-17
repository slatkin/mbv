//! Tests of the GUI Library's Podcasts data path (add-gui-library-panel
//! design D12, row 10.1; change `podcasts-grouped-tree-view` design D4): an
//! open of an unloaded show catalog starts the TUI's own show-list chain, an
//! episode select stores the pick, an episode row's identity round-trips
//! through its one encoding, a play and a queue command reach the Owner under
//! the Audiobookshelf admission, a stale id changes nothing, and the tree
//! offers no collection dropdown, no sort control, no List layout, and no Fact
//! column (change `podcasts-grouped-tree-view` design D4). The Audiobookshelf
//! boundary is the lib event channel, so no request leaves the process beyond
//! a mocked loopback port's refusal and no worker outlives the assertion. The
//! data path's tests live in the `data_path` child module, so this file stays
//! within its line ceiling.

use super::*;
use crate::bridge::frame::list::{GuiChoiceKey, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::gui_core::gui_library::GuiPodcastGroup;
use mbv_queue::ServiceKind;
use mbv_ui_model::audiobookshelf_browse::{AudiobookshelfBrowseState, PodcastDetailScope};
use mbv_ui_model::feed::IncomingWindow;
use mbv_ui_msg::QueueInsertAt;
mod data_path;

/// A stub `App` whose Audiobookshelf catalog holds one book library and one
/// podcast library, with the podcast destination active and a resolvable
/// Audiobookshelf setup over a closed loopback port: the state a settled
/// Audiobookshelf startup leaves before its show pages land, with the
/// loaders' workers sending their failure class instead of hanging. The
/// caller holds the test state dir, so the secret file and the workers'
/// connection attempts stay inside the scratch path.
fn podcast_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.config_for_test(|config| {
        config.audiobookshelf_setup =
            Some(mbv_config::AudiobookshelfSetup::new("http://127.0.0.1:1"));
    });
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Audiobookshelf, "test-token")
        .expect("the secret is written under the test state dir");
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 1));
    app
}

/// The podcast browse state the seeded catalog holds for library 1.
fn podcast_state(app: &App) -> &AudiobookshelfBrowseState {
    &app.audiobookshelf_browse_states_for_test()[1]
}

/// A stub `App` whose podcast library 1 holds `shows` in the list's title
/// order, with each show's episodes cached through [`episode_cache`] — the
/// data a landed fan-out leaves.
fn projection_app() -> App {
    let mut app = podcast_app();
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A"), ("show-b", "Show B")]);
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-a",
        Some("show-a-cover"),
        &[
            (
                "a-old",
                "A Old",
                Some("The A show's older episode."),
                Some(1_700_000_000),
                Some(600.0),
            ),
            ("a-undated", "A Undated", None, None, Some(600.0)),
        ],
    );
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-b",
        Some("show-b-cover"),
        &[(
            "b-new",
            "B New",
            Some("The B show's newest episode."),
            Some(1_800_000_000),
            Some(1200.0),
        )],
    );
    app
}

/// The episode row id round-trips through its one encoding (row 10.1): the
/// length prefix keeps the pair unambiguous even when the ids hold the
/// separator, and a string of another shape decodes to nothing.
#[test]
fn the_episode_row_id_round_trips_through_its_encoding() {
    let episode = GuiPodcastEpisodeId::new("show:1".into(), "ep:2".into());
    let encoded = episode.encode();

    assert_eq!(GuiPodcastEpisodeId::decode(&encoded), Some(episode));
    assert_eq!(GuiPodcastEpisodeId::decode("no-separator"), None);
    assert_eq!(GuiPodcastEpisodeId::decode("99:too-short"), None);
    assert_eq!(
        GuiPodcastEpisodeId::decode("0:empty-show"),
        None,
        "an empty show id names no episode"
    );
}

/// The play and queue commands reach the Owner under the admission (row
/// 10.1): the play replaces the queue with the episode, and the queue command
/// appends it.
#[test]
fn the_play_and_queue_commands_replace_and_append_under_the_admission() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();
    let cmd_rx = super::live_owner_channel(&mut app);
    let row = GuiPodcastEpisodeId::new("show-a".into(), "a-old".into()).encode();

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Play,
            id: row.clone(),
        },
    );
    let replaced = cmd_rx
        .try_iter()
        .find_map(|command| match command {
            mbv_ctrl::CtrlCmd::UnifiedQueueReplace { items, .. } => match &*items {
                [
                    mbv_queue::QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
                        episode,
                    )),
                ] => Some((episode.library_item_id.clone(), episode.episode_id.clone())),
                _ => None,
            },
            _ => None,
        })
        .expect("the Owner received a queue replacement");
    assert_eq!(replaced, ("show-a".to_string(), "a-old".to_string()));

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: row,
        },
    );
    let appended: Vec<String> = cmd_rx
        .try_iter()
        .filter_map(|command| match command {
            mbv_ctrl::CtrlCmd::UnifiedQueueAppend { items, .. } => match &*items {
                [
                    mbv_queue::QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
                        episode,
                    )),
                ] => Some(episode.episode_id.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(appended, vec!["a-old".to_string()]);
}

/// A denied Owner flashes the TUI's owner-unavailable toast and submits
/// nothing (row 10.1): both the play and the queue command gate on the
/// Audiobookshelf admission.
#[test]
fn a_denied_podcast_owner_flashes_the_owner_unavailable_toast() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();
    let cmd_rx = super::live_owner_channel(&mut app);
    app.set_abs_admission_for_test(false);
    let row = GuiPodcastEpisodeId::new("show-a".into(), "a-old".into()).encode();

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Play,
            id: row.clone(),
        },
    );
    assert_eq!(
        app.newest_toast_text(),
        "Audiobookshelf playback owner is unavailable",
        "the play's refusal flashes the owner-unavailable toast"
    );
    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: row,
        },
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "a denied Owner receives no queue change"
    );
}

/// Stale Podcasts ids change nothing (row 10.1): a row id of no valid shape, a
/// play of an episode the cache does not hold, and an enqueue of one all
/// submit nothing and flash no toast, and a select of a stale row leaves the
/// pick as it was.
#[test]
fn stale_podcast_ids_change_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();
    let cmd_rx = super::live_owner_channel(&mut app);
    let picked = GuiPodcastEpisodeId::new("show-a".into(), "a-old".into()).encode();
    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Select,
            id: picked.clone(),
        },
    );
    let gone = GuiPodcastEpisodeId::new("show-a".into(), "gone".into()).encode();

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Select,
            id: "not-an-id".into(),
        },
    );
    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Play,
            id: gone.clone(),
        },
    );
    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: gone,
        },
    );

    assert!(cmd_rx.try_recv().is_err(), "a stale id submits nothing");
    assert!(
        app.newest_toast_text().is_empty(),
        "a stale id flashes no toast"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| {
            gui.podcast_libs
                .get(&1)
                .and_then(|selection| selection.picked_row.saved())
                .cloned()
        }),
        Some(picked.clone()),
        "a stale select leaves the pick as it was"
    );
}

/// The command the active destination resolves `act` to over `app`.
fn resolved(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_list(act))
}

/// The group library 1's tree has open, as the frame seeds it.
fn open_group_of(gui: &GuiClientState) -> Option<GuiPodcastGroup> {
    crate::gui_core::gui_library::podcasts::open_group(gui, 1).cloned()
}

/// Contract (design D4): the tree's open act stores the band's group, and only
/// the closed control (`None`) closes every group — a `Some` key that names no
/// band is a stale or malformed row and changes nothing.
#[test]
fn the_open_act_stores_the_podcast_group_it_names() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::OpenCollection(Some(GuiRowKey::new("podcast-group:show:show-a")))
        ),
        None,
        "the open runs the destination's own write and no command"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| open_group_of(gui)),
        Some(GuiPodcastGroup::Show("show-a".to_owned())),
        "the opened band's group is stored"
    );

    resolved(
        &mut app,
        &GuiListAct::OpenCollection(Some(GuiRowKey::new("podcast-spacer:shows"))),
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| open_group_of(gui)),
        Some(GuiPodcastGroup::Show("show-a".to_owned())),
        "a key that names no band leaves the open group as it was"
    );

    resolved(&mut app, &GuiListAct::OpenCollection(None));
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| open_group_of(gui)),
        None,
        "the closed control closes every group"
    );
}

/// The `Incoming` window the GUI holds for the stub's podcast library.
fn podcast_window_held(app: &mut App) -> IncomingWindow {
    with_stub_gui(app, |core| {
        crate::gui_core::gui_library::podcasts::podcast_window(&core.app, &core.gui, 1)
    })
}

/// Contract (design D4): the `Incoming` band's switch stores the rolling window
/// the band paints, and an option on a band that paints no switch stores none.
#[test]
fn the_incoming_switch_stores_the_rolling_window() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::RowChoice(
                GuiRowKey::new("podcast-group:incoming"),
                GuiChoiceKey::new("30d")
            )
        ),
        None,
        "the switch runs the destination's own write and no command"
    );
    assert_eq!(
        podcast_window_held(&mut app),
        IncomingWindow::Days30,
        "the pressed option's window is stored"
    );

    resolved(
        &mut app,
        &GuiListAct::RowChoice(
            GuiRowKey::new("podcast-group:show:show-a"),
            GuiChoiceKey::new("14d"),
        ),
    );
    assert_eq!(
        podcast_window_held(&mut app),
        IncomingWindow::Days30,
        "a show band paints no switch, so its option names no window"
    );
}

/// The Podcasts tree's list frame, as the active destination's section mints
/// it. The tree always paints its `Incoming` band, so a frame with no row
/// would leave the contract's assertions vacuous.
fn podcasts_list(app: &mut App) -> crate::bridge::frame::list::GuiListFrame {
    let list = with_stub_gui(app, |core| {
        core.gui_library_section()
            .expect("the podcast destination paints its section")
            .list
    });
    assert!(!list.rows.is_empty(), "the tree paints its bands");
    list
}

/// Contract (change `podcasts-grouped-tree-view` design D4): the Podcasts tree
/// offers no collection dropdown — its header carries no choice control, and a
/// choice id names no painted control.
#[test]
fn the_podcasts_tree_offers_no_collection_dropdown() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    assert!(
        podcasts_list(&mut app).header.choices.is_empty(),
        "the tree's header paints no dropdown"
    );
    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::Choose(
                crate::bridge::frame::list::GuiChoiceId::new("collections"),
                GuiChoiceKey::new("show-a"),
            ),
        ),
        None,
        "a choice id names no painted control"
    );
}

/// Contract (change `podcasts-grouped-tree-view` design D4): the Podcasts tree
/// offers no sort control — its header carries no sort, and a sort press names
/// no sort.
#[test]
fn the_podcasts_tree_offers_no_sort_control() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    assert!(
        podcasts_list(&mut app).header.sort.is_none(),
        "the tree's header paints no sort control"
    );
    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::Header(GuiListHeaderAct::Sort(GuiListSort::Oldest)),
        ),
        None,
        "a sort press names no sort"
    );
}

/// Contract (change `podcasts-grouped-tree-view` design D4): the Podcasts tree
/// offers no List layout — its header carries none, and a layout press resolves
/// to nothing.
#[test]
fn the_podcasts_tree_offers_no_list_layout() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    assert!(
        podcasts_list(&mut app).header.layout.is_none(),
        "the tree's header paints no layout switch"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Layout(GuiListLayout::Large)),
        None,
        "a layout press names no layout"
    );
}

/// Contract (change `podcasts-grouped-tree-view` design D4): the Podcasts tree
/// paints no Fact columns — the header names none, and no row carries a cell.
#[test]
fn the_podcasts_tree_paints_no_fact_columns() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    let list = podcasts_list(&mut app);
    assert!(
        list.header.columns.is_empty(),
        "the tree's header names no Fact column"
    );
    let cells: usize = list.rows.iter().map(|row| row.columns.len()).sum();
    assert_eq!(cells, 0, "no painted row carries a Fact cell");
}

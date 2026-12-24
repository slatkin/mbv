//! The core thread's intent resolution (design D7 of
//! `gui-component-architecture`, design D11 and D13 of
//! `gui-native-drag-and-drop`, design D1 of `library-summary-panel`): a Queue
//! reorder becomes one slot-run move of the rows the queue still holds, a
//! Library list or Hero body drop resolves the row's own Enqueue command at the
//! slot the drop painted, and the summary panel's list and chrome acts resolve
//! against the shown destination.

use super::{ResolvedCommand, queue_reorder, resolve_hero, resolve_list, resolve_summary};
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{GuiListFrame, GuiListId, GuiRowKey};
use crate::bridge::frame::queue::{queue_list_id, queue_row_key};
use crate::bridge::frame::summary::{
    GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryMode, GuiSummaryTab, GuiSummaryTabFrame,
};
use crate::bridge::intent::{
    GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListDrop, GuiListIntent, GuiPressMode, GuiRowAnchor,
    GuiSummaryAct, GuiSummaryIntent,
};
use crate::gui_core::test_support::{GuiStateSeams, core_holding_stub_gui};
use crate::gui_core::{GuiCore, GuiLibraryCommand, MusicDestination, MusicRowTarget};
use crate::sections::PaintedFrames;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::{App, install_test_emby, make_app_stub};
use mbv_config::TabIdentity;
use mbv_emby_model::TICKS_PER_SECOND;
use mbv_emby_model::test_support::make_item;
use mbv_net::mock_http::MockHttp;
use mbv_queue::QueueSlotId;
use mbv_queue::ServiceKind;
use mbv_surfaces::queue::QueueSurface;
use mbv_ui_model::browse::{BrowseLevel, BrowseResting, ServerRows};
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::media_list::{MediaKind, MediaListRow, MediaSemanticState};
use mbv_ui_model::tab_selection::TabSelection;
use mbv_ui_msg::{Msg, QueueInsertAt, QueueRequest};
use rstest::rstest;

/// The stub's Grouped Music library, and one of its collections.
const LIB_ID: &str = "lib-music";
const HIPHOP: &str = "grp-hiphop";

/// The summary panel's list identity in the stub's section.
const SUMMARY_ID: &str = "summary:music:0";

/// The picked album, whose cached tracklist carries [`TRACK_ID`].
const ALBUM_ID: &str = "alb-paul";
const TRACK_ID: &str = "trk-2";

/// One item row for `slot`.
fn item_row(slot: u64) -> MediaListRow<QueueSlotId> {
    MediaListRow::Item {
        target: QueueSlotId::from_raw(slot),
        primary: format!("Item {slot}"),
        secondary: None,
        trailing: None,
        duration: None,
        kind: MediaKind::Media,
        semantic_state: MediaSemanticState::Ordinary,
    }
}

/// A Queue Surface holding the rows named by `slots`, in order.
fn queue_of(slots: &[u64]) -> QueueSurface {
    let mut surface = QueueSurface::new();
    surface
        .list_mut()
        .set_content(slots.iter().copied().map(item_row).collect());
    surface
}

/// A group row of the stub library's group level.
fn group_item(id: &str, name: &str) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, "MusicArtist");
    item.id = id.to_string();
    item.is_folder = true;
    item
}

/// A browse level over `items`, hanging off `parent_id`.
fn level(parent_id: &str, title: &str, items: Vec<mbv_emby_model::EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
        items,
        rows: ServerRows::new(0),
        resting: BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
    }
}

/// One cached track of the picked album.
fn cached_track(id: &str, name: &str) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, "Audio");
    item.id = id.to_string();
    item.media_type = "Audio".to_string();
    item.index_number = 1;
    item.runtime_ticks = 195 * TICKS_PER_SECOND;
    item
}

/// A stub `App` whose active tab is a Grouped Music library over the
/// in-memory mock transport: Hip-Hop is one of its collections, its store holds
/// the kept album [`ALBUM_ID`], and the album's cached tracklist holds
/// [`TRACK_ID`]. The store seeds alone, so no request leaves the process.
fn music_app() -> App {
    let http = MockHttp::new();
    let mut app = make_app_stub();
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    app.seed_music_levels_for_test(&["group", "album"]);
    let mut library = make_item("Music", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "music".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack
        .push(level(LIB_ID, "Music", vec![group_item(HIPHOP, "Hip-Hop")]));
    tab.nav_stack.push(level(HIPHOP, "Hip-Hop", Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.seed_gui_music_albums_for_test(0, HIPHOP, &[(ALBUM_ID, "Paul's Boutique")]);
    app.pick_gui_album_for_test(0, ALBUM_ID);
    app.seed_album_track_items_for_test(ALBUM_ID, vec![cached_track(TRACK_ID, "Shake Your Rump")]);
    app
}

/// The Library command one list resolution runs, or `None` while it runs no
/// Library command.
fn library_command(resolved: Option<ResolvedCommand>) -> Option<GuiLibraryCommand> {
    match resolved {
        Some(ResolvedCommand::Library(command)) => Some(command),
        Some(ResolvedCommand::Playlists(_) | ResolvedCommand::Queue(_)) | None => None,
    }
}

/// A drop of `key` onto `target`, anchored `anchor` rows down that list.
fn drop_of(key: &str, target: GuiListId, anchor: GuiRowAnchor) -> GuiListAct {
    GuiListAct::Drop(GuiRowKey::new(key), GuiListDrop { target, anchor })
}

/// The kept album row's key, as the tree paints it (change
/// `tree-accordion-library-roots` design D5): the collection's row key prefix,
/// then the album's own encoding.
fn album_row_key() -> String {
    format!("collection:{HIPHOP}/album:{ALBUM_ID}")
}

/// The tracklist body the shown Hero paints, which a Hero body act names.
fn hero_body(section: &GuiLibrarySection) -> &GuiListFrame {
    let hero = section
        .hero
        .as_ref()
        .expect("the picked album paints its Hero");
    let GuiHeroBodyFrame::Tracklist { list: body, .. } = &hero.body else {
        panic!("the Music Hero paints its tracklist body");
    };
    body
}

/// Contract (design D11): a Music album row dropped on the Queue resolves to
/// the album's own Enqueue, re-anchored at the slot the drop painted, so a drop
/// enqueues exactly what the row's Enqueue control enqueues.
#[test]
fn a_music_album_drop_on_the_queue_enqueues_the_album_at_the_drop_slot() {
    let _guard = TestStateDirGuard::new();
    let mut app = music_app();
    let mut core = core_holding_stub_gui(&mut app);
    let section = core
        .gui_library_section()
        .expect("the Music destination paints its section");
    let slot = QueueSlotId::from_raw(7);
    let intent = GuiListIntent::new(
        section.list.id.clone(),
        drop_of(
            &album_row_key(),
            queue_list_id(),
            GuiRowAnchor::Before(queue_row_key(slot)),
        ),
    );
    let mut queue = QueueSurface::new();

    let resolved = resolve_list(
        &mut core,
        &mut queue,
        PaintedFrames {
            library: Some(&section),
            search: None,
            playlists: None,
        },
        &intent,
    );

    assert_eq!(
        library_command(resolved),
        Some(GuiLibraryCommand::EnqueueMusic {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Album(ALBUM_ID.to_owned()),
            at: QueueInsertAt::Before(slot),
        })
    );
}

/// Contract (design D11 step 1): a drop that names a list other than the Queue
/// resolves to nothing, because the Queue is the one list that takes a
/// cross-list drop.
#[test]
fn a_drop_that_names_another_list_resolves_to_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = music_app();
    let mut core = core_holding_stub_gui(&mut app);
    let section = core
        .gui_library_section()
        .expect("the Music destination paints its section");
    let intent = GuiListIntent::new(
        section.list.id.clone(),
        drop_of(
            &album_row_key(),
            GuiListId::new("library:home"),
            GuiRowAnchor::Before(queue_row_key(QueueSlotId::from_raw(7))),
        ),
    );
    let mut queue = QueueSurface::new();

    let resolved = resolve_list(
        &mut core,
        &mut queue,
        PaintedFrames {
            library: Some(&section),
            search: None,
            playlists: None,
        },
        &intent,
    );

    assert!(
        resolved.is_none(),
        "a drop on a list the Queue is not runs nothing"
    );
}

/// Contract (design D11 step 3): a tracklist body row dropped on the Queue
/// resolves the body row's own Enqueue through the Hero's resolver, re-anchored
/// at the slot the drop painted.
#[test]
fn a_tracklist_row_drop_resolves_through_the_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = music_app();
    let mut core = core_holding_stub_gui(&mut app);
    let section = core
        .gui_library_section()
        .expect("the Music destination paints its section");
    let body = hero_body(&section);
    let slot = QueueSlotId::from_raw(7);
    let intent = GuiHeroIntent {
        list: body.id.clone(),
        act: GuiHeroAct::Body(
            drop_of(
                TRACK_ID,
                queue_list_id(),
                GuiRowAnchor::After(queue_row_key(slot)),
            ),
            GuiPressMode::Plain,
        ),
    };

    let resolved = resolve_hero(
        &mut core,
        PaintedFrames {
            library: Some(&section),
            search: None,
            playlists: None,
        },
        &intent,
    );

    assert_eq!(
        resolved,
        Some(GuiLibraryCommand::EnqueueMusic {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Track {
                album_id: ALBUM_ID.to_owned(),
                track_id: TRACK_ID.to_owned(),
            },
            at: QueueInsertAt::After(slot),
        })
    );
}

/// Contract (design D13): a reorder of one row sends one slot-run move of that
/// row to the anchor the drop names, before or after it.
#[rstest]
#[case::before(true)]
#[case::after(false)]
fn a_reorder_sends_one_move_of_the_carried_slot(#[case] before: bool) {
    let queue = queue_of(&[1, 2, 3, 4]);
    let dragged = QueueSlotId::from_raw(4);
    let anchor_slot = QueueSlotId::from_raw(2);
    let (anchor, at) = if before {
        (
            GuiRowAnchor::Before(queue_row_key(anchor_slot)),
            QueueInsertAt::Before(anchor_slot),
        )
    } else {
        (
            GuiRowAnchor::After(queue_row_key(anchor_slot)),
            QueueInsertAt::After(anchor_slot),
        )
    };

    assert_eq!(
        queue_reorder(&queue, &[queue_row_key(dragged)], &anchor),
        Some(Msg::Queue(QueueRequest::MoveSlots {
            link: queue.link(),
            slot_ids: vec![dragged],
            at,
        }))
    );
}

/// Contract (design D13): a reorder of two rows is one slot-run move carrying
/// both slots in the order the drag carried them.
#[test]
fn a_two_key_reorder_becomes_one_move_of_both_slots() {
    let queue = queue_of(&[1, 2, 3, 4]);
    let first = QueueSlotId::from_raw(1);
    let second = QueueSlotId::from_raw(3);
    let last = QueueSlotId::from_raw(4);
    let anchor = GuiRowAnchor::After(queue_row_key(last));

    assert_eq!(
        queue_reorder(
            &queue,
            &[queue_row_key(first), queue_row_key(second)],
            &anchor
        ),
        Some(Msg::Queue(QueueRequest::MoveSlots {
            link: queue.link(),
            slot_ids: vec![first, second],
            at: QueueInsertAt::After(last),
        }))
    );
}

/// One press on `key` in `list`, with the selection `press` requests.
fn press_of(list: &GuiListId, key: &GuiRowKey, press: GuiPressMode) -> GuiListIntent {
    GuiListIntent {
        list: list.clone(),
        act: GuiListAct::Press(key.clone()),
        press,
    }
}

/// One list's marks, as the marks section reads them.
fn marks_of(core: &GuiCore, list: &GuiListId) -> Vec<GuiRowKey> {
    core.gui
        .list_marks
        .lists()
        .find(|(painted, _)| *painted == list)
        .map_or_else(Vec::new, |(_, marks)| marks.to_vec())
}

/// Contract (the multi-selection of every list but the Queue): the three press
/// modes reach the list's marks — Ctrl flips one row, Shift extends from the row
/// the last press named, and a plain press marks nothing — and only the plain
/// press runs the destination's own press.
#[test]
fn the_press_modes_mark_rows_and_only_a_plain_press_runs_the_destination_press() {
    let _guard = TestStateDirGuard::new();
    let mut app = music_app();
    let mut core = core_holding_stub_gui(&mut app);
    let section = core
        .gui_library_section()
        .expect("the Music destination paints its section");
    let keys: Vec<GuiRowKey> = section
        .list
        .rows
        .iter()
        .filter(|row| row.role.takes_press())
        .map(|row| row.key.clone())
        .collect();
    assert!(
        keys.len() >= 2,
        "the tree paints at least two pressable rows"
    );
    let list = section.list.id.clone();
    let painted = PaintedFrames {
        library: Some(&section),
        search: None,
        playlists: None,
    };
    let mut queue = QueueSurface::new();

    resolve_list(
        &mut core,
        &mut queue,
        painted,
        &press_of(&list, &keys[0], GuiPressMode::Plain),
    );
    assert!(
        marks_of(&core, &list).is_empty(),
        "a plain press marks no row"
    );
    let ctrl = resolve_list(
        &mut core,
        &mut queue,
        painted,
        &press_of(&list, &keys[1], GuiPressMode::Toggle),
    );
    let shift = resolve_list(
        &mut core,
        &mut queue,
        painted,
        &press_of(&list, &keys[keys.len() - 1], GuiPressMode::Range),
    );

    assert_eq!(marks_of(&core, &list), keys[1..].to_vec());
    assert!(
        ctrl.is_none() && shift.is_none(),
        "a Ctrl or Shift press runs no destination command"
    );
}

/// The frames the window holds, with `section` as the Library section.
fn painted(section: &GuiLibrarySection) -> PaintedFrames<'_> {
    PaintedFrames {
        library: Some(section),
        search: None,
        playlists: None,
    }
}

/// The section the window paints, carrying a summary panel under `id`: the
/// destination's own section plus one active `Recent` tab with no rows.
fn with_summary(section: GuiLibrarySection, id: &str) -> GuiLibrarySection {
    GuiLibrarySection {
        summary: Some(GuiSummaryFrame {
            id: GuiListId::new(id),
            tabs: vec![GuiSummaryTabFrame {
                tab: GuiSummaryTab::Recent,
                count: 0,
                active: true,
            }],
            mode: GuiSummaryMode::Carousel,
            hide_played: Some(false),
            window_switch: None,
            art_shape: GuiSummaryArtShape::Portrait,
            selected: None,
            rows: Vec::new().into(),
            notice: None,
        }),
        ..section
    }
}

/// Contract (design D1 of `library-summary-panel`): a list act that names the
/// summary panel's own list resolves through the destination's resolver exactly
/// as the main list's does. Regression for the review finding that
/// `resolve_list` dropped every act sent with `summary.id`, because its id
/// check named the main list alone.
#[test]
fn a_summary_list_press_resolves_through_the_destination() {
    let _guard = TestStateDirGuard::new();
    let mut app = music_app();
    let mut core = core_holding_stub_gui(&mut app);
    let section = with_summary(
        core.gui_library_section()
            .expect("the Music destination paints its section"),
        SUMMARY_ID,
    );
    let intent = GuiListIntent::new(
        GuiListId::new(SUMMARY_ID),
        GuiListAct::Press(GuiRowKey::new(album_row_key())),
    );

    let resolved = resolve_list(
        &mut core,
        &mut QueueSurface::new(),
        painted(&section),
        &intent,
    );

    assert_eq!(
        library_command(resolved),
        Some(GuiLibraryCommand::ShowAlbum {
            dest: MusicDestination::emby(0),
            album_id: ALBUM_ID.to_owned(),
        })
    );
}

/// Contract (design D1 of `library-summary-panel`): one summary-panel act
/// changes the shown destination's own state, keyed by the identity the launch
/// surface resolves for it.
#[test]
fn a_summary_mode_act_stores_the_shown_destinations_mode() {
    let _guard = TestStateDirGuard::new();
    let mut app = music_app();
    let mut core = core_holding_stub_gui(&mut app);
    let section = with_summary(
        core.gui_library_section()
            .expect("the Music destination paints its section"),
        SUMMARY_ID,
    );
    let intent = GuiSummaryIntent {
        act: GuiSummaryAct::SetMode(GuiSummaryMode::List),
    };

    resolve_summary(&mut core, painted(&section), &intent);

    assert_eq!(
        core.gui.summary_mode(&TabIdentity::ServiceLibrary {
            kind: ServiceKind::Emby,
            library_id: LIB_ID.to_owned(),
        }),
        GuiSummaryMode::List
    );
}

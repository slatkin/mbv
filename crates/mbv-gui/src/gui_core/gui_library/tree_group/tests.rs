//! Tests of the shared open-group lifecycle (change
//! `unify-tree-group-state-and-podcast-keys` design D2, task 3.1): the store's
//! three states, the one-key rule, both key codecs, the saved entry's shape, and
//! the restore guard's answer per listing.
//!
//! The tree behind the restore table is a stand-in whose store, listing, and
//! opens are the test thread's own, so the shared lifecycle runs with no
//! Service and no GUI state of its own.

use std::cell::{Cell, RefCell};

use mbv_client_core::{App, make_app_stub};
use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget, TabIdentity};
use rstest::rstest;

use super::{
    GroupKey, Listing, OpenGroups, TreeGroupKind, entry, restore, row_key, row_of, saved_key,
    saved_of, single_key,
};
use crate::gui_core::gui_client_state::GuiClientState;

/// One band id of the stand-in tree: the shared codec reads a kind's key as an
/// id and builds one back from an id.
impl GroupKey for String {
    fn id(&self) -> &str {
        self
    }

    fn from_id(id: String) -> Self {
        id
    }
}

/// The stand-in tree the restore table drives (design D2). Each test runs on its
/// own thread, so one test's stand-in state reaches no other.
struct StandInTree;

impl TreeGroupKind for StandInTree {
    type Key = String;

    const TARGET: GuiLaunchCollectionTarget = GuiLaunchCollectionTarget::Podcasts;
    const ROW_PREFIX: &'static str = "stand-in-group:show:";
    const SAVED_PREFIX: &'static str = "show:";

    fn groups<R>(_gui: &GuiClientState, read: impl FnOnce(&OpenGroups<Self::Key>) -> R) -> R {
        GROUPS.with(|groups| read(&groups.borrow()))
    }

    fn store<R>(
        _gui: &mut GuiClientState,
        change: impl FnOnce(&mut OpenGroups<Self::Key>) -> R,
    ) -> R {
        GROUPS.with(|groups| change(&mut groups.borrow_mut()))
    }

    fn listing(_app: &App, _lib_idx: usize, _key: &Self::Key) -> Listing {
        LISTING.with(Cell::get)
    }

    fn open(_app: &mut App, _gui: &mut GuiClientState, _lib_idx: usize, key: Option<Self::Key>) {
        OPENED.with(|opened| opened.borrow_mut().push(key));
    }
}

thread_local! {
    /// The stand-in tree's store, as the shared code writes it.
    static GROUPS: RefCell<OpenGroups<String>> = RefCell::new(OpenGroups::default());
    /// What the stand-in tree's listing answers.
    static LISTING: Cell<Listing> = const { Cell::new(Listing::Listed) };
    /// The opens the stand-in tree recorded.
    static OPENED: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
}

/// The saved set an entry holds over `keys`.
fn saved_keys(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

/// One restore over the stand-in tree in `gui`, with `listing` as the answer the
/// tree gives: the opens the run recorded, and the guard's answer.
fn restore_over(
    gui: &mut GuiClientState,
    listing: Listing,
    keys: &[&str],
) -> (Vec<Option<String>>, bool) {
    LISTING.set(listing);
    let mut app = make_app_stub();
    let done = restore::<StandInTree>(&mut app, gui, 1, &saved_keys(keys));
    (opened(), done)
}

/// The opens the stand-in tree recorded, emptying the record.
fn opened() -> Vec<Option<String>> {
    OPENED.with(|opened| std::mem::take(&mut *opened.borrow_mut()))
}

/// A library the session has not opened or closed yet is undecided, which is how
/// the launch restore reads a saved band as still worth restoring (design D2).
#[test]
fn a_new_store_has_decided_nothing() {
    let groups = OpenGroups::<&str>::default();

    assert!(
        !groups.decided(3),
        "a library with no entry has not decided"
    );
    assert_eq!(
        groups.open(3),
        None,
        "a library with no entry opens no band"
    );
}

/// An open band reads back as its library's group (design D2).
#[test]
fn a_set_band_reads_back() {
    let mut groups = OpenGroups::<&str>::default();

    groups.set(3, Some("show-a"));

    assert_eq!(groups.open(3), Some(&"show-a"), "the open band reads back");
    assert!(groups.decided(3), "an open is the session's decision");
}

/// A session that closed every band has decided too (design D2): closing is not
/// the undecided state, so no restore reopens a band the user closed.
#[test]
fn a_closed_band_is_a_decision() {
    let mut groups = OpenGroups::<&str>::default();

    groups.set(3, None);

    assert!(groups.decided(3), "closing every band decides the library");
    assert_eq!(groups.open(3), None, "a closed library opens no band");
}

/// The reset undecides every library (design D2): an open band and a closed
/// verdict are both forgotten, so the next start restores its saved band again.
#[test]
fn clear_undecides_every_library() {
    let mut groups = OpenGroups::<&str>::default();
    groups.set(1, Some("show-a"));
    groups.set(2, None);

    groups.clear();

    assert!(!groups.decided(1), "the open band is forgotten");
    assert!(!groups.decided(2), "the closed verdict is forgotten");
}

/// Both trees hold one band, so a saved set names one only when it holds exactly
/// one key (design D2).
#[test]
fn a_saved_set_names_a_band_only_when_it_holds_one_key() {
    let one = saved_keys(&["show:show-a"]);
    let several = saved_keys(&["show:show-a", "show:show-b"]);

    assert_eq!(
        single_key(&one),
        Some("show:show-a"),
        "one key names a band"
    );
    assert_eq!(single_key(&several), None, "several keys name no band");
    assert_eq!(single_key(&[]), None, "an empty set names no band");
}

/// The saved-key codec reads back the band it wrote (design D2, D3), so the
/// saved open band of this build restores.
#[test]
fn the_saved_key_reads_back() {
    let key = "show-a".to_owned();

    assert_eq!(saved_key::<StandInTree>(&key), "show:show-a");
    assert_eq!(saved_of::<StandInTree>("show:show-a"), Some(key));
}

/// The row-key codec reads back the band it wrote (design D2), so the tree's
/// open control and the band row it opens are one key.
#[test]
fn the_row_key_reads_back() {
    let key = "show-a".to_owned();

    assert_eq!(row_key::<StandInTree>(&key), "stand-in-group:show:show-a");
    assert_eq!(
        row_of::<StandInTree>("stand-in-group:show:show-a"),
        Some(key)
    );
}

/// One library's saved entry is the open band's saved key and nothing else
/// (design D2): the tree's own collection target, one `group_ids` key, no date
/// order, and no group picks — the shape both trees save today.
#[test]
fn the_saved_entry_holds_the_open_band() {
    let mut gui = GuiClientState::new(false);
    StandInTree::store(&mut gui, |groups| groups.set(1, Some("show-a".to_owned())));

    let saved = entry::<StandInTree>(&gui, 1, TabIdentity::Feeds);

    assert_eq!(
        saved,
        Some(GuiDestinationCollections {
            destination: TabIdentity::Feeds,
            target: GuiLaunchCollectionTarget::Podcasts,
            group_ids: vec!["show:show-a".to_owned()],
            order: None,
            picks: Vec::new(),
        })
    );
}

/// The restore guard's answer per listing (design D2): a listed band opens and
/// the restore is done; a gone band opens nothing and is done, so the caller
/// stops retrying; a pending listing opens nothing and tells the caller to
/// retry.
#[rstest]
#[case::listed(Listing::Listed, vec![Some("show-a".to_owned())], true)]
#[case::gone(Listing::Gone, Vec::new(), true)]
#[case::pending(Listing::Pending, Vec::new(), false)]
fn the_restore_follows_the_listing(
    #[case] listing: Listing,
    #[case] expected_opens: Vec<Option<String>>,
    #[case] done: bool,
) {
    let mut gui = GuiClientState::new(false);

    let (opens, restored) = restore_over(&mut gui, listing, &["show:show-a"]);

    assert_eq!(opens, expected_opens, "the listing decides what opens");
    assert_eq!(
        restored, done,
        "the listing decides whether the caller retries"
    );
}

/// The user's own open wins over the saved one (design D2): a session that
/// already decided opens nothing and reports done, so the launch restore never
/// clobbers a choice the user made.
#[test]
fn a_decided_session_keeps_its_own_open() {
    let mut gui = GuiClientState::new(false);
    StandInTree::store(&mut gui, |groups| groups.set(1, None));

    let (opens, done) = restore_over(&mut gui, Listing::Listed, &["show:show-a"]);

    assert_eq!(opens, Vec::new(), "a decided session opens no saved band");
    assert!(done, "the restore has nothing left to do");
}

/// A saved set of a form this build does not write opens no band and is done
/// (design D2, D3): an older build's raw show id names no restored band.
#[test]
fn a_saved_set_of_no_saved_key_opens_nothing() {
    let mut gui = GuiClientState::new(false);

    let (opens, done) = restore_over(&mut gui, Listing::Listed, &["show-a"]);

    assert_eq!(
        opens,
        Vec::new(),
        "a key under no saved prefix opens no band"
    );
    assert!(done, "the restore has nothing left to try");
}

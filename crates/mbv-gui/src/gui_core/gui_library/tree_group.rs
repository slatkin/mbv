//! The one open-group lifecycle the GUI Library's two group trees share (change
//! `unify-tree-group-state-and-podcast-keys` design D2): the Emby feed tree's
//! folder bands and the Podcasts tree's show bands.
//!
//! Both trees hold one open band per library, read "no entry" as "the session
//! has not decided yet" so a start may still restore the saved band, save that
//! band as the launch file's one `group_ids` key, and restore it as a user's own
//! open. The lifecycle is one store ([`OpenGroups`]), one launch entry
//! ([`entry`]), one restore guard ([`restore`]), the one-key rule
//! ([`single_key`]), and one `prefix{id}` codec over the kind's two prefixes.
//!
//! Each tree keeps the part only its Service knows: what its listing says about
//! a saved band ([`TreeGroupKind::listing`]), what an open does
//! ([`TreeGroupKind::open`]), the gates it puts around [`restore`], and the
//! legacy saved forms it migrates before it calls `restore`.

use std::collections::HashMap;

use mbv_client_core::App;
use mbv_config::{GuiDestinationCollections, GuiLaunchCollectionTarget, TabIdentity};

use crate::gui_core::gui_client_state::GuiClientState;

/// One group tree's open band per library (design D1, D2).
///
/// The map's three states are the launch restore's own: no entry means the
/// session has not decided, so a saved band may still restore; `Some(key)` is
/// the open band; `Some(None)` is a session that closed every band, which no
/// restore touches.
#[derive(Clone, Debug)]
pub(crate) struct OpenGroups<K> {
    groups: HashMap<usize, Option<K>>,
}

impl<K> Default for OpenGroups<K> {
    fn default() -> Self {
        Self {
            groups: HashMap::new(),
        }
    }
}

impl<K> OpenGroups<K> {
    /// The band `lib_idx` has open, or `None` while every band is closed and
    /// while the session has not decided.
    #[must_use]
    pub(crate) fn open(&self, lib_idx: usize) -> Option<&K> {
        self.groups.get(&lib_idx)?.as_ref()
    }

    /// Open `key` in `lib_idx`, or close every band (`None`), which is a
    /// decision like an open.
    pub(crate) fn set(&mut self, lib_idx: usize, key: Option<K>) {
        self.groups.insert(lib_idx, key);
    }

    /// Whether the session decided `lib_idx`: it opened a band or closed every
    /// band, so no restore may clobber that choice.
    #[must_use]
    pub(crate) fn decided(&self, lib_idx: usize) -> bool {
        self.groups.contains_key(&lib_idx)
    }

    /// Forget every library's decision, as a UI reset leaves the store: the next
    /// start restores its saved band again.
    pub(crate) fn clear(&mut self) {
        self.groups.clear();
    }
}

/// The stable Service id one band is keyed by (design D2): the tree's row key
/// and the launch file's saved key name the same id, so both are built from it.
pub(crate) trait GroupKey {
    /// The id the band is keyed by.
    fn id(&self) -> &str;

    /// The band the id names.
    fn from_id(id: String) -> Self;
}

/// What a tree's landed listing says about a saved band (design D2): the one
/// fact each Service answers for itself during a restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Listing {
    /// The listing holds the band's item, so the restore opens it.
    Listed,
    /// The listing landed and no longer names the item, so nothing opens.
    Gone,
    /// The listing has not landed, so the caller retries rather than reading a
    /// saved band as gone.
    Pending,
}

/// One group tree's Service-side facts (design D2): the shared store, entry,
/// restore, and codec run over an impl of this trait, and each impl keeps only
/// what its own Service knows.
pub(crate) trait TreeGroupKind {
    /// The band key this tree mints and saves.
    type Key: GroupKey;

    /// The launch file's collection target the tree's entry saves under.
    const TARGET: GuiLaunchCollectionTarget;

    /// The prefix every band row key carries.
    const ROW_PREFIX: &'static str;

    /// The prefix every saved band key carries.
    const SAVED_PREFIX: &'static str;

    /// Read this tree's store in `gui`.
    fn groups<R>(gui: &GuiClientState, read: impl FnOnce(&OpenGroups<Self::Key>) -> R) -> R;

    /// Change this tree's store in `gui`: a user's open, a repaint's close, the
    /// reset's `clear`, and a Find site's `set`.
    fn store<R>(
        gui: &mut GuiClientState,
        change: impl FnOnce(&mut OpenGroups<Self::Key>) -> R,
    ) -> R;

    /// What `app`'s landed listing for `lib_idx` says about `key`.
    fn listing(app: &App, lib_idx: usize, key: &Self::Key) -> Listing;

    /// Open `key` in `lib_idx`'s tree, or close every band: what only the
    /// Service knows, from the failure mark an open clears to the loads it
    /// starts.
    fn open(app: &mut App, gui: &mut GuiClientState, lib_idx: usize, key: Option<Self::Key>);
}

/// One library's saved entry for this tree (design D2): its one `group_ids` key
/// is the open band's saved key, and no entry while every band is closed, which
/// is how a tree opens.
#[must_use]
pub(crate) fn entry<S: TreeGroupKind>(
    gui: &GuiClientState,
    lib_idx: usize,
    destination: TabIdentity,
) -> Option<GuiDestinationCollections> {
    let saved = S::groups(gui, |groups| groups.open(lib_idx).map(saved_key::<S>))?;
    Some(GuiDestinationCollections {
        destination,
        target: S::TARGET,
        group_ids: vec![saved],
        order: None,
        picks: Vec::new(),
    })
}

/// Apply one saved entry to `lib_idx`'s tree (design D2): the band the entry's
/// one saved key names opens, and every other saved set opens nothing — no key,
/// several keys, and a key under no saved prefix.
///
/// `false` while the listing is [`Listing::Pending`], so the caller retries.
/// `true` once the session already decided and once the listing answered,
/// whether or not a band opened.
pub(crate) fn restore<S: TreeGroupKind>(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    keys: &[String],
) -> bool {
    if S::groups(gui, |groups| groups.decided(lib_idx)) {
        // The session already opened or closed this tree's bands: the restore
        // never clobbers a choice the user made.
        return true;
    }
    let Some(key) = single_key(keys).and_then(saved_of::<S>) else {
        return true;
    };
    match S::listing(app, lib_idx, &key) {
        Listing::Pending => false,
        Listing::Gone => true,
        Listing::Listed => {
            S::open(app, gui, lib_idx, Some(key));
            true
        }
    }
}

/// The one key a saved set names (design D2): both trees hold one band, so a set
/// of no key or of several names no band, which leaves the tree as it opens.
#[must_use]
pub(crate) fn single_key(keys: &[String]) -> Option<&str> {
    match keys {
        [key] => Some(key.as_str()),
        [..] => None,
    }
}

/// The saved key of `key` (design D2): the band's id under the kind's saved
/// prefix.
#[must_use]
pub(crate) fn saved_key<S: TreeGroupKind>(key: &S::Key) -> String {
    keyed(S::SAVED_PREFIX, key.id())
}

/// The band a saved key names, or `None` for a key of another form (design D2).
#[must_use]
pub(crate) fn saved_of<S: TreeGroupKind>(saved: &str) -> Option<S::Key> {
    id_under(S::SAVED_PREFIX, saved).map(|id| S::Key::from_id(id.to_owned()))
}

/// The row key of `key` (design D2): the string the tree's open control names,
/// so the open band and the band row it opens are one key.
#[must_use]
pub(crate) fn row_key<S: TreeGroupKind>(key: &S::Key) -> String {
    keyed(S::ROW_PREFIX, key.id())
}

/// The band a row key names, or `None` for a key that is no band of this tree
/// (design D2): a video or episode row, and a band another tree minted.
#[must_use]
pub(crate) fn row_of<S: TreeGroupKind>(row: &str) -> Option<S::Key> {
    id_under(S::ROW_PREFIX, row).map(|id| S::Key::from_id(id.to_owned()))
}

/// The `prefix{id}` key a band's saved and row forms are built from (design D2):
/// both prefixes end in `:`, so the codec writes no separator of its own.
fn keyed(prefix: &str, id: &str) -> String {
    format!("{prefix}{id}")
}

/// The id `key` carries under `prefix`: `None` for a key under another prefix
/// and for a prefix with no id after it.
fn id_under<'a>(prefix: &str, key: &'a str) -> Option<&'a str> {
    key.strip_prefix(prefix).filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests;

//! Versioned GUI launch location: the destination and the selected collections
//! of each destination that a completed GUI Client session leaves for the next
//! start (`add-gui-library-panel` design D9).
//
// The snapshot holds stable Service identities only — a `TabIdentity` for the
// destination and each collection set's destination, and the collection
// groups' Service ids — never a tab position, a pill position, or a display
// name, because the catalog's order and the groups' labels can change between
// exit and the next launch. Resolution against the launched catalog (a
// destination the Client does not present, a group the library no longer
// holds) belongs to the Client, not to this file.

use super::launch_state::{LaunchStateError, load_state_at, write_state_at};
use super::state_dir;
use mbv_queue::ServiceKind;
use std::path::{Path, PathBuf};

/// Current on-disk format version. The loader accepts only this version and
/// returns `None` for anything else, so a newer file never mis-resolves into
/// stale identities — a start without a location falls back to the Client's
/// own first-choice rules.
pub const GUI_LAUNCH_STATE_VERSION: u32 = 1;

const fn default_gui_launch_state_version() -> u32 {
    GUI_LAUNCH_STATE_VERSION
}

/// Stable identity of a selectable Library tab: the fixed Home/Feeds/Books
/// tabs, or a Service library keyed by Service kind plus library ID.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TabIdentity {
    Home,
    Feeds,
    /// The OPDS books destination (change `add-opds-ebook-reader`, design D3).
    /// It names no server item — one catalog is configured per file — so it
    /// needs no key beside the variant.
    OpdsBooks,
    ServiceLibrary {
        kind: ServiceKind,
        library_id: String,
    },
}

/// One pin of the pinned window's navigation rail, in the order the rail paints
/// it (`add-miniview-navigation-rail` design D5): the Queue, the Playlists
/// screen, or a destination's stable identity. The rail resolves a destination
/// against the launched catalog, and a pin that resolves to no presented
/// destination stays saved and paints nothing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "pin", rename_all = "snake_case")]
pub enum GuiRailPin {
    /// The Queue section.
    Queue,
    /// The Playlists section.
    Playlists,
    /// A destination section, keyed by its stable identity.
    Destination { destination: TabIdentity },
}

/// One GUI launch location: the active destination and the selected
/// collections of each destination. Written only at orderly GUI exit, and read
/// once at start.
///
/// The struct does not deny unknown fields: a file that an earlier build wrote
/// with a Panel focus still loads, and that field is ignored.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiLaunchState {
    #[serde(default = "default_gui_launch_state_version")]
    pub version: u32,
    /// The destination that was active at exit.
    pub destination: TabIdentity,
    /// One entry per destination whose selection the session changed, in the
    /// catalog's order. A destination with no entry had no selection: it opens
    /// with none.
    #[serde(default)]
    pub collections: Vec<GuiDestinationCollections>,
    /// One entry per destination whose list sort the session changed, in the
    /// store's order. An older file without the field loads as no saved sort,
    /// and each destination opens on its own default sort.
    #[serde(default)]
    pub sorts: Vec<GuiLaunchListSort>,
    /// One entry per destination whose List layout the session changed, in the
    /// store's order (gui-library-first-layout design D7). An older file
    /// without the field loads as no saved layout, and every destination opens
    /// as Compact.
    #[serde(default)]
    pub layouts: Vec<GuiLaunchListLayout>,
    /// Whether the GUI window was pinned at exit. An older file without the
    /// field loads as unpinned.
    #[serde(default)]
    pub pinned: bool,
    /// One entry per destination and view whose row pick was selected. An older
    /// file without the field loads as no saved picks, and Music entries still
    /// fall back to `collections[].picks`.
    #[serde(default)]
    pub picks: Vec<GuiLaunchListPick>,
    /// The Playlists screen's selected row key, when one was picked. An older
    /// file without the field loads as none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlists_pick: Option<String>,
    /// One entry per destination whose rolling window the session changed: the
    /// Emby homevideos summary panel's `Recent` tab and an Audiobookshelf
    /// Podcasts tree's `Incoming` band share the one table. An older file
    /// without the field loads as no saved window, and each destination opens
    /// on the seven-day window. The field was `feed_incoming_windows` before
    /// podcasts read it too, so that name still loads.
    #[serde(default, alias = "feed_incoming_windows")]
    pub incoming_windows: Vec<GuiLaunchIncomingWindow>,
    /// One entry per destination whose summary-panel preference the session
    /// changed. An older file without the field loads as no saved preference,
    /// and each destination opens the carousel with played rows shown.
    #[serde(default)]
    pub summary_prefs: Vec<GuiLaunchSummaryPrefs>,
    /// One entry per destination whose view mode the session changed, in the
    /// store's order. An older file without the field loads as no saved mode,
    /// and each destination opens on its own default view. The field was
    /// `movies_view_modes`, and that name still loads: an older file's
    /// `{destination, mode: "grouped"|"flat"}` entries land here.
    #[serde(default, alias = "movies_view_modes")]
    pub view_modes: Vec<GuiLaunchViewMode>,
    /// The pinned window's navigation rail, in rail order (change
    /// `add-miniview-navigation-rail` design D5). An older file without the
    /// field loads as no saved pin, and the rail shows the Queue and Playlists
    /// only.
    #[serde(default)]
    pub rail_pins: Vec<GuiRailPin>,
}

/// Which view of a destination a saved row pick belongs to: the destination's
/// primary list, or the Emby library's retired Favourites view a file written
/// before change `library-summary-panel` may still name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiLaunchPickScope {
    /// The destination's main list.
    #[default]
    Primary,
    /// An Emby library's Favourites view. The Client retires that view (change
    /// `library-summary-panel` design D6), so an older file's entry still loads
    /// and is dropped unfilled.
    Favourites,
}

/// The saved selected item of one destination list: its stable destination
/// identity, which view scope it belongs to, and the row's stable key.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiLaunchListPick {
    pub destination: TabIdentity,
    #[serde(default)]
    pub scope: GuiLaunchPickScope,
    pub item_key: String,
}

/// The one sort a flat GUI Library list held at exit
/// (gui-flat-list-sort design D10). The saved value names the order only; the
/// choices and the default of each list are the Client's, so a value the list
/// no longer offers falls back to that list's default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiLaunchSort {
    /// The row's title.
    Title,
    /// The row's author.
    Author,
    /// The most recently added row first.
    Newest,
    /// The earliest added row first.
    Oldest,
}

/// The saved sort of one destination: its stable identity, never a tab or a
/// library position, and the sort that identity held.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiLaunchListSort {
    pub destination: TabIdentity,
    pub sort: GuiLaunchSort,
}

/// The one List layout a flat GUI Library list held at exit
/// (gui-library-first-layout design D7). The saved value names the layout only;
/// the lists that offer one and the default of each are the Client's, so a
/// value a list no longer offers falls back to Compact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiLaunchLayout {
    /// The compact rows every flat list paints by default.
    Compact,
    /// Taller rows with a larger thumb and the item's description line.
    Large,
    /// A grid of tiles.
    Thumbnails,
}

/// The saved List layout of one destination: its stable identity, never a tab
/// or a library position, and the layout that identity held.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiLaunchListLayout {
    pub destination: TabIdentity,
    pub layout: GuiLaunchLayout,
}

/// The selected collections of one destination: the destination's stable
/// identity, the collection dropdown kind the ids and picks belong to, the
/// checked ids in press order, the list's date order, and the album each
/// collection's pill last showed (`add-gui-library-panel` design D13).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiDestinationCollections {
    pub destination: TabIdentity,
    /// The collection dropdown whose selection this entry holds. An entry
    /// written before this field held a Grouped Music library's groups.
    #[serde(default)]
    pub target: GuiLaunchCollectionTarget,
    pub group_ids: Vec<String>,
    /// The list's date order where an older file stored one. The field stays
    /// readable so that a saved order migrates to that destination's sort, and
    /// a save no longer writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<GuiLaunchDateOrder>,
    /// The last picked album of each collection group, so each pill reopens
    /// on its own album. Absent in a file written before this field.
    #[serde(default)]
    pub picks: Vec<GuiGroupPick>,
}

/// The collection dropdown a saved entry belongs to. The destination's
/// identity names the library or tab; this kind distinguishes the dropdowns
/// one identity can hold, so a Music group list and an Emby feed's folder
/// list never read each other's saved ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiLaunchCollectionTarget {
    /// A Grouped Music library's groups. This is the default an old entry
    /// without a `target` field held.
    #[default]
    Music,
    /// An Audiobookshelf podcast library's shows.
    Podcasts,
    /// The Feeds tab's subscriptions.
    Feeds,
    /// An Emby feed-view library's folders.
    EmbyFeed,
    /// A non-Music aggregate destination's member libraries, keyed by the lead
    /// member's library id (change `aggregate-libraries` design D5).
    Libraries,
    /// A Shows tree's open top-level row: one section key.
    Shows,
    /// A Movies grouped tree's open top-level row: one section key.
    Movies,
    /// A Books tree's open letter band and author row: one section key and, in
    /// `picks`, the open author row's key (change `add-opds-ebook-reader`,
    /// design D4).
    Books,
}

/// The date order a saved feed-based list sorts by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiLaunchDateOrder {
    /// The most recent row first.
    #[default]
    Newest,
    /// The earliest row first.
    Oldest,
}

/// The album a collection group's pill last showed: the group's Service id
/// and the album's Service id, never a position or a display name.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiGroupPick {
    pub group_id: String,
    pub album_id: String,
}

/// The saved view mode of one destination: its stable identity, never a tab or
/// a library position, and the mode name that identity held. The names and each
/// destination's default are the Client's, so a name this build no longer
/// offers falls back to that destination's default.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiLaunchViewMode {
    pub destination: TabIdentity,
    pub mode: String,
}

/// The saved `Incoming` window of one destination: its stable identity, never
/// a tab or a library position, and the window that identity held. Absent
/// means no saved window, and the Client opens the seven-day window.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiLaunchIncomingWindow {
    pub destination: TabIdentity,
    #[serde(default)]
    pub days: GuiLaunchIncomingDays,
}

/// The rolling window a destination's `Incoming` group covers. The saved value
/// names the window only; a window this build does not know reads as the
/// seven-day window, so one unknown value never costs the whole launch file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum GuiLaunchIncomingDays {
    /// The last seven days.
    #[default]
    #[serde(rename = "7d")]
    Days7,
    /// The last fourteen days.
    #[serde(rename = "14d")]
    Days14,
    /// The last thirty days.
    #[serde(rename = "30d")]
    Days30,
}

impl<'de> serde::Deserialize<'de> for GuiLaunchIncomingDays {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let name = <String as serde::Deserialize>::deserialize(deserializer)?;
        Ok(match name.as_str() {
            "14d" => Self::Days14,
            "30d" => Self::Days30,
            _ => Self::Days7,
        })
    }
}

/// The view a summary panel paints: a horizontal carousel of cards or a
/// vertical list of rows. The saved value names the mode only; an absent entry
/// opens the carousel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiLaunchSummaryMode {
    /// The horizontal carousel of cards.
    #[default]
    Carousel,
    /// The vertical list of rows.
    List,
}

/// The saved summary-panel preference of one destination: its stable identity,
/// never a tab or a library position, the view mode, and whether played rows
/// are hidden. Absent means no saved preference, and the Client opens the
/// carousel with played rows shown.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuiLaunchSummaryPrefs {
    pub destination: TabIdentity,
    #[serde(default)]
    pub mode: GuiLaunchSummaryMode,
    #[serde(default)]
    pub hide_played: bool,
}

#[must_use]
pub fn gui_launch_state_path() -> PathBuf {
    state_dir().join("gui_launch_state.json")
}

/// Serialize the location and write it atomically over the GUI launch-state
/// file.
pub fn save_gui_launch_state(state: &GuiLaunchState) -> Result<(), LaunchStateError> {
    save_gui_launch_state_at(&gui_launch_state_path(), state)
}

/// The location a start without a saved one restores (design D9): the
/// restore takes the same open path a saved location takes, and every start
/// opens on Home. The identity is Home, with no saved collection sets, so the
/// restore selects nothing for any destination and each opens on its default
/// first group (design D6's single-select pills; see
/// `restore_gui_launch_collections`).
#[must_use]
pub fn first_launch() -> GuiLaunchState {
    GuiLaunchState {
        version: GUI_LAUNCH_STATE_VERSION,
        destination: TabIdentity::Home,
        collections: Vec::new(),
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: Vec::new(),
        summary_prefs: Vec::new(),
        view_modes: Vec::new(),
        rail_pins: Vec::new(),
    }
}

pub(super) fn save_gui_launch_state_at(
    path: &Path,
    state: &GuiLaunchState,
) -> Result<(), LaunchStateError> {
    write_state_at(path, state)
}

/// Delete the saved location, so the next start falls back to the Client's
/// own first-choice rules (the GUI's Reset UI State,
/// `add-gui-settings-screen` D10). A file that is already absent is a
/// cleared state, not a failure.
pub fn clear_gui_launch_state() -> Result<(), LaunchStateError> {
    clear_gui_launch_state_at(&gui_launch_state_path())
}

pub(super) fn clear_gui_launch_state_at(path: &Path) -> Result<(), LaunchStateError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(LaunchStateError::remove(format!(
            "remove {}: {error}",
            path.display()
        ))),
    }
}

/// Load the saved location. Missing, unreadable, malformed, or
/// version-mismatched files all yield `None` — a start is never prevented by
/// launch-state data.
#[must_use]
pub fn load_gui_launch_state() -> Option<GuiLaunchState> {
    load_gui_launch_state_at(&gui_launch_state_path())
}

pub(super) fn load_gui_launch_state_at(path: &Path) -> Option<GuiLaunchState> {
    load_state_at(path, GUI_LAUNCH_STATE_VERSION)
}

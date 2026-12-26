//! The Library's neutral frame vocabulary (design D6 and D5 of
//! `gui-component-architecture`): the one section the Library panel paints,
//! and the small shared conversions every projection's list and Hero frames
//! read. The core mints each destination's [`GuiListFrame`](super::list::GuiListFrame)
//! and [`GuiHeroFrame`] in `crate::gui_core::gui_library`, so no
//! per-destination frame type lives here.
//!
//! The section carries the shown list and Hero, the top bar's destination
//! tabs, and the navigation rail's pinned sections. Each is a neutral value: a
//! list frame names no destination, a Hero frame names no destination, a tab is
//! a position, a label, the icon the core resolved for its destination, and the
//! destination's stable identity, and a pin is the saved pin with the tab it
//! resolved to.

use crate::gui_core::{
    GuiArtShape, GuiLibraryArtwork, GuiLibraryIcon, GuiLibraryMenuItem, GuiLibraryTab, GuiRowArt,
    GuiRowMediaKind,
};
use mbv_config::{GuiRailPin, TabIdentity};

use crate::art::{GuiArtRef, PLACEHOLDER_PATH, art_url, card_path};

pub(crate) mod collections;

use super::hero::GuiHeroFrame;
use super::list::{
    GUI_RAIL_LETTERS, GuiLetterFrame, GuiLettersFrame, GuiListFrame, GuiListRowFrame,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowMediaKind as NeutralRowMediaKind,
    GuiRowRole, GuiRowThumbFrame,
};
use super::summary::GuiSummaryFrame;

/// The Library's one section (design D6): the shown list, the shown Hero, and
/// the destination tabs the top bar paints. The core mints it from the active
/// destination's projection and sends it as the `library` section; `null`
/// while no presented destination is active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLibrarySection {
    /// The shown list's frame.
    pub list: GuiListFrame,
    /// The shown Hero, `None` while no row is selected.
    pub hero: Option<GuiHeroFrame>,
    /// The destination's summary panel (design D1 of `library-summary-panel`),
    /// `None` on a destination that mounts no panel.
    pub summary: Option<GuiSummaryFrame>,
    /// The presented destination tabs in catalog order.
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position while the active destination is one of the
    /// presented tabs; `None` for Home, Feeds, and every destination the GUI
    /// does not present.
    pub current_tab: Option<usize>,
    /// Whether the Home destination is active: the top bar's Home control and
    /// the Mini view's toggle read it (Home is no tab, so `current_tab`
    /// cannot answer it).
    pub home_active: bool,
    /// Monotonic counter bumped whenever a Find in Library request needs the
    /// window to surface the Library panel (expanding a Pinned Queue view to
    /// Full view, or switching Mini Queue view to Library view).
    pub reveal_panel: u64,
    /// The Services Global Search can query right now, in the canonical
    /// presentation order (change `expand-global-search-services` design D1):
    /// the core resolves them once, so the window paints a scope choice for
    /// each Service it may ask and never reads the setup itself.
    pub searchable_services: Vec<mbv_ui_model::search_sidebar::SearchService>,
    /// Monotonic counter the window watches to reset its own Search input: the
    /// core bumps it when a Search result activation ends the search, so a
    /// mouse press on a result and a keyboard `Enter` both collapse the
    /// window's Search control, clear its query, and return its scope to All
    /// (change `expand-global-search-services` design D1).
    pub search_reset_epoch: u64,
    /// Monotonic counter bumped when a Find in Library request settles naming
    /// no row to reveal (a Feed subscription the destination landed on holds no
    /// entry), so the window clears an active `/` filter without a field on
    /// [`GuiListFrame`](super::list::GuiListFrame).
    pub find_clear_filter_id: u64,
    /// The navigation rail's pinned sections, in pin order (design D5 of
    /// `add-miniview-navigation-rail`): the Queue and Playlists pins, and each
    /// destination pin that resolves to a presented tab. A pin that resolves to
    /// no presented destination is left out here and stays in the core's store.
    pub rail_pins: Vec<GuiLibraryPinFrame>,
    /// The OPDS catalog's browse band (change `add-opds-ebook-reader`, design
    /// D4): the mode pills, the Back control, and the placeholder a catalog
    /// that cannot present paints. `None` on every destination that browses no
    /// OPDS catalog.
    pub opds: Option<GuiOpdsBandFrame>,
}

/// The OPDS catalog's browse band (change `add-opds-ebook-reader`, design D4):
/// the browse modes the root navigation feed supplies, as one pill each, the
/// Back control a drilled-down browse paints, and the placeholder a catalog
/// that cannot present shows instead of its book list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiOpdsBandFrame {
    /// One pill per root navigation entry, in root order, the selected mode's
    /// marked.
    pub modes: Vec<GuiOpdsModeFrame>,
    /// The title of the feed the Back control restores, `None` while the
    /// browse sits at a mode's own root.
    pub back: Option<String>,
    /// The placeholder the band paints instead of a book list, `None` while
    /// the catalog can present one.
    pub placeholder: Option<String>,
}

/// One OPDS browse-mode pill (change `add-opds-ebook-reader`, design D4): the
/// mode's index in the root feed's entries, its label, and whether the browse
/// sits on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiOpdsModeFrame {
    /// The mode's index in the root navigation feed.
    pub index: usize,
    /// The mode's label: the root entry's title.
    pub label: String,
    /// Whether the browse sits on this mode.
    pub active: bool,
}

impl GuiLibrarySection {
    /// One destination's frames before the Library's own chrome: the list, the
    /// Hero, and the summary panel a destination's builder mints.
    ///
    /// The chrome belongs to the Library rather than to one destination — the
    /// tabs, the current tab, the Home fact, the reveal counter, the Search and
    /// Find counters, and the rail pins — so the section that presents a
    /// destination fills it, and a destination's builder spells none of it.
    #[must_use]
    pub fn without_chrome(
        list: GuiListFrame,
        hero: Option<GuiHeroFrame>,
        summary: Option<GuiSummaryFrame>,
    ) -> Self {
        Self {
            list,
            hero,
            summary,
            tabs: Vec::new(),
            current_tab: None,
            home_active: false,
            reveal_panel: 0,
            searchable_services: Vec::new(),
            search_reset_epoch: 0,
            find_clear_filter_id: 0,
            rail_pins: Vec::new(),
            opds: None,
        }
    }
}

/// One destination tab of the top bar (design D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLibraryTabFrame {
    /// The tab position the open-destination command takes, where 0 is Home.
    pub position: usize,
    /// The tab's label: the library's display name.
    pub label: String,
    /// The Service group the tab sits under in the Library sidebar (change
    /// `gui-library-navigation-sidebar` design D2): the label the core resolved
    /// for the destination's Service, so the sidebar groups tabs without
    /// naming a Service or a destination.
    pub service: String,
    /// The destination's resolved icon (design D1 of
    /// `add-miniview-navigation-rail`): the core minted it, so no window file
    /// names a destination or a collection type.
    pub icon: GuiLibraryIcon,
    /// The destination's stable identity (design D5 of
    /// `add-miniview-navigation-rail`): the value a rail pin names, so a right
    /// press on an unpinned tab pins the destination the next launch restores.
    pub identity: TabIdentity,
}

impl From<GuiLibraryTab> for GuiLibraryTabFrame {
    fn from(tab: GuiLibraryTab) -> Self {
        Self {
            position: tab.position,
            label: tab.label,
            service: tab.service,
            icon: tab.icon,
            identity: tab.identity,
        }
    }
}

/// One pinned section of the navigation rail (design D5 of
/// `add-miniview-navigation-rail`): the saved pin, with the presented tab it
/// resolved to. The core leaves out a pin that resolves to no presented
/// destination, so every entry the rail paints names a section it can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLibraryPinFrame {
    /// The pin itself, so a right press unpins the section it paints.
    pub pin: GuiRailPin,
    /// The tab position a destination pin resolved to, which its press opens;
    /// `None` for the Queue and Playlists pins, which name no tab.
    pub position: Option<usize>,
}

/// The Library's right-click item menu (the row-menu command): the row the
/// entries are about, and the TUI menu builder's entries in the builder's
/// order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLibraryRowMenuFrame {
    /// The row's destination identity the command named.
    pub row: crate::gui_core::GuiLibraryMenuRow,
    /// The TUI menu builder's entries for the row.
    pub entries: Vec<GuiMenuEntryFrame>,
}

/// One entry of the picked item's menu, as the window paints it (design D8):
/// the label, the key hint the row menu shows when the entry has one, and the
/// entry's index in the shared builder's order — the index a chosen entry
/// sends back, so a window that paints only some entries still executes
/// the one it painted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiMenuEntryFrame {
    pub label: String,
    pub key_hint: Option<String>,
    pub index: usize,
}

impl From<&crate::gui_core::GuiLibraryRowMenu> for GuiLibraryRowMenuFrame {
    fn from(menu: &crate::gui_core::GuiLibraryRowMenu) -> Self {
        Self {
            row: menu.row.clone(),
            entries: menu.entries.iter().map(GuiMenuEntryFrame::from).collect(),
        }
    }
}

impl From<&GuiLibraryMenuItem> for GuiMenuEntryFrame {
    fn from(entry: &GuiLibraryMenuItem) -> Self {
        Self {
            label: entry.label.clone(),
            key_hint: entry.key_hint.clone(),
            index: entry.index,
        }
    }
}

impl From<&GuiLibraryArtwork> for GuiArtRef {
    fn from(artwork: &GuiLibraryArtwork) -> Self {
        match artwork {
            GuiLibraryArtwork::Image { key, .. } => Self::Image {
                src: art_url(&card_path(key)),
            },
            GuiLibraryArtwork::Placeholder => Self::Placeholder {
                src: art_url(PLACEHOLDER_PATH),
            },
            GuiLibraryArtwork::Loading => Self::Loading,
        }
    }
}

/// The art one top-level Library row shows (gui-delineated-rows design D4),
/// mirroring `crate::gui_core::GuiRowArt`: the row's cached image and the fit its own
/// pixels ask for, a fetch in flight, a source that gave no image, or a row
/// kind with no art source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiRowArtFrame {
    /// The row's cached image, painted as `src`; `square` says the image shows
    /// whole instead of cover-filling the thumb.
    Image { art: GuiArtRef, square: bool },
    /// The row's image fetch is in flight or awaits its retry.
    Loading,
    /// The row's source answered with no image.
    Missing,
    /// The row's kind declares no art source.
    NoSource,
}

impl From<&GuiRowArt> for GuiRowArtFrame {
    fn from(art: &GuiRowArt) -> Self {
        match art {
            GuiRowArt::Image { key, square } => Self::Image {
                art: GuiArtRef::Image {
                    src: art_url(&card_path(key)),
                },
                square: *square,
            },
            GuiRowArt::Loading => Self::Loading,
            GuiRowArt::Missing => Self::Missing,
            GuiRowArt::NoSource => Self::NoSource,
        }
    }
}

/// The media kind a row without an image shows (design D4), mirroring
/// `crate::gui_core::GuiRowMediaKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiRowMediaKindFrame {
    Audio,
    Video,
}

impl From<GuiRowMediaKind> for GuiRowMediaKindFrame {
    fn from(kind: GuiRowMediaKind) -> Self {
        match kind {
            GuiRowMediaKind::Audio => Self::Audio,
            GuiRowMediaKind::Video => Self::Video,
        }
    }
}

/// One row's neutral thumb frame (design D6): the row's art state with its
/// fit, and the media kind every state carries, which shapes the thumb's box
/// before the image arrives and picks the icon the thumb paints while the row
/// holds no image. The one conversion every destination's row projection
/// reads, so no destination restates which states fall back to the icon.
#[must_use]
pub fn row_thumb_frame(art: &GuiRowArtFrame, media: GuiRowMediaKindFrame) -> GuiRowThumbFrame {
    let media = match media {
        GuiRowMediaKindFrame::Audio => NeutralRowMediaKind::Audio,
        GuiRowMediaKindFrame::Video => NeutralRowMediaKind::Video,
    };
    match art {
        GuiRowArtFrame::Image { art, square } => GuiRowThumbFrame::Image {
            art: art.clone(),
            square: *square,
            media,
        },
        GuiRowArtFrame::Loading => GuiRowThumbFrame::Loading(media),
        GuiRowArtFrame::Missing => GuiRowThumbFrame::Missing(media),
        GuiRowArtFrame::NoSource => GuiRowThumbFrame::NoSource(media),
    }
}

/// One lettered flat list's rows and rail (design D6): the `Heading` row above
/// the first row of each letter, then the row itself, and the A to Z rail
/// anchored on the first row under each letter. The rail is present exactly
/// while a painted row carries a letter, so a date-sorted list paints none.
/// Each row arrives as its sort letter and its neutral frame, so the Audiobooks,
/// Podcasts, and Feeds projections share the heading and rail rule.
#[must_use]
pub fn lettered_list_rows(
    heading_key: &str,
    rows: impl IntoIterator<Item = (Option<char>, GuiListRowFrame)>,
) -> (Vec<GuiListRowFrame>, Option<GuiLettersFrame>) {
    let mut built = Vec::new();
    let mut heading: Option<char> = None;
    let mut letters: Vec<(Option<char>, GuiRowKey)> = Vec::new();
    for (letter, row) in rows {
        if let Some(letter) = letter
            && heading != Some(letter)
        {
            heading = Some(letter);
            built.push(letter_heading_row(heading_key, letter));
        }
        letters.push((letter, row.key.clone()));
        built.push(row);
    }
    let rail = letters
        .iter()
        .any(|(letter, _)| letter.is_some())
        .then(|| GuiLettersFrame {
            letters: GUI_RAIL_LETTERS
                .iter()
                .map(|letter| GuiLetterFrame {
                    letter: *letter,
                    first: letters
                        .iter()
                        .find(|(carried, _)| *carried == Some(*letter))
                        .map(|(_, key)| key.clone()),
                })
                .collect(),
        });
    (built, rail)
}

/// One letter heading of a lettered list: a `Heading` row that paints no press
/// and carries the letter as its title cell.
fn letter_heading_row(heading_key: &str, letter: char) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(format!("{heading_key}:{letter}")),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: letter.to_string(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The Hero artwork's box shape, mirroring `crate::gui_core::GuiArtShape` (the artwork
/// policy's arms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiArtShapeFrame {
    Landscape,
    Square,
    Portrait,
}

impl From<GuiArtShape> for GuiArtShapeFrame {
    fn from(shape: GuiArtShape) -> Self {
        match shape {
            GuiArtShape::Landscape => Self::Landscape,
            GuiArtShape::Square => Self::Square,
            GuiArtShape::Portrait => Self::Portrait,
        }
    }
}

//! The neutral Hero vocabulary (design D5 of `gui-component-architecture`):
//! one `GuiHeroFrame` carries the title and meta band, the artwork, the
//! overview, the cast, the actions, the favourite heart, and the body. The
//! core mints the frame; the window paints it and sends a `GuiHeroAct` back
//! (design D7). The facts and pills that the per-destination Heroes already
//! shared move here with the one frame, so the window holds no destination
//! Hero.

use crate::art::GuiArtRef;
use crate::gui_core::{GuiCastMember, GuiHeroFactLabel, GuiHeroFactRow, GuiHeroPill};

use super::library::{GuiArtShapeFrame, GuiMenuEntryFrame};
use super::list::{GuiListFrame, GuiMetaSegmentFrame, GuiRowKey, gui_meta_segments};

/// One Hero (design D5): the title and meta band, the artwork box, the
/// overview and cast bands, the action row, the favourite heart, and the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroFrame {
    /// The picked item's own name, as the Hero's title.
    pub title: String,
    /// Whether the title is a link to the item's place in its library (user
    /// request 2026-11-29): a press sends `GuiHeroAct::Title`, and the core
    /// navigates to the item. True only when the item has a place and no
    /// larger unit took the meta band's place entry (design D6).
    pub title_link: bool,
    /// Whether the title paints in capitals (user request 2026-12-10): the
    /// window transforms the painted text, and the title string keeps the
    /// item's own case. True only on the artist page's Hero.
    pub title_caps: bool,
    /// The meta band's entries, in paint order: the item's own short facts,
    /// then the larger unit's name.
    pub meta: Vec<GuiHeroMetaFrame>,
    /// The labelled fact rows, in paint order.
    pub rows: Vec<GuiHeroFactRowFrame>,
    /// The artwork box the Hero reserves.
    pub art_shape: GuiArtShapeFrame,
    /// The Hero's artwork, present exactly while the item obtains art from
    /// the image cache; the window paints its own placeholder while `None`.
    pub art: Option<GuiArtRef>,
    /// The cleaned overview text, when the item's payload carries one.
    pub overview: Option<String>,
    /// The movie's cast members, in the order Emby gives. Empty on every other
    /// item kind.
    pub cast: Vec<GuiCastMemberFrame>,
    /// The action row, painted by CONTROL BASE.
    pub actions: Vec<GuiHeroActionFrame>,
    /// The picked item's menu entries the More-actions control paints (design
    /// D8): the core builds what its own action buttons do not already offer,
    /// so the window paints what the core can run. Empty while the item
    /// offers no menu.
    pub menu: Vec<GuiHeroMenuEntryFrame>,
    /// The heart control's facts, present exactly when the item supports
    /// favourites.
    pub favourite: Option<GuiHeroFavouriteFrame>,
    /// The Hero's body band.
    pub body: GuiHeroBodyFrame,
}

/// One cast member of a Hero (user request 2026-12-08): the person's name and
/// the role the item credits them with, when it names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiCastMemberFrame {
    /// The person's name.
    pub name: String,
    /// The role the item credits the person with, when the payload carries
    /// one.
    pub role: Option<String>,
}

impl From<&GuiCastMember> for GuiCastMemberFrame {
    fn from(member: &GuiCastMember) -> Self {
        Self {
            name: member.name.clone(),
            role: member.role.clone(),
        }
    }
}

/// One Hero meta entry (design D6): one short fact the band paints under the
/// title, as typed segments with an optional external URL, or the larger
/// unit's name as the Home library-place link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroMetaFrame {
    /// The entry's typed runs of text.
    pub segments: Vec<GuiMetaSegmentFrame>,
    /// The external URL a press opens (`None` on plain text and on the place
    /// entry).
    pub link: Option<String>,
    /// Whether the entry's text is the larger unit's name as the Home
    /// library-place link: a press navigates to that unit.
    pub place: bool,
}

/// One Hero action (design D5): the action's stable identity and the label
/// its control paints. A press sends the identity in `GuiHeroAct::Action`
/// (design D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroActionFrame {
    /// The action's stable identity.
    pub id: GuiHeroActionId,
    /// The label the control paints.
    pub label: String,
    /// Whether the control is the pick of its group (change
    /// `add-opds-ebook-reader`, design D4): the Book Hero's format selector
    /// marks the format its Read action opens. Every other Hero's actions
    /// carry `false`.
    pub active: bool,
    /// Whether the control is unavailable (change `add-opds-ebook-reader`,
    /// design D4): the Book Hero's Read action while the catalog offers no
    /// format this build opens. A disabled control paints dimmed and sends
    /// nothing.
    pub disabled: bool,
}

/// One Hero action's stable identity (design D7): the core resolves it to the
/// destination's own action.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuiHeroActionId(String);

impl GuiHeroActionId {
    /// The id the core mints for one Hero action.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id's string form.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The Hero's More-actions menu entry (design D8): the entry's label and key
/// hint, and the core's shared-builder index a press sends in
/// `GuiHeroAct::MenuEntry` (design D7), so the core rebuilds the action for
/// the picked item at that index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroMenuEntryFrame {
    /// The label the entry paints.
    pub label: String,
    /// The key hint painted beside the label, when the entry names one.
    pub key_hint: Option<String>,
    /// The entry's own shared-builder index, forwarded verbatim on a press —
    /// never a position in the list the menu paints.
    pub index: usize,
    /// Whether the entry paints in the canvas's destructive tone (change
    /// `filesystem-item-rename-delete`, task 4.2): the flag derives from the
    /// entry's action in the core's projection, so a Delete entry paints the
    /// destructive tone under a divider.
    pub destructive: bool,
}

impl From<&GuiMenuEntryFrame> for GuiHeroMenuEntryFrame {
    fn from(entry: &GuiMenuEntryFrame) -> Self {
        Self {
            label: entry.label.clone(),
            key_hint: entry.key_hint.clone(),
            index: entry.index,
            destructive: entry.destructive,
        }
    }
}

/// The Hero's favourite heart (design D5): the item the toggle addresses and
/// its current state. A press sends `GuiHeroAct::SetFavourite` with the new
/// state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroFavouriteFrame {
    /// The item the heart addresses.
    pub item: GuiRowKey,
    /// Whether the item is a favourite.
    pub favourite: bool,
}

/// The Hero's body band (design D5): nothing, or one list the Hero paints
/// under its section header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiHeroBodyFrame {
    /// The Hero paints no body band.
    None,
    /// The Hero paints one WORKSPACE list under its section header.
    Workspace(GuiListFrame),
    /// The Hero paints one grouped body under its section header (change
    /// `artist-page-album-sections` design D2): the album Hero's tracklist, the
    /// artist page's albums over their tracks, and the Shows series' seasons
    /// over their episodes (change `shows-hero-season-sections` design D1).
    Tracklist {
        /// The body list the Hero paints.
        list: GuiListFrame,
        /// Whether every section the body paints has landed, even when a
        /// section holds no row (change `artist-page-album-sections` design D4,
        /// renamed by change `shows-hero-season-sections` design D1): the fact
        /// belongs to the sections, not to the tracks, because this variant
        /// carries the Music Hero's grouped bodies and the Shows series body.
        /// `false` while a fetch is pending, so the window waits before it
        /// opens the first section.
        sections_landed: bool,
        /// The section the body asks the window to open first (change
        /// `shows-hero-season-sections` design D9), `None` while the core asks
        /// for no seed.
        section_seed: Option<GuiSectionSeed>,
        /// What each of the body's sections holds (change
        /// `shows-hero-season-sections` design D4, D6): a Music track list's
        /// plain rows, or a Shows season's detailed episode rows. The window
        /// picks the body's look from it, so the look follows a fact the core
        /// states and never the rows' own content.
        section_rows: GuiSectionRowsFrame,
        /// Per-section Hero artwork keyed by the section's heading row key:
        /// when a section is open and maps to an entry here, the Hero paints
        /// that art in place of `frame.art`; otherwise it falls back to
        /// `frame.art`. Empty when sections do not override Hero art.
        section_art: Vec<(GuiRowKey, GuiArtRef)>,
    },
}

/// What each section of a grouped body holds (change
/// `shows-hero-season-sections` design D4, D6): the plain rows of a Music track
/// list, or the detailed rows of a Shows season.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSectionRowsFrame {
    /// A plain row: the item's number, its name, and its duration.
    Plain,
    /// A detailed row: the item's name, its trailing runtime, and the item's
    /// description under them.
    Detailed,
}

/// The section a Hero body asks the window to open first (change
/// `shows-hero-season-sections` design D9): the section's header row key and
/// the press number that minted it. The window opens the section once per
/// press, so a later frame of the same press leaves a section the user closed
/// shut, and a new press opens it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSectionSeed {
    /// The section's header row key.
    pub key: GuiRowKey,
    /// The press number that minted the seed: it rises on each press, so the
    /// window tells one press's seed from the next.
    pub press: u64,
}

impl GuiHeroBodyFrame {
    /// The list the body paints, whichever look it takes; `None` while the
    /// Hero paints no body band.
    #[must_use]
    pub fn list(&self) -> Option<&GuiListFrame> {
        match self {
            Self::Workspace(body) => Some(body),
            Self::Tracklist { list, .. } => Some(list),
            Self::None => None,
        }
    }
}

/// One labelled Hero fact row (design D1): the window paints the label word
/// from the label enum, and the value through its typed segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroFactRowFrame {
    /// Which label word the row paints.
    pub label: GuiHeroFactLabelFrame,
    /// The row's typed runs of text.
    pub value: Vec<GuiMetaSegmentFrame>,
}

/// The label word of one Hero fact row (design D1), mirroring
/// `crate::gui_core::GuiHeroFactLabel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiHeroFactLabelFrame {
    /// The movie's directors, joined with `, `.
    Director,
    /// The item's release date.
    Released,
    /// The movie's studios, joined with `, `.
    Studio,
    /// The audiobook's author.
    Author,
    /// The podcast episode's or the feed entry's publish date.
    Published,
    /// The home-video item's date added (`DateCreated`).
    Added,
    /// The book's categories (change `add-opds-ebook-reader`, design D4).
    Categories,
    /// The book's reading progress (change `add-opds-ebook-reader`, design
    /// D4): the percentage this device recorded.
    Progress,
}

impl From<&GuiHeroPill> for GuiHeroMetaFrame {
    fn from(pill: &GuiHeroPill) -> Self {
        Self {
            segments: gui_meta_segments(&pill.segments),
            link: pill.link.clone(),
            place: false,
        }
    }
}

impl From<&GuiHeroFactRow> for GuiHeroFactRowFrame {
    fn from(row: &GuiHeroFactRow) -> Self {
        Self {
            label: GuiHeroFactLabelFrame::from(row.label),
            value: gui_meta_segments(&row.value),
        }
    }
}

impl From<GuiHeroFactLabel> for GuiHeroFactLabelFrame {
    fn from(label: GuiHeroFactLabel) -> Self {
        match label {
            GuiHeroFactLabel::Director => Self::Director,
            GuiHeroFactLabel::Released => Self::Released,
            GuiHeroFactLabel::Studio => Self::Studio,
            GuiHeroFactLabel::Author => Self::Author,
            GuiHeroFactLabel::Published => Self::Published,
            GuiHeroFactLabel::Added => Self::Added,
        }
    }
}

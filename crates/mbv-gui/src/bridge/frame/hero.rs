//! The neutral Hero vocabulary (design D5 of `gui-component-architecture`):
//! one `GuiHeroFrame` carries the header, the detail block, the artwork, the
//! overview, the cast, the actions, the favourite heart, and the body. The core mints the frame; the window paints it and sends a
//! `GuiHeroAct` back (design D7). The facts, pills, and cast member frames
//! that the per-destination Heroes already shared move here with the one
//! frame, so the window holds no destination Hero.

use crate::art::GuiArtRef;
use crate::gui_core::{
    GuiHeroCastMember, GuiHeroFactLabel, GuiHeroFactRow, GuiHeroFacts, GuiHeroPill,
};

use super::library::{GuiArtShapeFrame, GuiMenuEntryFrame};
use super::list::{GuiListFrame, GuiMetaSegmentFrame, GuiRowKey, gui_meta_segments};

/// One Hero (design D5): the header band, the detail block, the artwork box,
/// the overview and cast bands, the action row, the favourite heart, and the
/// body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroFrame {
    /// The header band's title and fact pills.
    pub header: GuiHeroHeaderFrame,
    /// The detail block's text, beside the artwork.
    pub detail: GuiHeroDetailFrame,
    /// The artwork box the Hero reserves.
    pub art_shape: GuiArtShapeFrame,
    /// The Hero's artwork, present exactly while the item obtains art from
    /// the image cache; the window paints its own placeholder while `None`.
    pub art: Option<GuiArtRef>,
    /// The cleaned overview text, when the item's payload carries one.
    pub overview: Option<String>,
    /// The movie's cast, in the order Emby gives. Empty on every other item
    /// kind.
    pub cast: Vec<GuiHeroCastMemberFrame>,
    /// The detail block's actions, painted by CONTROL BASE.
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

/// The Hero's header band (design D5): the title and the fact pills, in paint
/// order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroHeaderFrame {
    /// The big title: the largest unit.
    pub title: String,
    /// Whether the title is a link to the item's place in its library (user
    /// request 2026-11-29): a press sends `GuiHeroAct::Title`, and the core
    /// navigates to the item. A title with no such place is plain text.
    pub title_link: bool,
    /// The fact pills, in paint order.
    pub pills: Vec<GuiHeroPillFrame>,
}

/// The Hero's detail block (design D5): the label, the eyebrow, the selected
/// item's name when a parent took the header, the block's pills, and the
/// labelled fact rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroDetailFrame {
    /// The block's label.
    pub label: String,
    /// The block's label line, when the item has one.
    pub eyebrow: Option<Vec<GuiMetaSegmentFrame>>,
    /// The selected item's name, only when a parent took the header.
    pub name: Option<String>,
    /// Whether the name line names an episode.
    pub name_episode: bool,
    /// The block's pills, in paint order.
    pub pills: Vec<GuiHeroPillFrame>,
    /// The labelled fact rows, in paint order.
    pub rows: Vec<GuiHeroFactRowFrame>,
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
}

impl From<&GuiMenuEntryFrame> for GuiHeroMenuEntryFrame {
    fn from(entry: &GuiMenuEntryFrame) -> Self {
        Self {
            label: entry.label.clone(),
            key_hint: entry.key_hint.clone(),
            index: entry.index,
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

/// The Hero's body band (design D5): nothing, or a WORKSPACE list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiHeroBodyFrame {
    /// The Hero paints no body band.
    None,
    /// The Hero paints one WORKSPACE list under its section header.
    Workspace(GuiListFrame),
}

/// One Hero's facts (design D1 of `gui-hero-design-polish`): the header
/// band's pills and the detail block's labelled rows, each in paint order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroFactsFrame {
    /// One short fact per pill, in paint order.
    pub pills: Vec<GuiHeroPillFrame>,
    /// One labelled fact per row, in paint order.
    pub rows: Vec<GuiHeroFactRowFrame>,
}

/// One short Hero fact (design D1): its typed segments, so the pill's text
/// and type colour stay as today, and the optional URL a link pill opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroPillFrame {
    /// The pill's typed runs of text.
    pub segments: Vec<GuiMetaSegmentFrame>,
    /// The URL a link pill opens (`None` on a plain fact pill).
    pub link: Option<String>,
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
    /// The series' network: its first studio.
    Network,
    /// The audiobook's author.
    Author,
    /// The podcast episode's or the feed entry's publish date.
    Published,
}

/// One member of a movie's cast section (design D3 of
/// `gui-hero-design-polish`), mirroring `crate::gui_core::GuiHeroCastMember`:
/// the person's name and role, the initials the photo's round box falls back
/// to, and the photo reference the window paints — `None` when the person
/// carries no photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeroCastMemberFrame {
    /// The person's name.
    pub name: String,
    /// The role painted beside the name: the person's role, else their kind.
    pub role: String,
    /// The initials the photo box paints when no photo shows: the first
    /// letter of the name's first two words, upper case.
    pub initials: String,
    /// The person's Primary photo as the window paints it. `None` with no id
    /// or no tag; `Some` holds the fetch's loading state while it runs.
    pub photo: Option<GuiArtRef>,
}

impl From<&GuiHeroFacts> for GuiHeroFactsFrame {
    fn from(facts: &GuiHeroFacts) -> Self {
        Self {
            pills: facts.pills.iter().map(GuiHeroPillFrame::from).collect(),
            rows: facts.rows.iter().map(GuiHeroFactRowFrame::from).collect(),
        }
    }
}

impl From<&GuiHeroPill> for GuiHeroPillFrame {
    fn from(pill: &GuiHeroPill) -> Self {
        Self {
            segments: gui_meta_segments(&pill.segments),
            link: pill.link.clone(),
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
            GuiHeroFactLabel::Network => Self::Network,
            GuiHeroFactLabel::Author => Self::Author,
            GuiHeroFactLabel::Published => Self::Published,
        }
    }
}

impl From<&GuiHeroCastMember> for GuiHeroCastMemberFrame {
    fn from(member: &GuiHeroCastMember) -> Self {
        Self {
            name: member.name.clone(),
            role: member.role.clone(),
            initials: member.initials.clone(),
            photo: member.photo.as_ref().map(GuiArtRef::from),
        }
    }
}

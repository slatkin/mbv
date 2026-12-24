//! The neutral list vocabulary (design D6 of `gui-component-architecture`):
//! the list identity, the row identity, the row's role, its cells, its hover
//! actions, and one row frame. The core mints every value; the window paints
//! it and sends the identity back in a `GuiListAct` (design D7). A row carries
//! no destination fact: the destination lives in the core's projection, and
//! the window keys its list state by `GuiListId` alone.

use std::fmt;
use std::sync::Arc;

use mbv_feed::FeedPlatform;
use mbv_ui_model::media_list::{ActiveProgress, MediaSemanticState};
use mbv_ui_model::meta::{MetaKind, MetaSegment};

use crate::art::GuiArtRef;
use crate::gui_core::{GuiListLayout, GuiListSortFrame};

/// One typed segment of a meta row: `{ text, kind }` on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiMetaSegmentFrame {
    /// The segment's text.
    pub text: String,
    /// The data type the text carries, which picks its colour.
    pub kind: GuiMetaKindFrame,
}

/// The data type of a meta segment, mirroring `mbv_ui_model::meta::MetaKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiMetaKindFrame {
    Plain,
    Time,
    Date,
    Count,
    Label,
    Secondary,
    Role,
}

impl From<MetaKind> for GuiMetaKindFrame {
    fn from(kind: MetaKind) -> Self {
        match kind {
            MetaKind::Plain => Self::Plain,
            MetaKind::Time => Self::Time,
            MetaKind::Date => Self::Date,
            MetaKind::Count => Self::Count,
            MetaKind::Label => Self::Label,
            MetaKind::Secondary => Self::Secondary,
            MetaKind::Role => Self::Role,
        }
    }
}

impl From<&MetaSegment> for GuiMetaSegmentFrame {
    fn from(segment: &MetaSegment) -> Self {
        Self {
            text: segment.text.clone(),
            kind: segment.kind.into(),
        }
    }
}

/// The wire segments of one typed text run, in paint order: the pills and
/// the fact rows' values (`gui-hero-design-polish` design D1).
#[must_use]
pub fn gui_meta_segments(segments: &[MetaSegment]) -> Vec<GuiMetaSegmentFrame> {
    segments.iter().map(GuiMetaSegmentFrame::from).collect()
}

/// One list instance's opaque identity (design D6): the core mints it per
/// destination, view, and collection, and the window keys its list state by
/// it. The window never reads its parts; it prints the id for the pointer
/// marker (design D8).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuiListId(String);

impl GuiListId {
    /// The id the core mints for one list instance.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl fmt::Display for GuiListId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One row's stable identity (design D6): the id the core mints today, as the
/// row's own id string. A `GuiListAct` names a row by this key, never by a
/// position, so a press built from a stale paint addresses the row that paint
/// showed or nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuiRowKey(String);

impl GuiRowKey {
    /// The key the core mints for one row.
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The key's string form, which a projection matches against the core's
    /// own row ids.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GuiRowKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The part a row plays in its list (design D3, D6): the row host paints one
/// shape per role, and the level's own cells stay inside the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiRowRole {
    /// A tree list's top-level row, or a flat list's only row kind.
    Root,
    /// A tree row that opens to show children.
    Branch,
    /// A tree row with no children, and a flat list's ordinary item row.
    Leaf,
    /// A tree list's top-level row over one collection's own tree — a Music
    /// collection — which opens and closes and offers nothing else
    /// (`tree-accordion-library-roots` design D5): no art, no menu, no drag,
    /// and no control but its toggle.
    Collection,
    /// A grouped body's letter or section heading: it paints no press.
    Heading,
    /// The gap between two sections of a flat list, such as Home's: it paints
    /// no cell, no press, and no art. It is a row so the frame carries the gap
    /// the projection decides, and the level paints it at its own height.
    Spacer,
    /// A draft field row, such as the Playlists rename row.
    Field,
}

impl GuiRowRole {
    /// Whether a press lands on the row: a heading, a spacer, and a draft field
    /// take none, so a press on one names no row, and a multi-selection never
    /// marks one.
    #[must_use]
    pub fn takes_press(self) -> bool {
        !matches!(self, Self::Heading | Self::Spacer | Self::Field)
    }
}

/// The text cells one row paints (design D3): the number, the primary and
/// secondary labels, the typed fact runs, and the typed trailing text. The art
/// thumb rides the row frame's `art`, and the level's own cells stay inside
/// the level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiRowCellsFrame {
    /// The number cell's text, `None` on a row that paints none.
    pub number: Option<String>,
    /// The row's primary label.
    pub title: String,
    /// The row's secondary label, `None` while the row paints one line.
    pub subtitle: Option<String>,
    /// The row's typed fact runs, in paint order.
    pub facts: Vec<GuiMetaSegmentFrame>,
    /// The row's trailing text and its data type, which picks its colour,
    /// `None` while the row paints no gutter value.
    pub trailing: Option<GuiMetaSegmentFrame>,
}

/// The media kind a row's thumb is shaped for (design D6): the box shape the
/// thumb takes, and the icon it shows while the row's source holds no image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiRowMediaKind {
    /// The row's item is audio.
    Audio,
    /// The row's item is video.
    Video,
}

/// One row's art thumb (design D6; gui-library-first-layout design D9): the
/// cached image with its fit, the fetch in flight, the source's answer of no
/// image, or a row kind with no art source. Every state carries the media kind,
/// so the thumb's box shape comes from the item's kind before its image
/// arrives, never from the loaded pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiRowThumbFrame {
    /// The row's cached image. `square` says the image shows whole instead of
    /// cover-filling the thumb.
    Image {
        /// The image the window paints.
        art: GuiArtRef,
        /// Whether the image shows whole.
        square: bool,
        /// The media kind the thumb's box is shaped for.
        media: GuiRowMediaKind,
    },
    /// The row's image fetch is in flight or awaits its retry; the media kind
    /// shapes the box the image arrives in.
    Loading(GuiRowMediaKind),
    /// The row's source answered with no image: final, and the thumb paints
    /// the media kind's icon.
    Missing(GuiRowMediaKind),
    /// The row's kind declares no art source: final, and the thumb paints the
    /// media kind's icon.
    NoSource(GuiRowMediaKind),
}

/// One row action a hover control sends (design D7): the control runs the same
/// path as the row's gesture or its menu entry, so it adds no new action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiRowActionId {
    /// Play the row.
    Play,
    /// Add the row to the queue.
    Enqueue,
    /// Shuffle the row's items.
    Shuffle,
    /// Delete the row's item through the destination's confirmation
    /// (`gui-component-architecture` design D7, task 3.5). Only a Playlists
    /// playlist row offers it today; every other destination's row resolves it
    /// to no command.
    Delete,
}

/// The hover controls one row offers (design D3, D7): the actions in paint
/// order, and whether the row is a tree parent whose control toggles it. The
/// row's open state stays window list state (design D11), so it rides no
/// frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiRowActionsFrame {
    /// The row actions the row offers, in paint order.
    pub actions: Vec<GuiRowActionId>,
    /// Whether the row is a tree parent, whose hover control opens or closes
    /// it.
    pub toggle: bool,
}

/// One row's inline segmented switch, as the summary panel's header names it
/// (design D3 of `library-summary-panel`): the switch's accessible name and its
/// options in paint order. The panel's header paints it and sends the pressed
/// option back as a `GuiSummaryAct`, so it carries no destination fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiRowSwitchFrame {
    /// The switch's accessible name.
    pub label: String,
    /// The options the switch offers, in paint order.
    pub options: Vec<GuiRowSwitchOptionFrame>,
}

/// One option of a row's inline switch (design D3 of `library-summary-panel`):
/// its stable key, its label, and whether the current choice marks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiRowSwitchOptionFrame {
    /// The option's stable key.
    pub key: GuiChoiceKey,
    /// The option's label.
    pub label: String,
    /// Whether the current choice marks the option.
    pub active: bool,
}

/// One row's span on its item's timeline (design D5): the half-open interval
/// `[start_ticks, end_ticks)`, in ticks, that the row covers. The window
/// compares the playhead's predicted position against it, so a row whose span
/// holds the position is the one playing there. An empty span holds no
/// position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiRowSpanFrame {
    /// The span's first tick, which the span holds.
    pub start_ticks: i64,
    /// The span's end tick, which the span does not hold.
    pub end_ticks: i64,
}

/// One row of a neutral list (design D6): the identity, the role, the depth,
/// the text cells, the Fact cells, the description, the play state, whether it
/// plays at the playhead, the art thumb, whether the row opens, and the hover
/// controls it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListRowFrame {
    /// The row's stable identity.
    pub key: GuiRowKey,
    /// The part the row plays in its list.
    pub role: GuiRowRole,
    /// The row's depth in a tree list; zero on a flat list's top level.
    pub depth: usize,
    /// The row's text cells.
    pub cells: GuiRowCellsFrame,
    /// The row's Fact cells (gui-library-first-layout design D8), aligned to
    /// the header's `columns`: `None` is an empty cell. Empty on every row
    /// until the destination's projection fills it.
    pub columns: Vec<Option<GuiMetaSegmentFrame>>,
    /// The row's description line, which the Large layout paints under the
    /// title (gui-library-first-layout design D8), `None` on a row that paints
    /// no description.
    pub description: Option<String>,
    /// The row's played or resume state, `None` on a list that carries none.
    pub play: Option<GuiHomeRowStateFrame>,
    /// Whether the row is the one playing at the playhead: the Workspace
    /// paints its whole row as playing, with the playing mark in its number
    /// cell, and the row's carried `play` state changes none of it.
    pub playing: bool,
    /// The row's span on its item's timeline (design D5), carried exactly
    /// while the row's item plays at the playhead and the window's predicted
    /// position picks which row of the body holds the playing mark — an
    /// Audiobooks book's chapters. The window marks the row whose span holds
    /// the position, so `playing` stays `false` on those rows. Every other
    /// row carries `None`.
    pub span: Option<GuiRowSpanFrame>,
    /// The row's art thumb, `None` on a row that paints none (a nested row).
    pub art: Option<GuiRowThumbFrame>,
    /// Whether the row opens to show children: a tree parent, or a flat row
    /// whose item the core expands.
    pub expandable: bool,
    /// The item's date as the one short row date (`day month`, the shared
    /// `row_date` over the field its Service dates the item by: Emby's
    /// `DateCreated`, a podcast episode's `publishedAt`). A podcast episode row
    /// carries its publish date here, the same date its trail holds, so a
    /// podcast card dates the episode by when it was published. `None` on an
    /// item that holds no such date, which paints none rather than an invented
    /// one. The summary panel's card paints it under its art; no other surface
    /// paints it.
    pub date_added: Option<String>,
    /// The hover controls the row offers.
    pub hover_actions: GuiRowActionsFrame,
}

impl GuiListRowFrame {
    /// Whether the row heads an album section: an expandable `Heading` row,
    /// which a Music artist page's body builds for one album (change
    /// `artist-page-album-sections` design D3).
    #[must_use]
    pub fn heads_section(&self) -> bool {
        self.role == GuiRowRole::Heading && self.expandable
    }
}

/// The state one item row paints (design D6), from the shared
/// `MediaSemanticState`: a resume state is `active` with the bounded
/// percentage (`playing`'s resume position maps the same way), `played` is
/// `played`, otherwise `ordinary`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiHomeRowStateFrame {
    Ordinary,
    Played,
    Active {
        /// The resume progress's bounded percentage, `None` when the
        /// item's runtime is unknown.
        progress: Option<u8>,
    },
}

impl From<&MediaSemanticState> for GuiHomeRowStateFrame {
    fn from(state: &MediaSemanticState) -> Self {
        match state {
            MediaSemanticState::Ordinary => Self::Ordinary,
            MediaSemanticState::Played => Self::Played,
            MediaSemanticState::Active { progress }
            | MediaSemanticState::NowPlaying { progress } => Self::Active {
                progress: progress.map(ActiveProgress::percent),
            },
        }
    }
}

/// The shape a neutral list paints (design D6): a flat list of top-level
/// rows, or a tree list whose rows open and close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiListShape {
    Flat,
    Tree,
}

/// One Fact column a flat list's header names and its rows fill
/// (gui-library-first-layout design D8): the destination's columns in priority
/// order, each holding the fact of its kind. The window decides how many show
/// from the list's measured width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiFactColumn {
    /// The item's release year.
    Year,
    /// The item's date.
    Date,
    /// The item's runtime.
    Runtime,
    /// The item's duration, or the time it has left.
    Duration,
    /// The item's genre.
    Genre,
    /// The book's narrator.
    Narrator,
    /// The item's description: a column on the layouts that show it as one,
    /// and the row's own line on the Large layout.
    Description,
    /// The row's trailing text, the gutter value a plain row shows alone.
    Trailing,
}

/// One list's header facts (design D6): the heading, the flat list's sort
/// control, its List layout, its Fact columns, the dropdowns as choice data, and
/// the refresh control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListHeaderFrame {
    /// What the heading line paints at its left end.
    pub heading: GuiListHeadingFrame,
    /// The flat list's sort control, `None` on a list with no sort.
    pub sort: Option<GuiListSortFrame>,
    /// The flat list's List layout, and the layout switch's active choice
    /// (gui-library-first-layout design D7): `Some` exactly on the flat lists
    /// the `gui-library-layouts` requirement names, `None` on the Music and
    /// Shows tree lists, Search results, a Hero list
    /// band, and the Playlists screen.
    pub layout: Option<GuiListLayout>,
    /// The destination's Fact columns in priority order
    /// (gui-library-first-layout design D8), which the rows' `columns` align
    /// to. Empty until the destinations name their columns.
    pub columns: Vec<GuiFactColumn>,
    /// The dropdowns the heading line paints, in paint order (the collection
    /// selector and the view selector, when the destination has them).
    pub choices: Vec<GuiChoiceFrame>,
    /// The `/` filter field the band paints under the heading line, `None` on a
    /// list that paints no field (the Search results and a Hero body list).
    pub filter: Option<GuiListFilterFrame>,
    /// Whether the header paints its refresh control, and whether its glyph
    /// spins.
    pub refresh: GuiListRefreshFrame,
    /// The segmented view switch the band paints after the refresh control,
    /// `None` on every list but an Emby Movies library's. A press sends
    /// [`GuiListAct::Choose`](crate::bridge::intent::GuiListAct::Choose) with the switch's id and
    /// the option's key.
    pub view_switch: Option<GuiHeaderSwitchFrame>,
}

/// One segmented view switch on a list header (change
/// `movies-grouped-tree-view` design D3): its id, its accessible name, and its
/// options in paint order, one of them active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeaderSwitchFrame {
    /// The choice id a press sends in `GuiListAct::Choose`.
    pub id: GuiChoiceId,
    /// The switch's accessible name.
    pub label: String,
    /// The options in paint order.
    pub options: Vec<GuiHeaderSwitchOptionFrame>,
}

/// One option of a [`GuiHeaderSwitchFrame`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiHeaderSwitchOptionFrame {
    /// The key a press sends in `GuiListAct::Choose`.
    pub key: GuiChoiceKey,
    /// The label the option paints.
    pub label: String,
    /// Whether the option is the active one.
    pub active: bool,
}

/// What a list header's refresh control paints (design D6;
/// gui-list-header-buttons design D7): a header that paints no control, one
/// that paints it idle, or one whose refresh is in flight and whose glyph
/// spins. The last state carries the refreshing fact, which the section build
/// fills from the active destination's own busy read, so no painter reads a
/// second source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiListRefreshFrame {
    /// The header paints no refresh control.
    None,
    /// The header paints its refresh control, and no refresh is in flight.
    Idle,
    /// The list's refresh is in flight: the control's glyph spins while it
    /// holds.
    InFlight,
}

impl GuiListRefreshFrame {
    /// Whether the header paints the refresh control at all.
    #[must_use]
    pub fn paints(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Whether the refresh is in flight, so the control's glyph spins.
    #[must_use]
    pub fn in_flight(self) -> bool {
        matches!(self, Self::InFlight)
    }

    /// The same control's paint with the refresh's busy fact: a header that
    /// paints no control keeps none.
    #[must_use]
    pub fn with_refreshing(self, refreshing: bool) -> Self {
        if !self.paints() {
            return Self::None;
        }
        if refreshing {
            Self::InFlight
        } else {
            Self::Idle
        }
    }
}

/// The `/` filter field a list header paints (design D6, D4): the placeholder
/// that names what the field narrows, which every destination words for
/// itself, and the field's accessible name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListFilterFrame {
    /// The field's placeholder, such as `Filter home`.
    pub placeholder: String,
    /// The field's accessible name, such as `Filter items`.
    pub label: String,
    /// Whether the field searches the list's own source instead of narrowing
    /// the painted rows (change `add-opds-ebook-reader`, design D4): a
    /// server-backed field sends its text to the core on Enter and the rows
    /// the source answered paint whole, because the source already narrowed
    /// them.
    pub search: bool,
    /// The text the field shows while the core owns it — a searched catalog's
    /// query — which the window mirrors while the field is closed so a press
    /// that ends the search empties the box it was typed in. `None` on a field
    /// whose text is the window's own.
    pub value: Option<String>,
}

impl GuiListFilterFrame {
    /// The field that narrows the rows a list already paints (design D6): its
    /// text is the window's own, so it searches no source and shows nothing the
    /// core owns, and each destination words its own two names.
    #[must_use]
    pub fn local(placeholder: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            placeholder: placeholder.into(),
            label: label.into(),
            search: false,
            value: None,
        }
    }
}

/// What a list header paints at the left end of its heading line (design D6):
/// a text title, or a Service mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiListHeadingFrame {
    /// A text title, as the Playlists screen paints.
    Title(String),
    /// A Service mark, which the window maps to its own mark painter, beside
    /// the name the heading paints: the destination's library name (user
    /// request 2026-12-08). `None` paints the Service's own name, as the Feeds
    /// destination's platform name and Home's route name are.
    Mark {
        mark: GuiServiceMarkFrame,
        name: Option<String>,
    },
}

/// The Service mark a list header paints (design D6), as the core names it.
/// The window maps each variant to its own brand mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiServiceMarkFrame {
    /// Home's route mark: the house the top bar's Home control paints.
    Home,
    /// Emby.
    Emby,
    /// Audiobookshelf.
    Audiobookshelf,
    /// Subsonic.
    Subsonic,
    /// A generic feed, painted with the RSS mark.
    Rss,
    /// A feed on a known Feed platform.
    Feed(FeedPlatform),
}

/// One choice control's identity (design D7): the `Choose` act names it, and
/// the core resolves it to the destination's own selector.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuiChoiceId(String);

impl GuiChoiceId {
    /// The id the core mints for one choice control.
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

impl fmt::Display for GuiChoiceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One choice entry's stable key (design D7): the `Choose` act names it, and
/// the core resolves it to the destination's own choice.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuiChoiceKey(String);

impl GuiChoiceKey {
    /// The key the core mints for one choice entry.
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The key's string form.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GuiChoiceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The mark one dropdown entry paints on its leading edge (design D6): the
/// multi-choice checkbox of a collection selector, or the single-choice radio
/// of a view selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiChoiceMarkFrame {
    /// A checkbox: every collection the selection holds is checked.
    Checkbox,
    /// A radio: exactly the chosen entry is marked.
    Radio,
}

/// The filter row one dropdown's open menu paints above its entries (design
/// D6): the collection selector narrows its collections by the typed text, and
/// the phrase says what the field finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiChoiceFilterFrame {
    /// The filter field's placeholder, such as `Find a show`.
    pub placeholder: String,
}

/// One dropdown's data (design D6): the control's identity, its trigger label,
/// the mark its entries paint, the filter row its open menu paints, and the
/// entries themselves. The window paints the menu through MENU and sends a
/// press back as `Choose` (design D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiChoiceFrame {
    /// The control's identity.
    pub id: GuiChoiceId,
    /// The trigger's label.
    pub label: String,
    /// The mark each entry paints.
    pub mark: GuiChoiceMarkFrame,
    /// The filter row the open menu paints above its entries, `None` on a
    /// dropdown that narrows nothing.
    pub filter: Option<GuiChoiceFilterFrame>,
    /// The entries the open menu paints, in order.
    pub entries: Vec<GuiChoiceEntryFrame>,
}

/// One entry of a dropdown's open menu (design D6): its stable key, its
/// label, and whether the current selection checks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiChoiceEntryFrame {
    /// The entry's stable key.
    pub key: GuiChoiceKey,
    /// The entry's label.
    pub label: String,
    /// Whether the current selection checks the entry.
    pub checked: bool,
}

/// The letters a lettered list's rail spans (design D6): A to Z, in the order
/// the rail paints them. A `#` heading for a Service's non-alphabetic names
/// stays off the rail, so it holds no entry.
pub const GUI_RAIL_LETTERS: [char; 26] = [
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S',
    'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];

/// A list's A to Z rail (design D6): one entry per letter, with the first row
/// under it. A letter no painted row carries holds no first row, so the rail
/// paints it disabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLettersFrame {
    /// The rail's letters, in order.
    pub letters: Vec<GuiLetterFrame>,
}

/// One rail letter (design D6): the letter, and the first row under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiLetterFrame {
    /// The rail letter.
    pub letter: char,
    /// The first row under the letter, `None` while no painted row carries
    /// it.
    pub first: Option<GuiRowKey>,
}

/// One list notice's kind (design D3, D6): the load line, the failure line,
/// or the empty line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiListNoticeKind {
    /// The list has not landed yet.
    Loading,
    /// The list's fetch failed.
    Failed,
    /// The list landed holding no row.
    Empty,
}

/// The one notice a list paints above its rows (design D3, D6): the kind and
/// the line's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListNoticeFrame {
    /// Which line the notice paints.
    pub kind: GuiListNoticeKind,
    /// The line's text.
    pub text: String,
}

/// One core-driven row reveal request (Find in Library, global search
/// activation, or Home Hero title link).
///
/// The monotonic `id` lets the window apply each reveal request once — even
/// after the list has already been visited — without fighting the user's later
/// collapses or scrolls. While `key` is absent from `frame.rows`, the window
/// waits without spending `id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListReveal {
    /// Monotonic request identifier minted by the GUI core.
    pub id: u64,
    /// The target row key in `frame.rows` to expand ancestors for and reveal.
    pub key: GuiRowKey,
    /// Whether `key` itself (when expandable) should also open.
    pub expand: bool,
}

/// One neutral list (design D6): the list instance's identity, its shape, its
/// header, its pick, its rows, its letter rail, and its one notice. The rows
/// ride one `Arc`, so a repaint copies no section content (the `gui-client`
/// spec).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListFrame {
    /// The list instance's identity, which the window keys its state by.
    pub id: GuiListId,
    /// The shape the list paints.
    pub shape: GuiListShape,
    /// The destination's one pick (design D6, D11; design D7 of
    /// `library-summary-panel`): the row the Hero shows, so the row the window
    /// fills and the row the Hero paints cannot name two rows. The frame
    /// carries it whether the pressed row is the list's or the summary panel's,
    /// and a key the list paints no row of fills nothing here. `None` on a list
    /// whose pick the window owns — the Search results' highlight and the
    /// Playlists screen's pick — and on a Hero body list, whose rows paint no
    /// pick.
    pub selected: Option<GuiRowKey>,
    /// The list's header facts. Boxed, so a list frame stays small enough
    /// that `GuiHeroBodyFrame` holds it without boxing (design D5).
    pub header: Box<GuiListHeaderFrame>,
    /// The list's rows, in paint order.
    pub rows: Arc<[GuiListRowFrame]>,
    /// The list's letter rail, `None` on a list with no rail.
    pub letters: Option<GuiLettersFrame>,
    /// The list's one notice, `None` while the list paints no line.
    pub notice: Option<GuiListNoticeFrame>,
    /// The row the core keeps open in this list, which the window opens one
    /// time (change `tree-accordion-library-roots` design D10): the Music
    /// tree's saved collection, so a destination opens with the collection the
    /// user left open. `None` on every other list.
    pub open_seed: Option<GuiRowKey>,
    /// Core-initiated reveal request for a specific row (Find in Library).
    pub reveal: Option<GuiListReveal>,
}

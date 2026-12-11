//! Neutral operation vocabulary of the canonical media-list owner.

use mbv_ui_msg::SelectionSummary;

/// Target-resolved operation accepted by the canonical media-list owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaListOperation<Target> {
    Move(i64),
    Page(i64),
    /// A wheel scroll of the viewport by `delta` flow rows. The viewport is
    /// released to a free anchor; the selection, multi-selection, and live
    /// range stay untouched.
    Scroll(i64),
    First,
    Last,
    ActivateCurrent,
    ContextCurrent,
    Select(Target),
    Toggle(Target),
    Range(Target),
    /// Replace the marks with exactly these rows: the rows a drag box crossed.
    /// The cursor stays, because a box picks rows and moves nothing.
    SetMarks(Vec<Target>),
    Activate(Target),
    Context(Target),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaListDisposition {
    Unhandled,
    Consumed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaListTransition<Target> {
    pub disposition: MediaListDisposition,
    pub selected_target: Option<Target>,
    pub selection_summary: Option<SelectionSummary>,
    pub external_intent: Option<RowIntent<Target>>,
}

impl<Target> MediaListTransition<Target> {
    #[must_use]
    pub fn unhandled() -> Self {
        Self {
            disposition: MediaListDisposition::Unhandled,
            selected_target: None,
            selection_summary: None,
            external_intent: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowIntent<Target> {
    Activate(Target),
    Context(Target),
    ContextSelection(Vec<Target>),
}

/// The clamped one-column viewport of a [`MediaList`](super::MediaList) for a
/// given painted height: `offset` is the display-row index at the viewport
/// top, so display row `i` paints at screen row `i - offset`. `total_rows`
/// counts every display row (items, headings, spacers alike).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WideViewport {
    pub offset: usize,
    pub height: usize,
    pub total_rows: usize,
}

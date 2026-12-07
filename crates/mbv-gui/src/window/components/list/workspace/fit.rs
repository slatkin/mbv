//! WORKSPACE's column fit (design D12): which of the table's columns the
//! measured width holds.
//!
//! The table paints a number cell, a title, a duration, and a resume run. A
//! Hero pane too narrow for all four drops the run first and the duration next,
//! and keeps the number and the title: the name is worth more to the reader
//! than either. The fit is one pure function of the measured width, and the
//! column header and every row read it, so the header's `TIME` cannot outlive
//! the durations under it.
//!
//! The two widths are the row's own grid in CSS pixels, and they are product
//! tunables: the user tunes them after implementation (design D12).

/// The column header's and every row's grid while the fit holds the duration:
/// the 16 px number, the title, and the trailing cell's 88 px.
const GRID_TRAILING: &str = "grid-template-columns: 16px minmax(0, 1fr) 88px; column-gap: 14px;";

/// The same grid once the duration goes: the trailing cell collapses to its
/// content — the hover controls, which the stylesheet overlays on the row's
/// trailing end — so the title takes the width the duration gave up.
const GRID_BARE: &str = "grid-template-columns: 16px minmax(0, 1fr) auto; column-gap: 14px;";

/// The narrowest measured width that holds the duration, in CSS pixels: the
/// row's 12 px padding on each side, the 16 px number column, the two 14 px
/// gaps, the 88 px trailing cell, and a 64 px floor under the title — 220 px.
/// Below it the duration goes, and the title takes its 88 px.
const DURATION_MIN_WIDTH_PX: f64 = 220.0;

/// The narrowest measured width that holds the resume run, in CSS pixels: the
/// duration's 220 px and the 20 px the title keeps over its floor while the run
/// still reads as a position rather than a stub — 240 px. The run goes first,
/// and the duration follows it (design D12).
const RUN_MIN_WIDTH_PX: f64 = 240.0;

/// Which of the table's columns the measured width holds (design D12): the
/// order the table gives them up in is the enum's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkspaceFit {
    /// The whole table: the number, the title, the duration, and the resume
    /// run.
    Whole,
    /// The number, the title, and the duration: the row is too narrow for the
    /// run to read, and wide enough for the time.
    NoRun,
    /// The number and the title alone: the row is too narrow for the run and
    /// the duration alike.
    TitleOnly,
}

impl WorkspaceFit {
    /// The fit of a table measured `width` CSS pixels wide. A width of zero or
    /// less is a box the layout has not measured yet, and it holds every column
    /// — the rule [`fit_text`](crate::window::truncate::fit_text) keeps, so the
    /// table never loses a column before its first report.
    #[must_use]
    pub(super) fn of(width: f64) -> Self {
        if width <= 0.0 {
            return Self::Whole;
        }
        if width >= RUN_MIN_WIDTH_PX {
            Self::Whole
        } else if width >= DURATION_MIN_WIDTH_PX {
            Self::NoRun
        } else {
            Self::TitleOnly
        }
    }

    /// The grid the column header and every row paint: the number and the title
    /// always, and the trailing cell at the duration's width while the fit
    /// holds it.
    #[must_use]
    pub(super) fn grid(self) -> &'static str {
        match self {
            Self::Whole | Self::NoRun => GRID_TRAILING,
            Self::TitleOnly => GRID_BARE,
        }
    }

    /// Whether the table paints the duration: the trailing cell's time, and the
    /// column header's `TIME` over it.
    #[must_use]
    pub(super) fn shows_duration(self) -> bool {
        matches!(self, Self::Whole | Self::NoRun)
    }

    /// Whether the table paints the resume run under a row's bottom edge.
    #[must_use]
    pub(super) fn shows_run(self) -> bool {
        matches!(self, Self::Whole)
    }
}

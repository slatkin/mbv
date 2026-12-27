//! The reader's toolbar (design D7 of `add-opds-ebook-reader`): the way back to
//! the Books destination, the book's title and where the reader is in it, the
//! table of contents toggle, the format's own controls, and the focus toggle.
//!
//! Every control the reader's keys reach has a pill here, so the same action is
//! always one press away (design D9). The toolbar paints no state of its own: it
//! shows what the reader holds and reports each press.

use dioxus_native::prelude::*;
use mbv_config::{PageFitMode, ReaderTheme};

use crate::window::components::control::pill::{Pill, PillTone};

use super::{ChapterTurn, clamped_zoom};

/// What the toolbar paints.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ToolbarView {
    /// The book's title.
    pub(super) title: String,
    /// Where the reader is: `Ch 4/18` for an EPUB, `Page 42/310` for a PDF or
    /// CBZ.
    pub(super) place: String,
    /// How far through the book the reader is, in whole percent.
    pub(super) percent: u16,
    /// How many entries the book's contents hold. A book listing none paints
    /// no toggle.
    pub(super) contents: usize,
    /// Whether the contents drawer shows.
    pub(super) contents_open: bool,
    /// Whether focus mode is on.
    pub(super) focus: bool,
    /// The controls the open book's format adds.
    pub(super) controls: FormatControls,
}

/// The controls a format adds to the toolbar (design D7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum FormatControls {
    /// An EPUB: the reading size and the theme.
    EpubMedia {
        /// The reading size the reader paints, in CSS pixels.
        font_px: u16,
        /// The theme the reader paints.
        theme: ReaderTheme,
    },
    /// A PDF or CBZ: the page turn, the fit, and the zoom.
    Pages {
        /// The page the reader shows.
        page_idx: usize,
        /// How many pages the book holds.
        page_count: usize,
        /// How the page fills the reading pane.
        fit: PageFitMode,
        /// The `[reader]` zoom a custom fit holds, in percent.
        zoom_percent: u16,
    },
}

/// The presses the toolbar reports, one handler per control.
#[derive(Debug, Clone, Copy)]
pub(super) struct ToolbarPresses {
    /// Switch back to the book library without closing the open book.
    pub(super) library: EventHandler<()>,
    /// Close the open book and return to the book library.
    pub(super) close: EventHandler<()>,
    /// The contents drawer's toggle.
    pub(super) contents: EventHandler<()>,
    /// The focus toggle.
    pub(super) focus: EventHandler<()>,
    /// The reading size, one step: `-1` smaller, `1` larger.
    pub(super) font: EventHandler<i8>,
    /// The theme cycle.
    pub(super) theme: EventHandler<()>,
    /// The chapter turn.
    pub(super) chapter: EventHandler<ChapterTurn>,
    /// The page turn: `-1` back, `1` forward.
    pub(super) page: EventHandler<i8>,
    /// The fit a fit control names.
    pub(super) fit: EventHandler<PageFitMode>,
    /// The zoom, one step: `-1` out, `1` in.
    pub(super) zoom: EventHandler<i8>,
}

/// The toolbar: the bar the reader holds above its page, with tab pills to
/// switch between the book library and the open book plus a close control.
pub(super) fn toolbar(view: &ToolbarView, presses: &ToolbarPresses) -> Element {
    let title = view.title.clone();
    let place = view.place.clone();
    let percent = view.percent;
    let library = toned_pill(
        "Library",
        PillTone::Raised,
        "data-reader-library",
        presses.library,
    );
    let reading = active_tab_pill("Reading", "data-reader-reading");
    let controls = format_controls(view, presses);
    let contents = (view.contents > 0).then(|| {
        let label = if view.contents_open {
            "Hide Contents"
        } else {
            "Contents"
        };
        pill(label, "data-reader-toc-toggle", presses.contents)
    });
    let focus = if view.focus {
        toned_pill(
            "Focus On",
            PillTone::Accent,
            "data-reader-focus-toggle",
            presses.focus,
        )
    } else {
        pill("Focus", "data-reader-focus-toggle", presses.focus)
    };
    let close = toned_pill(
        "Close",
        PillTone::Raised,
        "data-reader-close",
        presses.close,
    );
    rsx! {
        div {
            class: "reader-toolbar",
            "data-reader-toolbar": "",
            {library}
            {reading}
            div {
                class: "flex min-w-0 flex-1 flex-col",
                p {
                    class: "truncate",
                    "data-reader-title": "",
                    "{title}"
                }
                p {
                    class: "truncate",
                    "data-reader-place": "",
                    "{place} · {percent}%"
                }
            }
            {controls}
            {contents}
            {focus}
            {close}
        }
    }
}

/// The matching tab bar painted above the book library while a book is open and
/// parked, so the user can flip straight back into the open book or close it.
pub(crate) fn parked_book_bar(
    title: &str,
    on_resume: Callback<()>,
    on_close: Callback<()>,
) -> Element {
    let library = active_tab_pill("Library", "data-reader-library");
    let resume = rsx! {
        Pill {
            label: title.to_owned(),
            tone: PillTone::Raised,
            press: Some(on_resume),
            attrs: vec![Attribute::new("data-reader-resume", "", None, false)],
        }
    };
    let close = rsx! {
        Pill {
            label: "Close".to_owned(),
            tone: PillTone::Neutral,
            press: Some(on_close),
            attrs: vec![Attribute::new("data-reader-parked-close", "", None, false)],
        }
    };
    rsx! {
        div {
            class: "reader-toolbar reader-theme-default",
            "data-reader-parked-bar": "",
            {library}
            {resume}
            div { class: "flex-1" }
            {close}
        }
    }
}

/// The controls the open book's format adds.
fn format_controls(view: &ToolbarView, presses: &ToolbarPresses) -> Element {
    match view.controls {
        FormatControls::EpubMedia { font_px, theme } => {
            let previous = pill(
                "Prev",
                "data-reader-chapter-prev",
                turn(presses.chapter, ChapterTurn::Previous),
            );
            let next = pill(
                "Next",
                "data-reader-chapter-next",
                turn(presses.chapter, ChapterTurn::Next),
            );
            let smaller = pill("A-", "data-reader-font-down", step(presses.font, -1));
            let larger = pill("A+", "data-reader-font-up", step(presses.font, 1));
            let theme = pill(theme_label(theme), "data-reader-theme", presses.theme);
            rsx! {
                {previous}
                {next}
                {smaller}
                span {
                    "data-reader-font-size": "{font_px}",
                    "{font_px}px"
                }
                {larger}
                {theme}
            }
        }
        FormatControls::Pages {
            page_idx,
            page_count,
            fit,
            zoom_percent,
        } => {
            let previous = pill("Prev", "data-reader-page-prev", step(presses.page, -1));
            let next = pill("Next", "data-reader-page-next", step(presses.page, 1));
            let fit_width = fit_pill(PageFitMode::FitWidth, fit, presses.fit);
            let fit_height = fit_pill(PageFitMode::FitHeight, fit, presses.fit);
            let zoom_out = pill("Zoom -", "data-reader-zoom-out", step(presses.zoom, -1));
            let zoom_in = pill("Zoom +", "data-reader-zoom-in", step(presses.zoom, 1));
            let zoom = clamped_zoom(zoom_percent);
            rsx! {
                {previous}
                span {
                    "data-reader-page-count": "{page_count}",
                    "{page_idx + 1}/{page_count}"
                }
                {next}
                {fit_width}
                {fit_height}
                {zoom_out}
                span {
                    "data-reader-zoom": "{zoom}",
                    "{zoom}%"
                }
                {zoom_in}
            }
        }
    }
}

/// A fit control, marked as pressed while its fit is the one the reader holds.
fn fit_pill(fit: PageFitMode, active: PageFitMode, press: EventHandler<PageFitMode>) -> Element {
    let label = match fit {
        PageFitMode::FitWidth => "Fit Width",
        PageFitMode::FitHeight => "Fit Height",
        PageFitMode::Custom => "Custom",
    };
    let marker = match fit {
        PageFitMode::FitWidth => "data-reader-fit-width",
        PageFitMode::FitHeight => "data-reader-fit-height",
        PageFitMode::Custom => "data-reader-fit-custom",
    };
    let mut attrs = vec![Attribute::new(marker, "", None, false)];
    let tone = if fit == active {
        attrs.push(Attribute::new("data-reader-active", "", None, false));
        PillTone::Accent
    } else {
        PillTone::Neutral
    };
    rsx! {
        Pill {
            label: label.to_owned(),
            tone,
            press: Some(Callback::new(move |()| press.call(fit))),
            attrs,
        }
    }
}

/// One pill that reports a press with no argument.
fn pill(label: &str, marker: &'static str, press: EventHandler<()>) -> Element {
    toned_pill(label, PillTone::Neutral, marker, press)
}

/// One pressable pill painted with an explicit tone.
fn toned_pill(
    label: &str,
    tone: PillTone,
    marker: &'static str,
    press: EventHandler<()>,
) -> Element {
    rsx! {
        Pill {
            label: label.to_owned(),
            tone,
            press: Some(Callback::new(move |()| press.call(()))),
            attrs: vec![Attribute::new(marker, "", None, false)],
        }
    }
}

/// The active tab pill in the Library / Reading switcher.
fn active_tab_pill(label: &str, marker: &'static str) -> Element {
    rsx! {
        Pill {
            label: label.to_owned(),
            tone: PillTone::Accent,
            attrs: vec![
                Attribute::new(marker, "", None, false),
                Attribute::new("data-reader-active", "", None, false),
            ],
        }
    }
}

/// A pill's press of `step`, folded into the handler the toolbar reports.
fn step(press: EventHandler<i8>, step: i8) -> EventHandler<()> {
    EventHandler::new(move |()| press.call(step))
}

/// A pill's press of `turn`, folded into the handler the toolbar reports.
fn turn(press: EventHandler<ChapterTurn>, turn: ChapterTurn) -> EventHandler<()> {
    EventHandler::new(move |()| press.call(turn))
}

/// The theme cycle's label: the theme the reader paints.
fn theme_label(theme: ReaderTheme) -> &'static str {
    match theme {
        ReaderTheme::Default => "Theme: Default",
        ReaderTheme::Sepia => "Theme: Sepia",
        ReaderTheme::Light => "Theme: Light",
    }
}

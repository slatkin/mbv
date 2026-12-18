//! The ellipsis in mbv (D12 of `replace-tauri-with-blitz`): the `Truncate` and
//! `TruncateLines` components and the pure cut functions [`fit_text`] and
//! [`cut_lines`] behind them. Blitz has no `text-overflow: ellipsis` (gap G1),
//! so mbv measures the text itself over one process-wide parley context holding
//! the seven bundled faces, and writes a cut text that ends in `…` when the
//! full text does not fit.
//!
//! `Truncate` cuts one line by the box's width. `TruncateLines` cuts a wrapped
//! text by a line count: it wraps the text at the box's measured width, and a
//! text that needs more lines than the box shows keeps the longest prefix whose
//! text plus `…` still wraps within them. A wrapped box cannot cut with a
//! `max-height` alone, because the clip falls mid-line and paints no ellipsis;
//! the painter keeps its `max-height` and hidden overflow as the clip for the
//! frames before the box reports.
//!
//! The box reports its own width: it attaches an `onresize` handler, and the
//! first resolve that lays the box out queues the event (Blitz reports a box
//! that has not reported yet). The handler writes the border-box width, and the
//! cut re-runs on that width, on the text, and on the style. A box that has not
//! reported yet holds a zero width, so it keeps its whole text and its clip
//! hides the rest.

use std::borrow::Cow;
use std::sync::{LazyLock, Mutex};

use blitz_dom::decode_font_bytes;
use dioxus_native::prelude::*;
use parley::style::{FontFamily, FontWeight, LineHeight, StyleProperty};
use unicode_segmentation::UnicodeSegmentation;

use crate::window::input::f32_from_f64;
use crate::window::net::font_bytes;

/// The text style a call site measures (D12): the family, size, weight, and
/// letter spacing the class string names. `TextStyle::sans(13.0, 500.0)` is
/// the port of a 13 px medium body text box's classes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// The face family the class string names.
    family: Family,
    /// The font size, in CSS pixels.
    size: f32,
    /// The CSS font weight: 400, 500, or 600 on either face, or 700 on the mono
    /// face.
    weight: f32,
    /// The letter spacing, in em, as a Tailwind `tracking-*` value names it.
    letter_spacing: f32,
}

/// The bundled face families (D11): the sans body face and the mono face.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Family {
    /// `IBM Plex Sans`, the body face.
    Sans,
    /// `JetBrains Mono`, the mono face.
    Mono,
}

impl Family {
    /// The family name the fonts registered under (D11).
    fn name(self) -> &'static str {
        match self {
            Family::Sans => "IBM Plex Sans",
            Family::Mono => "JetBrains Mono",
        }
    }
}

impl TextStyle {
    /// The sans face at `size` CSS pixels and CSS weight `weight`.
    #[must_use]
    pub fn sans(size: f32, weight: f32) -> Self {
        Self {
            family: Family::Sans,
            size,
            weight,
            letter_spacing: 0.0,
        }
    }

    /// The mono face at `size` CSS pixels and CSS weight `weight`.
    #[must_use]
    pub fn mono(size: f32, weight: f32) -> Self {
        Self {
            family: Family::Mono,
            size,
            weight,
            letter_spacing: 0.0,
        }
    }

    /// Letter spacing in em, for a class string that carries a `tracking-*`
    /// value.
    #[must_use]
    pub fn tracking(mut self, em: f32) -> Self {
        self.letter_spacing = em;
        self
    }
}

/// The process measure (D12): one parley font context with the six bundled
/// faces, registered once, and one layout context. A `Mutex`, because the
/// measure runs on the core thread's render ticks and in tests.
struct Measure {
    fonts: parley::FontContext,
    /// No brush: the layouts carry glyphs alone, never a colour.
    layout: parley::LayoutContext<()>,
}

static MEASURE: LazyLock<Mutex<Measure>> = LazyLock::new(|| Mutex::new(Measure::new()));

impl Measure {
    /// A context with the seven bundled faces (D11) decoded from their WOFF2
    /// bytes.
    fn new() -> Self {
        let mut fonts = parley::FontContext::default();
        for face in FACE_FILES {
            let bytes = font_bytes(face).expect("every listed face is bundled");
            fonts.collection.register_fonts(
                parley::fontique::Blob::from(decode_font_bytes(bytes).into_owned()),
                None,
            );
        }
        Self {
            fonts,
            layout: parley::LayoutContext::new(),
        }
    }

    /// The builder every measure starts from: `text` at `style`. Parley takes
    /// letter spacing in pixels, so the em value scales by the font size here,
    /// as the CSS `letter-spacing: <em>` does.
    fn builder<'a>(
        &'a mut self,
        text: &'a str,
        style: &TextStyle,
    ) -> parley::RangedBuilder<'a, ()> {
        let mut builder = self
            .layout
            .ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(FontFamily::Source(
            Cow::Borrowed(style.family.name()),
        )));
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight)));
        builder.push_default(StyleProperty::LetterSpacing(
            style.letter_spacing * style.size,
        ));
        builder
    }

    /// The width of `text` at `style`, in CSS pixels, on one line.
    fn width(&mut self, text: &str, style: &TextStyle) -> f32 {
        let mut layout = self.builder(text, style).build(text);
        layout.break_all_lines(None);
        layout.width()
    }

    /// The lines `text` wraps to at `width` CSS pixels and `style`.
    fn lines(&mut self, text: &str, style: &TextStyle, width: f32) -> usize {
        let mut layout = self.builder(text, style).build(text);
        layout.break_all_lines(Some(width));
        layout.lines().count()
    }

    /// The size of the box `text` lays out at `style`: on one line when
    /// `max_width` is `None`, else wrapped within `max_width` CSS pixels.
    /// `line_height` is the multiple of the font size the box paints its lines
    /// at, so the height is the painted height and not the face's own metrics.
    fn text_box(
        &mut self,
        text: &str,
        style: &TextStyle,
        max_width: Option<f32>,
        line_height: f32,
    ) -> (f32, f32) {
        let mut builder = self.builder(text, style);
        builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
            line_height,
        )));
        let mut layout = builder.build(text);
        layout.break_all_lines(max_width);
        (layout.width(), layout.height())
    }
}

/// The line height the tooltip bubble paints its text at: the stylesheet's
/// `[data-tooltip-bubble] { line-height: 1.35 }` (`assets/app.css`), as a
/// multiple of the font size. The face's own metrics are shorter, so a measure
/// on them would size the bubble short of the line it paints.
const TOOLTIP_LINE_HEIGHT: f32 = 1.35;

/// The seven bundled face files (D11), as `net.rs` serves them.
const FACE_FILES: &[&str] = &[
    "ibm-plex-sans-latin-400-normal.woff2",
    "ibm-plex-sans-latin-500-normal.woff2",
    "ibm-plex-sans-latin-600-normal.woff2",
    "jetbrains-mono-latin-400-normal.woff2",
    "jetbrains-mono-latin-500-normal.woff2",
    "jetbrains-mono-latin-600-normal.woff2",
    "jetbrains-mono-latin-700-normal.woff2",
];

/// The width of `text` at `style`, in CSS pixels, on one line: the measure
/// the fit and the tab bar's overflow window share.
///
/// # Panics
/// Panics when the process measure is poisoned — only possible if a caller
/// panicked while holding it.
#[must_use]
pub fn text_width(text: &str, style: &TextStyle) -> f32 {
    MEASURE
        .lock()
        .expect("the measure is not poisoned")
        .width(text, style)
}

/// The size of the box `text` lays out at `style`, in CSS pixels: `(width,
/// height)`. A `max_width` of `None` lays the text out on one line; `Some` wraps
/// it within that many CSS pixels, so the box grows taller and never wider. This
/// is the measure a caller that sizes its own box takes before the first layout
/// runs — the tooltip bubble (design D4 of `gui-tooltips`).
///
/// The height is counted at [`TOOLTIP_LINE_HEIGHT`], the line height the bubble
/// paints, so a flipped bubble sits the distance from its anchor that the paint
/// puts it. The other measures keep the face's own line metrics.
///
/// # Panics
/// Panics when the process measure is poisoned — only possible if a caller
/// panicked while holding it.
#[must_use]
pub(crate) fn measure_text_box(text: &str, style: TextStyle, max_width: Option<f32>) -> (f32, f32) {
    MEASURE
        .lock()
        .expect("the measure is not poisoned")
        .text_box(text, &style, max_width, TOOLTIP_LINE_HEIGHT)
}

/// The byte index of the longest grapheme-cluster prefix of `text` that `fits`
/// accepts, or `None` when it accepts none. The predicate is monotone — a
/// longer prefix never needs fewer glyphs — so a binary search over the cluster
/// boundaries finds the longest one.
fn longest_fitting_end(text: &str, mut fits: impl FnMut(usize) -> bool) -> Option<usize> {
    let ends: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(index, cluster)| index + cluster.len())
        .collect();
    let mut low = 0;
    let mut high = ends.len();
    let mut best = None;
    while low < high {
        let mid = low + (high - low) / 2;
        if fits(ends[mid]) {
            best = Some(ends[mid]);
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    best
}

/// The longest text that fits `width` CSS pixels at `style` (D12): the text
/// unchanged when it fits, else the longest grapheme-cluster prefix whose
/// width plus the ellipsis width fits, ending in `…` (U+2026). A binary
/// search over the grapheme boundaries finds the prefix. The box width is
/// `f64` — the client rect's unit — widened from the `f32` measures it
/// compares against.
///
/// A width of zero or less is a box the layout has not measured yet — a
/// document that never resolved, or a box a layout pass collapsed. Such a box
/// keeps its whole text, and its `truncate` class clips it: measuring against
/// zero would paint the ellipsis alone.
///
/// # Panics
/// Panics when the process measure is poisoned — only possible if a caller
/// panicked while holding it.
#[must_use]
pub fn fit_text(text: &str, style: &TextStyle, width: f64) -> String {
    const ELLIPSIS: &str = "\u{2026}";
    if width <= 0.0 {
        return text.to_owned();
    }
    let mut measure = MEASURE.lock().expect("the measure is not poisoned");
    if f64::from(measure.width(text, style)) <= width {
        return text.to_owned();
    }
    let ellipsis_width = f64::from(measure.width(ELLIPSIS, style));
    let fits = |end: usize| f64::from(measure.width(&text[..end], style)) + ellipsis_width <= width;
    match longest_fitting_end(text, fits) {
        Some(end) => format!("{}{ELLIPSIS}", &text[..end]),
        // Even the ellipsis does not fit; the box clips it.
        None => ELLIPSIS.to_owned(),
    }
}

/// The text `text` cut to `lines` wrapped lines at `width` CSS pixels and
/// `style` (the boxes that show a paragraph rather than a line): `None` while
/// the whole text wraps within `lines` lines, else the longest
/// grapheme-cluster prefix whose text plus `…` still wraps within them, ending
/// in `…` (U+2026), with the whitespace the cut left before the ellipsis
/// dropped.
///
/// The wrap is the painted box's: the same face, size, weight, and letter
/// spacing ([`TextStyle`]), at the box's own content width. A box whose width
/// is zero or less has not been measured yet — the same case [`fit_text`]
/// keeps — and answers `None`, so it keeps its whole text and its painter's
/// `max-height` and hidden overflow clip it.
///
/// # Panics
/// Panics when the process measure is poisoned — only possible if a caller
/// panicked while holding it.
#[must_use]
pub fn cut_lines(text: &str, style: &TextStyle, width: f64, lines: usize) -> Option<String> {
    const ELLIPSIS: &str = "\u{2026}";
    if width <= 0.0 {
        return None;
    }
    let width = f32_from_f64(width);
    let lines = lines.max(1);
    let mut measure = MEASURE.lock().expect("the measure is not poisoned");
    if measure.lines(text, style, width) <= lines {
        return None;
    }
    let fits = |end: usize| {
        let cut = format!("{}{ELLIPSIS}", text[..end].trim_end());
        measure.lines(&cut, style, width) <= lines
    };
    match longest_fitting_end(text, fits) {
        Some(end) => Some(format!("{}{ELLIPSIS}", text[..end].trim_end())),
        // Even the ellipsis alone needs more lines; the box clips it.
        None => Some(ELLIPSIS.to_owned()),
    }
}

#[cfg(test)]
mod tests;

/// The `onresize` handler every measuring box attaches: it writes the box's
/// measured border-box width, deduped at half a pixel, so the cut re-runs on the
/// width the text wraps in.
fn report_width(mut width: Signal<f64>) -> impl FnMut(Event<ResizeData>) + 'static {
    move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let measured = border.width;
        if (*width.peek() - measured).abs() > 0.5 {
            width.set(measured);
        }
    }
}

/// The `Truncate` component (D12): the port of a text box whose the former client markup
/// carries the `truncate` class. It renders the box with the call site's
/// classes plus `truncate` — so a measure that is one frame late still clips
/// (`overflow: hidden`, `white-space: nowrap`) — and its current display
/// text, which the measure cuts when the full text does not fit.
#[derive(Props, Clone, PartialEq)]
pub struct TruncateProps {
    /// The full text.
    pub text: String,
    /// the former client class string, without `truncate` — the component appends it.
    #[props(default)]
    pub class: String,
    /// the former client element's inline `style:` string — the attributes the
    /// markup carried beside the `truncate` class (the colour and font size
    /// the text paints at, which the [`TextStyle`] only mirrors for the
    /// measure).
    #[props(default)]
    pub css: String,
    /// The further attributes the call site's box carries beside its classes
    /// and style — the `data-*` paint hooks the former markup set on the same
    /// box.
    #[props(default)]
    pub attrs: Vec<Attribute>,
    /// The style the class string names, for the measure.
    pub style: TextStyle,
}

impl std::fmt::Debug for TruncateProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TruncateProps")
            .field("text", &self.text)
            .field("class", &self.class)
            .field("css", &self.css)
            .field("attrs", &self.attrs)
            .field("style", &self.style)
            .finish()
    }
}

#[component]
pub fn Truncate(props: TruncateProps) -> Element {
    let mut display = use_signal(|| props.text.clone());
    // The box's measured width, in CSS pixels (D12): the `onresize` handler
    // writes the border-box width, and the cut re-runs on it, on the text, and
    // on the style.
    let width = use_signal(|| 0.0_f64);
    use_effect(use_reactive(
        (&props.text, &props.style),
        move |(text, style)| {
            // Reading the width subscribes the cut to every resize of the box.
            let measured = width.cloned();
            let cut = fit_text(&text, &style, measured);
            // A peek, so the write below cannot re-trigger this effect.
            if cut != display.peek().clone() {
                display.set(cut);
            }
        },
    ));

    let class = if props.class.is_empty() {
        "truncate".to_owned()
    } else {
        format!("{} truncate", props.class)
    };
    rsx! {
        div {
            class: "{class}",
            style: "{props.css}",
            onresize: report_width(width),
            ..props.attrs,
            "{display}"
        }
    }
}

/// The props of a [`TruncateLines`] box: the full text, the lines it shows, and
/// the box's own paint.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TruncateLinesProps {
    /// The full text.
    pub text: String,
    /// The lines the box shows before it cuts the text.
    pub lines: usize,
    /// The call site's class string, painted as it stands: a wrapped box keeps
    /// its own wrapping classes, so no `truncate` class is appended.
    #[props(default)]
    pub class: String,
    /// The call site's inline `style:` string — the colour, the font size, and
    /// the leading the text paints at (which the [`TextStyle`] only mirrors for
    /// the measure), and the `max-height` the box clips with until the box
    /// reports its width.
    #[props(default)]
    pub css: String,
    /// The further attributes the call site's box carries beside its classes and
    /// style — the `data-*` paint hooks the painter sets on the same box.
    #[props(default)]
    pub attrs: Vec<Attribute>,
    /// The style the class string names, for the measure.
    pub style: TextStyle,
}

/// The wrapped cut (the boxes that show a paragraph rather than a line): the
/// text wrapped at the box's own width, showing `lines` lines of it and ending
/// in `…` while it needs more. Blitz paints no `-webkit-line-clamp`, so the cut
/// is [`cut_lines`], and the call site keeps its `max-height` and hidden
/// overflow as the clip for the frames before the box reports its width.
#[component]
pub fn TruncateLines(props: TruncateLinesProps) -> Element {
    // The box's measured width, in CSS pixels: the `onresize` handler writes
    // the border-box width, and reading it here re-runs the cut on every
    // resize, on the text, and on the style.
    let width = use_signal(|| 0.0_f64);
    let painted = cut_lines(&props.text, &props.style, width.cloned(), props.lines)
        .unwrap_or_else(|| props.text.clone());
    rsx! {
        div {
            class: "{props.class}",
            style: "{props.css}",
            onresize: report_width(width),
            ..props.attrs,
            "{painted}"
        }
    }
}

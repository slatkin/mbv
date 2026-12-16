//! Headless tests of the truncate measure: the letter spacing unit
//! [`TextStyle::tracking`] is an em value, so the measure adds `em * font size`
//! per glyph, and the wrapped cut [`cut_lines`] the boxes that show a paragraph
//! make — a text that fits its lines, a text that overruns them, and a box that
//! has not reported its width.

use super::{MEASURE, TextStyle, cut_lines, measure_text_box, text_width};

/// The width the cut tests wrap at, in CSS pixels: about thirty characters of
/// the body face, so a two-line box holds a sentence and a paragraph overruns
/// it.
const WIDTH: f32 = 200.0;

/// The lines the cut tests allow.
const LINES: usize = 2;

/// A description that wraps within the cut's lines at [`WIDTH`].
const FITS: &str = "The colony wakes.";

/// A description that needs more lines than the cut allows at [`WIDTH`], with a
/// distinct head and tail: the cut keeps the head and drops the tail.
const OVERRUNS: &str = "The colony wakes to a winter nobody planned for, and the far shore answers with a silence no survey ever charted.";

/// The lines `text` wraps to at `width`, over the painted box's measure.
fn lines(text: &str, style: &TextStyle, width: f32) -> usize {
    let mut measure = MEASURE.lock().expect("the measure is not poisoned");
    measure.lines(text, style, width)
}

/// Contract (defect 1 of the artist page review): tracking adds `em * size` px
/// per glyph. Ten glyphs at 12 px and 0.14em add about 16.8 px; the unit bug
/// added about 1.4 px.
#[test]
fn tracking_adds_em_times_the_font_size_per_glyph() {
    let text = "ABCDEFGHIJ";
    let plain = text_width(text, &TextStyle::mono(12.0, 500.0));
    let tracked = text_width(text, &TextStyle::mono(12.0, 500.0).tracking(0.14));
    let spacing = tracked - plain;
    // Parley may add the spacing after each glyph or only between glyphs, so
    // the spacing is nine or ten steps of 1.68 px.
    assert!(
        (9.0 * 1.68..=10.0 * 1.68 + 0.01).contains(&spacing),
        "tracking added {spacing} px over ten glyphs"
    );
}

/// Contract (user requirement, 2026-12-11: every text the GUI cuts ends in
/// `…`): a text that wraps within the box's lines is no cut, so the painter
/// shows it whole.
#[test]
fn a_text_that_fits_its_lines_is_not_cut() {
    let style = TextStyle::sans(12.0, 400.0);
    assert!(
        lines(FITS, &style, WIDTH) <= LINES,
        "the fixture already overruns the box"
    );
    assert_eq!(cut_lines(FITS, &style, f64::from(WIDTH), LINES), None);
}

/// Contract: a text that needs more lines than the box shows ends in `…`, the
/// cut still wraps within those lines (so no paint clips it mid-line), and it
/// keeps the text's head while it drops the tail the lines cannot hold.
#[test]
fn a_long_text_ends_in_the_ellipsis_within_its_lines() {
    let style = TextStyle::sans(12.0, 400.0);
    assert!(
        lines(OVERRUNS, &style, WIDTH) > LINES,
        "the fixture fits the box"
    );
    let cut = cut_lines(OVERRUNS, &style, f64::from(WIDTH), LINES).expect("an overrun text is cut");
    assert!(
        cut.ends_with('\u{2026}'),
        "the cut does not end in the ellipsis: {cut}"
    );
    assert!(
        lines(&cut, &style, WIDTH) <= LINES,
        "the cut wraps past its lines: {cut}"
    );
    assert!(
        cut.starts_with("The colony wakes to a winter") && !cut.contains("ever charted"),
        "the cut does not keep the text's head and drop its tail: {cut}"
    );
}

/// Contract: a box that has not reported its width keeps its whole text, as the
/// single-line fit does, and the painter's `max-height` clips it.
#[test]
fn an_unmeasured_box_keeps_the_whole_text() {
    let style = TextStyle::sans(12.0, 400.0);
    assert_eq!(cut_lines(OVERRUNS, &style, 0.0, LINES), None);
}

/// Contract (design D4 of `gui-tooltips`): the box measure wraps a text within a
/// `max_width` — the box grows taller and never wider — and lays it out on one
/// line without one.
#[test]
fn a_constrained_width_wraps_the_text_taller() {
    let style = TextStyle::sans(12.0, 500.0);
    let (free_width, free_height) = measure_text_box("Expand panel", style, None);
    let (wrapped_width, wrapped_height) = measure_text_box("Expand panel", style, Some(46.0));

    assert!(wrapped_width <= 46.0);
    assert!(free_width > 46.0);
    assert!(wrapped_height > free_height);
}

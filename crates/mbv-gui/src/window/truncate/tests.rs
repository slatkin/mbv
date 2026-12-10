//! Headless tests of the truncate measure's letter spacing unit: `tracking(em)`
//! is an em value, so the measure adds `em * font size` per glyph. A regression
//! here measured 0.14em at 12 px as 0.14 px, so a long heading overflowed before
//! it cut.

use super::{TextStyle, text_width};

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

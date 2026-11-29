#[must_use]
pub fn is_control_char(ch: char) -> bool {
    ch.is_ascii_control() || matches!(ch, '\u{80}'..='\u{9f}')
}

/// Whether `ch` is an emoji or emoji-presentation codepoint: the pictograph
/// blocks, the dingbat and misc-symbol blocks the color bitmap fonts cover,
/// and the variation selectors that request emoji presentation. mbv paints
/// no emoji (2026-11-29 user rule) — a bitmap color-emoji glyph crashes the
/// GUI's GPU renderer — so provider text strips these at the wire boundary.
/// The zero-width joiner is not stripped: on its own it shapes nothing and
/// paints nothing.
#[must_use]
pub fn is_emoji_char(ch: char) -> bool {
    matches!(ch,
        '\u{2194}'..='\u{2199}'
        | '\u{21a9}'..='\u{21aa}'
        | '\u{203c}'
        | '\u{2049}'
        | '\u{2122}'
        | '\u{2139}'
        | '\u{2300}'..='\u{23ff}'
        | '\u{2600}'..='\u{27bf}'
        | '\u{2b00}'..='\u{2bff}'
        | '\u{3030}'
        | '\u{303d}'
        | '\u{3297}'
        | '\u{3299}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{20e3}'
        | '\u{1f000}'..='\u{1faff}'
        | '\u{e0020}'..='\u{e007f}'
    )
}

/// `text` with every emoji codepoint ([`is_emoji_char`]) removed. Returns the
/// input unchanged when it holds none, so the common case copies nothing new.
#[must_use]
pub fn strip_emoji(text: &str) -> String {
    if text.chars().any(is_emoji_char) {
        text.chars().filter(|ch| !is_emoji_char(*ch)).collect()
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests;

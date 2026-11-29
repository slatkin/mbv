use super::{is_emoji_char, strip_emoji};

#[test]
fn plain_text_is_unchanged() {
    assert_eq!(
        strip_emoji("Chinese Cooking Demystified"),
        "Chinese Cooking Demystified"
    );
    assert_eq!(strip_emoji("Björk — Debut"), "Björk — Debut");
}

#[test]
fn emoji_are_removed() {
    assert_eq!(
        strip_emoji("I built a PC \u{1f528}\u{1f4bb}!!"),
        "I built a PC !!"
    );
    assert_eq!(strip_emoji("\u{2764}\u{fe0f} love"), " love");
    // A flag is two regional indicators; both go.
    assert_eq!(strip_emoji("home \u{1f1fa}\u{1f1f8}"), "home ");
    // A dingbat the bitmap font also covers goes.
    assert_eq!(strip_emoji("star \u{2605}"), "star ");
}

#[test]
fn the_zero_width_joiner_stays() {
    // Sequence emoji lose their visible parts; the joiner itself paints
    // nothing, so it is not the strip's contract.
    assert!(!is_emoji_char('\u{200d}'));
}

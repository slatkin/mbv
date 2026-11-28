//! Tests of the theme layer (D16): an absent theme writes nothing, and every
//! `--ef-*` token the typed accessor names is a property `app.css` defines.
//! Pure string builders, so no document harness runs.

use super::{EfToken, ef_var, theme_style_rule};

/// The stylesheet the app loads, read so a palette name the Rust side writes
/// must exist there.
const APP_CSS: &str = include_str!("../../../assets/app.css");

/// An absent theme writes nothing, so `app.css`'s fallbacks stay and the
/// chrome paints before the first theme.
#[test]
fn an_absent_theme_writes_nothing() {
    assert_eq!(theme_style_rule(None), "");
}

/// Contract (design D1 of `gui-queue-panel-redesign`): every `--ef-*` token the
/// typed accessor names is a property `assets/app.css` defines, so a painter
/// cannot name a token that compiles and paints nothing.
#[test]
fn every_ef_token_names_a_stylesheet_property() {
    for token in EfToken::ALL {
        assert!(
            APP_CSS.contains(&format!("--ef-{}:", token.name())),
            "{} is not a property in app.css",
            token.name()
        );
        assert_eq!(ef_var(token), format!("var(--ef-{})", token.name()));
    }
}

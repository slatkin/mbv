//! The Branch swatch (`gui-tree-row-roles` design D4, D6): the token pick for
//! the flat colour square that tells a branch row apart from its siblings.
//!
//! The five canvas tokens cycle over the branch rows under one root — swatches
//! 1 to 5 over the first five, then the cycle restarts at swatch 2, so orange
//! is never followed by red. The position a swatch reads is the row's place
//! among the frame's branch rows, before any filter (change
//! `artist-page-album-sections`), so a search never repaints a swatch.

use crate::window::theme::canvas_var;

/// The five Branch swatch canvas token names, in sibling order (design D6).
pub const SWATCH_TOKENS: [&str; 5] = [
    "tree-swatch-1",
    "tree-swatch-2",
    "tree-swatch-3",
    "tree-swatch-4",
    "tree-swatch-5",
];

/// The swatch a branch row paints for its position among the branch rows under
/// its root (design D4): swatches 1 to 5 over the first five siblings, then the
/// cycle restarts at swatch 2, so orange is never followed by red.
#[must_use]
pub fn swatch_var(sibling: usize) -> String {
    canvas_var(SWATCH_TOKENS[swatch_index(sibling)])
}

/// The swatch's index into [`SWATCH_TOKENS`] for its position among the branch
/// rows under its root (design D4): the wrap rule [`swatch_var`] names, exposed
/// for the `data-tree-swatch` hook that carries the swatch number.
#[must_use]
pub fn swatch_index(sibling: usize) -> usize {
    if sibling < SWATCH_TOKENS.len() {
        sibling
    } else {
        1 + (sibling - SWATCH_TOKENS.len()) % (SWATCH_TOKENS.len() - 1)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{SWATCH_TOKENS, canvas_var, swatch_var};

    /// The stylesheet the app loads, read so a palette name the Rust side writes
    /// must exist there.
    const APP_CSS: &str = include_str!("../../assets/app.css");

    /// Contract (design D4): the swatch wraps from the fifth sibling back to
    /// blue, so orange is never followed by red.
    #[rstest]
    #[case(0, "tree-swatch-1")]
    #[case(4, "tree-swatch-5")]
    #[case(5, "tree-swatch-2")]
    #[case(9, "tree-swatch-2")]
    fn swatch_var_wraps_from_blue(#[case] sibling: usize, #[case] token: &str) {
        assert_eq!(swatch_var(sibling), canvas_var(token));
    }

    /// Contract (design D6): every swatch token this module names is a property
    /// `assets/app.css` defines, so a painter cannot name a token that compiles
    /// and paints nothing.
    #[test]
    fn every_token_names_a_stylesheet_property() {
        for token in SWATCH_TOKENS {
            assert!(
                APP_CSS.contains(&format!("--canvas-{token}:")),
                "{token} is not a property in app.css"
            );
        }
    }
}

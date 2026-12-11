//! A secret field's mask (user request 2026-12-07: the Subsonic password
//! showed as typed). Blitz paints an `<input type="password">` as plain text,
//! so a secret input asks for a face that draws a disc for every character
//! (`assets/fonts/mbv-password-dots.woff2`) while its value stays the typed
//! text. One test reads the input the field paints; the other shapes text in
//! the bundled face, so a face that stopped masking fails here and not in a
//! window nobody looked at.

use blitz_dom::{Document as _, decode_font_bytes};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use parley::PositionedLayoutItem;
use parley::style::{FontFamily, StyleProperty};

use super::super::input::{Field, FieldSecret};
use super::super::look::FieldLook;
use crate::window::net::font_bytes;

/// The face's family name in `app.css`'s `@font-face` rule.
const MASK_FAMILY: &str = "mbv Password Dots";

/// A document whose root mounts one Settings field hiding what `secret` says.
fn mounted(secret: FieldSecret) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |secret: FieldSecret| {
                rsx! {
                    Field {
                        look: FieldLook::Settings,
                        label: Some("Password".to_owned()),
                        aria_label: "Subsonic password",
                        value: "hunter2".to_owned(),
                        secret,
                        on_input: move |_: String| {},
                    }
                }
            },
            secret,
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// The one input's `attr`.
fn input_attr(doc: &DioxusDocument, attr: &str) -> Option<String> {
    let dom = doc.inner();
    let inputs = dom
        .query_selector_all("[data-field-input]")
        .expect("the selector is valid");
    assert_eq!(inputs.len(), 1, "the field painted one input");
    dom.get_node(inputs[0])
        .and_then(|node| node.attr(attr.into()))
        .map(str::to_owned)
}

/// Contract: a secret field is a password input that asks for the mask face
/// through the field token, and an ordinary field asks for neither.
#[test]
fn a_secret_input_asks_for_the_mask_face() {
    let secret = mounted(FieldSecret::Typed);
    assert_eq!(input_attr(&secret, "type").as_deref(), Some("password"));
    assert!(
        input_attr(&secret, "style")
            .is_some_and(|style| style.contains("font-family: var(--field-secret-font-family)")),
        "a secret input's own style names the mask face's token"
    );

    let plain = mounted(FieldSecret::None);
    assert_eq!(input_attr(&plain, "type").as_deref(), Some("text"));
    assert!(
        input_attr(&plain, "style").is_some_and(|style| !style.contains("secret")),
        "an ordinary input keeps its look's face"
    );
}

/// The glyph ids and advances `text` shapes to in the mask face alone.
fn shaped(text: &str) -> Vec<(u32, f32)> {
    let bytes = font_bytes("mbv-password-dots.woff2").expect("the mask face is bundled");
    let mut fonts = parley::FontContext::default();
    fonts.collection.register_fonts(
        parley::fontique::Blob::from(decode_font_bytes(bytes).into_owned()),
        None,
    );
    let mut context: parley::LayoutContext<[u8; 4]> = parley::LayoutContext::new();
    let mut builder = context.ranged_builder(&mut fonts, text, 1.0, false);
    builder.push_default(StyleProperty::FontFamily(FontFamily::Source(
        MASK_FAMILY.into(),
    )));
    builder.push_default(StyleProperty::FontSize(13.0));
    let mut layout = builder.build(text);
    layout.break_all_lines(None);
    let mut glyphs = Vec::new();
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(run) = item {
                glyphs.extend(run.glyphs().map(|glyph| (glyph.id, glyph.advance)));
            }
        }
    }
    glyphs
}

/// Contract: the face draws one same-width disc for every character, the Latin
/// letters and the ones a font usually lacks — accents, CJK, emoji — so no
/// character of a secret falls back to a face that shows it.
#[test]
fn the_mask_face_draws_one_disc_per_character() {
    let secret = "pässw0rd 中文 😀";
    let glyphs = shaped(secret);

    assert_eq!(
        glyphs.len(),
        secret.chars().count(),
        "one glyph for each character"
    );
    let (first_id, first_advance) = glyphs[0];
    assert_ne!(first_id, 0, "the disc is a glyph and not .notdef");
    assert!(
        glyphs
            .iter()
            .all(|&(id, advance)| id == first_id && (advance - first_advance).abs() < 0.01),
        "every character shapes to the same disc and the same advance: {glyphs:?}"
    );
}

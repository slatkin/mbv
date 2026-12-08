//! The one progress ring: a track circle under the played arc, turned so the
//! arc starts at the top. The queue row, the play mark, and the collapsed rail
//! each paint it at their own geometry and tokens, inside their own box.
//!
//! Each circle names `currentColor` and carries its token in its own computed
//! `color`: Blitz serialises the inline svg to usvg for painting, and usvg
//! cannot parse a `var()` in a `stroke` attribute (it drops the stroke), while
//! the serialiser resolves `currentColor` per element.

use std::f32::consts::PI;

use dioxus_native::prelude::*;

/// One ring's geometry, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingGeometry {
    /// The side of the svg's square box.
    pub size: f32,
    /// The circles' radius.
    pub radius: f32,
    /// The circles' stroke width.
    pub stroke: f32,
}

impl RingGeometry {
    /// The circles' circumference: `2π × radius`.
    #[must_use]
    pub const fn circumference(self) -> f32 {
        2.0 * PI * self.radius
    }

    /// The played arc's length: `fraction` of the circumference, clamped to
    /// the circle.
    #[must_use]
    pub const fn arc(self, fraction: f32) -> f32 {
        self.circumference() * fraction.clamp(0.0, 1.0)
    }
}

/// The ring's svg at `geometry`: the track circle in `track` under an arc of
/// `fraction` of the circle in `fill`. `class` positions the svg in the
/// caller's box.
pub fn ring_svg(
    geometry: RingGeometry,
    fraction: f32,
    track: &str,
    fill: &str,
    class: &'static str,
) -> Element {
    let RingGeometry {
        size,
        radius,
        stroke,
    } = geometry;
    let centre = size / 2.0;
    let arc = geometry.arc(fraction);
    let circumference = geometry.circumference();
    rsx! {
        svg {
            class: "{class}",
            view_box: "0 0 {size} {size}",
            width: "{size}",
            height: "{size}",
            "aria-hidden": "true",
            circle {
                cx: "{centre}",
                cy: "{centre}",
                r: "{radius}",
                fill: "none",
                stroke: "currentColor",
                style: "color: {track};",
                "stroke-width": "{stroke}",
            }
            circle {
                cx: "{centre}",
                cy: "{centre}",
                r: "{radius}",
                fill: "none",
                stroke: "currentColor",
                style: "color: {fill};",
                "stroke-width": "{stroke}",
                "stroke-linecap": "round",
                "stroke-dasharray": "{arc} {circumference}",
            }
        }
    }
}

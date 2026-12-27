//! The Lucide icons (D13 of `replace-tauri-with-blitz`): the 84 icons the window
//! paints, as inline `svg` components over the child elements of
//! `@lucide/svelte` 1.70.0 — 57 in this module, 23 for the Library section in
//! `library`, and 4 toast severities in `toast`. Lucide is ISC-licensed; the
//! notice is `assets/vendor/lucide-ISC.txt`.
//!
//! the former client call sites render `<Icon size={..} class=".." />`, which
//! Lucide's `buildLucideIconNode` turns into an `svg` with the default
//! attributes (24 × 24 view box, `stroke="currentColor"`, `stroke-width="2"`,
//! round caps and joins, no fill), the class list `lucide lucide-<name>`
//! (plus one `lucide-<alias>` per alias), and the icon's child elements. The
//! ports keep those attributes and class lists character for character, so
//! the ported tests that query `svg.lucide-check` and friends keep working.
//! Call sites that pass more props (`color`, `fill`, `strokeWidth`) pass the
//! same values here; the shared shell names them in the attributes it
//! writes.
//!
//! The one attribute the ports cannot copy character for character is the
//! colour: the former call sites passed a `var(--mbv-…)` string into the
//! `stroke` and `fill` attributes, which a browser resolves and usvg cannot.
//! Blitz paints an inline `svg` by serialising the subtree and re-parsing it
//! with usvg, and usvg has no `var()` support: it drops the stroke and paints
//! the fill black. So the shell writes `stroke="currentColor"` and leaves the
//! role colour to the svg's computed `color`, which the serialiser resolves
//! into the attribute before usvg sees it — the same pattern the hand-written
//! svgs in this window use.

use dioxus_native::prelude::*;
use std::f64::consts::TAU;
use std::fmt::Write as _;

use crate::window::playhead::mark::{MarkPhase, STEPS, use_mounted_mark};

/// The props the former call sites pass: the icon's size in CSS pixels
/// (Lucide's default 24) and extra classes merged into the svg's `class`.
#[derive(Props, Clone, PartialEq)]
pub struct IconProps {
    /// Extra classes, as a the former client call site's `class="..."` value.
    #[props(default)]
    pub class: String,
    /// The svg's rendered width and height, in CSS pixels.
    #[props(default = 24)]
    pub size: u16,
    /// The colour the icon paints in, as a the former client call site's `color={...}`
    /// value: it lands on the svg's computed `color`, which the stroke and a
    /// filled body read as `currentColor`. Lucide's default is `currentColor`.
    #[props(default = "currentColor".to_owned())]
    pub color: String,
    /// The svg's fill, as a the former client call site's `fill={...}` value. Lucide's
    /// default is `none`; any other value paints the body in [`Self::color`].
    #[props(default = "none".to_owned())]
    pub fill: String,
    /// The svg's stroke width, as a the former client call site's `strokeWidth={...}`
    /// value. Lucide's default is 2.
    #[props(default = 2.0)]
    pub stroke_width: f32,
    /// The svg's `aria-hidden="true"`, as a the former client call site's
    /// `aria-hidden={...}` value. Lucide's default leaves it unset.
    #[props(default)]
    pub aria_hidden: bool,
}

impl std::fmt::Debug for IconProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IconProps")
            .field("class", &self.class)
            .field("size", &self.size)
            .field("color", &self.color)
            .field("fill", &self.fill)
            .field("stroke_width", &self.stroke_width)
            .field("aria_hidden", &self.aria_hidden)
            .finish()
    }
}

/// The `svg` every icon renders: Lucide's default attributes, the Lucide
/// class list, and the icon's own child elements.
fn icon_shell(
    name: &'static str,
    aliases: &[&'static str],
    props: &IconProps,
    children: Element,
) -> Element {
    let mut class = format!("lucide lucide-{name}");
    for alias in aliases {
        let _ = write!(class, " lucide-{alias}");
    }
    if !props.class.is_empty() {
        class.push(' ');
        class.push_str(&props.class);
    }
    let size = props.size;
    let color = &props.color;
    // Lucide's `fill` prop paints the glyph's body, so a call site that sets
    // it names the colour the stroke already has: both reach the paint as
    // `currentColor`, and the svg's computed `color` carries the role.
    let fill = if props.fill == "none" {
        "none"
    } else {
        "currentColor"
    };
    let stroke_width = props.stroke_width;
    let aria_hidden = props.aria_hidden;
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "{fill}",
            stroke: "currentColor",
            stroke_width: "{stroke_width}",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            class: "{class}",
            style: "color: {color};",
            "aria-hidden": aria_hidden.then_some("true"),
            {children}
        }
    }
}

/// Generates one `#[component]` per icon from its name, its alias classes,
/// and its child elements; every icon renders [`icon_shell`] over the same
/// [`IconProps`].
macro_rules! lucide_icons {
    ($(
        $(#[$meta:meta])*
        $component:ident($name:literal $(, $alias:literal)*) { $($children:tt)* }
    )*) => {
        $(
            $(#[$meta])*
            #[component]
            pub fn $component(props: IconProps) -> Element {
                icon_shell($name, &[$($alias),*], &props, rsx! { $($children)* })
            }
        )*
    };
}

lucide_icons! {
    /// The Lucide `arrow-left` icon.
    ArrowLeft("arrow-left") {
        path { d: "m12 19-7-7 7-7" }
        path { d: "M19 12H5" }
    }

    /// The Lucide `audio-lines` icon.
    AudioLines("audio-lines") {
        path { d: "M2 10v3" }
        path { d: "M6 6v11" }
        path { d: "M10 3v18" }
        path { d: "M14 8v7" }
        path { d: "M18 5v13" }
        path { d: "M22 10v3" }
    }

    /// The Lucide `closed-caption` icon.
    ClosedCaption("closed-caption") {
        path { d: "M10 9.17a3 3 0 1 0 0 5.66" }
        path { d: "M17 9.17a3 3 0 1 0 0 5.66" }
        rect { width: "20", height: "14", x: "2", y: "5", rx: "2" }
    }

    /// The Lucide `cast` icon.
    Cast("cast") {
        path { d: "M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6" }
        path { d: "M2 12a9 9 0 0 1 8 8" }
        path { d: "M2 16a5 5 0 0 1 4 4" }
        line { x1: "2", x2: "2.01", y1: "20", y2: "20" }
    }

    /// The Lucide `check` icon.
    Check("check") {
        path { d: "M20 6 9 17l-5-5" }
    }

    /// The Lucide `heart` icon: the Emby favourite mark.
    Heart("heart") {
        path { d: "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.51 4.04 3 5.5l7 7Z" }
    }

    /// The Lucide `chevron-down` icon.
    ChevronDown("chevron-down") {
        path { d: "m6 9 6 6 6-6" }
    }

    /// The Lucide `chevron-up` icon.
    ChevronUp("chevron-up") {
        path { d: "m18 15-6-6-6 6" }
    }

    /// The Lucide `chevron-left` icon.
    ChevronLeft("chevron-left") {
        path { d: "m15 18-6-6 6-6" }
    }

    /// The Lucide `chevron-right` icon.
    ChevronRight("chevron-right") {
        path { d: "m9 18 6-6-6-6" }
    }

    /// The Lucide `chevrons-left` icon.
    ChevronsLeft("chevrons-left") {
        path { d: "m11 17-5-5 5-5" }
        path { d: "m18 17-5-5 5-5" }
    }

    /// The Lucide `chevrons-right` icon: the inverse of [`ChevronsLeft`].
    ChevronsRight("chevrons-right") {
        path { d: "m6 17 5-5-5-5" }
        path { d: "m13 17 5-5-5-5" }
    }

    /// The Lucide `clock` icon.
    Clock("clock") {
        circle { cx: "12", cy: "12", r: "10" }
        path { d: "M12 6v6l4 2" }
    }

    /// The Lucide `eighth-notes` icon (`lucide-music` is its alias class).
    EighthNotes("eighth-notes", "music") {
        path { d: "M21 16V3a1 1 0 0 0-1.28-.96l-10 2.917a1 1 0 0 0-.72.96V19" }
        circle { cx: "18", cy: "16", r: "3" }
        circle { cx: "6", cy: "19", r: "3" }
    }

    /// The Lucide `ellipsis` icon (`lucide-more-horizontal` is its alias class).
    Ellipsis("ellipsis", "more-horizontal") {
        circle { cx: "12", cy: "12", r: "1" }
        circle { cx: "19", cy: "12", r: "1" }
        circle { cx: "5", cy: "12", r: "1" }
    }

    /// The Lucide `eye` icon: a secret field's show control (change
    /// `unify-service-setup-lifecycle`, design D6).
    Eye("eye") {
        path { d: "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0" }
        circle { cx: "12", cy: "12", r: "3" }
    }

    /// The Lucide `eye-off` icon: the hide control of a secret field the user
    /// has shown.
    EyeOff("eye-off") {
        path { d: "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49" }
        path { d: "M14.084 14.158a3 3 0 0 1-4.242-4.242" }
        path { d: "M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143" }
        path { d: "m2 2 20 20" }
    }

    /// The Lucide `gallery-horizontal` icon: the summary panel's Carousel view
    /// control. From Lucide's `icons/gallery-horizontal.svg`.
    GalleryHorizontal("gallery-horizontal") {
        path { d: "M2 3v18" }
        rect { width: "12", height: "18", x: "6", y: "3", rx: "2" }
        path { d: "M22 3v18" }
    }

    /// The Lucide `house` icon: the Library top bar's Home route.
    House("house") {
        path { d: "M3 11 12 4l9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z" }
    }

    /// The Lucide `grip-vertical` icon.
    GripVertical("grip-vertical") {        circle { cx: "9", cy: "12", r: "1" }
        circle { cx: "9", cy: "5", r: "1" }
        circle { cx: "9", cy: "19", r: "1" }
        circle { cx: "15", cy: "12", r: "1" }
        circle { cx: "15", cy: "5", r: "1" }
        circle { cx: "15", cy: "19", r: "1" }
    }

    /// The Lucide `keyboard` icon.
    Keyboard("keyboard") {
        path { d: "M10 8h.01" }
        path { d: "M12 12h.01" }
        path { d: "M14 8h.01" }
        path { d: "M16 12h.01" }
        path { d: "M18 8h.01" }
        path { d: "M6 8h.01" }
        path { d: "M7 16h10" }
        path { d: "M8 12h.01" }
        rect { width: "20", height: "16", x: "2", y: "4", rx: "2" }
    }

    /// The Lucide `layout-grid` icon: the List layout switch's Thumbnails
    /// choice (gui-library-first-layout design D7). A hand addition
    /// (2026-12-07), from Lucide main's `icons/layout-grid.svg`.
    LayoutGrid("layout-grid") {
        rect { width: "7", height: "7", x: "3", y: "3", rx: "1" }
        rect { width: "7", height: "7", x: "14", y: "3", rx: "1" }
        rect { width: "7", height: "7", x: "14", y: "14", rx: "1" }
        rect { width: "7", height: "7", x: "3", y: "14", rx: "1" }
    }

    /// The Lucide `layout-list` icon: the List layout switch's Large list
    /// choice (gui-library-first-layout design D7). A hand addition
    /// (2026-12-07), from Lucide main's `icons/layout-list.svg`.
    LayoutList("layout-list") {
        rect { width: "7", height: "7", x: "3", y: "3", rx: "1" }
        rect { width: "7", height: "7", x: "3", y: "14", rx: "1" }
        path { d: "M14 4h7" }
        path { d: "M14 9h7" }
        path { d: "M14 15h7" }
        path { d: "M14 20h7" }
    }

    /// The Lucide `library` icon.
    Library("library") {
        path { d: "m16 6 4 14" }
        path { d: "M12 6v14" }
        path { d: "M8 8v12" }
        path { d: "M4 4v16" }
    }

    /// The Lucide `list` icon: the List layout switch's Compact list choice
    /// (gui-library-first-layout design D7). A hand addition (2026-12-07),
    /// from Lucide main's `icons/list.svg`.
    List("list") {
        path { d: "M3 5h.01" }
        path { d: "M3 12h.01" }
        path { d: "M3 19h.01" }
        path { d: "M8 5h13" }
        path { d: "M8 12h13" }
        path { d: "M8 19h13" }
    }

    /// The Lucide `list-end` icon.
    ListEnd("list-end") {
        path { d: "M16 5H3" }
        path { d: "M16 12H3" }
        path { d: "M9 19H3" }
        path { d: "m16 16-3 3 3 3" }
        path { d: "M21 5v12a2 2 0 0 1-2 2h-6" }
    }

    /// The Lucide `list-ordered` icon.
    ListOrdered("list-ordered") {
        path { d: "M11 5h10" }
        path { d: "M11 12h10" }
        path { d: "M11 19h10" }
        path { d: "M4 4h1v5" }
        path { d: "M4 9h2" }
        path { d: "M6.5 20H3.4c0-1 2.6-1.925 2.6-3.5a1.5 1.5 0 0 0-2.6-1.02" }
    }

    /// The Lucide `list-plus` icon.
    ListPlus("list-plus") {
        path { d: "M16 5H3" }
        path { d: "M11 12H3" }
        path { d: "M16 19H3" }
        path { d: "M18 9v6" }
        path { d: "M21 12h-6" }
    }

    /// The Lucide `list-video` icon. A hand addition (user request 2026-11-19):
    /// the former front end imported 36 icons and this is not one of them, so its
    /// port keeps the same `@lucide/svelte` 1.70.0 child elements the rest port
    /// from.
    ListVideo("list-video") {
        path { d: "M21 5H3" }
        path { d: "M10 12H3" }
        path { d: "M10 19H3" }
        path { d: "M15 12.003a1 1 0 0 1 1.517-.859l4.997 2.997a1 1 0 0 1 0 1.718l-4.997 2.997a1 1 0 0 1-1.517-.86z" }
    }

    /// The Lucide `loader-circle` icon (`lucide-loader-2` is its alias class).
    LoaderCircle("loader-circle", "loader-2") {
        path { d: "M21 12a9 9 0 1 1-6.219-8.56" }
    }

    /// The Lucide `maximize-2` icon.
    Maximize2("maximize-2") {
        path { d: "M15 3h6v6" }
        path { d: "m21 3-7 7" }
        path { d: "m3 21 7-7" }
        path { d: "M9 21H3v-6" }
    }

    /// The Lucide `monitor` icon.
    Monitor("monitor") {
        rect { width: "20", height: "14", x: "2", y: "3", rx: "2" }
        line { x1: "8", x2: "16", y1: "21", y2: "21" }
        line { x1: "12", x2: "12", y1: "17", y2: "21" }
    }

    /// The Lucide `monitor-play` icon.
    MonitorPlay("monitor-play") {
        path { d: "M15.033 9.44a.647.647 0 0 1 0 1.12l-4.065 2.352a.645.645 0 0 1-.968-.56V7.648a.645.645 0 0 1 .967-.56z" }
        path { d: "M12 17v4" }
        path { d: "M8 21h8" }
        rect { x: "2", y: "3", width: "20", height: "14", rx: "2" }
    }

    /// The Lucide `pause` icon.
    Pause("pause") {
        rect { x: "14", y: "3", width: "5", height: "18", rx: "1" }
        rect { x: "5", y: "3", width: "5", height: "18", rx: "1" }
    }

    /// The Lucide `pin` icon.
    Pin("pin") {
        path { d: "M12 17v5" }
        path { d: "M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z" }
    }

    /// The Lucide `pin-off` icon.
    PinOff("pin-off") {
        path { d: "M12 17v5" }
        path { d: "M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89" }
        path { d: "m2 2 20 20" }
        path { d: "M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11" }
    }

    /// The Lucide `play` icon.
    Play("play") {
        path { d: "M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" }
    }

    /// The Lucide `plus` icon.
    Plus("plus") {
        path { d: "M5 12h14" }
        path { d: "M12 5v14" }
    }

    /// The Lucide `refresh-ccw` icon: the list headers' and the Playlists
    /// screen's Refresh control.
    RefreshCcw("refresh-ccw") {
        path { d: "M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" }
        path { d: "M3 3v5h5" }
        path { d: "M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" }
        path { d: "M16 16h5v5" }
    }

    /// The Lucide `refresh-ccw-dot` icon: the playback targets' Refresh
    /// control. A hand addition (user request 2026-11-23), from Lucide's own
    /// `icons/refresh-ccw-dot.svg`.
    RefreshCcwDot("refresh-ccw-dot") {
        path { d: "M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" }
        path { d: "M3 3v5h5" }
        path { d: "M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" }
        path { d: "M16 16h5v5" }
        circle { cx: "12", cy: "12", r: "1" }
    }

    /// The Lucide `rss` icon.
    Rss("rss") {
        path { d: "M4 11a9 9 0 0 1 9 9" }
        path { d: "M4 4a16 16 0 0 1 16 16" }
        circle { cx: "5", cy: "19", r: "1" }
    }

    /// The Lucide `save-check` icon.
    SaveCheck("save-check") {
        path { d: "M12.5 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h10.2a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4v4.35" }
        path { d: "m16 19 2 2 4-4" }
        path { d: "M17 15.13V14a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7" }
        path { d: "M7 3v4a1 1 0 0 0 1 1h7" }
    }

    /// The Lucide `save-off` icon.
    SaveOff("save-off") {
        path { d: "M13 13H8a1 1 0 0 0-1 1v7" }
        path { d: "M14 8h1" }
        path { d: "M17 21v-4" }
        path { d: "m2 2 20 20" }
        path { d: "M20.41 20.41A2 2 0 0 1 19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 .59-1.41" }
        path { d: "M9 3h6.2a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V15" }
    }

    /// The Lucide `search` icon.
    Search("search") {
        path { d: "m21 21-4.34-4.34" }
        circle { cx: "11", cy: "11", r: "8" }
    }

    /// The Lucide `server` icon.
    Server("server") {
        rect { width: "20", height: "8", x: "2", y: "2", rx: "2", ry: "2" }
        rect { width: "20", height: "8", x: "2", y: "14", rx: "2", ry: "2" }
        line { x1: "6", x2: "6.01", y1: "6", y2: "6" }
        line { x1: "6", x2: "6.01", y1: "18", y2: "18" }
    }

    /// The Lucide `settings` icon.
    Settings("settings") {        path { d: "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" }
        circle { cx: "12", cy: "12", r: "3" }
    }

    /// The Lucide `shuffle` icon.
    Shuffle("shuffle") {
        path { d: "m18 14 4 4-4 4" }
        path { d: "m18 2 4 4-4 4" }
        path { d: "M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22" }
        path { d: "M2 6h1.972a4 4 0 0 1 3.6 2.2" }
        path { d: "M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45" }
    }

    /// The Lucide `skip-back` icon.
    SkipBack("skip-back") {
        path { d: "M17.971 4.285A2 2 0 0 1 21 6v12a2 2 0 0 1-3.029 1.715l-9.997-5.998a2 2 0 0 1-.003-3.432z" }
        path { d: "M3 20V4" }
    }

    /// The Lucide `skip-forward` icon.
    SkipForward("skip-forward") {
        path { d: "M21 4v16" }
        path { d: "M6.029 4.285A2 2 0 0 0 3 6v12a2 2 0 0 0 3.029 1.715l9.997-5.998a2 2 0 0 0 .003-3.432z" }
    }

    /// The Lucide `speaker` icon: the Queue header's Speaker control (design
    /// D8 of `local-audio-output`). A hand addition (2026-12-06), from
    /// `@lucide/svelte` 1.70.0's `icons/speaker.svg`.
    Speaker("speaker") {
        rect { width: "16", height: "20", x: "4", y: "2", rx: "2" }
        path { d: "M12 6h.01" }
        circle { cx: "12", cy: "14", r: "4" }
        path { d: "M12 14h.01" }
    }

    /// The Lucide `square-pen` icon.
    SquarePen("square-pen") {
        path { d: "M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" }
        path { d: "M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z" }
    }

    /// The Lucide `square-play` icon (`lucide-play-square` is its alias class).
    SquarePlay("square-play", "play-square") {
        rect { x: "3", y: "3", width: "18", height: "18", rx: "2" }
        path { d: "M9 9.003a1 1 0 0 1 1.517-.859l4.997 2.997a1 1 0 0 1 0 1.718l-4.997 2.997A1 1 0 0 1 9 14.996z" }
    }

    /// The Lucide `square` icon: the player's Stop body.
    Square("square") {
        rect { width: "18", height: "18", x: "3", y: "3", rx: "2" }
    }

    /// The Lucide `x` icon.
    X("x") {
        path { d: "M18 6 6 18" }
        path { d: "m6 6 12 12" }
    }

    /// The Lucide `volume-2` icon: the Snapcast screen's speaker mute control in
    /// its unmuted state. A hand addition (Snapcast fidelity pass 2026-12-02),
    /// from Lucide's own `icons/volume-2.svg`.
    Volume2("volume-2") {
        path { d: "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z" }
        path { d: "M16 9a5 5 0 0 1 0 6" }
        path { d: "M19.364 18.364a9 9 0 0 0 0-12.728" }
    }

    /// The Lucide `volume-x` icon: the Snapcast screen's mute control in its
    /// muted state. A hand addition (Snapcast fidelity pass 2026-12-02), from
    /// Lucide's own `icons/volume-x.svg`.
    VolumeX("volume-x") {
        path { d: "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z" }
        path { d: "m22 9-6 6" }
        path { d: "m16 9 6 6" }
    }

    /// The Lucide `zap` icon.
    Zap("zap") {
        path { d: "M15.914 4a1.5 1.5 0 00-2.474-1.561l-9 9A1.5 1.5 0 005.5 14h4.002a.5.5 0 01.471.666L8.086 20a1.5 1.5 0 002.475 1.56l9-9A1.5 1.5 0 0018.5 10h-3.997a.5.5 0 01-.472-.667z" }
    }
}

/// The mark's box, in its own units: a full bar's height.
const BARS_BOX: f64 = 24.0;

/// The middle of a bar's travel, and how far it moves to each side of it: a bar
/// rises to the full box and falls to a quarter of it.
const BAR_MID: f64 = 15.0;
const BAR_SWING: f64 = 9.0;

/// One bar of the mark: where it stands and how it moves.
struct Bar {
    /// The bar's left edge.
    x: &'static str,
    /// The height the bar rests at, and starts its motion from.
    rest: f64,
    /// How many times the bar rises and falls in one loop of the phase. A whole
    /// number, so the loop closes with no jump.
    cycles: f64,
}

/// The mark's three bars, left to right: 16.8, 24, and 12 units tall at rest.
/// Each bar has its own pace, so the three do not move as one wave.
const BARS: [Bar; 3] = [
    Bar {
        x: "0",
        rest: 16.8,
        cycles: 2.0,
    },
    Bar {
        x: "9.6",
        rest: 24.0,
        cycles: 4.0,
    },
    Bar {
        x: "19.2",
        rest: 12.0,
        cycles: 3.0,
    },
];

impl Bar {
    /// The bar's height at `step`: a sine through the rest height at the first
    /// step, so the mark starts to move with no jump. `None` is the rest height.
    fn height(&self, step: Option<u8>) -> f64 {
        let Some(step) = step else {
            return self.rest;
        };
        let start = ((self.rest - BAR_MID) / BAR_SWING).asin();
        let turn = f64::from(step) / f64::from(STEPS) * self.cycles;
        BAR_SWING.mul_add((start + turn * TAU).sin(), BAR_MID)
    }
}

/// The playing mark (gui-hero-design-polish design D6, artboard
/// `album-proposed-wide.png`): three solid bars, bottom-aligned, the tallest in
/// the middle, each 4 px wide with 4 px gaps on a 20 px mark. It is not a Lucide
/// icon, so it paints filled rectangles with no stroke, in the svg's computed
/// `color`. The viewBox is 24 units, so each bar is 4.8 units (the artboard's
/// 4 px, scaled 1.2), and the mark fills the box at any size.
///
/// A mounted mark joins the window's `MarkPhase` (change
/// `artist-page-album-sections` design D9) and paints the step that phase
/// holds, so the mark moves while playback plays and stands still while it is
/// paused. Only the mounted marks read the step, so a step repaints no other
/// component.
#[component]
pub fn PlayingBars(props: IconProps) -> Element {
    let size = props.size;
    let color = &props.color;
    let mark = use_mounted_mark();
    let step = mark.as_ref().and_then(MarkPhase::step);
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "currentColor",
            class: "playing-bars",
            style: "color: {color};",
            "aria-hidden": "true",
            for (x , height) in BARS.iter().map(|bar| (bar.x, bar.height(step))) {
                rect {
                    key: "{x}",
                    x,
                    y: "{BARS_BOX - height:.2}",
                    width: "4.8",
                    height: "{height:.2}",
                    stroke: "none",
                }
            }
        }
    }
}

pub mod library;
pub mod toast;

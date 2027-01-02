//! The Library section's icons (design D1 of `add-miniview-navigation-rail`),
//! ported from `@lucide/svelte` 1.70.0 the same way as the icons in the parent
//! module: [`super::icon_shell`] writes Lucide's default svg attributes, the
//! class list `lucide lucide-<name>` (plus one `lucide-<alias>` per alias), and
//! the icon's child elements, character for character. Lucide is ISC-licensed;
//! the notice is `assets/vendor/lucide-ISC.txt`.
//!
//! Design D1 gives every Library type and every app section one icon, so the
//! window paints one family for both. The icons D1 names that the window
//! already had stay in the parent module: `eighth-notes` for Music,
//! `ellipsis` for Overflow, `heart`, `list-video` for Queue, and `rss` for
//! Feeds.

use dioxus_native::prelude::*;

use super::{IconProps, icon_shell};

lucide_icons! {
    /// The Lucide `baby` icon: one of the general icons a Library may take.
    Baby("baby") {
        path { d: "M10 16c.5.3 1.2.5 2 .5s1.5-.2 2-.5" }
        path { d: "M15 12h.01" }
        path { d: "M19.38 6.813A9 9 0 0 1 20.8 10.2a2 2 0 0 1 0 3.6 9 9 0 0 1-17.6 0 2 2 0 0 1 0-3.6A9 9 0 0 1 12 3c2 0 3.5 1.1 3.5 2.5s-.9 2.5-2 2.5c-.8 0-1.5-.4-1.5-1" }
        path { d: "M9 12h.01" }
    }

    /// The Lucide `book-headphones` icon: an Audiobooks Library.
    BookHeadphones("book-headphones") {
        path { d: "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20" }
        path { d: "M8 12v-2a4 4 0 0 1 8 0v2" }
        circle { cx: "15", cy: "12", r: "1" }
        circle { cx: "9", cy: "12", r: "1" }
    }

    /// The Lucide `book-open` icon: a Books Library.
    BookOpen("book-open") {
        path { d: "M12 5v16" }
        path { d: "M20.001 19A2 2 0 0022 17V5a2 2 0 00-1.999-2L16 3.002A5 5 0 0012 5a5 5 0 00-4-2H4a2 2 0 00-2 2v12a2 2 0 001.999 2H8a5 5 0 014 2 5 5 0 014-2z" }
    }

    /// The Lucide `circle-help` icon: an unknown or unrecognized item.
    CircleHelp("circle-help") {
        circle { cx: "12", cy: "12", r: "10" }
        path { d: "M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3" }
        path { d: "M12 17h.01" }
    }

    /// The Lucide `file-music` icon: a Music videos Library.
    FileMusic("file-music") {
        path { d: "M11.65 22H18a2 2 0 0 0 2-2V8a2.4 2.4 0 0 0-.706-1.706l-3.588-3.588A2.4 2.4 0 0 0 14 2H6a2 2 0 0 0-2 2v10.35" }
        path { d: "M14 2v5a1 1 0 0 0 1 1h5" }
        path { d: "M8 20v-7l3 1.474" }
        circle { cx: "6", cy: "20", r: "2" }
    }

    /// The Lucide `film` icon: a Movies Library.
    Film("film") {
        rect { width: "18", height: "18", x: "3", y: "3", rx: "2" }
        path { d: "M7 3v18" }
        path { d: "M3 7.5h4" }
        path { d: "M3 12h18" }
        path { d: "M3 16.5h4" }
        path { d: "M17 3v18" }
        path { d: "M17 7.5h4" }
        path { d: "M17 16.5h4" }
    }

    /// The Lucide `flame` icon: one of the general icons a Library may take.
    Flame("flame") {
        path { d: "M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4" }
    }

    /// The Lucide `folder` icon: an Emby Library whose collection type is missing or other.
    Folder("folder") {
        path { d: "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" }
    }

    /// The Lucide `folder-open` icon: an expanded header in a list.
    FolderOpen("folder-open") {
        path { d: "m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" }
    }

    /// The Lucide `gamepad-2` icon: a Games Library.
    Gamepad2("gamepad-2") {
        line { x1: "6", x2: "10", y1: "11", y2: "11" }
        line { x1: "8", x2: "8", y1: "9", y2: "13" }
        line { x1: "15", x2: "15.01", y1: "12", y2: "12" }
        line { x1: "18", x2: "18.01", y1: "10", y2: "10" }
        path { d: "M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z" }
    }

    /// The Lucide `ghost` icon: one of the general icons a Library may take.
    Ghost("ghost") {
        path { d: "M15 10v1" }
        path { d: "M7.528 20.472a1.6 1.6 0 012.277 0l1.057 1.056a1.6 1.6 0 002.276 0l1.057-1.056a1.6 1.6 0 012.277 0l1.114 1.114a1.4 1.4 0 002.414-1V10a8 8 0 00-16 0v10.586a1.4 1.4 0 002.414 1z" }
        path { d: "M9 10v1" }
    }

    /// The Lucide `globe` icon: one of the general icons a Library may take.
    Globe("globe") {
        circle { cx: "12", cy: "12", r: "10" }
        path { d: "M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" }
        path { d: "M2 12h20" }
    }

    /// The Lucide `graduation-cap` icon: one of the general icons a Library may take.
    GraduationCap("graduation-cap") {
        path { d: "M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z" }
        path { d: "M22 10v6" }
        path { d: "M6 12.5V16a6 3 0 0 0 12 0v-3.5" }
    }

    /// The Lucide `layers` icon: a Collections Library.
    Layers("layers") {
        path { d: "M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z" }
        path { d: "M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12" }
        path { d: "M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17" }
    }

    /// The Lucide `list-music` icon: the Playlists destination.
    ListMusic("list-music") {
        path { d: "M16 5H3" }
        path { d: "M11 12H3" }
        path { d: "M11 19H3" }
        path { d: "M21 16V5" }
        circle { cx: "18", cy: "16", r: "3" }
    }

    /// The Lucide `mic` icon: one of the general icons a Library may take.
    Mic("mic") {
        path { d: "M12 19v3" }
        path { d: "M19 10v2a7 7 0 0 1-14 0v-2" }
        rect { x: "9", y: "2", width: "6", height: "13", rx: "3" }
    }

    /// The Lucide `newspaper` icon: one of the general icons a Library may take.
    Newspaper("newspaper") {
        path { d: "M15 18h-5" }
        path { d: "M18 14h-8" }
        path { d: "M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-4 0v-9a2 2 0 0 1 2-2h2" }
        rect { width: "8", height: "4", x: "10", y: "6", rx: "1" }
    }

    /// The Lucide `palette` icon: one of the general icons a Library may take.
    Palette("palette") {
        path { d: "M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z" }
        circle { cx: "13.5", cy: "6.5", r: ".5", fill: "currentColor" }
        circle { cx: "17.5", cy: "10.5", r: ".5", fill: "currentColor" }
        circle { cx: "6.5", cy: "12.5", r: ".5", fill: "currentColor" }
        circle { cx: "8.5", cy: "7.5", r: ".5", fill: "currentColor" }
    }

    /// The Lucide `plane` icon: one of the general icons a Library may take.
    Plane("plane") {
        path { d: "M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z" }
    }

    /// The Lucide `podcast` icon: a Podcasts Library.
    Podcast("podcast") {
        path { d: "M12 17v4" }
        path { d: "M18 11a6 6 0 00-3-5.197" }
        path { d: "M2 11a10 10 0 015-8.662" }
        path { d: "M22 11a10 10 0 00-5-8.662" }
        path { d: "M6 11a6 6 0 013-5.197" }
        path { d: "M9 21h6" }
        rect { x: "10", y: "9", width: "4", height: "8", rx: "2" }
    }

    /// The Lucide `radio-tower` icon: a Live TV Library.
    RadioTower("radio-tower") {
        path { d: "M4.9 16.1C1 12.2 1 5.8 4.9 1.9" }
        path { d: "M7.8 4.7a6.14 6.14 0 0 0-.8 7.5" }
        circle { cx: "12", cy: "9", r: "2" }
        path { d: "M16.2 4.8c2 2 2.26 5.11.8 7.47" }
        path { d: "M19.1 1.9a9.96 9.96 0 0 1 0 14.1" }
        path { d: "M9.5 18h5" }
        path { d: "m8 22 4-11 4 11" }
    }

    /// The Lucide `star` icon: one of the general icons a Library may take.
    Star("star") {
        path { d: "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z" }
    }

    /// The Lucide `trophy` icon: one of the general icons a Library may take.
    Trophy("trophy") {
        path { d: "M10 14.66V17a1 1 0 0 1-1 1 2 2 0 0 0-2 2v2" }
        path { d: "M14 14.66V17a1 1 0 0 0 1 1 2 2 0 0 1 2 2v2" }
        path { d: "M17.916 10H19.5A2.5 2.5 0 0 0 22 7.5V5a1 1 0 0 0-1-1h-3" }
        path { d: "M4 22h16" }
        path { d: "M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z" }
        path { d: "M6.084 10H4.5A2.5 2.5 0 0 1 2 7.5V5a1 1 0 0 1 1-1h3" }
    }

    /// The Lucide `tv` icon: a TV Library.
    Tv("tv") {
        path { d: "m17 2-5 5-5-5" }
        rect { width: "20", height: "15", x: "2", y: "7", rx: "2" }
    }

    /// The Lucide `video` icon: a Home videos Library.
    Video("video") {
        path { d: "m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5" }
        rect { x: "2", y: "6", width: "14", height: "12", rx: "2" }
    }
}

//! The glyphs a control paints (`gui-component-architecture` design D1, D2):
//! the icon is data, never a consumer's `Element`, so a control cannot be
//! handed its own markup. The glyph paints through the `window::icons` leaf
//! parts, which stay where they are.
//!
//! A glyph's box and stroke are the two numbers an icon writes as its svg's
//! `width`, `height`, and `stroke-width` attributes, which the window's icons
//! resolve before usvg sees the subtree; no stylesheet token can carry them.
//! Each look names its own [`GlyphPaint`], so the numbers live with the look
//! that paints them and the stylesheet carries every other value.
//!
//! A glyph paints in the control's ink, and a look that paints its glyph apart
//! from its label names the glyph's own token (`--control-glyph-ink`): the
//! glyph rides in [`glyph_box`], which reads that token with the ink as its
//! fallback.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsSection;
use crate::gui_core::{GuiLibraryIcon, GuiListLayout};
use crate::window::brand_icons::{TargetBrand, TargetBrandIcon};
use crate::window::icons::library::{
    Baby, BookHeadphones, BookOpen, FileMusic, Film, Flame, Folder, Gamepad2, Ghost, Globe,
    GraduationCap, Layers, ListMusic, Mic, Newspaper, Palette, Plane, Podcast, RadioTower, Star,
    Trophy, Tv, Video,
};
use crate::window::icons::toast::CircleX;
use crate::window::icons::{
    ArrowLeft, AudioLines, Check, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, ChevronsLeft,
    ChevronsRight, Clock, ClosedCaption, EighthNotes, Ellipsis, Eye, EyeOff, Heart, House,
    IconProps, Keyboard, LayoutGrid, LayoutList, Library, List, ListOrdered, ListVideo, Monitor,
    MonitorPlay, Pause, Pin, PinOff, Play, Plus, RefreshCcw, RefreshCcwDot, Rss, SaveCheck,
    SaveOff, Search, Server, Settings, Shuffle, SkipBack, SkipForward, Speaker, Square, SquarePen,
    SquarePlay, VolumeX, X, Zap,
};
use crate::window::service_mark::library_marks;
use crate::window::service_mark::{SnapcastGlyph, ink_mark_svg};

/// A glyph's box and stroke: the svg attributes an icon paints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::window::components) struct GlyphPaint {
    /// The svg's width and height, in CSS pixels.
    pub size: u16,
    /// The svg's stroke width, in the 24-unit view box.
    pub stroke: f32,
}

/// The glyph a control paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlGlyph {
    /// The list header's refresh.
    Refresh,
    /// The playback-target chooser's discovery refresh.
    RefreshTargets,
    /// The Library top bar's Home route.
    Home,
    /// The Library top bar's Snapcast route: the Snapcast mark in the
    /// control's ink, so the bar's current tone tints it.
    Snapcast,
    /// The Library top bar's Settings route, and a Service mark's fallback.
    Settings,
    /// The header's Pin control, while the window is unpinned.
    Pin,
    /// The header's Unpin control, while the window is pinned.
    PinOff,
    /// A text field's or the Queue filter's magnifier.
    Search,
    /// The Queue chooser entry's rename control.
    Rename,
    /// A single left chevron: the summary carousel's previous control.
    ChevronStepLeft,
    /// A single right chevron: the summary carousel's next control.
    ChevronStepRight,
    /// The Queue chooser's list mark, and a saved queue's source.
    List,
    /// A saved playlist's autosave-on indicator.
    SaveOn,
    /// A saved playlist's unsaved-changes mark.
    SaveOff,
    /// A field's clear control.
    Close,
    /// The pinned header's Close control: the circled x, so the window's own
    /// close reads apart from a field's clear or a queue's close mark.
    CloseWindow,
    /// A secret field's show control, while its text is masked (change
    /// `unify-service-setup-lifecycle`, design D6).
    Eye,
    /// A secret field's hide control, while its text shows.
    EyeOff,
    /// A filled Play.
    Play,
    /// A Shuffle.
    Shuffle,
    /// An Enqueue.
    Plus,
    /// A checkbox's check mark.
    Check,
    /// A closed node's toggle, and a pick button's menu mark.
    ChevronDown,
    /// An open node's toggle.
    ChevronUp,
    /// A fold control's left chevron.
    ChevronLeft,
    /// A fold control's right chevron.
    ChevronsRight,
    /// The player's Pause.
    Pause,
    /// The player's Stop: a filled square.
    Stop,
    /// The player's previous track.
    SkipBack,
    /// The player's next track.
    SkipForward,
    /// A stream chip's audio mark.
    AudioLines,
    /// A stream chip's video mark.
    MonitorPlay,
    /// A stream chip's subtitle mark.
    ClosedCaption,
    /// The local playback target's monitor.
    Monitor,
    /// The Queue header's Speaker control (design D8 of
    /// `local-audio-output`).
    Speaker,
    /// The pinned rail's Mute control: the muted speaker mark.
    Mute,
    /// A playback target's brand mark.
    Brand(TargetBrand),
    /// One choice of a List layout switch (gui-library-first-layout design
    /// D7): the layout's own mark, so the switch's three segments paint the
    /// three Lucide icons the requirement names.
    ListLayout(GuiListLayout),
    /// A Library's icon (design D1 of `add-miniview-navigation-rail`): the
    /// core's resolved icon, so a section, a library, and a Service mark all
    /// paint from the one registry the config file is keyed by.
    Library(GuiLibraryIcon),
    /// The Settings sidebar's Back control.
    Back,
    /// A Settings sidebar section's mark.
    SettingsSection(GuiSettingsSection),
}

impl ControlGlyph {
    /// The glyph, at `paint`'s box and stroke, with `class` merged into its svg
    /// class list.
    pub(in crate::window::components) fn paint(
        self,
        paint: GlyphPaint,
        class: &'static str,
    ) -> Element {
        let GlyphPaint { size, stroke } = paint;
        match self {
            Self::Refresh => rsx! { RefreshCcw { size, stroke_width: stroke, class } },
            Self::RefreshTargets => {
                rsx! { RefreshCcwDot { size, stroke_width: stroke, class } }
            }
            Self::Close | Self::CloseWindow => self.close_glyph(paint, class),
            Self::Mute => rsx! { VolumeX { size, stroke_width: stroke, class } },
            Self::Eye => rsx! { Eye { size, stroke_width: stroke, class } },
            Self::EyeOff => rsx! { EyeOff { size, stroke_width: stroke, class } },
            // A Play in this window is the filled triangle: its body takes the
            // control's ink and its stroke adds nothing.
            Self::Play => rsx! {
                Play { size, stroke_width: 0.0, fill: "currentColor".to_owned(), class }
            },
            Self::Shuffle => rsx! { Shuffle { size, stroke_width: stroke, class } },
            Self::Plus => rsx! { Plus { size, stroke_width: stroke, class } },
            Self::Check => rsx! { Check { size, stroke_width: stroke, class } },
            Self::ChevronDown => rsx! { ChevronDown { size, stroke_width: stroke, class } },
            Self::ChevronUp => rsx! { ChevronUp { size, stroke_width: stroke, class } },
            Self::ChevronLeft => rsx! { ChevronsLeft { size, stroke_width: stroke, class } },
            Self::ChevronsRight => rsx! { ChevronsRight { size, stroke_width: stroke, class } },
            // The player's glyphs are filled bodies drawn in the ink: the fill
            // and the stroke paint the one colour.
            Self::Pause => rsx! {
                Pause { size, stroke_width: stroke, fill: "currentColor".to_owned(), class }
            },
            // A Stop in this window is the filled square: its body takes the
            // control's ink and its stroke adds nothing.
            Self::Stop => rsx! {
                Square { size, stroke_width: 0.0, fill: "currentColor".to_owned(), class }
            },
            Self::SkipBack => rsx! {
                SkipBack { size, stroke_width: stroke, fill: "currentColor".to_owned(), class }
            },
            Self::SkipForward => rsx! {
                SkipForward { size, stroke_width: stroke, fill: "currentColor".to_owned(), class }
            },
            Self::AudioLines | Self::MonitorPlay | Self::ClosedCaption | Self::Monitor => {
                self.media_glyph(paint, class)
            }
            Self::Brand(brand) => rsx! { TargetBrandIcon { brand, size } },
            Self::Back => rsx! { ArrowLeft { size, stroke_width: stroke, class } },
            Self::SettingsSection(section) => section_glyph(section, paint, class),
            Self::Library(icon) => library_glyph(icon, paint, class),
            Self::Snapcast => rsx! { SnapcastGlyph { size } },
            // The bars' routes, marks, and indicators paint their own family.
            Self::Home
            | Self::Settings
            | Self::Pin
            | Self::PinOff
            | Self::Search
            | Self::Rename
            | Self::ChevronStepLeft
            | Self::ChevronStepRight
            | Self::List
            | Self::ListLayout(_)
            | Self::Speaker
            | Self::SaveOn
            | Self::SaveOff => self.band_glyph(paint, class),
        }
    }

    /// The stream and playback-target marks.
    fn media_glyph(self, paint: GlyphPaint, class: &'static str) -> Element {
        let GlyphPaint { size, stroke } = paint;
        match self {
            Self::AudioLines => rsx! { AudioLines { size, stroke_width: stroke, class } },
            Self::MonitorPlay => rsx! { MonitorPlay { size, stroke_width: stroke, class } },
            Self::ClosedCaption => rsx! { ClosedCaption { size, stroke_width: stroke, class } },
            _ => rsx! { Monitor { size, stroke_width: stroke, class } },
        }
    }

    /// The close marks: a field's clear control and the pinned header's own
    /// Close, which reads with a circle round it.
    fn close_glyph(self, paint: GlyphPaint, class: &'static str) -> Element {
        let GlyphPaint { size, stroke } = paint;
        match self {
            Self::CloseWindow => rsx! { CircleX { size, stroke_width: stroke, class } },
            _ => rsx! { X { size, stroke_width: stroke, class } },
        }
    }

    /// The bars' glyphs: the top bar's routes, the Queue header's marks, the
    /// filter's magnifier, and the footer's save indicators.
    fn band_glyph(self, paint: GlyphPaint, class: &'static str) -> Element {
        let GlyphPaint { size, stroke } = paint;
        match self {
            Self::Home => rsx! { House { size, stroke_width: stroke, class } },
            Self::Settings => rsx! { Settings { size, stroke_width: stroke, class } },
            Self::Pin => rsx! { Pin { size, stroke_width: stroke, class } },
            Self::PinOff => rsx! { PinOff { size, stroke_width: stroke, class } },
            Self::Search => rsx! { Search { size, stroke_width: stroke, class } },
            Self::Rename => rsx! { SquarePen { size, stroke_width: stroke, class } },
            Self::ChevronStepLeft => rsx! { ChevronLeft { size, stroke_width: stroke, class } },
            Self::ChevronStepRight => rsx! { ChevronRight { size, stroke_width: stroke, class } },
            Self::List => rsx! { ListOrdered { size, stroke_width: stroke, class } },
            Self::ListLayout(layout) => list_layout_glyph(layout, paint, class),
            Self::Speaker => rsx! { Speaker { size, stroke_width: stroke, class } },
            Self::SaveOn => rsx! { SaveCheck { size, stroke_width: stroke, class } },
            _ => rsx! { SaveOff { size, stroke_width: stroke, class } },
        }
    }
}

/// The List layout switch's three marks (gui-library-first-layout design D7):
/// Lucide `list` for Compact list, `layout-list` for Large list, and
/// `layout-grid` for Thumbnails.
fn list_layout_glyph(layout: GuiListLayout, paint: GlyphPaint, class: &'static str) -> Element {
    let GlyphPaint { size, stroke } = paint;
    match layout {
        GuiListLayout::Compact => rsx! { List { size, stroke_width: stroke, class } },
        GuiListLayout::Large => rsx! { LayoutList { size, stroke_width: stroke, class } },
        GuiListLayout::Thumbnails => rsx! { LayoutGrid { size, stroke_width: stroke, class } },
    }
}

/// A Lucide icon at the glyph's box and stroke, in the control's class: the
/// Library types, the sections, and the general icons paint the one family.
fn lucide_glyph(icon: fn(IconProps) -> Element, paint: GlyphPaint, class: &'static str) -> Element {
    let GlyphPaint { size, stroke } = paint;
    icon(IconProps {
        class: class.to_owned(),
        size,
        color: "currentColor".to_owned(),
        fill: "none".to_owned(),
        stroke_width: stroke,
        aria_hidden: false,
    })
}

/// A Library's icon (design D1 of `add-miniview-navigation-rail`): the Lucide
/// family for the types, the sections, and the general icons, and the mark's
/// own path for a Service mark, so one icon never means two sections.
fn library_glyph(icon: GuiLibraryIcon, paint: GlyphPaint, class: &'static str) -> Element {
    match icon {
        GuiLibraryIcon::Movies => lucide_glyph(Film, paint, class),
        GuiLibraryIcon::Tv => lucide_glyph(Tv, paint, class),
        GuiLibraryIcon::Music => lucide_glyph(EighthNotes, paint, class),
        GuiLibraryIcon::MusicVideos => lucide_glyph(FileMusic, paint, class),
        GuiLibraryIcon::HomeVideos => lucide_glyph(Video, paint, class),
        GuiLibraryIcon::Audiobooks => lucide_glyph(BookHeadphones, paint, class),
        GuiLibraryIcon::Books => lucide_glyph(BookOpen, paint, class),
        GuiLibraryIcon::Games => lucide_glyph(Gamepad2, paint, class),
        GuiLibraryIcon::Collections => lucide_glyph(Layers, paint, class),
        GuiLibraryIcon::Playlists => lucide_glyph(ListMusic, paint, class),
        GuiLibraryIcon::LiveTv => lucide_glyph(RadioTower, paint, class),
        GuiLibraryIcon::Folder => lucide_glyph(Folder, paint, class),
        GuiLibraryIcon::Queue => lucide_glyph(ListVideo, paint, class),
        GuiLibraryIcon::Feeds => lucide_glyph(Rss, paint, class),
        GuiLibraryIcon::Podcasts => lucide_glyph(Podcast, paint, class),
        GuiLibraryIcon::Overflow => lucide_glyph(Ellipsis, paint, class),
        GuiLibraryIcon::Star => lucide_glyph(Star, paint, class),
        GuiLibraryIcon::Heart => lucide_glyph(Heart, paint, class),
        GuiLibraryIcon::Globe => lucide_glyph(Globe, paint, class),
        GuiLibraryIcon::Trophy => lucide_glyph(Trophy, paint, class),
        GuiLibraryIcon::Baby => lucide_glyph(Baby, paint, class),
        GuiLibraryIcon::Mic => lucide_glyph(Mic, paint, class),
        GuiLibraryIcon::GraduationCap => lucide_glyph(GraduationCap, paint, class),
        GuiLibraryIcon::Flame => lucide_glyph(Flame, paint, class),
        GuiLibraryIcon::Newspaper => lucide_glyph(Newspaper, paint, class),
        GuiLibraryIcon::Plane => lucide_glyph(Plane, paint, class),
        GuiLibraryIcon::Ghost => lucide_glyph(Ghost, paint, class),
        GuiLibraryIcon::Palette => lucide_glyph(Palette, paint, class),
        GuiLibraryIcon::YouTube => library_mark_glyph(library_marks::YOUTUBE_PATH, paint, class),
        GuiLibraryIcon::SoundCloud => {
            library_mark_glyph(library_marks::SOUNDCLOUD_PATH, paint, class)
        }
        GuiLibraryIcon::Spotify => library_mark_glyph(library_marks::SPOTIFY_PATH, paint, class),
        GuiLibraryIcon::Patreon => library_mark_glyph(library_marks::PATREON_PATH, paint, class),
        GuiLibraryIcon::Emby => library_mark_glyph(library_marks::EMBY_PATH, paint, class),
        GuiLibraryIcon::Audiobookshelf => {
            library_mark_glyph(library_marks::AUDIOBOOKSHELF_PATH, paint, class)
        }
        GuiLibraryIcon::Twitch => library_mark_glyph(library_marks::TWITCH_PATH, paint, class),
        GuiLibraryIcon::Kick => library_mark_glyph(library_marks::KICK_PATH, paint, class),
        GuiLibraryIcon::Vimeo => library_mark_glyph(library_marks::VIMEO_PATH, paint, class),
        GuiLibraryIcon::Dailymotion => {
            library_mark_glyph(library_marks::DAILYMOTION_PATH, paint, class)
        }
        GuiLibraryIcon::TikTok => library_mark_glyph(library_marks::TIKTOK_PATH, paint, class),
        GuiLibraryIcon::Netflix => library_mark_glyph(library_marks::NETFLIX_PATH, paint, class),
        GuiLibraryIcon::HboMax => library_mark_glyph(library_marks::HBO_MAX_PATH, paint, class),
        GuiLibraryIcon::ParamountPlus => {
            library_mark_glyph(library_marks::PARAMOUNT_PLUS_PATH, paint, class)
        }
        GuiLibraryIcon::AppleTv => library_mark_glyph(library_marks::APPLE_TV_PATH, paint, class),
        GuiLibraryIcon::Crunchyroll => {
            library_mark_glyph(library_marks::CRUNCHYROLL_PATH, paint, class)
        }
        GuiLibraryIcon::Plex => library_mark_glyph(library_marks::PLEX_PATH, paint, class),
        GuiLibraryIcon::Jellyfin => library_mark_glyph(library_marks::JELLYFIN_PATH, paint, class),
        GuiLibraryIcon::AppleMusic => {
            library_mark_glyph(library_marks::APPLE_MUSIC_PATH, paint, class)
        }
        GuiLibraryIcon::ApplePodcasts => {
            library_mark_glyph(library_marks::APPLE_PODCASTS_PATH, paint, class)
        }
        GuiLibraryIcon::YouTubeMusic => {
            library_mark_glyph(library_marks::YOUTUBE_MUSIC_PATH, paint, class)
        }
        GuiLibraryIcon::Bandcamp => library_mark_glyph(library_marks::BANDCAMP_PATH, paint, class),
        GuiLibraryIcon::Tidal => library_mark_glyph(library_marks::TIDAL_PATH, paint, class),
        GuiLibraryIcon::Deezer => library_mark_glyph(library_marks::DEEZER_PATH, paint, class),
        GuiLibraryIcon::Mixcloud => library_mark_glyph(library_marks::MIXCLOUD_PATH, paint, class),
        GuiLibraryIcon::LastFm => library_mark_glyph(library_marks::LAST_FM_PATH, paint, class),
        GuiLibraryIcon::PocketCasts => {
            library_mark_glyph(library_marks::POCKET_CASTS_PATH, paint, class)
        }
        GuiLibraryIcon::Overcast => library_mark_glyph(library_marks::OVERCAST_PATH, paint, class),
        GuiLibraryIcon::Audible => library_mark_glyph(library_marks::AUDIBLE_PATH, paint, class),
        GuiLibraryIcon::Audacity => library_mark_glyph(library_marks::AUDACITY_PATH, paint, class),
    }
}

/// A Service mark in the control's ink (design D1 of
/// `add-miniview-navigation-rail`): the mark fills with the control's own
/// colour, so no brand colour reaches the window and the bar's tone tints the
/// mark as it tints every other glyph.
fn library_mark_glyph(path: &'static str, paint: GlyphPaint, class: &'static str) -> Element {
    ink_mark_svg(path, paint.size, Some(class))
}

/// A glyph as a control paints it: the svg in the box the control gives it.
/// The box carries the glyph's own ink where the look names one apart from the
/// label's, and the control's ink otherwise.
pub(super) fn glyph_box(glyph: Element) -> Element {
    rsx! {
        span { "data-control-glyph": "", {glyph} }
    }
}

/// The Settings sidebar's section marks: the Lucide icon closest to each
/// section, in the box the row hands it.
fn section_glyph(section: GuiSettingsSection, paint: GlyphPaint, class: &'static str) -> Element {
    let GlyphPaint { size, stroke } = paint;
    match section {
        GuiSettingsSection::Services => rsx! { Server { size, stroke_width: stroke, class } },
        GuiSettingsSection::ServiceEmby => rsx! { Server { size, stroke_width: stroke, class } },
        GuiSettingsSection::ServiceAudiobookshelf => {
            rsx! { Server { size, stroke_width: stroke, class } }
        }
        GuiSettingsSection::ServiceSubsonic => {
            rsx! { AudioLines { size, stroke_width: stroke, class } }
        }
        GuiSettingsSection::ServiceFilesystem => {
            rsx! { Folder { size, stroke_width: stroke, class } }
        }
        GuiSettingsSection::ServiceOpds => {
            rsx! { BookOpen { size, stroke_width: stroke, class } }
        }
        GuiSettingsSection::ServiceFeeds => rsx! { Rss { size, stroke_width: stroke, class } },
        GuiSettingsSection::ServiceSnapcast => rsx! { SnapcastGlyph { size } },
        GuiSettingsSection::Playback => rsx! { Play { size, stroke_width: stroke, class } },
        GuiSettingsSection::Display => rsx! { Monitor { size, stroke_width: stroke, class } },
        GuiSettingsSection::Panel => rsx! { Pin { size, stroke_width: stroke, class } },
        GuiSettingsSection::Session => rsx! { Clock { size, stroke_width: stroke, class } },
        GuiSettingsSection::Library => rsx! { Library { size, stroke_width: stroke, class } },
        GuiSettingsSection::Queue => rsx! { ListOrdered { size, stroke_width: stroke, class } },
        GuiSettingsSection::Mpv => rsx! { SquarePlay { size, stroke_width: stroke, class } },
        GuiSettingsSection::Actions => rsx! { Zap { size, stroke_width: stroke, class } },
        GuiSettingsSection::Keys => rsx! { Keyboard { size, stroke_width: stroke, class } },
    }
}

#[cfg(test)]
mod tests;

//! The type scale and the colour roles (D1 of `gui-ui-refresh`): one
//! [`TypeRole`] for every kind of text the GUI paints, and the [`EfToken`]
//! names a painter takes an Everforest colour from. A Library destination's
//! accent (D4) maps to its own `--accent-*` and `--accent-tint-*` properties.
//!
//! A role answers twice from one definition: [`TypeRole::css`] is the
//! declaration string a box paints with, and [`TypeRole::text_style`] is the
//! [`TextStyle`] `Truncate` measures with, so the paint and the measure cannot
//! disagree. The values themselves live in the `--type-*` block of
//! `assets/app.css`, which is the one place a role's face, size, weight,
//! tracking, and case are written down.

use crate::bridge::frame::library::GuiLibraryAccent;
use crate::window::truncate::TextStyle;

/// The type scale's roles (D1): the face, size, line height, weight, tracking,
/// and case a box paints with, and the measure that matches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeRole {
    /// The mono face in caps at 0.08em: a shelf tab, a section label, an art
    /// badge, a settings tag, a key hint.
    Label,
    /// The mono face for a number: a duration, a date, a count, a queue index,
    /// a clock, a count pill.
    SmallNumber,
    /// Small sans prose: an episode title on a card, a toggle segment, a
    /// caption, a field error.
    SmallProse,
    /// A wrapped small paragraph: an episode synopsis, a season overview.
    Synopsis,
    /// Body text: a button, a menu, a filter input, a dialog, a settings row.
    Body,
    /// Medium body text: a nav tab, a tree row, a child row, a queue title, a
    /// secondary button.
    BodyMedium,
    /// Semibold body text: the active nav tab, the selected tree row, a card
    /// title, the Play button.
    BodyStrong,
    /// A roomier body line: the Hero's description.
    Paragraph,
    /// A heading: a letter-group header, a season header, the now-playing
    /// title, a settings card heading.
    Heading,
    /// The largest role: the Hero's title, a screen title.
    Title,
}

/// The declarations that paint one role, so every role reads the same six
/// properties and only its token prefix differs.
macro_rules! role_css {
    ($role:literal) => {
        concat!(
            "font-family: var(--type-",
            $role,
            "-family); ",
            "font-size: var(--type-",
            $role,
            "-size); ",
            "line-height: var(--type-",
            $role,
            "-line); ",
            "font-weight: var(--type-",
            $role,
            "-weight); ",
            "letter-spacing: var(--type-",
            $role,
            "-tracking); ",
            "text-transform: var(--type-",
            $role,
            "-case);"
        )
    };
}

impl TypeRole {
    /// The declarations a box paints the role with: its face, size, line
    /// height, weight, tracking, and case, each read from the role's
    /// `--type-*` properties so the stylesheet holds the values.
    #[must_use]
    pub const fn css(self) -> &'static str {
        match self {
            Self::Label => role_css!("label"),
            Self::SmallNumber => role_css!("small-number"),
            Self::SmallProse => role_css!("small-prose"),
            Self::Synopsis => role_css!("synopsis"),
            Self::Body => role_css!("body"),
            Self::BodyMedium => role_css!("body-medium"),
            Self::BodyStrong => role_css!("body-strong"),
            Self::Paragraph => role_css!("paragraph"),
            Self::Heading => role_css!("heading"),
            Self::Title => role_css!("title"),
        }
    }

    /// The role's measure for [`TextStyle`] call sites: the same face, size,
    /// weight, and tracking [`TypeRole::css`] paints. The line height is
    /// painted only, because the measure counts the box's own lines.
    #[must_use]
    pub fn text_style(self) -> TextStyle {
        match self {
            Self::Label => TextStyle::mono(11.0, 500.0).tracking(0.08),
            Self::SmallNumber => TextStyle::mono(12.0, 400.0),
            Self::SmallProse | Self::Synopsis => TextStyle::sans(12.0, 400.0),
            Self::Body | Self::Paragraph => TextStyle::sans(14.0, 400.0),
            Self::BodyMedium => TextStyle::sans(14.0, 500.0),
            Self::BodyStrong => TextStyle::sans(14.0, 600.0),
            Self::Heading => TextStyle::sans(16.0, 600.0),
            Self::Title => TextStyle::sans(20.0, 600.0),
        }
    }
}

/// The Queue column's `--ef-*` palette names (design D1 of
/// `gui-queue-panel-redesign`, and the roles D3 of `gui-ui-refresh` adds): the
/// Everforest Dark Hard values the redesign's canvas names, which
/// `assets/app.css` defines. A painter reads one through [`ef_var`], so a name
/// the stylesheet does not define fails
/// `every_ef_token_names_a_stylesheet_property` instead of painting nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EfToken {
    Player,
    BgDim,
    Bg0,
    Bg1,
    Bg2,
    Bg3,
    Bg4,
    Bg5,
    BgGreen,
    BgRed,
    BgBlue,
    Fg,
    Grey0,
    Grey1,
    Grey2,
    Green,
    Aqua,
    Orange,
    Red,
    Yellow,
    Blue,
    Purple,
}

impl EfToken {
    /// Every token, in the stylesheet's declaration order.
    pub const ALL: [Self; 22] = [
        Self::Player,
        Self::BgDim,
        Self::Bg0,
        Self::Bg1,
        Self::Bg2,
        Self::Bg3,
        Self::Bg4,
        Self::Bg5,
        Self::BgGreen,
        Self::BgRed,
        Self::BgBlue,
        Self::Fg,
        Self::Grey0,
        Self::Grey1,
        Self::Grey2,
        Self::Green,
        Self::Aqua,
        Self::Orange,
        Self::Red,
        Self::Yellow,
        Self::Blue,
        Self::Purple,
    ];

    /// The token's name after `--ef-`, such as `bg-green`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Player => "player",
            Self::BgDim => "bg-dim",
            Self::Bg0 => "bg0",
            Self::Bg1 => "bg1",
            Self::Bg2 => "bg2",
            Self::Bg3 => "bg3",
            Self::Bg4 => "bg4",
            Self::Bg5 => "bg5",
            Self::BgGreen => "bg-green",
            Self::BgRed => "bg-red",
            Self::BgBlue => "bg-blue",
            Self::Fg => "fg",
            Self::Grey0 => "grey0",
            Self::Grey1 => "grey1",
            Self::Grey2 => "grey2",
            Self::Green => "green",
            Self::Aqua => "aqua",
            Self::Orange => "orange",
            Self::Red => "red",
            Self::Yellow => "yellow",
            Self::Blue => "blue",
            Self::Purple => "purple",
        }
    }

    /// The `var(--ef-<name>)` value a part paints in.
    #[must_use]
    pub const fn var(self) -> &'static str {
        match self {
            Self::Player => "var(--ef-player)",
            Self::BgDim => "var(--ef-bg-dim)",
            Self::Bg0 => "var(--ef-bg0)",
            Self::Bg1 => "var(--ef-bg1)",
            Self::Bg2 => "var(--ef-bg2)",
            Self::Bg3 => "var(--ef-bg3)",
            Self::Bg4 => "var(--ef-bg4)",
            Self::Bg5 => "var(--ef-bg5)",
            Self::BgGreen => "var(--ef-bg-green)",
            Self::BgRed => "var(--ef-bg-red)",
            Self::BgBlue => "var(--ef-bg-blue)",
            Self::Fg => "var(--ef-fg)",
            Self::Grey0 => "var(--ef-grey0)",
            Self::Grey1 => "var(--ef-grey1)",
            Self::Grey2 => "var(--ef-grey2)",
            Self::Green => "var(--ef-green)",
            Self::Aqua => "var(--ef-aqua)",
            Self::Orange => "var(--ef-orange)",
            Self::Red => "var(--ef-red)",
            Self::Yellow => "var(--ef-yellow)",
            Self::Blue => "var(--ef-blue)",
            Self::Purple => "var(--ef-purple)",
        }
    }
}

/// The `var(--ef-<name>)` value a Queue column part paints in. The const
/// return lets a `const` and a plain style field hold it alike.
#[must_use]
pub const fn ef_var(token: EfToken) -> &'static str {
    token.var()
}

impl GuiLibraryAccent {
    /// The `var(--accent-<name>)` value the accent paints its marks and its
    /// underlines in (design D4). Each `--accent-*` property aliases its
    /// `--ef-*` hue in `assets/app.css`, so the accent stays its own concept
    /// and a part reads one property.
    #[must_use]
    pub const fn var(self) -> &'static str {
        match self {
            Self::Orange => "var(--accent-orange)",
            Self::Blue => "var(--accent-blue)",
            Self::Red => "var(--accent-red)",
            Self::Purple => "var(--accent-purple)",
            Self::Yellow => "var(--accent-yellow)",
            Self::Aqua => "var(--accent-aqua)",
            Self::Green => "var(--accent-green)",
        }
    }

    /// The `var(--accent-tint-<name>)` value: the accent's own tint, which a
    /// count pill fills with and `fg` text reads over.
    #[must_use]
    pub const fn tint_var(self) -> &'static str {
        match self {
            Self::Orange => "var(--accent-tint-orange)",
            Self::Blue => "var(--accent-tint-blue)",
            Self::Red => "var(--accent-tint-red)",
            Self::Purple => "var(--accent-tint-purple)",
            Self::Yellow => "var(--accent-tint-yellow)",
            Self::Aqua => "var(--accent-tint-aqua)",
            Self::Green => "var(--accent-tint-green)",
        }
    }
}

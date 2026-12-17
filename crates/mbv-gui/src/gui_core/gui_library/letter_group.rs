//! The shared three-letter letter grouping of the grouped tree views: `A-C`
//! through `Y-Z`, with `#` by itself at the end. The Shows and Movies trees both
//! bucket their items by this one owner (change `movies-grouped-tree-view`
//! design D1), so the two trees can never drift.

/// One three-letter range (or `#`) of a grouped tree's alphabetical sections,
/// in display order: `A-C` through `Y-Z`, with `#` by itself at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuiLetterGroup {
    Ac,
    Df,
    Gi,
    Jl,
    Mo,
    Pr,
    Su,
    Vx,
    Yz,
    Other,
}

impl GuiLetterGroup {
    /// The group a sort letter (`A`..=`Z`, or `#` / non-ASCII) belongs to.
    #[must_use]
    pub const fn of(letter: char) -> Self {
        match letter.to_ascii_uppercase() {
            'A'..='C' => Self::Ac,
            'D'..='F' => Self::Df,
            'G'..='I' => Self::Gi,
            'J'..='L' => Self::Jl,
            'M'..='O' => Self::Mo,
            'P'..='R' => Self::Pr,
            'S'..='U' => Self::Su,
            'V'..='X' => Self::Vx,
            'Y'..='Z' => Self::Yz,
            _ => Self::Other,
        }
    }

    /// The stable key fragment saved in the launch file and row id.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ac => "group-a-c",
            Self::Df => "group-d-f",
            Self::Gi => "group-g-i",
            Self::Jl => "group-j-l",
            Self::Mo => "group-m-o",
            Self::Pr => "group-p-r",
            Self::Su => "group-s-u",
            Self::Vx => "group-v-x",
            Self::Yz => "group-y-z",
            Self::Other => "group-other",
        }
    }

    /// Parse a saved group key fragment, or an older single-letter key
    /// (`letter-A`..`letter-Z`, `letter-#`).
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "group-a-c" => Some(Self::Ac),
            "group-d-f" => Some(Self::Df),
            "group-g-i" => Some(Self::Gi),
            "group-j-l" => Some(Self::Jl),
            "group-m-o" => Some(Self::Mo),
            "group-p-r" => Some(Self::Pr),
            "group-s-u" => Some(Self::Su),
            "group-v-x" => Some(Self::Vx),
            "group-y-z" => Some(Self::Yz),
            "group-other" => Some(Self::Other),
            _ => {
                let mut letters = key.strip_prefix("letter-")?.chars();
                let letter = letters.next()?;
                letters.next().is_none().then(|| Self::of(letter))
            }
        }
    }

    /// The display title painted on the section band.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Ac => "A-C",
            Self::Df => "D-F",
            Self::Gi => "G-I",
            Self::Jl => "J-L",
            Self::Mo => "M-O",
            Self::Pr => "P-R",
            Self::Su => "S-U",
            Self::Vx => "V-X",
            Self::Yz => "Y-Z",
            Self::Other => "#",
        }
    }
}

//! The ebook formats this build can open: how a server names them, and which
//! one to prefer when a book is offered in several.

/// The ebook formats a reader can open, ordered by preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookFormat {
    /// An EPUB book: `application/epub+zip`.
    Epub,
    /// A comic archive: `application/vnd.comicbook+zip` or `application/x-cbz`.
    Cbz,
    /// A PDF document: `application/pdf`.
    Pdf,
}

impl BookFormat {
    /// The format a media type names, ignoring any parameters, or `None` when
    /// this build cannot open it.
    #[must_use]
    pub fn from_mime(mime: &str) -> Option<Self> {
        let base = mime
            .split(';')
            .next()
            .unwrap_or(mime)
            .trim()
            .to_ascii_lowercase();
        match base.as_str() {
            "application/epub+zip" => Some(Self::Epub),
            "application/vnd.comicbook+zip" | "application/x-cbz" => Some(Self::Cbz),
            "application/pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    /// The preference order of the format, lowest first: EPUB, then CBZ, then
    /// PDF.
    #[must_use]
    pub fn priority(&self) -> u8 {
        match self {
            Self::Epub => 0,
            Self::Cbz => 1,
            Self::Pdf => 2,
        }
    }

    /// The lowercase name the format is cached under and identified by:
    /// `epub`, `cbz`, or `pdf`.
    #[must_use]
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Cbz => "cbz",
            Self::Pdf => "pdf",
        }
    }

    /// The lowercase file name extension the format carries, which is the same
    /// name as its slug.
    #[must_use]
    pub fn extension(&self) -> &'static str {
        self.slug()
    }
}

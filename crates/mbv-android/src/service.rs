//! The Services the JSON bridge serves (design D6).
//!
//! One name per Service crosses the JNI boundary: it is the request's
//! `service` value, the `service` field of every row a page carries, and the
//! spelling `config.toml` uses. Kotlin switches on these, so they never change.

use mbv_queue::ServiceKind;

/// One Service the app can browse in Library and configure in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Emby,
    Audiobookshelf,
    Subsonic,
    Feeds,
}

impl Service {
    /// Every Service, in the order Settings lists them.
    pub(crate) const ALL: [Self; 4] = [
        Self::Emby,
        Self::Audiobookshelf,
        Self::Subsonic,
        Self::Feeds,
    ];

    /// The Service's DTO spelling.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Emby => "emby",
            Self::Audiobookshelf => "audiobookshelf",
            Self::Subsonic => "subsonic",
            Self::Feeds => "feeds",
        }
    }

    /// The config crate's identity for the Service's secret file, or `None`
    /// for a Service that is read without a credential.
    pub(crate) const fn secret_kind(self) -> Option<ServiceKind> {
        match self {
            Self::Emby => Some(ServiceKind::Emby),
            Self::Audiobookshelf => Some(ServiceKind::Audiobookshelf),
            Self::Subsonic => Some(ServiceKind::Subsonic),
            Self::Feeds => None,
        }
    }

    /// The Service a request names, or `None` when it names no Service.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|service| service.name() == text.trim())
    }
}

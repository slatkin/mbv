//! The Music artist-name fixtures a Client test drives (`split-tui-gui-clients`
//! design D4b rule 5): a recorded `ArtistItems` identity per artist name, and a
//! ready Emby runtime the artwork requests are observable from.
//!
//! The shell's tests seeded that state by writing the lookup fields directly;
//! the seams name the fixture instead, so those tests keep their claims and
//! reach no field.

use super::super::App;

impl App {
    /// Record `id` as the Service artist item id for `name`, as a level fill
    /// that named the artist on its tracks leaves it: the fallback artist row
    /// then reads the artist's own image.
    #[cfg(any(test, feature = "test"))]
    pub fn record_artist_name_for_test(&mut self, name: &str, id: &str) {
        crate::app::dispatch::library::artist_lookup::ArtistNameLookup::record(
            self,
            name,
            id.to_string(),
        );
    }
}

/// A ready Emby runtime: a configured, unroutable client whose state is
/// `Ready`, so a launch-time fetch path arms with no live Service.
#[cfg(any(test, feature = "test"))]
pub(super) fn ready_emby_runtime_for_test() -> crate::app::state::service_runtime::EmbyRuntime {
    use mbv_emby::EmbyCredentialExchange;
    let mut client = mbv_emby::EmbyClient::new(crate::app::config::Config::default());
    client.apply_credential_exchange(&EmbyCredentialExchange {
        server_url: "http://127.0.0.1:1".into(),
        user_id: "user-id".into(),
        username: "user".into(),
        token: "token".into(),
    });
    crate::app::state::service_runtime::EmbyRuntime::ready(std::sync::Arc::new(
        std::sync::Mutex::new(client),
    ))
}

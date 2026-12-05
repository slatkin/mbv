use super::{EmbyClient, clear_cached_token, device_id, device_name, load_cached_token};
use mbv_config::Config;
use serde_json::Value;

fn user_matches_username(user: &Value, username: &str) -> bool {
    user["Name"]
        .as_str()
        .is_some_and(|name| name.eq_ignore_ascii_case(username))
}

fn emby_agent(
    connect_timeout: std::time::Duration,
    total_timeout: std::time::Duration,
) -> ureq::Agent {
    mbv_net::native_tls_agent(
        mbv_net::HttpService::Emby,
        Some(connect_timeout),
        Some(total_timeout),
    )
}

impl EmbyClient {
    pub(super) fn service_failure(context: &str, error: &ureq::Error) -> crate::EmbyFailure {
        let class = match error {
            ureq::Error::StatusCode(401 | 403) => crate::EmbyFailureClass::AuthenticationRejected,
            _ => crate::EmbyFailureClass::Unavailable,
        };
        crate::EmbyFailure {
            class,
            message: format!("{context}: {error}"),
        }
    }

    // ── HTTP infrastructure ──────────────────────────────────────────────────

    #[must_use]
    pub fn new(config: Config) -> Self {
        let agent = emby_agent(
            std::time::Duration::from_secs(5),
            std::time::Duration::from_secs(30),
        );
        EmbyClient {
            config,
            user_id: String::new(),
            token: String::new(),
            device_name: device_name(),
            device_id: device_id(),
            agent,
            mock_agent: false,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.config.server_url, path)
    }

    fn unauthenticated_header(&self) -> String {
        format!(
            "Emby Client=\"mbv\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
            self.device_name,
            self.device_id,
            env!("CARGO_PKG_VERSION")
        )
    }

    pub(super) fn auth_header(&self) -> String {
        format!(
            "{}, Token=\"{}\"",
            self.unauthenticated_header(),
            self.token
        )
    }

    pub(super) fn get(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        self.agent
            .get(&self.url(path))
            .header("Authorization", &self.auth_header())
            .header("X-Emby-Token", &self.token)
    }

    pub(super) fn post(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithBody> {
        self.agent
            .post(&self.url(path))
            .header("Authorization", &self.auth_header())
            .header("X-Emby-Token", &self.token)
    }

    pub(super) fn with_request_timeout(&self, timeout: std::time::Duration) -> Self {
        let mut client = self.clone();
        if !client.mock_agent {
            client.agent = emby_agent(timeout, timeout);
        }
        client
    }

    /// Install an in-memory mock transport (see `mock_http`).
    #[must_use]
    pub fn with_test_agent(mut self, agent: ureq::Agent) -> Self {
        self.agent = agent;
        self.mock_agent = true;
        self
    }

    /// The pooled agent with this client's timeouts, for requests issued
    /// outside the client's own helpers. Cloning shares the connection pool.
    #[must_use]
    pub fn http_agent(&self) -> ureq::Agent {
        self.agent.clone()
    }

    pub(super) fn delete(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        self.agent
            .delete(&self.url(path))
            .header("Authorization", &self.auth_header())
            .header("X-Emby-Token", &self.token)
    }

    // ── Authentication ───────────────────────────────────────────────────────

    pub fn authenticate(&mut self) -> Result<(), crate::EmbyError> {
        let Some((cached_url, token, user_id)) = load_cached_token() else {
            return Err(crate::EmbyError::auth("No cached credentials"));
        };

        if self.config.server_url.is_empty() {
            if cached_url.is_empty() {
                return Err(crate::EmbyError::auth("No server URL configured"));
            }
            self.config.server_url = cached_url;
        }

        self.token = token;
        self.user_id = user_id;

        match self
            .get(&format!(
                "/Users/{}",
                mbv_net::encode_path_segment(&self.user_id)
            ))
            .call()
        {
            Ok(mut resp) => {
                if let Ok(user) = resp.body_mut().read_json::<Value>()
                    && let Some(name) = user["Name"].as_str().filter(|name| !name.is_empty())
                {
                    self.config.username = name.to_string();
                }
                Ok(())
            }
            Err(ureq::Error::StatusCode(401 | 403)) => {
                clear_cached_token();
                self.token.clear();
                self.user_id.clear();
                Err(crate::EmbyError::auth("Cached credentials expired"))
            }
            Err(e) => {
                // Connectivity failure (timeout/refused/DNS/TLS): the token
                // itself is untouched and may still be valid, so keep it in
                // memory and on disk for the next attempt (issue #192). Only
                // 401/403 (above) counts as "credentials expired".
                Err(crate::EmbyError::auth_context(
                    "Cached credential validation failed",
                    e,
                ))
            }
        }
    }

    /// Hard wall-clock bound for `authenticate_bounded`, independent of
    /// ureq's own connect/total timeouts (see issue #191: those don't
    /// reliably cover every stall mode, e.g. TLS handshake hangs). 5s
    /// matches the connect timeout; it is the worst-case wait before mbv
    /// reports the server unreachable (issue #192).
    pub const AUTHENTICATE_HARD_BOUND: std::time::Duration = std::time::Duration::from_secs(5);

    /// Runs `authenticate()` on a clone, bounded by `hard_bound` wall-clock
    /// time. On success, returns the authenticated clone -- callers should
    /// use it in place of the original, since `self` is never mutated. On
    /// timeout (or any other failure), `self` is left untouched.
    pub fn authenticate_bounded(
        &self,
        hard_bound: std::time::Duration,
    ) -> Result<EmbyClient, crate::EmbyError> {
        let mut clone = self.clone();
        mbv_net::bounded::run_with_hard_bound_or_error(
            move || clone.authenticate().map(|()| clone),
            {
                let secs = hard_bound.as_secs();
                move || crate::EmbyError::bounded_timeout(format!("timed out after {secs}s"))
            },
            hard_bound,
        )
    }

    /// Validate a token from the Service secret store without consulting the
    /// legacy token cache. The whole operation is bounded so startup can leave
    /// the TUI responsive even when Emby is unreachable.
    pub fn authenticate_service_token_bounded(
        &self,
        token: String,
        hard_bound: std::time::Duration,
    ) -> Result<EmbyClient, crate::EmbyError> {
        let mut clone = self.clone();
        clone.token = token;
        mbv_net::bounded::run_with_hard_bound_or_error(
            move || {
                let users: Value = clone
                    .get("/Users")
                    .call()
                    .map_err(|e| {
                        crate::EmbyError::auth_context("service credential validation failed", e)
                    })?
                    .body_mut()
                    .read_json()
                    .map_err(|e| {
                        crate::EmbyError::auth_context("service credential response failed", e)
                    })?;
                let users = users.as_array().ok_or_else(|| {
                    crate::EmbyError::auth("service credential response was not a user list")
                })?;
                let user = clone
                    .config
                    .username
                    .is_empty()
                    .then(|| users.first())
                    .flatten()
                    .or_else(|| {
                        users
                            .iter()
                            .find(|user| user_matches_username(user, &clone.config.username))
                    })
                    .ok_or_else(|| crate::EmbyError::auth("no matching Emby user"))?;
                clone.user_id = user["Id"].as_str().unwrap_or_default().to_string();
                if let Some(name) = user["Name"].as_str() {
                    clone.config.username = name.to_string();
                }
                Ok(clone)
            },
            {
                let secs = hard_bound.as_secs();
                move || crate::EmbyError::bounded_timeout(format!("timed out after {secs}s"))
            },
            hard_bound,
        )
    }

    /// Validate a token against the persisted provider identity. Unlike the
    /// older compatibility method, this never rediscovers the user via `/Users`.
    pub fn authenticate_service_setup_bounded(
        &self,
        token: String,
        setup: &mbv_config::EmbySetup,
        hard_bound: std::time::Duration,
    ) -> Result<EmbyClient, crate::EmbyFailure> {
        let mut clone = self.clone();
        clone.config.server_url.clone_from(&setup.server_url);
        clone.user_id.clone_from(&setup.user_id);
        clone.token = token;
        mbv_net::bounded::run_with_hard_bound(
            move || {
                let mut resp = clone
                    .get(&format!(
                        "/Users/{}",
                        mbv_net::encode_path_segment(&clone.user_id)
                    ))
                    .call()
                    .map_err(|e| {
                        Self::service_failure("service credential validation failed", &e)
                    })?;
                // The account's display name rides the validating call, so a
                // setup saved without one still shows its name.
                if let Ok(user) = resp.body_mut().read_json::<Value>()
                    && let Some(name) = user["Name"].as_str().filter(|name| !name.is_empty())
                {
                    clone.config.username = name.to_string();
                }
                Ok(clone)
            },
            hard_bound,
        )
    }

    /// Exchange transient setup credentials for an Emby Service credential.
    /// This deliberately has no persistence side effect: callers decide when
    /// the validated token is safe to commit.
    pub fn exchange_credentials_bounded(
        &self,
        server_url: &str,
        username: &str,
        password: &str,
        hard_bound: std::time::Duration,
    ) -> Result<EmbyCredentialExchange, crate::EmbyError> {
        let mut client = self.clone();
        client.config.server_url = server_url.trim().trim_end_matches('/').to_string();
        let username = username.trim().to_string();
        let password = password.to_string();
        if client.config.server_url.is_empty() || username.is_empty() || password.is_empty() {
            return Err(crate::EmbyError::auth(
                "server URL, username, and password are required",
            ));
        }
        mbv_net::bounded::run_with_hard_bound_or_error(
            move || {
                let resp: Value = client
                    .agent
                    .post(&client.url("/Users/AuthenticateByName"))
                    .header("Authorization", &client.unauthenticated_header())
                    .send_json(serde_json::json!({"Username": username, "Pw": password}))
                    .map_err(|e| crate::EmbyError::auth_context("Emby authentication failed", e))?
                    .body_mut()
                    .read_json()
                    .map_err(|e| {
                        crate::EmbyError::auth_context(
                            "Emby authentication response parse failed",
                            e,
                        )
                    })?;
                let token = resp["AccessToken"]
                    .as_str()
                    .map(str::trim)
                    .filter(|token| !token.is_empty())
                    .ok_or_else(|| {
                        crate::EmbyError::auth("Emby authentication returned an empty token")
                    })?;
                let user_id = resp["User"]["Id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| {
                        crate::EmbyError::auth("Emby authentication returned an empty user ID")
                    })?;
                // The server's own display name for the account, which the
                // Client reads at connect time and holds in memory for the
                // session. The typed username stands in when the response
                // names none.
                let username = resp["User"]["Name"]
                    .as_str()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map_or_else(|| username.clone(), str::to_owned);
                Ok(EmbyCredentialExchange {
                    server_url: client.config.server_url,
                    user_id: user_id.to_string(),
                    username,
                    token: token.to_string(),
                })
            },
            {
                let secs = hard_bound.as_secs();
                move || crate::EmbyError::bounded_timeout(format!("timed out after {secs}s"))
            },
            hard_bound,
        )
    }

    pub fn apply_credential_exchange(&mut self, exchange: &EmbyCredentialExchange) {
        self.config.server_url.clone_from(&exchange.server_url);
        self.config.username.clear();
        self.config.password.clear();
        self.config.api_key.clear();
        self.user_id.clone_from(&exchange.user_id);
        self.token.clone_from(&exchange.token);
    }

    /// Load the minimum Home/library data required by the existing TUI after
    /// Service authentication. This runs as one bounded operation so no
    /// Emby request is made from the event loop.
    pub fn load_startup_data_bounded(
        &self,
        hard_bound: std::time::Duration,
    ) -> Result<crate::EmbyBootstrap, crate::EmbyFailure> {
        let client = self.clone();
        mbv_net::bounded::run_with_hard_bound(
            move || {
                let continue_items = client.get_continue_watching(10).unwrap_or_default();
                let views = client.get_views_classified()?;
                Ok(crate::EmbyBootstrap {
                    continue_items,
                    views,
                })
            },
            hard_bound,
        )
    }

    /// Fetch the current user's subtitle and audio language preferences from Emby.
    pub fn get_user_subtitle_prefs(
        &self,
    ) -> Result<mbv_ctrl::player::SubtitlePrefs, crate::EmbyError> {
        let resp: serde_json::Value = self.get("/Users/Me").call()?.body_mut().read_json()?;
        let cfg = &resp["Configuration"];
        let mode = cfg["SubtitleMode"]
            .as_str()
            .unwrap_or("Default")
            .to_string();
        let subtitle_lang = cfg["SubtitleLanguagePreference"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let audio_lang = cfg["AudioLanguagePreference"]
            .as_str()
            .unwrap_or("")
            .to_string();
        Ok(mbv_ctrl::player::SubtitlePrefs {
            mode,
            subtitle_lang,
            audio_lang,
        })
    }

    // ── Browse / fetch ───────────────────────────────────────────────────────
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbyCredentialExchange {
    pub server_url: String,
    pub user_id: String,
    /// The server's own display name for the account, which the Client reads
    /// at connect time and holds in memory for the session.
    pub username: String,
    pub token: String,
}

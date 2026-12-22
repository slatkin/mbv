//! The F2 "Library routes" picker's shared effects (add-gui-settings-screen
//! design D7): the library/session fetches, route persistence, and
//! post-save refresh that both Clients run, moved out of the TUI shell. The
//! TUI `LibraryRoutesComponent` keeps its stages and cursor; these methods
//! return the stage content the caller assigns.
//!
//! The same Settings save shape carries a library's icon choice
//! (`add-miniview-navigation-rail` design D6): the override is one
//! `[library_icons]` entry per stable Service library, saved through
//! `mbv_config::save_library_icons_at`, which owns the table beside the routes'
//! `ConfigSection` save.

use super::super::App;
use super::notify::ToastSeverity;

/// One candidate library row: (lowercased name, display name, assigned
/// direct-connect endpoint, if any).
type LibraryRouteRow = (String, String, Option<String>);

/// One candidate device row: (device name, direct-connect endpoint as the
/// wire form, or `None` when it is not currently routable).
type DeviceRouteRow = (String, Option<String>);

/// The library rows the F2 picker lists: every view but the playlists view,
/// each with the route assigned to its lowercased name.
fn route_rows(
    views: &[mbv_emby_model::EmbyItem],
    routes: &std::collections::BTreeMap<String, String>,
) -> Vec<LibraryRouteRow> {
    views
        .iter()
        .filter(|v| v.collection_type != "playlists")
        .map(|v| {
            let lower = v.name.to_lowercase();
            let assigned = routes.get(&lower).cloned();
            (lower, v.name.clone(), assigned)
        })
        .collect()
}

impl App {
    /// Fetch the Emby library views and each one's assigned route
    /// (add-gui-settings-screen design D7): the body of the TUI shell's
    /// `open_library_routes` without the component calls. Returns `None`
    /// when there is no Emby client or the fetch failed (the failure toasts
    /// here).
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub fn route_libraries(&mut self) -> Option<Vec<LibraryRouteRow>> {
        tracing::info!(
            name: "library_route.picker.opened",
            target: "library_route",
            "F2 route picker opened"
        );
        let client = self.emby_client()?;
        let client = client.lock().unwrap();
        let all = match client.get_views() {
            Ok(all) => {
                tracing::info!(name: "library_route.library_fetch.succeeded", target: "library_route", count = all.len(), "F2 library fetch succeeded");
                all
            }
            Err(e) => {
                tracing::warn!(name: "library_route.library_fetch.failed", target: "library_route", { error = %e }, "F2 library fetch failed");
                drop(client);
                self.flash(
                    format!("⚠ Library routes couldn't load libraries ({e})"),
                    ToastSeverity::Error,
                );
                return None;
            }
        };
        let items = route_rows(&all, &self.config.lock().unwrap().library_routes);
        drop(client);
        Some(items)
    }

    /// Fetch the candidate output devices for `library_lower`
    /// (add-gui-settings-screen design D7): the body of the TUI shell's
    /// `enter_device_stage` without the component calls. Returns the
    /// `(device name, direct-connect endpoint)` candidates plus the cursor
    /// seed that points at the library's current route. Returns `None` when
    /// the session fetch failed (the failure toasts here) or there is no
    /// Emby client.
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub fn route_devices(&mut self, library_lower: &str) -> Option<(Vec<DeviceRouteRow>, usize)> {
        let sessions = match self.fetch_sessions_blocking() {
            Ok(sessions) => {
                tracing::info!(name: "library_route.session_fetch.succeeded", target: "library_route", count = sessions.len(), "F2 session fetch succeeded");
                sessions
            }
            Err(e) => {
                tracing::warn!(name: "library_route.session_fetch.failed", target: "library_route", { library = %library_lower, error = %e }, "F2 session fetch failed");
                self.flash(
                    format!("⚠ Library routes couldn't load devices ({e})"),
                    ToastSeverity::Error,
                );
                return None;
            }
        };
        let client = self.emby_client()?;
        let local_device_name = client.lock().unwrap().device_name.clone();
        let mut devices: Vec<(String, Option<mbv_remote_player::DaemonEndpoint>)> = sessions
            .iter()
            .filter(|s| s.client.eq_ignore_ascii_case("mbv"))
            .filter(|s| !s.device_name.eq_ignore_ascii_case(&local_device_name))
            .map(|s| {
                let endpoint = self.session_direct_endpoint(s);
                if let Some(endpoint) = &endpoint {
                    tracing::info!(name: "library_route.endpoint.eligible", target: "library_route", device = %s.device_name, endpoint = %endpoint, "F2 endpoint eligible");
                } else {
                    tracing::info!(name: "library_route.endpoint.rejected", target: "library_route", device = %s.device_name, reason = "no resolvable direct-connect endpoint", "F2 endpoint rejected");
                }
                (s.device_name.clone(), endpoint)
            })
            .collect();
        devices.sort_by(|a, b| a.0.cmp(&b.0));
        devices.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
        tracing::info!(name: "library_route.candidates.counted", target: "library_route", count = devices.len(), library = %library_lower, "F2 candidate count");

        let current_endpoint = self
            .config
            .lock()
            .unwrap()
            .library_routes
            .get(library_lower)
            .and_then(|raw| mbv_remote_player::DaemonEndpoint::parse(raw).ok());
        let cursor = current_endpoint
            .and_then(|current| {
                devices
                    .iter()
                    .position(|(_, ep)| ep.as_ref() == Some(&current))
            })
            .map_or(0, |idx| idx + 1);
        Some((
            devices
                .into_iter()
                .map(|(name, endpoint)| (name, endpoint.map(|endpoint| endpoint.to_string())))
                .collect(),
            cursor,
        ))
    }

    /// Write the chosen route for `library_lower` and refresh the library
    /// list (add-gui-settings-screen design D7): the body of the TUI
    /// shell's `commit_device_selection` without the component calls. The
    /// choice is the picked device row, where `None` (the list's automatic
    /// entry) removes the override; the refusal for a device with no
    /// resolvable endpoint stays here. On success returns the refreshed
    /// library rows plus the restored cursor for the picked library.
    pub fn assign_library_route(
        &mut self,
        library_lower: &str,
        device: Option<&DeviceRouteRow>,
    ) -> Option<(Vec<LibraryRouteRow>, usize)> {
        if let Some((name, None)) = device {
            self.flash(
                format!("{name} is not currently routable (no resolvable direct-connect endpoint)"),
                ToastSeverity::Neutral,
            );
            return None;
        }
        if !self.persist_library_route(library_lower, device) {
            return None;
        }
        self.refresh_library_rows(library_lower)
    }

    /// Writes the selected device route into config, or removes the
    /// override when the automatic (index 0) entry is chosen. A failed
    /// config save flashes a toast and ends the route change with
    /// `false`; the override itself stays written.
    fn persist_library_route(
        &mut self,
        library_lower: &str,
        device: Option<&DeviceRouteRow>,
    ) -> bool {
        self.write_library_route_override(library_lower, device);
        let config = std::sync::Arc::clone(&self.config);
        let cfg = config.lock().unwrap();
        self.library_routes = cfg.library_routes.clone();
        tracing::info!(name: "library_route.route_table.synchronized", target: "library_route", count = self.library_routes.len(), "runtime route table synchronized");
        self.save_library_routes(&cfg)
    }

    /// Writes the selected device route into config, or removes the
    /// override when the automatic (index 0) entry is chosen.
    fn write_library_route_override(
        &mut self,
        library_lower: &str,
        device: Option<&DeviceRouteRow>,
    ) {
        let mut c = self.config.lock().unwrap();
        if let Some((_, Some(endpoint))) = device {
            c.library_routes
                .insert(library_lower.to_string(), endpoint.clone());
            tracing::info!(name: "library_route.endpoint.persisted", target: "library_route", library = %library_lower, endpoint = %endpoint, "F2 endpoint persisted");
        } else {
            c.library_routes.remove(library_lower);
            tracing::info!(name: "library_route.route.removed", target: "library_route", library = %library_lower, "F2 route removed");
        }
    }

    /// A failed config save flashes a toast and ends the route change
    /// with `false`; the override itself stays written.
    fn save_library_routes(&mut self, cfg: &mbv_config::Config) -> bool {
        match crate::app::config::save_config_section(cfg, mbv_config::ConfigSection::LibraryRoutes)
        {
            Ok(()) => {
                tracing::info!(name: "library_route.config_save.succeeded", target: "library_route", "config save succeeded");
                true
            }
            Err(e) => {
                tracing::warn!(name: "library_route.config_save.failed", target: "library_route", { error = %e }, "config save failed");
                self.flash(
                    format!("⚠ Library route changed but config save failed ({e})"),
                    ToastSeverity::Error,
                );
                false
            }
        }
    }

    /// Re-reads the Emby views through the saved client and returns the
    /// library rows with the cursor restored to `library_lower`. A
    /// failed refresh flashes a toast and yields `None`.
    fn refresh_library_rows(
        &mut self,
        library_lower: &str,
    ) -> Option<(Vec<LibraryRouteRow>, usize)> {
        let client = self.emby_client()?;
        let refresh_result = { client.lock().unwrap().get_views() };
        let all = match refresh_result {
            Ok(all) => all,
            Err(e) => {
                tracing::warn!(name: "library_route.library_refresh.failed", target: "library_route", { error = %e }, "F2 post-save library refresh failed");
                self.flash(
                    format!("⚠ Library route saved but couldn't refresh libraries ({e})"),
                    ToastSeverity::Error,
                );
                return None;
            }
        };
        let items = route_rows(&all, &self.library_routes);
        let restored_cursor = items
            .iter()
            .position(|(lower, _, _)| lower == library_lower)
            .unwrap_or(0);
        Some((items, restored_cursor))
    }

    /// Set `library_key`'s icon override to `icon_key`, or clear the entry
    /// when `icon_key` is `None`, and save the `[library_icons]` table
    /// (`add-miniview-navigation-rail` design D6). The key is the stable
    /// Service library identity the session mints, and the icon is saved as
    /// text, so a key this build does not know stays saved and paints as the
    /// automatic icon.
    ///
    /// The choice is a Settings value, so it follows the Settings save path:
    /// it survives a restart and Reset UI State does not touch it. Returns
    /// whether the save succeeded; the override itself stays written either
    /// way, and a failed save flashes a toast here as the route's save does.
    /// A projection reads the table on its next build, so the caller's mark is
    /// what repaints the rail, the tabs, and the Settings card.
    ///
    /// # Panics
    ///
    /// Panics when the config lock is poisoned.
    pub fn set_library_icon(&mut self, library_key: &str, icon_key: Option<&str>) -> bool {
        let icons = {
            let mut cfg = self.config.lock().unwrap();
            if let Some(icon) = icon_key {
                cfg.library_icons
                    .insert(library_key.to_string(), icon.to_string());
            } else {
                cfg.library_icons.remove(library_key);
            }
            cfg.library_icons.clone()
        };
        tracing::info!(name: "library_icon.choice.saved", target: "library_icon", library = %library_key, icon = ?icon_key, "library icon choice saved");
        match mbv_config::save_library_icons_at(&mbv_config::config_path(), &icons) {
            Ok(()) => {
                tracing::info!(name: "library_icon.config_save.succeeded", target: "library_icon", "library icon config save succeeded");
                true
            }
            Err(e) => {
                tracing::warn!(name: "library_icon.config_save.failed", target: "library_icon", { error = %e }, "library icon config save failed");
                self.flash(
                    format!("⚠ Library icon changed but config save failed ({e})"),
                    ToastSeverity::Error,
                );
                false
            }
        }
    }
}

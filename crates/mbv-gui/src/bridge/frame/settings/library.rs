//! The Library section's content (`add-gui-settings-screen` design D9): its F2
//! choice rows, the routable libraries with their assigned devices, the
//! selected library, that library's candidate devices, and the presented
//! libraries with their icons (`add-miniview-navigation-rail` design D6). The
//! routes live inline in this section, so the `LibraryRoutes` F2 row is absent
//! from the rows (design D9).

use crate::gui_core::GuiLibraryIcon;

/// One routable library (design D9): `library` is the lowercased name the
/// saved route table is keyed by — the `routeDevices` and `assignRoute`
/// commands' identity — and `endpoint` the assigned device route, `null` while
/// the library uses the automatic route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSettingsRoute {
    pub library: String,
    /// The library's display name, as the TUI paints it.
    pub name: String,
    pub endpoint: Option<String>,
}

impl From<&crate::gui_core::GuiSettingsRouteProjection> for GuiSettingsRoute {
    fn from(row: &crate::gui_core::GuiSettingsRouteProjection) -> Self {
        Self {
            library: row.library.clone(),
            name: row.name.clone(),
            endpoint: row.endpoint.clone(),
        }
    }
}

/// One candidate device of the selected library (design D9): `name` is the
/// device the `assignRoute` command names, and `endpoint` the direct-connect
/// endpoint that command saves, `null` when the device is not currently
/// routable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSettingsRouteDevice {
    pub name: String,
    pub endpoint: Option<String>,
}

impl From<&crate::gui_core::GuiSettingsRouteDeviceProjection> for GuiSettingsRouteDevice {
    fn from(device: &crate::gui_core::GuiSettingsRouteDeviceProjection) -> Self {
        Self {
            name: device.name.clone(),
            endpoint: device.endpoint.clone(),
        }
    }
}

/// One library the Library section lists with its icon (`add-miniview-navigation-rail`
/// design D6): `library` is the `<service>:<library id>` key the
/// `setLibraryIcon` command names, `label` the library's name as its tab paints
/// it, `icon` the icon it currently shows, and `saved` whether an override this
/// build knows is saved for it — `false` marks Automatic as its current choice.
///
/// The choices the card lists in place are Automatic, then the icons in
/// [`GuiLibraryIcon::ALL`] order: the type icons, the general icons, and the
/// Service marks. The core hands the window no second list of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSettingsLibraryIcon {
    pub library: String,
    pub label: String,
    pub icon: GuiLibraryIcon,
    pub saved: bool,
}

impl From<&crate::gui_core::GuiSettingsLibraryIconProjection> for GuiSettingsLibraryIcon {
    fn from(entry: &crate::gui_core::GuiSettingsLibraryIconProjection) -> Self {
        Self {
            library: entry.library.clone(),
            label: entry.label.clone(),
            icon: entry.icon,
            saved: entry.saved,
        }
    }
}

//! The window attributes the launch copy opens with (design D5 of
//! `replace-tauri-with-blitz`): the title, the Wayland app id, the minimum
//! surface size, and the pin state a re-dock or a saved pin decides. They are
//! pure, so the tests check them without a window.
//!
//! This is `This crate:` code, not the pinned `dioxus-native` source: the
//! launch copy in `super` reads them where the source built its attributes
//! inline.

use dioxus_native::winit::dpi::LogicalSize;
use dioxus_native::winit::platform::wayland::WindowAttributesWayland;
use dioxus_native::winit::window::WindowAttributes;

use crate::window::pin::host::PinAvailability;
use crate::window::pin::start::{PinStart, open_startup_pin};

/// The Wayland app id of the window (D5). It is the GUI's current id, so the
/// desktop entry still matches.
const APP_ID: &str = "io.github.slatkin.mbv-gui";

/// The minimum surface width, in logical pixels (D5). The window sets
/// `minWidth` 400, so a floating window cannot shrink below the width where
/// the compact strip lays out.
const MIN_SURFACE_WIDTH: f64 = 400.0;

/// The minimum surface height, in logical pixels (D5). The window sets
/// `minHeight` 200.
const MIN_SURFACE_HEIGHT: f64 = 200.0;

/// The attributes every window the launch copy opens carries: the title and
/// the Wayland app id.
fn base_attributes() -> WindowAttributes {
    // Transparent, so winit sets no opaque region on the surface (winit-wayland
    // `WindowState`): the compositor then blends the stage box the window
    // leaves transparent, and draws the video surface under it and sends it
    // frame callbacks instead of treating it as covered (add-gui-inline-video
    // design D10; live test). The rest of the window paints opaque.
    WindowAttributes::default()
        .with_title("mbv")
        .with_transparent(true)
        .with_platform_attributes(Box::new(
            WindowAttributesWayland::default().with_name(APP_ID, "mbv"),
        ))
}

/// The layout of the window the launch copy opens (D5): the title, the
/// minimum surface size the earlier window carried, and the Wayland app id.
/// Pure, so the attributes are checkable without a window.
fn window_attributes() -> WindowAttributes {
    with_minimum_size(base_attributes())
}

/// The attributes of a re-dock (`gui-pin-window` design D5, step 3). A pinned
/// window has no minimum surface size, so the 72 px rail fits, and its size is
/// the panel host's to set. An unpinned window has the minimum of
/// [`window_attributes`] and the logical size it had before the pin,
/// `restore_size`. With no remembered size (a window born pinned), it sets no
/// surface size and the compositor picks one. Pure, so the attributes are
/// checkable without a window.
pub(super) fn redock_attributes(
    pinned: bool,
    restore_size: Option<LogicalSize<f64>>,
) -> WindowAttributes {
    if pinned {
        base_attributes()
    } else {
        let attributes = with_minimum_size(base_attributes());
        match restore_size {
            Some(size) => attributes.with_surface_size(size),
            None => attributes,
        }
    }
}

/// The minimum surface size of a normal window (D5) on `attributes`.
fn with_minimum_size(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_min_surface_size(LogicalSize::new(MIN_SURFACE_WIDTH, MIN_SURFACE_HEIGHT))
}

/// The attributes of the first window (`gui-pin-window` design D10), decided in
/// `can_create_surfaces` before `View::init`. A saved pin that the panel host
/// accepts opens the window with no minimum surface size, because the host owns
/// its size. A refusal opens a normal window, and so does an unavailable host,
/// which logs a warning when a pin was saved. The helper sends no core command.
pub(super) fn startup_attributes(start: &PinStart, pin: &PinAvailability) -> WindowAttributes {
    let pinned = match pin {
        PinAvailability::Available(host) => open_startup_pin(start, &**host),
        PinAvailability::Unavailable => {
            if start.saved_pinned() {
                tracing::warn!(
                    target: "gui_pin",
                    "pinning is unavailable; the window opens unpinned"
                );
            }
            false
        }
    };
    if pinned {
        base_attributes()
    } else {
        window_attributes()
    }
}

//! The renderer's device, and the window-bound root contexts the tree and the
//! video route read.

use super::*;
use anyrender::RenderContext as _;
use dioxus_native::DeviceHandle;

/// Why a run asked for on a window that cannot host it fails
/// (`add-gui-inline-video` design D7): the Owner shows it as the run's error.
pub(super) const NO_VIDEO_ROUTE_REASON: &str = "the window has no video route to host the run";

/// Provides the window-bound root contexts: the shell provider, the renderer
/// and the winit window.
pub(super) fn provide_window_contexts(
    doc: &mut DioxusDocument,
    renderer: DioxusNativeWindowRenderer,
    winit_window: Arc<dyn dioxus_native::winit::window::Window>,
) {
    let shell_provider =
        Arc::<dyn blitz_traits::shell::ShellProvider>::clone(&doc.inner.borrow().shell_provider);
    doc.vdom
        .in_scope(ScopeId::ROOT, move || provide_context(shell_provider));
    doc.vdom
        .in_scope(ScopeId::ROOT, move || provide_context(renderer));
    doc.vdom
        .in_scope(ScopeId::ROOT, move || provide_context(winit_window));
}

/// The window's device, as its renderer carries it (`add-gui-inline-video`
/// design D10): the route asks this device's `Instance` and `Adapter` for the
/// alpha modes a surface on the window offers, which is the fact the renderer
/// decides its own surface's mode on. `None` while the renderer holds no device
/// (it is pending on a launch, and suspended on a window a re-dock replaced).
pub(super) fn device_handle(renderer: &DioxusNativeWindowRenderer) -> Option<DeviceHandle> {
    renderer
        .renderer_specific_context()?
        .downcast::<DeviceHandle>()
        .ok()
        .map(|device| *device)
}

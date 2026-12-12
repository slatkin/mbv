//! The renderer's device and backend, and the window-bound root contexts the
//! tree and the video route read from it.

use super::*;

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
/// design D9): the renderer's own context is the `DeviceHandle` the video
/// route's render context and frame texture are made on. `None` while the
/// renderer is suspended (a window a re-dock replaced) or on a backend that
/// hands out none.
pub(super) fn device_handle(renderer: &DioxusNativeWindowRenderer) -> Option<DeviceHandle> {
    renderer
        .renderer_specific_context()?
        .downcast::<DeviceHandle>()
        .ok()
        .map(|device| *device)
}

/// Whether the window renders on wgpu's GL backend (`add-gui-inline-video`
/// design D10): the route's frames arrive as GL textures, so the route is
/// offered only when the adapter's backend is GL. A user's `WGPU_BACKEND`
/// override to another backend leaves the setting with no effect and the video
/// in mpv's own window.
pub(super) fn renders_on_gl(renderer: &DioxusNativeWindowRenderer) -> bool {
    device_handle(renderer)
        .is_some_and(|device| device.adapter.get_info().backend == wgpu::Backend::Gl)
}

//! The window-bound root contexts the tree and the video route read.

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

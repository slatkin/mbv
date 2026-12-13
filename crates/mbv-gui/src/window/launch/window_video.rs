//! The video route on the window's side: the events it sends and receives (the
//! frame wake that asks for a draw, and the request that starts a run's route),
//! and the shell's work for them — the offer to the Owner, a run's start and
//! stop, and each frame's draw.

use super::*;

/// The embedder event libmpv's update callback sends (`add-gui-inline-video`
/// design D9): the run's core has a frame the window can draw. The callback runs
/// on mpv's render thread, so it sends this event and nothing else, and
/// [`MbvApplication::render_video_frame`] draws the frame on the main thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFrameEvent;

impl VideoFrameEvent {
    /// The frame wake the route installs on its render context (design D9).
    #[must_use]
    pub fn wake(proxy: &BlitzShellProxy) -> FrameWake {
        let proxy = proxy.clone();
        Arc::new(move || proxy.send_event(BlitzShellEvent::embedder_event(Self)))
    }
}

/// The embedder event the root's drain sends the shell when the Owner asks the
/// window to host a video run's mpv core (`add-gui-inline-video` design D7). The
/// route starts on the main thread, because the window's device and display are
/// its own and the core and the render context are made there (D9).
#[derive(Debug)]
pub struct StartVideoRoute(pub WindowVideoCoreRequest);

/// The embedder event the daemon-lost edge sends the shell to stop the video
/// route and return the stage to the still (`add-gui-inline-video` design D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopVideoRouteEvent;

impl MbvApplication {
    /// Render the frame the core announced (`add-gui-inline-video` design D9).
    ///
    /// The route sits in the root scope, which a re-dock keeps, and the window's
    /// device comes from its renderer's own context. The route renders the frame
    /// into its texture — the mpv calls, the adapter-context lock and the bind of
    /// framebuffer 0 are its own — and answers `true` only when a stage widget
    /// shows that texture, so an unmounted stage costs the window no frame.
    pub(super) fn render_video_frame(&mut self) {
        let Some(window_id) = self.current_window else {
            return;
        };
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        // `None` while the renderer is suspended, which a re-dock's old window
        // is: the frame arrives again once the new one resumes.
        let Some(device) = device_handle(&view.renderer) else {
            return;
        };
        let vdom = &mut view.downcast_doc_mut::<DioxusDocument>().vdom;
        // Both root-scope values (design D8, D11): the route that hosts the run
        // and the signal the stage's fact is written through.
        let facts = vdom.in_scope(ScopeId::ROOT, || {
            Some((
                try_consume_context::<VideoRoute>()?,
                try_consume_context::<VideoStage>()?,
            ))
        });
        let Some((route, stage)) = facts else {
            return;
        };
        // The worker's reports are this event's to drain (design D8, D11): a new
        // display size, or the run's end, changes the stage's fact, and the
        // write is what swaps the still for the frame and the frame for the
        // still.
        if route.poll() {
            stage.set(vdom, route.aspect());
        }
        if route.frame(&device) {
            view.request_redraw();
        }
    }

    /// Tell the Owner once whether the window can host the video route (design
    /// D8, D10). The window hosts a video run's mpv core only on wgpu's GL
    /// backend; a user override to another backend keeps the video in mpv's own
    /// window. The renderer's device is made during its first frame, so the
    /// offer is made at the first frame that finds one, and only once.
    pub(super) fn offer_video_route_when_ready(&mut self, window_id: WindowId) {
        if self.video_route_offer.is_some() {
            return;
        }
        let Some(view) = self.inner.windows.get(&window_id) else {
            return;
        };
        if device_handle(&view.renderer).is_none() {
            return;
        }
        let on_gl = renders_on_gl(&view.renderer);
        self.video_route_offer = Some(on_gl);
        self.core.video_route_available(on_gl);
    }

    /// The window goes away (`add-gui-inline-video` design D8): the route offer
    /// is withdrawn, so the Owner releases the route before this process ends
    /// and the next video run plays in an `mpv` child again.
    pub(super) fn withdraw_video_route(&mut self) {
        self.core.video_route_available(false);
    }

    /// The daemon-lost edge (`add-gui-inline-video` design D7): the Owner link
    /// is gone, so the route stops and the stage returns to the still.
    pub(super) fn stop_video_route_on_daemon_lost(&mut self) {
        let Some(window_id) = self.current_window else {
            return;
        };
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        let vdom = &mut view.downcast_doc_mut::<DioxusDocument>().vdom;
        let facts = vdom.in_scope(ScopeId::ROOT, || {
            Some((
                try_consume_context::<VideoRoute>()?,
                try_consume_context::<VideoStage>()?,
            ))
        });
        let Some((route, stage)) = facts else {
            return;
        };
        route.stop();
        stage.set(vdom, None);
    }

    /// Host the run the Owner asked this window for (`add-gui-inline-video`
    /// design D7).
    ///
    /// The route sits in the root scope, and the window's device and display are
    /// its renderer's and its winit window's own. The frame wake is the window's
    /// frame event, so the core's update callback redraws the stage without a
    /// poll, and the answer names the request's run and crosses back on
    /// `CoreLink`. A window with no renderer, no display, or no route answers
    /// `failed` with the reason, so the Owner fails the run instead of waiting.
    pub(super) fn start_video_route(&mut self, request: &WindowVideoCoreRequest) {
        let route = self.route_parts();
        let (device, display, route) = match route {
            Ok(parts) => parts,
            Err(missing) => {
                tracing::warn!(
                    target: "gui_video",
                    run = request.run,
                    missing,
                    "the window holds no route; the run fails"
                );
                self.reset_video_stage();
                self.core
                    .reply_window_video_core(request.run, Err(NO_VIDEO_ROUTE_REASON.to_owned()));
                return;
            }
        };
        let core = self.core.clone();
        let wake = VideoFrameEvent::wake(&self.inner.proxy);
        let reply = move |run: u64, result: Result<(), String>| {
            core.reply_window_video_core(run, result);
        };
        route.start(request, &device, display, wake, &reply);
        // The route ended the run it hosted, and a start that failed hosts none:
        // either way there is no video, so the stage's fact goes back to the
        // still. Left alone it keeps the previous run's aspect, and the panel
        // paints an empty video box until some later write (`add-gui-inline-video`
        // design D11; PR 1134 review finding 5).
        self.reset_video_stage();
    }

    /// What a run needs from the current window: its device, its display, and
    /// the route in the root scope. `Err` names the first one it lacks.
    fn route_parts(
        &mut self,
    ) -> Result<(DeviceHandle, RawDisplayHandle, VideoRoute), &'static str> {
        let window_id = self.current_window.ok_or("no current window")?;
        let view = self
            .inner
            .windows
            .get_mut(&window_id)
            .ok_or("current window is not open")?;
        let device = device_handle(&view.renderer).ok_or("the renderer has no device")?;
        let display = view
            .window
            .display_handle()
            .ok()
            .ok_or("the window has no display handle")?
            .as_raw();
        let route = view
            .downcast_doc_mut::<DioxusDocument>()
            .vdom
            .in_scope(ScopeId::ROOT, try_consume_context::<VideoRoute>)
            .ok_or("the root scope holds no VideoRoute")?;
        Ok((device, display, route))
    }

    /// The stage's video fact goes back to the still (`add-gui-inline-video`
    /// design D11): the route holds no video, so the panel paints no video box
    /// until the run's worker reports a display size.
    fn reset_video_stage(&mut self) {
        let Some(window_id) = self.current_window else {
            return;
        };
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        let vdom = &mut view.downcast_doc_mut::<DioxusDocument>().vdom;
        let stage = vdom.in_scope(ScopeId::ROOT, try_consume_context::<VideoStage>);
        if let Some(stage) = stage {
            stage.set(vdom, None);
        }
    }
}

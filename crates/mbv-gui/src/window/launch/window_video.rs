//! The video route on the window's side: the events it receives (the request
//! that starts a run's route, and the one that stops it), and the shell's work
//! for them — the offer to the Owner, a run's start and stop.

use super::*;
use crate::window::video_route::support;

/// The embedder event the root's drain sends the shell when the Owner asks the
/// window to host a video run's mpv core (`add-gui-inline-video` design D7). The
/// route starts on the main thread, because the route's surface and render
/// thread are the window's own (D9).
#[derive(Debug)]
pub struct StartVideoRoute(pub WindowVideoCoreRequest);

/// The embedder event the daemon-lost edge sends the shell to stop the video
/// route and return the stage to the still (`add-gui-inline-video` design D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopVideoRouteEvent;

impl MbvApplication {
    /// Offer the Owner the window's video route, once per launch (design D8,
    /// D10). The facts the offer rests on are read here and logged with the
    /// outcome, so a launch says why the route is on or off. The route shows no
    /// video until mpv's own surface and render thread exist (design D9, tasks
    /// 14.3 to 14.5), so the offer still says no.
    pub(super) fn offer_video_route_when_ready(&mut self) {
        if self.video_route_offer.is_some() {
            return;
        }
        let Some(window) = self
            .current_window
            .and_then(|window_id| self.inner.windows.get(&window_id))
            .map(|view| Arc::clone(&view.window))
        else {
            return;
        };
        // The renderer is made with `CompositeAlphaMode::Transparent`, which
        // `anyrender_vello_gpu` 0.12.1 maps to wgpu's `PreMultiplied` off
        // Apple. The mode the surface ended up with is not readable in this
        // stack (task 14.2), so the window states the mode it asked for.
        let facts = support::facts(&*window, true);
        let offer = support::support(facts);
        self.video_route_offer = Some(false);
        tracing::info!(
            target: "gui_video",
            globals = ?facts.globals,
            pre_multiplied = facts.pre_multiplied,
            offer = ?offer,
            "the window's video route support"
        );
        // Task 14.5 offers `offer == support::Support::Offered` here.
        self.core.video_route_available(false);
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
    /// The route sits in the root scope. A window that hosts no run answers
    /// `failed` with the reason, so the Owner fails the run instead of waiting
    /// for a picture that never comes.
    pub(super) fn start_video_route(&mut self, request: &WindowVideoCoreRequest) {
        let route = match self.route_parts() {
            Ok(route) => route,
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
        let reply = move |run: u64, result: Result<(), String>| {
            core.reply_window_video_core(run, result);
        };
        route.start(request, &reply);
        // The route ended the run it hosted, and a start that failed hosts none:
        // either way there is no video, so the stage's fact goes back to the
        // still. Left alone it keeps the previous run's aspect, and the panel
        // paints an empty video box until some later write (`add-gui-inline-video`
        // design D11; PR 1134 review finding 5).
        self.reset_video_stage();
    }

    /// What a run needs from the current window: an offer that said the window
    /// can host it, and the route in the root scope. `Err` names the first one
    /// it lacks.
    fn route_parts(&mut self) -> Result<VideoRoute, &'static str> {
        if self.video_route_offer != Some(true) {
            return Err("the window offered no video route");
        }
        let window_id = self.current_window.ok_or("no current window")?;
        let view = self
            .inner
            .windows
            .get_mut(&window_id)
            .ok_or("current window is not open")?;
        view.downcast_doc_mut::<DioxusDocument>()
            .vdom
            .in_scope(ScopeId::ROOT, try_consume_context::<VideoRoute>)
            .ok_or("the root scope holds no VideoRoute")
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

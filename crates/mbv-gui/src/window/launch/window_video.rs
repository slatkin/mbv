//! The video-route events the window sends and receives: the frame wake that
//! asks for a draw, and the request that starts a run's route.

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

//! The stage's video frame (`add-gui-inline-video` design D11): the widget the
//! media box paints in place of the still while the route's core has video.
//!
//! The widget is one `blitz_dom::Widget` on the media box's `object` element.
//! It owns no frame of its own: the route draws the core's frames into a GL
//! texture and wraps it as a `wgpu::Texture` (design D9), so the widget
//! registers that texture with the window's renderer and fills its box with
//! the registered resource. A new handle — a changed target size, or a re-dock's
//! new device — replaces the registration, so the box samples the frame the
//! route is drawing into right now.
//!
//! The route keeps the run, not the widget (design D2): `destroy_surfaces`
//! drops the registration and nothing else, and a stage that unmounts only
//! clears the route's mounted flag, so the core plays on and its frames keep
//! their pace (design D9).
//!
//! The mounted flag is the widget's paint and its drop (design D11): this
//! Blitz revision calls neither `Widget::connected` nor `Widget::disconnected`
//! (`blitz-dom` 0.3.0-beta.6 has no caller), so a widget that reported only
//! through those two hooks was never mounted — the route kept rendering at the
//! hidden extent and asked the window for no frame. A box that paints is
//! mounted, and the removal that unmounts it drops the widget.
//!
//! Redraws are the route's own (design D9): libmpv's update callback sends the
//! window's frame event, and the window paints the frame after rendering it.
//! The widget never asks for a redraw of its own.

use anyrender::recording::Scene;
use anyrender::{AntiAliasing, Paint, PaintScene as _, RenderContext, ResourceId};
use blitz_dom::node::ComputedStyles;
use blitz_dom::{IntrinsicSizes, Widget};
use blitz_traits::events::{MouseEventButton, UiEvent};
use dioxus_native::CustomWidgetAttr;
use kurbo::{Affine, Rect};
use peniko::{Fill, ImageBrush, ImageSampler};

use crate::window::video_route::{Pointer, VideoRoute};

/// The stage's video frame as the media box's content (design D11): the
/// element carries the widget as its `data`, which makes the box the widget's
/// own — a replaced element sized by [`VideoWidget::intrinsic_sizes`].
#[must_use]
pub(super) fn video_frame(route: VideoRoute) -> CustomWidgetAttr {
    CustomWidgetAttr::new(VideoWidget::new(route))
}

/// The media box's video widget (design D11): the route it reports to, the
/// frame texture it registered, and the device scale its pointer events convert
/// through.
struct VideoWidget {
    /// The window's route (design D8). The widget reports to it and never
    /// owns the run.
    route: VideoRoute,
    /// The frame texture this widget registered and the resource id the scene
    /// samples it by, while one is registered (design D9, D11).
    frame: Option<(wgpu::Texture, ResourceId)>,
    /// The device scale the box last painted at (design D11): a pointer's CSS
    /// pixels become the frame's pixels through it.
    scale: f64,
}

impl VideoWidget {
    /// A widget over `route` (design D11), registering nothing yet: a route
    /// with no frame has no texture to sample.
    fn new(route: VideoRoute) -> Self {
        Self {
            route,
            frame: None,
            scale: 1.0,
        }
    }

    /// The resource id of the route's current frame texture (design D9, D11).
    /// A texture the widget has not registered replaces the registration it
    /// holds: the box samples the frame the route draws into now.
    fn resource(&mut self, render_ctx: &mut dyn RenderContext) -> Option<ResourceId> {
        let texture = self.route.texture()?;
        match &self.frame {
            Some((registered, id)) if *registered == texture => return Some(*id),
            Some((_, stale)) => {
                let stale = *stale;
                self.frame = None;
                render_ctx.unregister_resource(stale);
            }
            None => {}
        }
        let id = render_ctx
            .try_register_custom_resource(Box::new(texture.clone()))
            .ok()?;
        self.frame = Some((texture, id));
        Some(id)
    }
}

impl Drop for VideoWidget {
    /// The stage unmounted (design D8, D11): the run plays on, at the hidden
    /// extent, and the window paints no frame for it.
    fn drop(&mut self) {
        self.route.set_mounted(false);
    }
}

impl Widget for VideoWidget {
    /// The renderer is live (design D9, D11): the frame the route already draws
    /// into is the one the box samples.
    fn can_create_surfaces(&mut self, render_ctx: &mut dyn RenderContext) {
        let _ = self.resource(render_ctx);
    }

    /// The renderer is going away (design D2, D11): the registration belongs to
    /// it, so it goes with it. The run outlives the renderer and is never
    /// stopped from here.
    fn destroy_surfaces(&mut self) {
        self.frame = None;
    }

    /// Redraws come from the route's frame event (design D9), never from the
    /// document's own loop.
    fn requires_redraw(&self) -> bool {
        false
    }

    /// The video's aspect ratio (design D11): the stage takes its height from
    /// the video as it does from artwork. A route with no video resolves no
    /// ratio, so the layout's fallback stands.
    fn intrinsic_sizes(&self) -> IntrinsicSizes {
        IntrinsicSizes {
            width: None,
            height: None,
            ratio: self.route.aspect(),
        }
    }

    /// The pointer, in the frame's pixel space (design D11): mpv's own OSD hit
    /// tests read the coordinates the widget forwards, so the box and the frame
    /// agree. Only the left button acts.
    fn handle_event(&mut self, event: &UiEvent) {
        let pointer = match event {
            UiEvent::PointerMove(pointer) => Pointer::Move {
                x: f64::from(pointer.coords.client_x) * self.scale,
                y: f64::from(pointer.coords.client_y) * self.scale,
            },
            UiEvent::PointerDown(pointer) if pointer.button == MouseEventButton::Main => {
                Pointer::LeftPress
            }
            UiEvent::PointerUp(pointer) if pointer.button == MouseEventButton::Main => {
                Pointer::LeftRelease
            }
            _ => return,
        };
        self.route.pointer(pointer);
    }

    /// The box's paint (design D9, D11): the size the box paints at is the
    /// frame's target size, and the registered texture fills it.
    ///
    /// The width and the height are the box's physical pixels, so the target
    /// needs no scale, and the texture is sampled 1:1. A route with no frame
    /// paints nothing; the box's own fill stands.
    fn paint(
        &mut self,
        render_ctx: &mut dyn RenderContext,
        _styles: &ComputedStyles,
        width: u32,
        height: u32,
        scale: f64,
    ) -> Scene {
        self.scale = scale;
        // A box that paints is a mounted stage (design D8, D11): the route
        // renders in full and asks the window for the frame.
        self.route.set_mounted(true);
        self.route.set_target(width, height);
        let mut scene = Scene::new();
        let Some(id) = self.resource(render_ctx) else {
            return scene;
        };
        let paint = Paint::Resource(ImageBrush {
            image: id,
            sampler: ImageSampler::default(),
        });
        let box_extent = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            &paint,
            None,
            &box_extent,
            AntiAliasing::Enabled,
        );
        scene
    }
}

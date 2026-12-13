//! The stage's video frame (`add-gui-inline-video` design D11): the widget the
//! media box paints in place of the still while the route's core has video.
//!
//! The widget is one `blitz_dom::Widget` on the media box's `object` element. It
//! paints no picture: the picture is the route's own Wayland surface under the
//! window (design D9), not a texture the window's renderer samples. While the
//! route shows the video, the box is the hole the picture shows through: its
//! paint clears the box — a layer composed with `DestOut` over an opaque fill of
//! the box — so the window is transparent there and the stage overlay painted
//! after it composes over the video. While the route shows no video, no picture
//! is under the box, so the paint fills it opaque black and takes nothing out.
//! What the widget still does is mark the stage mounted, and forward the
//! pointer to the route's worker so mpv's own OSD hit tests line up with the box.
//!
//! The route keeps the run, not the widget (design D2): a stage that unmounts
//! only clears the route's mounted flag, so the core plays on.
//!
//! The mounted flag is the widget's paint and its drop (design D11): this
//! Blitz revision calls neither `Widget::connected` nor `Widget::disconnected`
//! (`blitz-dom` 0.3.0-beta.6 has no caller), so a widget that reported only
//! through those two hooks was never mounted. A box that paints is mounted, and
//! the removal that unmounts it drops the widget.
//!
//! The widget never asks for a redraw of its own: the picture is not the
//! window's to paint. It needs none for its own output either, because Blitz
//! paints every widget on every redraw. `blitz_paint::paint_scene` runs each
//! widget's `paint` into a `Scene` map it builds for that paint and keeps no
//! scene between redraws, and the route takes its step before the shell's paint
//! in the same redraw, so the box always paints the fact of the step that redraw
//! took.

use anyrender::recording::Scene;
use anyrender::{AntiAliasing, PaintScene as _, RenderContext};
use blitz_dom::Widget;
use blitz_dom::node::ComputedStyles;
use blitz_traits::events::{MouseEventButton, UiEvent};
use dioxus_native::CustomWidgetAttr;
use kurbo::{Affine, Rect};
use peniko::{BlendMode, Color, Compose, Fill, Mix};

use crate::window::video_route::{Pointer, VideoRoute};

/// The stage's video frame as the media box's content (design D11): the
/// element carries the widget as its `data`, which makes the box the widget's
/// own. Blitz lays the `object` out as an ordinary block, so its height comes
/// from the CSS `aspect-ratio` `VideoFrame` sets, not from the widget.
#[must_use]
pub(super) fn video_frame(route: VideoRoute) -> CustomWidgetAttr {
    CustomWidgetAttr::new(VideoWidget::new(route))
}

/// The media box's video widget (design D11): the route it reports to, and the
/// device scale its pointer events convert through.
struct VideoWidget {
    /// The window's route (design D8). The widget reports to it and never
    /// owns the run.
    route: VideoRoute,
    /// The device scale the box last painted at (design D11): a pointer's CSS
    /// pixels become the video's pixels through it.
    scale: f64,
}

impl VideoWidget {
    /// A widget over `route` (design D11).
    fn new(route: VideoRoute) -> Self {
        Self { route, scale: 1.0 }
    }
}

impl Drop for VideoWidget {
    /// The stage unmounted (design D8, D11): the run plays on, and the picture
    /// is the route's to hide.
    fn drop(&mut self) {
        // TEMP-DIAG: remove after the 2026-12-13 resize live test
        tracing::warn!(target: "gui_video", "TEMP-DIAG stage widget dropped");
        self.route.set_mounted(false);
    }
}

impl Widget for VideoWidget {
    /// Redraws are the window's own, never the widget's.
    fn requires_redraw(&self) -> bool {
        false
    }

    /// The pointer, in the video's pixel space (design D11): mpv's own OSD hit
    /// tests read the coordinates the widget forwards, so the box and the
    /// picture agree. Only the left button acts.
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

    /// The box's paint (design D11): the box clears itself while the route shows
    /// the video, and shows opaque black otherwise.
    ///
    /// A layer composed with `DestOut` and an opaque fill of the box takes out
    /// what the window painted under the box, so the window's surface is
    /// transparent there and the video below shows through. `DestOut` keeps
    /// the destination times one minus the source's alpha, so outside the fill
    /// nothing changes; `Copy` would replace it with the layer's transparent
    /// source wherever the layer reaches, and `vello_gpu`'s layer reaches past the
    /// box, which cleared the window painted before the stage (live test); the stage's overlay layers, which
    /// the window paints after this one, compose over the video.
    ///
    /// A route that shows no video has nothing under the box — the surface is
    /// unmapped while the panel is cropped, while pinwin tweens its width, and
    /// while the stage is not mounted — so a hole there shows the desktop. That
    /// case fills the box opaque black, with no layer and nothing taken out.
    /// A box that paints is a mounted stage, which is the fact the paint reports.
    fn paint(
        &mut self,
        _render_ctx: &mut dyn RenderContext,
        _styles: &ComputedStyles,
        width: u32,
        height: u32,
        scale: f64,
    ) -> Scene {
        self.scale = scale;
        self.route.set_mounted(true);
        let box_ = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let mut scene = Scene::new();
        if self.route.video_shown() {
            scene.push_layer(
                Fill::NonZero,
                BlendMode::new(Mix::Normal, Compose::DestOut),
                1.0,
                Affine::IDENTITY,
                &box_,
                None,
                None,
            );
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::BLACK,
                None,
                &box_,
                AntiAliasing::Disabled,
            );
            scene.pop_layer();
        } else {
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::BLACK,
                None,
                &box_,
                AntiAliasing::Disabled,
            );
        }
        scene
    }
}

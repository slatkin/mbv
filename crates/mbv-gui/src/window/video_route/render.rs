//! The route's GL render path (`add-gui-inline-video` design D9): mpv's render
//! context on the window's own GL context, the framebuffer and texture it draws
//! into, and the `wgpu::Texture` that wraps that texture for the stage widget.
//!
//! The render context names `MPV_RENDER_API_TYPE_OPENGL`, resolves GL functions
//! through the EGL instance of the wgpu adapter's own GL context, and names the
//! window's Wayland display so hardware decode interoperates. Only the main
//! thread touches what this module holds, and it holds it under the adapter
//! context's lock, which is what makes the GL context current (design D9).

use std::ffi::c_void;
use std::mem;
use std::num::NonZeroU32;
use std::ptr;
use std::sync::Arc;

use dioxus_native::DeviceHandle;
use dioxus_native::winit::raw_window_handle::{RawDisplayHandle, WaylandDisplayHandle};
use glow::HasContext as _;
use libmpv2::Mpv;
use libmpv2::render::{
    OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType, mpv_render_update,
};
use wgpu::hal::gles;

use super::{FrameWake, RouteError};
use shared_state::SharedGlState;

mod shared_state;

/// The GL texture format mpv draws frames in and vello samples (design D9): the
/// render API writes 8-bit RGBA, and the window's target carries sRGB-encoded
/// bytes, so the wrapper stays an unorm format and adds no transfer.
const FRAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Whether mpv draws the frame flipped (design D9). mpv's unflipped render into
/// a framebuffer object already puts the picture's top row where vello samples
/// the top of the texture; a flipped render shows the picture upside down (PR
/// 1134 live test).
const FLIP_Y: bool = false;

/// The extent a frame renders at while no stage shows it (design D9), and the
/// window's stand-in for `MPV_RENDER_PARAM_SKIP_RENDERING`. That parameter is
/// valid for `mpv_render_context_render()` only, and libmpv2 7.0.1's
/// `RenderContext::render` builds its own parameter array (the framebuffer and
/// the flip) with no way to add one; `set_parameter` cannot carry a per-render
/// parameter, and the raw context it would take is private to that crate. A
/// skipped render is not an option either: mpv's video output waits for the
/// embedder's render, and not calling it makes mpv log that render is not
/// being called and drop frames. A two-pixel target keeps the one thing that
/// parameter buys — the video output consumes the frame and keeps its pace —
/// while the scalers cover two pixels, so the GPU does no work of consequence.
/// Two, not one, so a 4:2:0 chroma plane is still a whole pixel.
const HIDDEN_EXTENT: (i32, i32) = (2, 2);

/// The texture the hidden frame draws into: [`HIDDEN_EXTENT`]'s own two pixels,
/// so the hidden render fills its texture instead of drawing two pixels into a
/// corner of a stage-sized one.
fn hidden_size() -> FrameSize {
    FrameSize {
        width: HIDDEN_EXTENT.0.cast_unsigned(),
        height: HIDDEN_EXTENT.1.cast_unsigned(),
    }
}

/// The EGL instance of a wgpu adapter's GL context, as the raw pointer mpv's
/// init params carry. The adapter context outlives every render context the
/// route makes (it belongs to the device the route holds a handle of).
type ProcContext = *const gles::AdapterContext;

/// A box's size in the frame's physical pixels (design D9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrameSize {
    pub(super) width: u32,
    pub(super) height: u32,
}

/// The run's render context and the frame it draws (design D9).
pub(super) struct GlRender {
    /// The run's render context. Only the main thread touches it, and it is
    /// freed before the core ends (design D2, D9).
    context: Option<RenderContext<'static>>,
    /// The window device the context and the texture are made on. A re-dock can
    /// hand the route a new window with a new device (design D8, D9).
    device: DeviceHandle,
    /// The display the render context names, for hardware decode (design D9).
    display: RawDisplayHandle,
    /// The frame the core draws into, while it has a target size.
    target: Option<Target>,
    /// The window's frame event, installed on every context this makes.
    wake: FrameWake,
}

/// One frame's GL framebuffer, the GL texture it renders into, and the `wgpu`
/// texture that wraps it (design D9).
struct Target {
    framebuffer: glow::Framebuffer,
    texture: wgpu::Texture,
    size: FrameSize,
}

impl GlRender {
    /// Make the run's render context on the window's device (design D9). The
    /// caller answers the Owner `ready` only after this succeeds, so its first
    /// `loadfile` never finds a core with no render context.
    pub(super) fn create(
        core: &Mpv,
        device: &DeviceHandle,
        display: RawDisplayHandle,
        wake: FrameWake,
    ) -> Result<Self, RouteError> {
        let mut render = Self {
            context: None,
            device: device.clone(),
            display,
            target: None,
            wake,
        };
        render.make_context(core)?;
        Ok(render)
    }

    /// The texture the stage widget registers (design D9, D11), while a frame
    /// exists.
    pub(super) fn texture(&self) -> Option<wgpu::Texture> {
        self.target.as_ref().map(|target| target.texture.clone())
    }

    /// Free the render context and the frame, in that order (design D2, D9): the
    /// context goes before the core ends, and it goes while the GL context is
    /// current, because mpv frees GL objects of its own with it.
    pub(super) fn free(&mut self) {
        self.release_target();
        let Some(context) = self.context.take() else {
            return;
        };
        let _ = self.with_mpv_gl(|_gl| drop(context));
    }

    /// Render the frame the core announces, into this route's texture (design
    /// D9). `true` when a frame went into it.
    ///
    /// A device the route has not seen yet is a re-dock: the render context and
    /// the texture are re-made on it first, and the core keeps running. A target
    /// size that changed re-creates the texture.
    ///
    /// An unmounted stage draws at [`HIDDEN_EXTENT`] instead, into a texture of
    /// that extent: the frame reaches the core's own pace with almost no GPU
    /// work, and no full-size texture holds a two-pixel image. A re-mounted
    /// stage changes the target size, which makes a new texture, and a new
    /// texture is never left empty: it would show nothing at all while the core
    /// is paused and announces no frame.
    ///
    /// So a target this call made — the first frame, a stage resize, a buried
    /// stage's hidden frame, and a renewed device after a re-dock (design D8) —
    /// is drawn into once, whether or not mpv announces a frame.
    pub(super) fn frame(
        &mut self,
        core: &Mpv,
        device: &DeviceHandle,
        target: Option<FrameSize>,
        mounted: bool,
    ) -> bool {
        if adapter_context(&self.device) != adapter_context(device) {
            self.renew(core, device);
        }
        let (size, extent) = if mounted {
            let Some(size) = target else {
                return false;
            };
            let Some(extent) = frame_extent(size) else {
                tracing::debug!(target: "gui_video", "the stage box is too large for a frame");
                return false;
            };
            (size, extent)
        } else {
            (hidden_size(), HIDDEN_EXTENT)
        };
        let made = match self.ensure_target(size) {
            Ok(made) => made,
            Err(error) => {
                tracing::debug!(target: "gui_video", error = %error, "the frame target was refused");
                return false;
            }
        };
        let Some(framebuffer) = self.target.as_ref().map(|target| target.framebuffer) else {
            return false;
        };
        let Ok(framebuffer) = i32::try_from(framebuffer.0.get()) else {
            return false;
        };
        let Some(context) = self.context.as_ref() else {
            return false;
        };
        let (width, height) = extent;
        let drawn = self.with_mpv_gl(|gl| {
            let Ok(update) = context.update() else {
                return false;
            };
            if !made && update & mpv_render_update::Frame == 0 {
                return false;
            }
            let drawn = context
                .render::<ProcContext>(framebuffer, width, height, FLIP_Y)
                .is_ok();
            // SAFETY: the GL context is current here (`with_gl`), and mpv drew
            // into this framebuffer; the window's own frame binds 0 again
            // (design D9).
            unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
            if drawn {
                // mpv's own timing reads the flip's time; `video-timing-offset=0`
                // means the window never blocks for it (design D9).
                context.report_swap();
            }
            drawn
        });
        drawn.unwrap_or(false)
    }

    /// Take the window's new device (design D8, D9): a Pin or Unpin re-dock
    /// keeps the `VirtualDom` and so keeps the route, and the window it opens can
    /// build a new device. The render context and the texture follow the device;
    /// the core does not. After the new render context is made, `vid` is re-set
    /// to its current value so mpv restarts its video output on the new context
    /// (design D9).
    fn renew(&mut self, core: &Mpv, device: &DeviceHandle) {
        let vid: Result<String, _> = core.get_property("vid");
        self.free();
        self.device = device.clone();
        if let Err(error) = self.make_context(core) {
            tracing::warn!(target: "gui_video", error = %error, "the video render context was not re-made");
            return;
        }
        if let Ok(vid) = vid
            && let Err(error) = core.set_property("vid", vid.as_str())
        {
            tracing::debug!(target: "gui_video", error = %error, "vid was not re-set after renew");
        }
    }

    /// Make the render context mpv draws through (design D9). The GL context
    /// is made current for the `mpv_render_context_create` call, as mpv's
    /// render API requires for every `mpv_render_*` entry point.
    fn make_context(&mut self, core: &Mpv) -> Result<(), RouteError> {
        let mut params = vec![
            RenderParam::ApiType(RenderParamApiType::OpenGl),
            RenderParam::InitParams(OpenGLInitParams {
                get_proc_address: egl_proc_address,
                ctx: proc_context(&self.device)?,
            }),
        ];
        if let Some(display) = wayland_display(self.display) {
            params.push(RenderParam::WaylandDisplay(display));
        }
        let context = self.with_mpv_gl(|_gl| {
            core.create_render_context::<ProcContext>(params)
                .map_err(|error| {
                    RouteError::new(format!("the render context was refused: {error}"))
                })
        })??;
        // SAFETY: `context` borrows the run's core, and the rest of this module
        // is what keeps that borrow: the core sits in a `Box` for the life of
        // the route's `Run`, and `Run`'s drop frees this context before the core
        // handle drops (design D2). No other reference to the core outlives it.
        let mut context: RenderContext<'static> = unsafe { mem::transmute(context) };
        let wake = Arc::clone(&self.wake);
        context.set_update_callback(move || wake());
        self.context = Some(context);
        Ok(())
    }

    /// Run `with` while the window's GL context is current (design D9): mpv's
    /// render API and every GL name this module hands it are only valid then.
    fn with_gl<T>(&self, with: impl FnOnce(&glow::Context) -> T) -> Result<T, RouteError> {
        // SAFETY: `as_hal` is the documented way to reach the backend device of a
        // wgpu device. The lock makes the GL context current for the call and
        // un-current after it, as wgpu's own rendering does, and `with` gets
        // nothing that outlives the lock.
        let hal_device = unsafe { self.device.device.as_hal::<gles::Api>() }
            .ok_or_else(|| RouteError::new("the window's renderer is not on the GL backend"))?;
        let context = hal_device.context().lock();
        Ok(with(&context))
    }

    /// Run `with` under [`Self::with_gl`], with the shared GL state handed over
    /// to mpv's defaults for its length and put back after (see
    /// [`SharedGlState`]): every call into mpv's render API goes through here.
    fn with_mpv_gl<T>(&self, with: impl FnOnce(&glow::Context) -> T) -> Result<T, RouteError> {
        self.with_gl(|gl| {
            // SAFETY: `with_gl` made the GL context current for this closure.
            let saved = unsafe { SharedGlState::enter_mpv(gl) };
            let out = with(gl);
            // SAFETY: the same context is still current.
            unsafe { saved.leave_mpv(gl) };
            out
        })
    }

    /// Make the frame texture at `size`, or keep the one that already matches
    /// (design D9): a size change re-creates it, and the widget reads the new
    /// handle at its next paint. `true` when it made a new texture, which starts
    /// empty and so needs the frame that follows.
    fn ensure_target(&mut self, size: FrameSize) -> Result<bool, RouteError> {
        if self
            .target
            .as_ref()
            .is_some_and(|target| target.size == size)
        {
            return Ok(false);
        }
        self.release_target();
        let (framebuffer, name) = self.with_gl(|gl| make_gl_frame(gl, size))??;
        let texture = match wrap_texture(&self.device.device, name, size) {
            Ok(texture) => texture,
            Err(error) => {
                let _ = self.with_gl(|gl| release_gl_frame(gl, framebuffer, name));
                return Err(error);
            }
        };
        self.target = Some(Target {
            framebuffer,
            texture,
            size,
        });
        Ok(true)
    }

    /// Release the frame texture and its framebuffer (design D9). The `wgpu`
    /// wrapper deletes the GL name itself, under the hal device's own context
    /// lock, so only the framebuffer is deleted here.
    fn release_target(&mut self) {
        let Some(target) = self.target.take() else {
            return;
        };
        let _ = self.with_gl(|gl| release_gl_framebuffer(gl, target.framebuffer));
        drop(target.texture);
    }
}

/// A GL enum as the `i32` glow's typed parameters take (design D9). A GL enum is
/// a bit pattern rather than a number, so the constant's four bytes are the
/// value.
fn gl_enum(value: u32) -> i32 {
    i32::from_ne_bytes(value.to_ne_bytes())
}

/// The frame's extent as mpv takes it, or `None` when the box is too large for
/// one frame (design D9).
fn frame_extent(size: FrameSize) -> Option<(i32, i32)> {
    Some((
        i32::try_from(size.width).ok()?,
        i32::try_from(size.height).ok()?,
    ))
}

/// The GL adapter context behind a wgpu device, as the identity of the GL
/// context a render context and a texture belong to (design D9). `None` when the
/// device is not on the GL backend.
fn adapter_context(handle: &DeviceHandle) -> Option<*const gles::AdapterContext> {
    // SAFETY: `as_hal` only reads the backend device; the pointer names the
    // adapter's own context, which the handle keeps alive.
    let hal_device = unsafe { handle.device.as_hal::<gles::Api>() }?;
    Some(ptr::from_ref(hal_device.context()))
}

/// The EGL resolver ctx: the adapter context the render context resolves GL
/// functions through (design D9).
fn proc_context(handle: &DeviceHandle) -> Result<ProcContext, RouteError> {
    adapter_context(handle)
        .ok_or_else(|| RouteError::new("the window's renderer is not on the GL backend"))
}

/// The wayland display mpv gets for hardware decode interop (design D9), or
/// `None` when the window is not on Wayland.
fn wayland_display(display: RawDisplayHandle) -> Option<*const c_void> {
    match display {
        RawDisplayHandle::Wayland(WaylandDisplayHandle { display, .. }) => {
            Some(display.as_ptr().cast_const())
        }
        _ => None,
    }
}

/// The GL functions mpv resolves through the EGL instance of the window's own
/// context (design D9). It runs on mpv's thread while the render context is
/// created and while it draws, so it touches no route state.
fn egl_proc_address(ctx: &ProcContext, name: &str) -> *mut c_void {
    // SAFETY: the pointer is the adapter context of a device the route holds for
    // the render context's whole life, and the GL context is current whenever
    // mpv resolves a name (creation and each frame hold the lock).
    let context = unsafe { &**ctx };
    match context
        .egl_instance()
        .and_then(|instance| instance.get_proc_address(name))
    {
        Some(address) => address as *mut c_void,
        None => ptr::null_mut(),
    }
}

/// Make the GL side of one frame (design D9): the texture mpv draws into at the
/// box's physical pixels, and the framebuffer that carries it.
fn make_gl_frame(
    gl: &glow::Context,
    size: FrameSize,
) -> Result<(glow::Framebuffer, glow::NativeTexture), RouteError> {
    let texture = make_gl_texture(gl, size)?;
    match attach_framebuffer(gl, texture) {
        Ok(framebuffer) => Ok((framebuffer, texture)),
        Err(error) => {
            delete_gl_texture(gl, texture);
            Err(error)
        }
    }
}

/// Make the frame's GL texture (design D9): 8-bit RGBA storage mpv writes and
/// vello samples, filtered linearly at the sampler's own scale.
fn make_gl_texture(gl: &glow::Context, size: FrameSize) -> Result<glow::NativeTexture, RouteError> {
    let Some((width, height)) = frame_extent(size) else {
        return Err(RouteError::new("the stage box is too large for a frame"));
    };
    // SAFETY: the GL context is current (`with_gl`), and every name this module
    // makes is its own: nothing else in the window holds it.
    let texture = unsafe { gl.create_texture() }
        .map_err(|error| RouteError::new(format!("the frame texture was refused: {error}")))?;
    // SAFETY: as above; the storage is this frame's, and mpv writes it whole at
    // each frame, so it needs no initial contents.
    Ok(unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            gl_enum(glow::RGBA8),
            width,
            height,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            gl_enum(glow::LINEAR),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            gl_enum(glow::LINEAR),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            gl_enum(glow::CLAMP_TO_EDGE),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            gl_enum(glow::CLAMP_TO_EDGE),
        );
        gl.bind_texture(glow::TEXTURE_2D, None);
        texture
    })
}

/// Attach `texture` to a framebuffer of its own (design D9): one color
/// attachment is all mpv's render API needs, and the caller binds 0 again after
/// each frame.
fn attach_framebuffer(
    gl: &glow::Context,
    texture: glow::NativeTexture,
) -> Result<glow::Framebuffer, RouteError> {
    // SAFETY: the GL context is current (`with_gl`), and the name is this
    // module's own.
    let framebuffer = unsafe { gl.create_framebuffer() }
        .map_err(|error| RouteError::new(format!("the frame framebuffer was refused: {error}")))?;
    // SAFETY: as above; the attachment is the texture just made, left unbound
    // again so nothing else in the window inherits it.
    Ok(unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        framebuffer
    })
}

/// Delete one frame's framebuffer and GL texture (design D9).
fn release_gl_frame(
    gl: &glow::Context,
    framebuffer: glow::Framebuffer,
    texture: glow::NativeTexture,
) {
    release_gl_framebuffer(gl, framebuffer);
    delete_gl_texture(gl, texture);
}

/// Delete one frame's GL texture (design D9).
fn delete_gl_texture(gl: &glow::Context, texture: glow::NativeTexture) {
    // SAFETY: the GL context is current (`with_gl`) and the name is this
    // module's own.
    unsafe { gl.delete_texture(texture) };
}

/// Delete one frame's framebuffer (design D9).
fn release_gl_framebuffer(gl: &glow::Context, framebuffer: glow::Framebuffer) {
    // SAFETY: the GL context is current (`with_gl`) and the name is this
    // module's own.
    unsafe { gl.delete_framebuffer(framebuffer) };
}

/// Wrap the GL texture mpv draws into as a `wgpu::Texture` the stage widget
/// registers (design D9): `wgpu-hal` takes the GL name over, so the wrapper's
/// drop deletes it, and wgpu samples exactly what mpv wrote.
fn wrap_texture(
    device: &wgpu::Device,
    texture: glow::NativeTexture,
    size: FrameSize,
) -> Result<wgpu::Texture, RouteError> {
    let descriptor = wgpu::TextureDescriptor {
        label: Some("mbv window video frame"),
        size: wgpu::Extent3d {
            width: size.width,
            height: size.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FRAME_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    let hal_descriptor = wgpu::hal::TextureDescriptor {
        label: descriptor.label,
        size: descriptor.size,
        mip_level_count: descriptor.mip_level_count,
        sample_count: descriptor.sample_count,
        dimension: descriptor.dimension,
        format: descriptor.format,
        usage: wgpu::TextureUses::RESOURCE,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
    };
    // SAFETY: `as_hal` is the documented way to reach the backend device; the
    // name is the texture this module just made on this device's GL context, the
    // descriptor matches how it was made, and no drop callback means wgpu-hal
    // takes the name over.
    let hal_texture = unsafe {
        device
            .as_hal::<gles::Api>()
            .ok_or_else(|| RouteError::new("the window's renderer is not on the GL backend"))?
            .texture_from_raw(
                NonZeroU32::new(texture.0.get())
                    .ok_or_else(|| RouteError::new("the frame texture has no GL name"))?,
                &hal_descriptor,
                None,
            )
    };
    // SAFETY: the hal texture was made on this device and matches `descriptor`,
    // and `RESOURCE` is the state its first use puts it in: mpv writes the GL
    // texture before vello samples it, and the GL backend keeps no barrier.
    Ok(unsafe {
        device.create_texture_from_hal::<gles::Api>(
            hal_texture,
            &descriptor,
            wgpu::TextureUses::RESOURCE,
        )
    })
}

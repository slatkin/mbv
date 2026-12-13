// Copyright 2022 the Vello Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Simple helpers for managing wgpu state and surfaces.
//!
//! **mbv vendor patch** of `wgpu_context` 0.11.0, at that same version, so it
//! stays a drop-in for the crates that depend on `0.11.0`. The `wgpu::Instance`
//! is built lazily by the first `create_surface`, and that call passes the
//! window's display handle to `InstanceDescriptor::display`.
//!
//! The upstream bug: upstream builds the instance eagerly with
//! `display: None`. `wgpu-hal`'s gles backend picks its EGL platform from that
//! display handle only, so an instance without one falls to the surfaceless
//! platform and cannot configure a Wayland surface: adapter selection then
//! fails with `RequestAdapterError(NotFound { incompatible_surface_backends:
//! GL })`.
//!
//! The same file carries a second mbv vendor patch: [`request_adapter`] tries
//! the GL backend first and falls back to any other backend when no GL adapter
//! can present to the surface, so a machine whose EGL driver cannot present GL
//! natively (e.g. NVIDIA's proprietary driver on Wayland) still starts on a
//! hardware adapter instead of panicking. It never requests a fallback (CPU)
//! adapter.
//!
//! mbv builds against this copy at version 0.11.0, and its window presents GL on
//! Wayland through it: the instance is made once, with the window's display
//! handle, and a GL-first adapter choice still starts the window on a hardware
//! adapter where the EGL driver cannot present GL. The sibling
//! `anyrender_vello_gpu` copy reads the instance through
//! [`WGPUContext::instance`].

use std::sync::OnceLock;

use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use wgpu::{
    Adapter, Device, Features, Instance, Limits, MemoryHints, Queue, Surface, SurfaceTarget,
};

/// Owned wrapper around a [`RawDisplayHandle`], which is what
/// [`wgpu::InstanceDescriptor::display`] takes: `Debug + Send + Sync + 'static`.
/// The window's own handle type is neither `Debug` nor, on the web, `Send`, so
/// the raw handle is carried here instead.
#[derive(Debug, Clone, Copy)]
struct OwnedDisplayHandle(RawDisplayHandle);

// SAFETY: a raw display handle is an opaque connection pointer (`wl_display*`,
// X11 `Display*`) that the platform keeps alive for the whole process, and wgpu
// only reads it where it builds a backend. It carries no thread-local state,
// and every surface wgpu makes from it is made on the thread that owns the
// window.
unsafe impl Send for OwnedDisplayHandle {}
unsafe impl Sync for OwnedDisplayHandle {}

impl HasDisplayHandle for OwnedDisplayHandle {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        // SAFETY: the raw handle came from a live window's `HasDisplayHandle`
        // impl in `seed_display`, and that connection outlives the instance.
        Ok(unsafe { raw_window_handle::DisplayHandle::borrow_raw(self.0) })
    }
}

mod alpha_blitter;
mod buffer_renderer;
mod error;
mod surface_renderer;
mod util;

pub use alpha_blitter::{AlphaConversion, AlphaConvertBlitter};
pub use buffer_renderer::{BufferRenderer, BufferRendererConfig};
pub use error::WgpuContextError;
pub use surface_renderer::{SurfaceRenderer, SurfaceRendererConfiguration, TextureConfiguration};
pub use util::block_on_wgpu;

/// A wgpu `Device`, it's associated `Queue`, and the `Adapter` and `Instance` used to create them
#[derive(Clone, Debug)]
pub struct DeviceHandle {
    pub instance: Instance,
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
}

impl DeviceHandle {
    /// Creates a `DeviceHandle` with `Device` that's compatible with the specified `Surface`
    pub async fn new_from_compatible_surface(
        instance: Instance,
        compatible_surface: Option<&Surface<'_>>,
        extra_features: Option<Features>,
        override_limits: Option<Limits>,
    ) -> Result<Self, WgpuContextError> {
        let adapter = request_adapter(&instance, compatible_surface).await?;

        // Determine features to request
        // The user may request additional features
        let requested_features = extra_features.unwrap_or(Features::empty());
        let available_features = adapter.features();
        let required_features = requested_features & available_features;

        // Determine limits to request
        // The user may override the limits
        let required_limits = override_limits.clone().unwrap_or_else(|| Limits {
            // Fix iOS simulator
            max_inter_stage_shader_variables: 15,
            ..Limits::default()
        });

        // Create the device and the queue
        let descripter = wgpu::DeviceDescriptor {
            label: None,
            required_features,
            required_limits,
            memory_hints: MemoryHints::MemoryUsage,
            trace: wgpu::Trace::default(),
            experimental_features: wgpu::ExperimentalFeatures::default(),
        };
        let (device, queue) = adapter.request_device(&descripter).await?;

        // Create the device handle and store in the pool
        Ok(DeviceHandle {
            instance,
            adapter,
            device,
            queue,
        })
    }

    /// Creates a new surface for the specified window and dimensions.
    pub async fn create_surface<'w>(
        &mut self,
        window: impl Into<SurfaceTarget<'w>>,
        surface_config: SurfaceRendererConfiguration,
        intermediate_texture_config: Option<TextureConfiguration>,
    ) -> Result<SurfaceRenderer<'w>, WgpuContextError> {
        // Create a surface from the window handle
        let surface = self.instance.create_surface(window.into())?;
        SurfaceRenderer::new(
            surface,
            surface_config,
            intermediate_texture_config,
            self.clone(),
        )
    }
}

/// Picks the adapter for a device (mbv vendor patch). A `WGPU_BACKEND` or
/// `WGPU_ADAPTER_NAME` setting is honored exactly, as upstream does.
/// Otherwise GL is tried first — the inline video stage hands mpv's frames to
/// the window as GL textures, so GL is the backend that hosts them — and any
/// other backend is the fallback: on a display whose EGL driver reports no
/// natively renderable window config (NVIDIA's proprietary EGL on Wayland is
/// one), wgpu-hal marks the GL adapter unpresentable and a GL-only request
/// fails with `RequestAdapterError(NotFound { incompatible_surface_backends:
/// GL })`, which used to panic the process before the window showed. The
/// fallback never sets `force_fallback_adapter`, so a CPU (software) adapter
/// is never picked, and every candidate is filtered by the surface when one
/// is given.
async fn request_adapter(
    instance: &Instance,
    compatible_surface: Option<&Surface<'_>>,
) -> Result<Adapter, WgpuContextError> {
    if std::env::var_os("WGPU_BACKEND").is_some() || std::env::var_os("WGPU_ADAPTER_NAME").is_some()
    {
        return Ok(
            wgpu::util::initialize_adapter_from_env_or_default(instance, compatible_surface)
                .await?,
        );
    }
    for backends in [wgpu::Backends::GL, wgpu::Backends::all()] {
        let adapters = instance.enumerate_adapters(backends).await;
        if let Some(adapter) = adapters.into_iter().find(|adapter| {
            compatible_surface.map_or(true, |surface| adapter.is_surface_supported(surface))
        }) {
            let info = adapter.get_info();
            log::info!("wgpu adapter picked: {} on {:?}", info.name, info.backend);
            return Ok(adapter);
        }
    }
    // No candidate worked: surface the standard error for the diagnosis.
    Ok(wgpu::util::initialize_adapter_from_env_or_default(instance, compatible_surface).await?)
}

/// Simple render context that maintains wgpu state for rendering the pipeline.
pub struct WGPUContext {
    /// The wgpu Instance, created lazily on first use so the display handle
    /// from the window can be passed to `InstanceDescriptor::display`.
    instance: OnceLock<Instance>,
    /// A pool of already-created devices so that we can avoid recreating devices
    /// when we already have a suitable one available
    pub device_pool: Vec<DeviceHandle>,

    // Config
    extra_features: Option<Features>,
    override_limits: Option<Limits>,

    /// The display handle from the first `create_surface` call, stored so the
    /// instance can be created with it.
    display: OnceLock<Option<OwnedDisplayHandle>>,
}

impl Default for WGPUContext {
    fn default() -> Self {
        Self::new()
    }
}

impl WGPUContext {
    pub fn new() -> Self {
        Self::with_features_and_limits(None, None)
    }

    pub fn with_features_and_limits(
        extra_features: Option<Features>,
        override_limits: Option<Limits>,
    ) -> Self {
        Self {
            instance: OnceLock::new(),
            device_pool: Vec::new(),
            extra_features,
            override_limits,
            display: OnceLock::new(),
        }
    }

    /// The wgpu Instance, built on first access with the display handle a
    /// `create_surface` call recorded first, or with none when an offscreen
    /// renderer reached it first.
    pub fn instance(&self) -> &Instance {
        self.instance.get_or_init(|| {
            let display = self
                .display
                .get()
                .copied()
                .flatten()
                .map(|h| Box::new(h) as _);
            Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::from_env().unwrap_or_default(),
                flags: wgpu::InstanceFlags::from_build_config().with_env(),
                backend_options: wgpu::BackendOptions::from_env_or_default(),
                memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
                display,
            })
        })
    }

    /// Record the window's display handle so the instance is built with it
    /// (mbv vendor patch). The first call wins: an instance is built once, and
    /// wgpu requires every surface of one instance to name the same display.
    fn seed_display(&self, window: &impl HasDisplayHandle) {
        let display = window
            .display_handle()
            .ok()
            .map(|handle| OwnedDisplayHandle(handle.as_raw()));
        let _ = self.display.set(display);
    }

    pub fn extra_features(&self) -> Option<Features> {
        self.extra_features
    }

    pub fn override_limits(&self) -> Option<Limits> {
        self.override_limits.clone()
    }

    /// Creates a new surface for the specified window and dimensions, and seeds
    /// the instance with the window's display handle (mbv vendor patch).
    pub fn create_surface<'w>(
        &self,
        window: impl HasDisplayHandle + Into<SurfaceTarget<'w>>,
    ) -> Result<Surface<'w>, WgpuContextError> {
        self.seed_display(&window);
        Ok(self.instance().create_surface(window.into())?)
    }

    /// Creates a new surface for the specified window and dimensions.
    pub async fn create_surface_renderer<'w>(
        &mut self,
        window: impl HasDisplayHandle + Into<SurfaceTarget<'w>>,
        surface_config: SurfaceRendererConfiguration,
        intermediate_texture_config: Option<TextureConfiguration>,
    ) -> Result<SurfaceRenderer<'w>, WgpuContextError> {
        // Create a surface from the window handle
        let surface = self.create_surface(window)?;

        // Find or create a suitable device for rendering to the surface
        let dev_id = self
            .find_or_create_device(Some(&surface))
            .await
            .or(Err(WgpuContextError::NoCompatibleDevice))?;
        let device_handle = self.device_pool[dev_id].clone();

        SurfaceRenderer::new(
            surface,
            surface_config,
            intermediate_texture_config,
            device_handle,
        )
    }

    /// Creates a new `BufferRenderer` for the specified dimensions.
    pub async fn create_buffer_renderer(
        &mut self,
        config: BufferRendererConfig,
    ) -> Result<BufferRenderer, WgpuContextError> {
        // Find or create a suitable device for rendering to the surface
        let dev_id = self
            .find_or_create_device(None)
            .await
            .or(Err(WgpuContextError::NoCompatibleDevice))?;
        let device_handle = self.device_pool[dev_id].clone();

        Ok(BufferRenderer::new(config, device_handle, dev_id))
    }

    /// Finds or creates a compatible device handle id.
    pub async fn find_or_create_device(
        &mut self,
        compatible_surface: Option<&Surface<'_>>,
    ) -> Result<usize, WgpuContextError> {
        match self.find_existing_device_idx(compatible_surface) {
            Some(device_id) => Ok(device_id),
            None => self.create_device(compatible_surface).await,
        }
    }

    /// Finds or creates a compatible device handle id.
    pub fn find_compatible_device_handle(
        &mut self,
        compatible_surface: Option<&Surface<'_>>,
    ) -> Option<DeviceHandle> {
        self.find_existing_device_idx(compatible_surface)
            .map(|idx| self.device_pool[idx].clone())
    }

    /// Finds  a compatible device handle id.
    fn find_existing_device_idx(&self, compatible_surface: Option<&Surface<'_>>) -> Option<usize> {
        match compatible_surface {
            Some(s) => self
                .device_pool
                .iter()
                .enumerate()
                .find(|(_, d)| d.adapter.is_surface_supported(s))
                .map(|(i, _)| i),
            None => (!self.device_pool.is_empty()).then_some(0),
        }
    }

    pub fn create_device_handle(
        &self,
        compatible_surface: Option<&Surface<'_>>,
    ) -> impl Future<Output = Result<DeviceHandle, WgpuContextError>> {
        DeviceHandle::new_from_compatible_surface(
            self.instance().clone(),
            compatible_surface,
            self.extra_features,
            self.override_limits.clone(),
        )
    }

    /// Creates a compatible device handle id.
    async fn create_device(
        &mut self,
        compatible_surface: Option<&Surface<'_>>,
    ) -> Result<usize, WgpuContextError> {
        let device_handle = self.create_device_handle(compatible_surface).await?;
        self.device_pool.push(device_handle);
        Ok(self.device_pool.len() - 1)
    }
}

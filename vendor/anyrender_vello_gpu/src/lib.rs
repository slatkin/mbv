//! A [`vello_gpu`] backend for the [`anyrender`] 2D drawing abstraction
//!
//! **mbv vendor patch** of `anyrender_vello_gpu` 0.12.1, at that same version,
//! so it stays a drop-in for the crates that depend on `0.12.1`. It reads the
//! `wgpu::Instance` through `wgpu_context`'s `instance` accessor instead of the
//! public field that crate used to carry. The sibling `vendor/wgpu_context`
//! copy makes that field private to build the instance lazily, with the
//! window's display handle: a GL instance built without one falls to the
//! surfaceless EGL platform and cannot present on Wayland. mbv builds against
//! both copies at these versions, so this crate and the instance it draws
//! through agree on the one `wgpu::Instance`.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod common;
#[cfg(all(target_arch = "wasm32", feature = "webgl"))]
mod webgl;
// Not named `wgpu`, which would clash with the `wgpu` crate re-export below.
#[path = "wgpu/mod.rs"]
mod wgpu_backend;

pub use common::{ImageCache, VelloGpuRendererOptions};
#[cfg(all(target_arch = "wasm32", feature = "webgl"))]
pub use webgl::*;
pub use wgpu_backend::*;

pub use wgpu;

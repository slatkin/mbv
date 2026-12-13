//! The GL state mpv and wgpu's GL backend both touch on the one shared context.
//!
//! `render_gl.h` is mpv's contract: mpv expects the standard GL defaults when
//! the host calls it, and it leaves the standard defaults when it returns.
//! wgpu's GL backend breaks the first half (its buffer-to-texture copies leave
//! `UNPACK_ROW_LENGTH` and `UNPACK_IMAGE_HEIGHT` set, so mpv's own texture
//! upload reads rows far past its buffer) and mpv breaks the second half for
//! wgpu (wgpu binds its one vertex array when the device opens and never again,
//! so after mpv's return to vertex array 0 every draw of a core-profile context
//! fails). wgpu also leaves its sampler objects bound to the texture units, and
//! a bound sampler overrides the filter of mpv's own textures: a mipmap filter
//! on a texture with no mipmaps makes it incomplete, and mpv then samples every
//! video plane as opaque black. The state is saved, set to mpv's defaults for
//! the call, and put back (`add-gui-inline-video` design D9; PR 1134 live test).

use std::num::NonZeroU32;

use glow::HasContext as _;

/// The texture units wgpu's GL backend binds samplers to (`wgpu-hal`'s
/// `MAX_TEXTURE_SLOTS`).
const SAMPLER_UNITS: usize = 16;

/// The state wgpu holds that mpv's defaults replace for the length of a call.
#[derive(Clone, Copy, Debug)]
pub(super) struct SharedGlState {
    vertex_array: i32,
    unpack_buffer: i32,
    unpack_alignment: i32,
    unpack_row_length: i32,
    unpack_image_height: i32,
    pack_alignment: i32,
    active_texture: i32,
    samplers: [i32; SAMPLER_UNITS],
}

impl SharedGlState {
    /// Read the state wgpu holds, then set mpv's defaults.
    ///
    /// # Safety
    ///
    /// The GL context must be current on this thread.
    pub(super) unsafe fn enter_mpv(gl: &glow::Context) -> Self {
        // SAFETY: the caller keeps the GL context current.
        unsafe {
            let mut saved = Self {
                vertex_array: gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING),
                unpack_buffer: gl.get_parameter_i32(glow::PIXEL_UNPACK_BUFFER_BINDING),
                unpack_alignment: gl.get_parameter_i32(glow::UNPACK_ALIGNMENT),
                unpack_row_length: gl.get_parameter_i32(glow::UNPACK_ROW_LENGTH),
                unpack_image_height: gl.get_parameter_i32(glow::UNPACK_IMAGE_HEIGHT),
                pack_alignment: gl.get_parameter_i32(glow::PACK_ALIGNMENT),
                active_texture: gl.get_parameter_i32(glow::ACTIVE_TEXTURE),
                samplers: [0; SAMPLER_UNITS],
            };
            for (unit, sampler) in (0_u32..).zip(saved.samplers.iter_mut()) {
                gl.active_texture(glow::TEXTURE0 + unit);
                *sampler = gl.get_parameter_i32(glow::SAMPLER_BINDING);
                gl.bind_sampler(unit, None);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
            gl.pixel_store_i32(glow::UNPACK_IMAGE_HEIGHT, 0);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            saved
        }
    }

    /// Put back the state `enter_mpv` read.
    ///
    /// # Safety
    ///
    /// The GL context must be current on this thread.
    pub(super) unsafe fn leave_mpv(self, gl: &glow::Context) {
        // SAFETY: the caller keeps the GL context current. The names are the
        // ones wgpu bound, read back by `enter_mpv`.
        unsafe {
            gl.bind_vertex_array(name(self.vertex_array).map(glow::NativeVertexArray));
            gl.bind_buffer(
                glow::PIXEL_UNPACK_BUFFER,
                name(self.unpack_buffer).map(glow::NativeBuffer),
            );
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, self.unpack_alignment);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, self.unpack_row_length);
            gl.pixel_store_i32(glow::UNPACK_IMAGE_HEIGHT, self.unpack_image_height);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, self.pack_alignment);
            for (unit, sampler) in (0_u32..).zip(self.samplers) {
                gl.bind_sampler(unit, name(sampler).map(glow::NativeSampler));
            }
            gl.active_texture(self.active_texture.cast_unsigned());
        }
    }
}

/// A GL object name read back as an integer; `0` is no object.
fn name(value: i32) -> Option<NonZeroU32> {
    u32::try_from(value).ok().and_then(NonZeroU32::new)
}

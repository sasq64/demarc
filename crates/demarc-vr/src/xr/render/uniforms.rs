//! What the shaders are told, and buffers.

use super::*;

/// As `scene.wgsl` has it.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub(super) struct Uniforms {
    pub(super) view_projection: Mat4,
    pub(super) screen: Vec4,
    pub(super) eye: Vec4,
    pub(super) dirt_light: Vec4,
    pub(super) patches: [Vec4; 12],
    pub(super) desk: [Vec4; 2],
    pub(super) night: Vec4,
    pub(super) towards: Vec4,
    pub(super) tint: Vec4,
    pub(super) bulb: Vec4,
    pub(super) screen_at: Vec4,
    pub(super) picture: Vec4,
    pub(super) hall: Vec4,
    pub(super) lamps: [Vec4; 4],
}

pub(super) const UNIFORMS: u64 = size_of::<Uniforms>() as u64;
/// How many things can be made after the start.
pub(super) const SPARE: u64 = 320;
/// From one thing's to the next one's.
pub(super) const STRIDE: u64 = 512;
pub(super) fn changing(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("loose"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(super) fn buffer(device: &wgpu::Device, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("scene"),
        contents,
        usage,
    })
}

pub(super) fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_ne_bytes).collect()
}

pub(super) fn vectors(values: &[Vec3]) -> &[u8] {
    bytemuck::cast_slice(values)
}

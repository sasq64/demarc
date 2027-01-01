//! What hangs flat on a wall of the drawn room: it is drawn as that is, with the light of the wall behind it.

use super::*;

/// How far from the wall's plane its vertices may be.
const FLAT: f32 = 0.001;

pub(super) struct Hung {
    vertices: wgpu::Buffer,
    light: wgpu::Buffer,
    textures: wgpu::BindGroup,
    /// The corners of the wall's triangle behind each vertex, and how much of each it has.
    behind: Vec<([usize; 3], Vec3)>,
}

/// The triangles of the wall behind what hangs at `pose`, in the plane that it has at 0.
fn wall(room: &room::Room, pose: &Pose) -> Vec<([usize; 3], [Vec2; 3])> {
    let indices = room.indices().as_chunks::<2>().0;
    let surfaces = room.surfaces().iter().filter(|surface| matches!(surface.texture.as_str(), "wallpaper" | "panel"));
    let corners = surfaces.flat_map(|surface| {
        let own = indices[surface.indices[0]..surface.indices[1]].as_chunks::<3>().0;
        own.iter().map(|t| t.map(|i| surface.base + u16::from_le_bytes(i) as usize))
    });
    let flat = corners.filter_map(|own| {
        let at = own.map(|i| pose.find(room.positions[i]));
        at.iter().all(|at| at.z.abs() < FLAT).then_some((own, at.map(Vec3::truncate)))
    });
    flat.collect()
}

/// The triangle with `at` in it, and how much of each corner that has.
fn find(wall: &[([usize; 3], [Vec2; 3])], at: Vec2) -> Option<([usize; 3], Vec3)> {
    wall.iter().find_map(|&(own, [a, b, c])| {
        let area = (b - a).perp_dot(c - a);
        let share = Vec3::new((b - at).perp_dot(c - at), (c - at).perp_dot(a - at), (a - at).perp_dot(b - at)) / area;
        share.cmpge(Vec3::splat(-1e-4)).all().then_some((own, share))
    })
}

impl Hung {
    /// `board` is where the wall's plane is.
    pub(super) fn new(
        xr: &Device,
        layout: &wgpu::BindGroupLayout,
        interior: &Interior,
        room: &room::Room,
        thing: &Shown,
        board: &Pose,
        color: &wgpu::TextureView,
    ) -> Result<Self> {
        let wall = wall(room, board);
        let baked = |i: usize| {
            let own = &room.vertices()[i * room::VERTEX_SIZE + 20..][..4];
            Vec2::new(u16::from_le_bytes([own[0], own[1]]) as f32, u16::from_le_bytes([own[2], own[3]]) as f32)
        };
        let pose = thing.object.start();
        let (mut vertices, mut behind) = (Vec::new(), Vec::new());
        for (at, surface) in thing.mesh.positions.iter().zip(thing.mesh.surface.as_chunks::<{ pack::SURFACE_SIZE }>().0) {
            let at = pose.at(*at);
            let (own, share) = find(&wall, board.find(at).truncate()).context("no wall behind it")?;
            let [a, b, c] = own.map(baked);
            let map = (a * share.x + b * share.y + c * share.z).round();
            vertices.extend_from_slice(bytemuck::cast_slice(&at.to_array()));
            vertices.extend_from_slice(&surface[16..24]);
            vertices.extend([map.x, map.y].into_iter().flat_map(|v| (v as u16).to_le_bytes()));
            behind.push((own, share));
        }
        Ok(Self {
            vertices: buffer(&xr.device, &vertices, wgpu::BufferUsages::VERTEX),
            light: changing(&xr.device, (behind.len() * size_of::<scene::RoomLight>()) as u64),
            textures: interior.textures(xr, layout, color),
            behind,
        })
    }

    /// `all` is the light of the room's vertices.
    pub(super) fn light(&self, queue: &wgpu::Queue, all: &[scene::RoomLight]) {
        let light = self.behind.iter().map(|(own, share)| -> scene::RoomLight {
            let [a, b, c] = own.map(|i| &all[i]);
            std::array::from_fn(|i| Vec3::new(a[i] as f32, b[i] as f32, c[i] as f32).dot(*share).round() as u16)
        });
        queue.write_buffer(&self.light, 0, bytemuck::cast_slice(&light.collect::<Vec<_>>()));
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass, thing: &Shown) {
        pass.set_bind_group(1, &self.textures, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.light.slice(..));
        pass.set_index_buffer(thing.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..thing.mesh.indices.len() as u32, 0, 0..1);
    }
}

use super::*;

#[test]
fn the_room_is_whole() {
    let room = Room::new().unwrap();
    // As the shader has it.
    assert_eq!(room.head.light_max, 4.0);
    let indices = room.indices().chunks_exact(2);
    let indices: Vec<_> = indices.map(|i| u16::from_le_bytes([i[0], i[1]])).collect();
    let mut last = 0;
    for surface in room.surfaces() {
        assert_eq!(surface.indices[0], last);
        last = surface.indices[1];
        let own = surface.vertices[0]..surface.vertices[1];
        let used = &indices[surface.indices[0]..last];
        assert!(used.iter().all(|&i| own.contains(&(i as usize))));
        assert_eq!(surface.lit, own.end <= room.lit);
    }
    assert_eq!(last, indices.len());
    assert_eq!(room.positions.len(), room.normals.len());
}

/// So that it stays light enough for the headset.
#[test]
fn the_room_is_not_too_heavy() {
    let room = Room::new().unwrap();
    assert!(room.indices().len() / 6 < 60_000 && room.positions.len() < 50_000);
    let names = room.head.textures.keys();
    let textures: Vec<_> = names.map(|name| room.texture(name).unwrap()).collect();
    let mut bytes = 0;
    for texture in &textures {
        let levels = (0..=texture.size.ilog2()).map(|level| texture.size >> level);
        let blocks: u32 = levels.map(|size| size.div_ceil(texture.block).pow(2)).sum();
        assert_eq!(texture.data.len(), blocks as usize * 16);
        bytes += texture.data.len();
    }
    assert!(bytes < 42_000_000);
}

#[test]
fn smoothing_evens_out_and_keeps_what_is_even() {
    let room = Room::new().unwrap();
    let even = room.smooth(vec![[0.5]; room.lit], 3);
    assert!(even.iter().all(|v| (v[0] - 0.5).abs() < 1e-4));
    let noise = (0..room.lit).map(|i| [(i % 2) as f32]).collect();
    let off = |v: &[f32; 1]| (v[0] - 0.5).abs();
    let left: f32 = room.smooth(noise, 6).iter().map(off).sum();
    assert!(left < 0.15 * room.lit as f32);
}

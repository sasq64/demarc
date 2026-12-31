use super::*;

#[test]
fn the_room_is_whole() {
    let room = Room::new(Location::Room).unwrap();
    // As the shader has it.
    assert_eq!(room.head.light_max, 4.0);
    let indices = room.indices().as_chunks::<2>().0.iter();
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
    let room = Room::new(Location::Room).unwrap();
    assert!(room.indices().len() / 6 < 62_000 && room.positions.len() < 55_000);
    let names = room.head.textures.keys();
    let textures: Vec<_> = names.map(|name| room.texture(name).unwrap()).collect();
    let mut bytes = 0;
    for texture in &textures {
        let levels = (0..=texture.size.ilog2()).map(|level| texture.size >> level);
        let blocks: u32 = levels.map(|size| size.div_ceil(texture.block).pow(2)).sum();
        assert_eq!(texture.data.len(), blocks as usize * 16);
        bytes += texture.data.len();
    }
    assert!(bytes < 44_000_000);
}

/// Six drawers, three in the desk and three in the nightstand, each of vertices that no other
/// triangle has, with its front first on the way out.
#[test]
fn the_drawers_come_out_into_the_room() {
    let room = Room::new(Location::Room).unwrap();
    let shapes = &SHAPES[Location::Room as usize];
    assert_eq!(shapes.drawers.len(), 6);
    let indices = room.indices().as_chunks::<2>().0.iter();
    let indices: Vec<_> = indices.map(|i| u16::from_le_bytes([i[0], i[1]]) as usize).collect();
    for drawer in &shapes.drawers {
        let own = drawer.vertices[0]..drawer.vertices[1];
        assert!(!own.is_empty() && own.end <= room.lit);
        for triangle in indices.as_chunks::<3>().0 {
            let inside = triangle.iter().filter(|&i| own.contains(i)).count();
            assert!(inside == 0 || inside == 3);
        }
        let (way, far) = (drawer.slide.normalize(), drawer.slide.length());
        assert!((0.25..0.5).contains(&far) && way.y.abs() < 1e-4);
        let along = |at: Vec3| at.dot(way);
        let front = room.positions[own].iter().map(|&at| along(at)).fold(f32::MIN, f32::max);
        assert!((along(drawer.hit.min).max(along(drawer.hit.max)) - front).abs() < 1e-3);
        // What is in it is behind the front, over the floor, and seen when it is out.
        let (inside, hit) = (&drawer.inside, &drawer.hit);
        assert!((inside.max - inside.min).cmpgt(Vec3::new(0.3, 0.09, 0.26)).all());
        assert!(inside.min.x > hit.min.x && inside.max.x < hit.max.x);
        assert!(inside.min.y > hit.min.y && inside.max.y < hit.max.y);
        assert!(along(inside.min).max(along(inside.max)) < front - 0.04);
        for end in [drawer.hit.min + drawer.slide, drawer.hit.max + drawer.slide] {
            assert!(end.cmpgt(shapes.room.min).all() && end.cmplt(shapes.room.max).all());
        }
    }
}

#[test]
fn smoothing_evens_out_and_keeps_what_is_even() {
    let room = Room::new(Location::Room).unwrap();
    let even = room.smooth(vec![[0.5]; room.lit], 3);
    assert!(even.iter().all(|v| (v[0] - 0.5).abs() < 1e-4));
    let noise = (0..room.lit).map(|i| [(i % 2) as f32]).collect();
    let off = |v: &[f32; 1]| (v[0] - 0.5).abs();
    let left: f32 = room.smooth(noise, 6).iter().map(off).sum();
    assert!(left < 0.15 * room.lit as f32);
}

#[test]
fn the_hall_is_whole_and_not_too_heavy() {
    for location in [Location::Tower, Location::Floor] {
        let room = Room::new(location).unwrap();
        assert!(room.by_map);
        assert_eq!(room.head.light_max, 4.0);
        let indices = room.indices().as_chunks::<2>().0.iter();
        let indices: Vec<_> = indices.map(|i| u16::from_le_bytes([i[0], i[1]])).collect();
        let mut last = 0;
        for surface in room.surfaces() {
            assert_eq!(surface.indices[0], last);
            last = surface.indices[1];
            let [first, end] = surface.vertices;
            assert_eq!(surface.base, first);
            let used = &indices[surface.indices[0]..last];
            assert!(used.iter().all(|&i| first + (i as usize) < end));
            assert_eq!(surface.lit, end <= room.lit);
        }
        assert_eq!(last, indices.len());
        assert_eq!(room.positions.len(), room.normals.len());
        assert!(indices.len() / 3 < 72_000 && room.positions.len() < 150_000);
        let names = room.head.textures.keys();
        let bytes: usize = names.map(|name| room.texture(name).unwrap().data.len()).sum();
        assert!(bytes < 27_000_000);
    }
}

/// As the room's desk is from its seat, so that what stands on that stands on these.
#[test]
fn every_seat_has_its_table_where_the_desk_is() {
    let desk = SHAPES[0].table();
    for seat in &SHAPES[1..] {
        let table = seat.table();
        assert!(seat.is_hall() && seat.sky.is_some());
        assert!((table.max.y - desk.max.y).abs() < 1e-4);
        assert!((table.max.z - desk.max.z).abs() < 0.05);
        assert!(table.min.x <= desk.min.x && table.max.x >= desk.max.x && table.min.z <= desk.min.z);
        // The floor is below it, and the roof far above.
        assert!(seat.room.min.y < table.max.y - 0.7 && seat.room.max.y > 10.0);
    }
    // One is higher up than the other.
    assert!((SHAPES[2].at - SHAPES[1].at).y > 1.0);
}

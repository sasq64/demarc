use super::*;
use crate::player::vr::room::{Room, VERTEX_SIZE};

fn slot(size: [f32; 2], centre: Vec3) -> Slot {
    Slot {
        centre: centre.to_array(),
        size,
        uv: [0.0; 4],
    }
}

/// How far the decoded finest level is from the picture, in dB.
#[cfg(not(target_os = "android"))]
fn quality(image: &image::RgbImage) -> f32 {
    let data = convert(image, 1.0);
    let texture = Texture {
        size: SIZE,
        block: BLOCK,
        data: &data,
    };
    let decoded = texture.decode().unwrap();
    let levels: u32 = levels().map(|size| size * size * 4).sum();
    assert_eq!(decoded.len(), levels as usize);
    assert!(decoded.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    let pairs = image.pixels().zip(decoded.as_chunks::<4>().0);
    let off = pairs.flat_map(|(a, b)| (0..3).map(|i| (a[i] as f32 - b[i] as f32).powi(2)));
    let mean = off.sum::<f32>() / (SIZE * SIZE * 3) as f32;
    10.0 * (255.0f32.powi(2) / mean.max(1e-6)).log10()
}

#[test]
#[cfg(not(target_os = "android"))]
fn a_picture_survives_the_conversion() {
    let wave = |v: u32, length: f32| (127.5 + 127.5 * (v as f32 / length).sin()) as u8;
    let smooth = image::RgbImage::from_fn(SIZE, SIZE, |x, y| {
        image::Rgb([wave(x, 40.0), wave(y, 25.0), wave(x + y, 60.0)])
    });
    assert!(quality(&smooth) > 38.0, "{}", quality(&smooth));
    let flat = image::RgbImage::from_pixel(SIZE, SIZE, image::Rgb([200, 30, 90]));
    assert!(quality(&flat) > 100.0);
    // Edges between colours that are the wrong way round, and opposite ones.
    let edges = image::RgbImage::from_fn(SIZE, SIZE, |x, y| {
        let odd = (x / 3 + y / 5) % 2 == 0;
        image::Rgb(if odd { [250, 10, 10] } else { [0, 60, 255] })
    });
    assert!(quality(&edges) > 100.0);
}

#[test]
fn pictures_go_where_they_fit() {
    let far = Vec3::new(0.0, -1.0, 1.0);
    let slots = [
        slot([0.6, 0.9], far),
        slot([0.9, 0.6], far),
        slot([0.6, 0.9], FRONT),
    ];
    assert_eq!(assign(&[0.66, 1.5, 0.67, 0.66], &slots), [Some(2), Some(1), Some(0), None]);
}

#[test]
fn wide_pictures_get_the_wide_slots_first() {
    let slots = [slot([0.6, 0.9], FRONT), slot([0.9, 0.6], FRONT)];
    assert_eq!(assign(&[0.66, 0.66, 2.0], &slots), [Some(0), None, Some(1)]);
    // A wide one too many waits its turn by name.
    assert_eq!(assign(&[1.5, 2.0, 0.66], &slots), [Some(1), Some(0), None]);
}

#[test]
fn the_cache_saves_converting_again() {
    let temp = tempfile::tempdir().unwrap();
    let pictures = temp.path().join("pictures");
    std::fs::create_dir(&pictures).unwrap();
    let picture = pictures.join("a.png");
    let save = |color| {
        let image = image::RgbImage::from_pixel(20, 30, image::Rgb(color));
        image.save(&picture).unwrap();
    };
    save([255, 0, 0]);
    std::fs::write(pictures.join("notes.txt"), "not a picture").unwrap();
    let cache = FileCache::at(temp.path().join("cache"), CACHE_LIMIT);
    let slots = [slot([0.6, 0.9], FRONT)];
    let load = || {
        let mut posters = load_from(&pictures, &cache, &slots);
        assert_eq!(posters.len(), 1);
        posters.remove(0).data
    };
    let red = load();
    // Something else in the cache is what comes back.
    let entry = std::fs::read_dir(cache.root()).unwrap().flatten();
    let entry = entry.map(|e| e.path().join("poster.astc"));
    let entry = entry.into_iter().find(|path| path.is_file()).unwrap();
    std::fs::write(&entry, vec![7; red.len()]).unwrap();
    assert_eq!(load(), vec![7; red.len()]);
    // A new picture of the same name is converted.
    save([0, 0, 255]);
    let blue = load();
    assert!(blue != red && blue != vec![7; red.len()]);
}

#[test]
fn the_room_has_a_sheet_for_every_slot() {
    let room = Room::new(crate::settings::Location::Room).unwrap();
    let slots = slots().unwrap();
    let (vertices, sheets) = room.sheets(&slots.iter().map(|s| s.uv).collect::<Vec<_>>());
    assert_eq!(vertices.len(), room.vertices().len());
    let surface = room.surfaces().iter().find(|s| s.texture == "posters");
    let [start, end] = surface.unwrap().indices;
    let indices: Vec<_> = room.indices().as_chunks::<2>().0.iter().collect();
    assert_eq!(sheets.len(), slots.len());
    for sheet in &sheets {
        assert!(start <= sheet.start && sheet.end <= end && sheet.len() >= 6);
        let mut seen = [[f32::INFINITY; 2], [f32::NEG_INFINITY; 2]];
        for i in &indices[sheet.clone()] {
            let at = u16::from_le_bytes([i[0], i[1]]) as usize * VERTEX_SIZE + 12;
            for axis in 0..2 {
                let from = at + axis * 4;
                let v = f32::from_le_bytes(vertices[from..from + 4].try_into().unwrap());
                seen[0][axis] = seen[0][axis].min(v);
                seen[1][axis] = seen[1][axis].max(v);
            }
        }
        // All of the picture, and nothing beside it.
        for axis in 0..2 {
            assert!(seen[0][axis].abs() < 2e-3 && (seen[1][axis] - 1.0).abs() < 2e-3, "{seen:?}");
        }
    }
}

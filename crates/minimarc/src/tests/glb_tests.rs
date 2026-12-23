use super::*;

const CRT: &[u8] = include_bytes!("../../models/crt.glb");

#[test]
fn only_the_textured_meshes_are_taken() {
    let mesh = mesh(CRT).unwrap();
    assert_eq!(mesh.vertices.len(), 15152 + 93);
    assert_eq!(mesh.indices.len(), 44802 + 276);
    assert!(
        mesh.indices
            .iter()
            .all(|&i| (i as usize) < mesh.vertices.len())
    );
    let glowing = mesh.vertices.iter().filter(|v| v.glow.y > 0.5);
    assert_eq!(glowing.count(), 93);
}

#[test]
fn the_c64s_keys_are_on_its_case() {
    let c64 = mesh(include_bytes!("../../../../models/c64/c64.glb")).unwrap();
    assert_eq!(c64.vertices.len(), 19616);
    assert_eq!(c64.parts.len(), 67);
    assert_eq!(c64.parts.last().unwrap().vertices.end, 19616);
    let space = c64.parts.iter().find(|p| p.name == "Key_SPACE").unwrap();
    assert!((space.rotation * Vec3::Y).z > 0.1);
    let top = c64.vertices.iter().map(|v| v.position.y);
    // The number row, on the tilted plate.
    assert!((top.fold(0.0, f32::max) - 0.0804).abs() < 1e-3);
    assert!(
        c64.vertices
            .iter()
            .all(|v| (v.normal.length() - 1.0).abs() < 1e-3)
    );
}

#[test]
fn the_mouse_has_its_textures() {
    let file = include_bytes!("../../../../models/a1352/a1352.glb");
    assert_eq!(mesh(file).unwrap().parts.len(), 3);
    let textures = textures(file).unwrap();
    assert_eq!((textures.color_size, textures.normal_size), (2048, 2048));
}

#[test]
fn every_level_of_a_texture_is_half_the_last() {
    let image: Vec<u8> = (0..4 * 4)
        .flat_map(|i| [if i % 4 < 2 { 0 } else { 200 }, 8, 0, 255])
        .collect();
    let levels = with_levels(image, 4);
    assert_eq!(levels.len(), (16 + 4 + 1) * 4);
    assert_eq!(levels[16 * 4..][..8], [0, 8, 0, 255, 200, 8, 0, 255]);
    assert_eq!(levels[20 * 4..], [100, 8, 0, 255]);
}

#[test]
fn a_broken_model_is_an_error() {
    assert!(mesh(&CRT[..10]).is_err());
    assert!(mesh(&CRT[..1000]).is_err());
}

use super::*;

const CRT: &[u8] = include_bytes!("../../models/crt.glb");

#[test]
fn only_the_textured_meshes_are_taken() {
    let mesh = mesh(CRT).unwrap();
    assert_eq!(mesh.vertices.len(), 15152 + 93);
    assert_eq!(mesh.indices.len(), 44802 + 276);
    assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
    let glowing = mesh.vertices.iter().filter(|v| v.glow.y > 0.5);
    assert_eq!(glowing.count(), 93);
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

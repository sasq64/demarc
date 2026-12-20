use super::*;

static SCENE: LazyLock<Scene> = LazyLock::new(Scene::new);

fn nearest(at: Vec3, normal: Vec3) -> usize {
    (0..SCENE.positions.len())
        .filter(|&i| SCENE.normals[i].dot(normal) > 0.9)
        .min_by(|&a, &b| {
            let distance = |i: usize| SCENE.positions[i].distance(at);
            distance(a).total_cmp(&distance(b))
        })
        .unwrap()
}

#[test]
fn triangles_face_the_way_of_their_normal() {
    for t in SCENE.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| SCENE.positions[t[i] as usize]);
        assert!((b - a).cross(c - a).dot(SCENE.normals[t[0] as usize]) > 0.0);
    }
}

#[test]
fn the_screen_lights_what_is_in_front_of_it() {
    let mut light = Vec::new();
    SCENE.light(&[Vec3::ONE; PATCH_COUNT], &mut light);
    let at = |x, y, z, normal| light[nearest(Vec3::new(x, y, z), normal)].x;
    let front = at(0.0, -0.45, -0.8, Vec3::Y);
    let side = at(0.8, -0.45, -0.8, Vec3::Y);
    let behind = at(0.0, -0.45, -1.55, Vec3::Y);
    assert!(front > 2.0 * side && side > 2.0 * behind && behind > 0.0);
    // Under the table only what bounces off the room gets there.
    assert!(at(0.0, -1.2, -0.8, Vec3::Y) < 0.1 * front);
    // A white screen does not light more than itself.
    assert!(light.iter().all(|l| l.x < SCREEN_GAIN * 1.2));
}

#[test]
fn a_patch_lights_its_own_side() {
    let mut patches = [Vec3::ZERO; PATCH_COUNT];
    patches[PATCHES.0] = Vec3::X;
    let mut light = Vec::new();
    SCENE.light(&patches, &mut light);
    let left = light[nearest(Vec3::new(-0.3, -0.1, -0.93), Vec3::X)];
    let right = light[nearest(Vec3::new(0.3, -0.1, -0.93), Vec3::NEG_X)];
    assert!(left.x > 4.0 * right.x);
    assert!(left.x > 10.0 * left.y);
}

#[test]
fn patches_take_the_colors_under_them() {
    let red = u32::from_ne_bytes([255, 0, 0, 255]);
    let blue = u32::from_ne_bytes([0, 0, 255, 255]);
    let pixels: Vec<u32> = (0..384 * 272)
        .map(|i| if i % 384 < 192 { red } else { blue })
        .collect();
    let colors = Colors::new(384, 272, &pixels);
    let size = (400, 300);
    let full = colors.patches(size, (0.0, 0.0, 400.0, 300.0), [0.0, 0.0, 1.0, 1.0]);
    assert!(full[0].distance(Vec3::X) < 1e-3 && full[3].distance(Vec3::Z) < 1e-3);
    // Only the right half of the frame, on the right half of the screen.
    let half = colors.patches(size, (200.0, 0.0, 200.0, 300.0), [0.5, 0.0, 0.5, 1.0]);
    assert_eq!(half[0], Vec3::ZERO);
    assert!(half[2].distance(Vec3::Z) < 1e-3);
}

#[test]
fn the_view_ends_at_its_tangents() {
    let eye = Vec3::new(0.1, 0.2, 0.3);
    let m = view_projection(eye, Quat::IDENTITY, [-1.0, 0.5, 0.8, -1.2], 0.1);
    let corner = m.project_point3(eye + Vec3::new(1.0, 1.6, -2.0));
    assert!(corner.distance(Vec3::new(1.0, 1.0, 0.05)) < 1e-4);
    let corner = m.project_point3(eye + Vec3::new(-0.1, -0.12, -0.1));
    assert!(corner.distance(Vec3::new(-1.0, -1.0, 1.0)) < 1e-4);
}

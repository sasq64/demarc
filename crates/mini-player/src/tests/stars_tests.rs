use super::*;

#[test]
fn the_star_shader_validates() {
    use wgpu::naga;
    let module = naga::front::wgsl::parse_str(STARS_WGSL).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn the_camera_moves_along_forward_and_wraps() {
    let mut camera = Camera {
        position: [0.0, 0.5, 0.0],
        right: [0.0, 0.0, 1.0],
        up: [0.0, 1.0, 0.0],
        forward: [-1.0, 0.0, 0.0],
    };
    camera.advance(1.0);
    assert!((camera.position[0] - (1.0 - SPEED)).abs() < 1e-9);
    assert_eq!(camera.position[1..], [0.5, 0.0]);
    assert_eq!(camera.uniform(1, 1).len(), 80);
}

#[test]
fn all_in_view_fits_the_cubes_sphere() {
    for (w, h) in [
        (1920.0, 1200.0),
        (1200.0, 1920.0),
        (1076.0, 1200.0),
        (1080.0, 2640.0),
    ] {
        let (ahead, far) = reach(w, h);
        let corner = f64::hypot(w, h) / f64::min(w, h);
        for i in 0..=100 {
            let angle = corner.atan() * i as f64 / 100.0;
            let d = f64::hypot(far * angle.sin(), far * angle.cos() - ahead);
            assert!(d <= 0.5 + 1e-9, "{w}x{h}: {d}");
        }
    }
}

use super::*;

#[test]
fn a_vertex_goes_with_its_joints() {
    let mut rest = [Pose::IDENTITY; JOINTS];
    rest[1].position = Vec3::X;
    let vertex = |weights| Vertex {
        position: Vec3::X * 2.0,
        normal: Vec3::X,
        joints: [1, 0, 0, 0],
        weights,
    };
    let mesh = Mesh {
        rest,
        vertices: vec![
            vertex([1.0, 0.0, 0.0, 0.0]),
            vertex([0.5, 0.5, 0.0, 0.0]),
        ],
        indices: Vec::new(),
    };
    let same = mesh.bend(&rest);
    assert!(same.iter().all(|v| v[0].distance(Vec3::X * 2.0) < 1e-5));

    let mut joints = rest;
    joints[1].rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let bent = mesh.bend(&joints);
    assert!(bent[0][0].distance(Vec3::new(1.0, 1.0, 0.0)) < 1e-5);
    assert!(bent[0][1].distance(Vec3::Y) < 1e-5);
    assert!(bent[1][0].distance(Vec3::new(1.5, 0.5, 0.0)) < 1e-5);
}

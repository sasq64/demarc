use super::*;

/// A triangle with a base `wide` and as high, moved by `at`, with a picture or a colour.
pub(crate) fn glb(wide: f32, at: [f32; 3], png: Option<&[u8]>) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let corners = [[0.0, 0.0, 0.0], [wide, 0.0, 0.0], [0.0, wide, 0.0_f32]];
    bin.extend(corners.iter().flatten().flat_map(|v| v.to_le_bytes()));
    bin.extend([[0.0, 1.0], [1.0, 1.0], [0.0, 0.0_f32]].iter().flatten().flat_map(|v| v.to_le_bytes()));
    bin.extend([0_u16, 1, 2, 0].iter().flat_map(|v| v.to_le_bytes()));
    let start = bin.len();
    bin.extend(png.unwrap_or_default());
    bin.resize(bin.len().next_multiple_of(4), 0);
    let (view, picture, base) = match png {
        Some(png) => (
            format!(",{{\"buffer\":0,\"byteOffset\":{start},\"byteLength\":{}}}", png.len()),
            r#""images":[{"bufferView":3,"mimeType":"image/png"}],"textures":[{"source":0}],"#,
            r#""baseColorTexture":{"index":0}"#,
        ),
        None => (String::new(), "", r#""baseColorFactor":[1.0,0.0,0.0,1.0]"#),
    };
    let [x, y, z] = at;
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
        "nodes":[{{"translation":[{x},{y},{z}],"children":[1]}},{{"mesh":0}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"TEXCOORD_0":1}},"indices":2,"material":0}}]}}],
        "materials":[{{"doubleSided":true,"pbrMetallicRoughness":{{{base}}}}}],{picture}
        "accessors":[
        {{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[{wide},{wide},0]}},
        {{"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}},
        {{"bufferView":2,"componentType":5123,"count":3,"type":"SCALAR"}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":24}},
        {{"buffer":0,"byteOffset":60,"byteLength":6}}{view}],
        "buffers":[{{"byteLength":{}}}]}}"#,
        bin.len()
    );
    while json.len() % 4 > 0 {
        json.push(' ');
    }
    let mut out = b"glTF".to_vec();
    let total = 12 + 8 + json.len() + 8 + bin.len();
    out.extend([2, total as u32, json.len() as u32].iter().flat_map(|v| v.to_le_bytes()));
    out.extend(b"JSON");
    out.extend(json.as_bytes());
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

fn png() -> Vec<u8> {
    let image = RgbaImage::from_fn(16, 16, |_, y| Rgba(if y < 8 { [0, 255, 0, 255] } else { [0, 0, 255, 255] }));
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn it_stands_on_its_foot_with_both_sides() {
    let Prop { shape, bounds, .. } = Prop::read(&glb(0.04, [5.0, 1.0, -2.0], None)).unwrap();
    assert!((bounds.min - Vec3::new(-0.02, 0.0, -0.0005)).abs().max_element() < 1e-5);
    assert!((bounds.max - Vec3::new(0.02, 0.04, 0.0005)).abs().max_element() < 1e-5);
    assert_eq!(shape.positions.len(), 6);
    for corners in shape.indices.as_chunks::<3>().0 {
        let [a, b, c] = corners.map(|i| shape.positions[i as usize]);
        assert!((b - a).cross(c - a).dot(shape.normals[corners[0] as usize]) > 0.0);
    }
}

#[test]
fn it_has_its_picture_or_its_colour() {
    let has = |prop: &Prop, color: [u8; 4]| prop.picture.pixels.as_chunks::<4>().0.contains(&color);
    let red = Prop::read(&glb(0.04, [0.0; 3], None)).unwrap();
    assert!(has(&red, [255, 0, 0, 255]));
    let drawn = Prop::read(&glb(0.04, [0.0; 3], Some(&png()))).unwrap();
    assert!(has(&drawn, [0, 255, 0, 255]) && has(&drawn, [0, 0, 255, 255]));
}

#[test]
fn what_is_too_large_or_broken_is_an_error() {
    assert!(Prop::read(&glb(2.0, [0.0; 3], None)).is_err());
    let whole = glb(0.04, [0.0; 3], Some(&png()));
    for end in [0, 10, 100, whole.len() - 40] {
        assert!(Prop::read(&whole[..end]).is_err());
    }
}

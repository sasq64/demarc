// A white icon with a dark edge: red is how much of a pixel the icon covers, green what it has with the edge.

@group(0) @binding(0) var image: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32(index >> 1u), f32(index & 1u)) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let cover = textureLoad(image, vec2<i32>(at.xy), 0).rg;
    return vec4<f32>(cover.rrr, max(cover.r, cover.g * 0.8));
}

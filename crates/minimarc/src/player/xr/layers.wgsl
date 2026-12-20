struct Layer {
    matrix: mat4x4<f32>,
    // How much of the texture is used.
    part: vec4<f32>,
};

@group(0) @binding(0) var<uniform> layer: Layer;
@group(0) @binding(1) var image: texture_2d<f32>;
@group(0) @binding(2) var image_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let at = vec4<f32>(uv.x - 0.5, 0.5 - uv.y, 0.0, 1.0);
    return VertexOutput(layer.matrix * at, uv);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(image, image_sampler, in.uv * layer.part.xy);
}

// White with a black edge.
@fragment
fn fragment_cross(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = abs(in.uv - 0.5) * 2.0;
    let thin = min(at.x, at.y);
    let long = max(at.x, at.y);
    if thin > 0.2 {
        discard;
    }
    let white = f32(thin < 0.1 && long < 0.9);
    return vec4<f32>(vec3<f32>(white), 1.0);
}

// The pointer's dot, and stretched out its beam: white, fading to the edge.

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32(index >> 1u), f32(index & 1u)) * 4.0 - 1.0;
    return VertexOutput(vec4<f32>(uv, 0.0, 1.0), uv);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(1.0 - smoothstep(0.5, 0.95, length(in.uv)));
}

// A cube of stars, one unit wide, that repeats in every direction.

struct Camera {
    position: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    // Window size in pixels, how far ahead the cube's centre is, and how far
    // a star is seen.
    window: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: Camera;

// Width of a star at SIZE_AT, as a fraction of the short side.
const SIZE: f32 = 0.005;
const MIN_PIXELS: f32 = 3.0;
const NEAR: f32 = 0.01;
const FALLOFF: f32 = 0.5;
// Distance at which a star has SIZE.
const SIZE_AT: f32 = 0.5;

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) light: f32,
}

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn unit(v: u32) -> f32 {
    return f32(v >> 8u) / 16777216.0;
}

@vertex
fn vertex(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) star: u32,
) -> Varyings {
    let a = pcg(star);
    let b = pcg(a);
    let c = pcg(b);
    let home = vec3<f32>(unit(a), unit(b), unit(c));
    let far = camera.window.w;
    let ahead = camera.forward.xyz * camera.window.z;
    let rel = fract(home - camera.position.xyz - ahead + 0.5) - 0.5 + ahead;
    let z = dot(rel, camera.forward.xyz);
    let distance = length(rel);

    var out: Varyings;
    out.corner = vec2<f32>(f32(vertex & 1u), f32(vertex >> 1u)) * 2.0 - 1.0;
    if z < NEAR || distance >= far {
        out.position = vec4<f32>(2.0, 2.0, 0.0, 1.0);
        return out;
    }
    let side = min(camera.window.x, camera.window.y);
    let center = vec2<f32>(dot(rel, camera.right.xyz), dot(rel, camera.up.xyz)) / z;
    //let wanted = SIZE * side / z;
    let wanted = SIZE * side * pow(SIZE_AT / z, FALLOFF);
    let pixels = max(wanted, MIN_PIXELS);
    // What a star is too small to show in size shows in brightness.
    let f = distance / far;
    out.light = (1.0 - f * f * f * f) * min(wanted / pixels, 1.0);
    out.position = vec4<f32>(
        (center * side + out.corner * pixels) / camera.window.xy, 0.0, 1.0
    );
    return out;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let light = in.light * max(1.0 - dot(in.corner, in.corner), 0.0);
    return vec4<f32>(vec3<f32>(light), 1.0);
}

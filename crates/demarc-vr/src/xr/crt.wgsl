// The picture on the monitor, after ../../crt.wgsl: one entry point for each
// mip level, so the phosphors come out when the eye is close. All have the same
// mean brightness, or the picture would change with the distance.

// Leaves room for the lit phosphors to be brighter than the rest.
const WHITE: f32 = 0.85;
// See `Settings::black_frames`. Full white has no room for more than 2.
override GAIN: f32 = 1.0;
// Pixels from one red stripe to the next on the finest level.
const TRIAD: u32 = 6u;
// Less on the next one, which the compositor may shrink to half.
const STRIPES: f32 = 0.5;

fn beam(uv: vec2<f32>) -> vec3<f32> {
    let b = block(uv);
    let top = h3(tap(b, -1.0, -1.0), tap(b, 0.0, -1.0), tap(b, 1.0, -1.0), b.d.x, HARD_PIX);
    let mid = h5(tap(b, -2.0, 0.0), tap(b, -1.0, 0.0), tap(b, 0.0, 0.0), tap(b, 1.0, 0.0),
        tap(b, 2.0, 0.0), b.d.x, HARD_PIX);
    let bot = h3(tap(b, -1.0, 1.0), tap(b, 0.0, 1.0), tap(b, 1.0, 1.0), b.d.x, HARD_PIX);
    let fw = abs(dpdy(uv.y)) * b.size.y;
    // A quarter line down: with two pixels to a line, one is on it and one between.
    let y = b.d.y + 0.25 + fw * vec4<f32>(-0.375, -0.125, 0.125, 0.375);
    let wt = scan(y - 1.0);
    let wm = scan(y);
    let wb = scan(y + 1.0);
    let even = mix(vec4<f32>(1.0), SCAN_MEAN / (wt + wm + wb), smoothstep(0.55, 0.75, fw)) * 0.25;
    let w = vec3<f32>(dot(wt, even), dot(wm, even), dot(wb, even));
    let lines = w.x + w.y + w.z;
    let color = min((top * w.x + mid * w.y + bot * w.z) / lines, vec3<f32>(1.0)) * WHITE * GAIN;
    // Where a line would be brighter than white, less of it and more between.
    let flat = saturate((1.0 - 1.0 / max(color, vec3<f32>(1.0))) / (1.0 - SCAN_MEAN));
    return min(color * mix(vec3<f32>(lines), vec3<f32>(SCAN_MEAN), flat), vec3<f32>(1.0));
}

// Light of mean `v` from a surface of which `share` is lit: what the lit part
// cannot give comes from the rest.
fn phosphor(v: vec3<f32>, lit: vec3<f32>, share: f32) -> vec3<f32> {
    let on = min(v / share, vec3<f32>(1.0));
    let off = (v - share * on) / (1.0 - share);
    return mix(off, on, lit);
}

fn stripe(i: u32) -> vec3<f32> {
    return vec3<f32>(vec3<u32>(i) == vec3<u32>(0u, 1u, 2u));
}

// Here the texture is what `fragment_lines` made, for the finest two levels.
@fragment
fn fragment_slots(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = vec2<u32>(in.position.xy);
    // Every other triad is half a slot down.
    let row = (p.y + (p.x / TRIAD % 2u) * (TRIAD / 2u)) % TRIAD;
    let lit = stripe(p.x % TRIAD / 2u) * f32(row != 0u);
    let uv = in.position.xy * 0.5 / vec2<f32>(textureDimensions(screen_texture));
    let v = textureSampleLevel(screen_texture, texture_sampler, uv, 0.0).rgb;
    return vec4<f32>(phosphor(v, lit, 5.0 / 18.0), 1.0);
}

@fragment
fn fragment_stripes(in: VertexOutput) -> @location(0) vec4<f32> {
    let v = textureLoad(screen_texture, vec2<u32>(in.position.xy), 0).rgb;
    let lit = stripe(u32(in.position.x) % 3u);
    return vec4<f32>(mix(v, phosphor(v, lit, 1.0 / 3.0), STRIPES), 1.0);
}

@fragment
fn fragment_lines(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(beam(in.uv), 1.0);
}

// The mean of the frame under a pixel.
fn box(uv: vec2<f32>) -> vec3<f32> {
    let step = vec2<f32>(dpdx(uv.x), dpdy(uv.y)) * 0.25;
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < 16u; i++) {
        let at = uv + (vec2<f32>(f32(i % 4u), f32(i / 4u)) - 1.5) * step;
        sum += textureSampleLevel(screen_texture, texture_sampler, at, 0.0).rgb;
    }
    return sum / 16.0;
}

@fragment
fn fragment_small(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(box(in.uv) * SCAN_MEAN * WHITE * GAIN, 1.0);
}

@fragment
fn fragment_small_plain(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(box(in.uv), 1.0);
}

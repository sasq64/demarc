// Timothy Lottes' public-domain CRT shader (system/shaders/lottes.wgsl), cut
// down for phone GPUs. The frame texture is sRGB, so sampling linearizes; the
// scanlines and a 3x5 bloom share one 3x5 block of fetches. One entry point
// per filter: a branch would make all of them pay for the biggest.

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// uv offset and scale of the part of the frame on screen.
@group(0) @binding(2) var<uniform> crop: vec4<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32(index >> 1u), f32(index & 1u)) * 2.0;
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return VertexOutput(clip, crop.xy + uv * crop.zw);
}

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;

const HARD_SCAN: f32 = -8.0;
// Mean of the scanline profile over a line.
const SCAN_MEAN: f32 = 0.576;
const HARD_PIX: f32 = -3.0;
const MASK_DARK: f32 = 0.5;
const MASK_LIGHT: f32 = 1.5;

// exp2(scale * |pos|^1.5)
fn gaus(pos: f32, scale: f32) -> f32 {
    let a = abs(pos);
    return exp2(scale * a * sqrt(a));
}

fn scan(pos: vec4<f32>) -> vec4<f32> {
    let a = abs(pos);
    return exp2(HARD_SCAN * a * sqrt(a));
}

struct Block {
    base: vec2<f32>,
    d: vec2<f32>,
    size: vec2<f32>,
}

fn block(uv: vec2<f32>) -> Block {
    let size = vec2<f32>(textureDimensions(screen_texture));
    let p = uv * size;
    let base = floor(p);
    return Block(base, vec2<f32>(0.5) - (p - base), size);
}

fn tap(b: Block, x: f32, y: f32) -> vec3<f32> {
    let p = (b.base + vec2<f32>(x + 0.5, y + 0.5)) / b.size;
    return textureSampleLevel(screen_texture, texture_sampler, p, 0.0).rgb;
}

fn h3(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: f32, s: f32) -> vec3<f32> {
    let wa = gaus(d - 1.0, s);
    let wb = gaus(d, s);
    let wc = gaus(d + 1.0, s);
    return (a * wa + b * wb + c * wc) / (wa + wb + wc);
}

fn h5(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, e: vec3<f32>, f: vec3<f32>, d: f32, s: f32) -> vec3<f32> {
    let wa = gaus(d - 2.0, s);
    let wb = gaus(d - 1.0, s);
    let wc = gaus(d, s);
    let we = gaus(d + 1.0, s);
    let wf = gaus(d + 2.0, s);
    return (a * wa + b * wb + c * wc + e * we + f * wf) / (wa + wb + wc + we + wf);
}

fn mask(pos: vec2<f32>) -> vec3<f32> {
    var m = vec3<f32>(MASK_DARK);
    let x = fract(pos.x * 0.333333333);
    if x < 0.333 {
        m.r = MASK_LIGHT;
    } else if x < 0.666 {
        m.g = MASK_LIGHT;
    } else {
        m.b = MASK_LIGHT;
    }
    return m;
}

@fragment
fn fragment_plain(in: VertexOutput) -> @location(0) vec4<f32> {
    // Nearest texel, unfiltered.
    let size = textureDimensions(screen_texture);
    let p = min(vec2<u32>(max(in.uv * vec2<f32>(size), vec2<f32>(0.0))), size - 1u);
    return vec4<f32>(textureLoad(screen_texture, p, 0).rgb, 1.0);
}

@fragment
fn fragment_normal(in: VertexOutput) -> @location(0) vec4<f32> {
    let b = block(in.uv);
    let top = h3(tap(b, -1.0, -1.0), tap(b, 0.0, -1.0), tap(b, 1.0, -1.0), b.d.x, HARD_PIX);
    let mid = h5(tap(b, -2.0, 0.0), tap(b, -1.0, 0.0), tap(b, 0.0, 0.0), tap(b, 1.0, 0.0),
        tap(b, 2.0, 0.0), b.d.x, HARD_PIX);
    let bot = h3(tap(b, -1.0, 1.0), tap(b, 0.0, 1.0), tap(b, 1.0, 1.0), b.d.x, HARD_PIX);
    let fw = abs(dpdy(in.uv.y)) * b.size.y;
    // Four heights within the pixel, or the scanlines beat with the pixel rows.
    let y = b.d.y + fw * vec4<f32>(-0.375, -0.125, 0.125, 0.375);
    let wt = scan(y - 1.0);
    let wm = scan(y);
    let wb = scan(y + 1.0);
    // Too few pixels per line for scanlines: an even brightness instead.
    let even = mix(vec4<f32>(1.0), SCAN_MEAN / (wt + wm + wb), smoothstep(0.4, 0.6, fw));
    let m = mask(in.position.xy * 1.000001);
    // Each is clipped on its own: clipping the average brings the beat back.
    let one = vec3<f32>(1.0);
    let color = min((top * wt.x + mid * wm.x + bot * wb.x) * even.x * m, one)
        + min((top * wt.y + mid * wm.y + bot * wb.y) * even.y * m, one)
        + min((top * wt.z + mid * wm.z + bot * wb.z) * even.z * m, one)
        + min((top * wt.w + mid * wm.w + bot * wb.w) * even.w * m, one);
    // Linear out; the sRGB render target encodes on write.
    return vec4<f32>(color * 0.25, 1.0);
}

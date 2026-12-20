struct Uniforms {
    view_projection: mat4x4<f32>,
    // The screen's width and height, 1 when it shows a picture, and 1 when it is
    // off. With neither it is black.
    screen: vec4<f32>,
    // Where the eye is, and 1 in the real room.
    eye: vec4<f32>,
    dirt_light: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var dirt: texture_2d<f32>;
@group(0) @binding(2) var dirt_sampler: sampler;

struct Surface {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) light: vec3<f32>,
};

@vertex
fn vertex(
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) light: vec3<f32>,
) -> Surface {
    return Surface(u.view_projection * vec4<f32>(position, 1.0), color, light);
}

// Keeps dark gradients from banding: less than one step of sRGB.
fn dither(color: vec3<f32>, pos: vec2<f32>) -> vec3<f32> {
    let noise = fract(52.9829189 * fract(dot(pos, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let c = max(sqrt(color) + noise / 255.0, vec3<f32>(0.0));
    return c * c;
}

@fragment
fn fragment(in: Surface) -> @location(0) vec4<f32> {
    let lit = in.color * in.light;
    // Keeps what is next to the screen from outshining it.
    let color = lit / (1.0 + 0.6 * lit);
    return vec4<f32>(dither(color, in.position.xy), 1.0);
}

struct Glass {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn glass_vertex(@location(0) position: vec3<f32>, @location(1) at: vec2<f32>) -> Glass {
    return Glass(u.view_projection * vec4<f32>(position, 1.0), at);
}

const GLASS: vec3<f32> = vec3<f32>(0.004, 0.0045, 0.0045);

// A hole to see the picture's layer through, with round corners.
@fragment
fn glass_fragment(in: Glass) -> @location(0) vec4<f32> {
    let corner = u.screen.x * 0.04;
    let d = abs(in.at) - u.screen.xy * 0.5 + corner;
    let edge = length(max(d, vec2<f32>(0.0))) - corner;
    let inside = 1.0 - smoothstep(-0.001, 0.0, edge);
    return vec4<f32>(GLASS * inside * u.screen.w, 1.0 - inside * u.screen.z);
}

struct Panel {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) world: vec3<f32>,
};

@vertex
fn panel_vertex(@location(0) position: vec3<f32>, @location(1) at: vec2<f32>) -> Panel {
    return Panel(u.view_projection * vec4<f32>(position, 1.0), at, position);
}

const DIRT: vec3<f32> = vec3<f32>(0.8, 0.77, 0.72);
// Less than plain glass: the tube has a coating.
const REFLECTANCE: f32 = 0.015;

// The glass in front of the picture: its dirt, and a faint shine of the room.
@fragment
fn panel_fragment(in: Panel) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(0.5, 0.5) + in.at / u.screen.xy * vec2<f32>(1.0, -1.0);
    let cover = textureSample(dirt, dirt_sampler, uv).r;
    let view = normalize(in.world - u.eye.xyz);
    let shine = REFLECTANCE + (1.0 - REFLECTANCE) * pow(1.0 - min(abs(view.z), 1.0), 5.0);
    let room = mix(vec3<f32>(0.02), vec3<f32>(0.5 + 0.3 * view.y), u.eye.w);
    let color = DIRT * u.dirt_light.rgb * cover + room * shine * (1.0 - cover);
    return vec4<f32>(dither(color, in.position.xy), 1.0 - (1.0 - cover) * (1.0 - shine));
}

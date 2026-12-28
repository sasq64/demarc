struct Uniforms {
    view_projection: mat4x4<f32>,
    // The screen's width and height, 1 when it shows a picture, and 1 when it is
    // off. With neither it is black.
    screen: vec4<f32>,
    // Where the eye is, and 1 in the real room.
    eye: vec4<f32>,
    // And how strong the room's own light is, 1 being the usual. In the drawn room the
    // lamp's, 0 when it is off.
    dirt_light: vec4<f32>,
    // The colour of each part of the screen, as a lamp.
    patches: array<vec4<f32>, 12>,
    // The desk's top: its back left corner and how high it is, and its size.
    desk: vec4<f32>,
    desk_size: vec4<f32>,
    // What light there is with the lamp off.
    night: vec4<f32>,
    // How much more of it comes from where, as the thing that is drawn sees it.
    towards: vec4<f32>,
    // The colour of what is drawn, where its plastic takes one, and 1 when it is pointed at.
    tint: vec4<f32>,
    // The lamp's bulb and the middle of the screen, as the thing that is drawn sees them.
    bulb: vec4<f32>,
    screen_at: vec4<f32>,
    // The mean of `patches`.
    picture: vec4<f32>,
    // In a party's hall: the picture's light where the lightmap's alpha is 1, and 1.
    hall: vec4<f32>,
    // In the drawn room: what 1 in each channel of the lightmap is, 0 for a light that is off.
    lamps: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var dirt: texture_2d<f32>;
@group(0) @binding(2) var dirt_sampler: sampler;
@group(0) @binding(3) var repeat_sampler: sampler;
@group(0) @binding(4) var desk_shade: texture_2d<f32>;

// Keeps dark gradients from banding: less than one step of sRGB.
fn dither(color: vec3<f32>, pos: vec2<f32>) -> vec3<f32> {
    let noise = fract(52.9829189 * fract(dot(pos, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let c = max(sqrt(color) + noise / 255.0, vec3<f32>(0.0));
    return c * c;
}

fn surface(lit: vec3<f32>, pos: vec2<f32>) -> vec4<f32> {
    // Keeps what is next to the screen from outshining it.
    let color = lit / (1.0 + 0.6 * lit);
    return vec4<f32>(dither(color, pos), 1.0);
}

@group(1) @binding(0) var colors: texture_2d<f32>;
@group(1) @binding(1) var normals: texture_2d<f32>;

struct Object {
    @builtin(position) position: vec4<f32>,
    @location(0) glow: vec3<f32>,
    @location(1) light: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tangent: vec4<f32>,
    // 1 where `Uniforms::tint` colours it. Of paper from -0.5 to -1, by how glossy it is.
    @location(5) tinted: f32,
    @location(6) at: vec3<f32>,
    // The lamp's share of `light`.
    @location(7) lamp: vec3<f32>,
    @location(8) metal: f32,
};

// What 1 in `ambient` stands for, as in `scene.rs`.
const AMBIENT_MAX: f32 = 16.0;

@vertex
fn object_vertex(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) glow: vec4<f32>,
    @location(5) a: vec4<f32>,
    @location(6) b: vec4<f32>,
    @location(7) c: vec4<f32>,
    @location(8) ambient: vec4<f32>,
    @location(9) tint: vec4<f32>,
) -> Object {
    let own = ambient.rgb * AMBIENT_MAX * u.dirt_light.w;
    let light = u.night.rgb + own + tint.rgb * from_screen(a, b, c);
    let at = u.view_projection * vec4<f32>(position, 1.0);
    return Object(at, glow.rgb, light, normal.xyz, uv, tangent, normal.w, position, own, glow.a);
}

// The setup picker's lamp, which is at `Uniforms::bulb`.
const VOID_LAMP: vec3<f32> = vec3<f32>(1.45, 1.4, 1.3);

// Lit by that and by one at `screen_at`, as `picture` has it, wherever it is turned.
fn void_light(position: vec3<f32>, normal: vec3<f32>) -> array<vec3<f32>, 2> {
    let lamp = VOID_LAMP * max(dot(normal, normalize(u.bulb.xyz - position)), 0.0);
    let fill = u.picture.rgb * max(dot(normal, normalize(u.screen_at.xyz - position)), 0.0);
    return array(u.night.rgb + fill + lamp, lamp);
}

@vertex
fn void_vertex(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) glow: vec4<f32>,
) -> Object {
    let light = void_light(position, normal.xyz);
    let at = u.view_projection * vec4<f32>(position, 1.0);
    return Object(at, glow.rgb, light[0], normal.xyz, uv, tangent, normal.w, position, light[1], glow.a);
}

const STAND: vec3<f32> = vec3<f32>(0.16, 0.16, 0.17);

// The box that the computer or monitor stands on.
@vertex
fn stand_vertex(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>) -> Object {
    let light = void_light(position, normal);
    let at = u.view_projection * vec4<f32>(position, 1.0);
    return Object(at, STAND, light[0], normal, vec2<f32>(), vec4<f32>(), 0.0, position, light[1], 0.0);
}

fn from_screen(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        light += a[i] * u.patches[i].rgb + b[i] * u.patches[i + 4].rgb + c[i] * u.patches[i + 8].rgb;
    }
    return light;
}

// What is pointed at glows: in its own colour, and a little where that is black.
const POINTED: vec3<f32> = vec3<f32>(0.12, 0.2, 0.3);

fn pointed(color: vec3<f32>) -> vec3<f32> {
    return u.tint.w * POINTED * (color + 0.1);
}

// It has no textures: `glow` is its colour.
@fragment
fn plain_fragment(in: Object) -> @location(0) vec4<f32> {
    return surface(in.glow * in.light + pointed(in.glow), in.position.xy);
}

// What plastic mirrors seen from straight on, and along it: it is not smooth.
const F0: f32 = 0.04;
const F90: f32 = 0.2;
// How strong the lamp's highlight is, and the screen's, which is wider.
const LAMP_SHINE: f32 = 2.0;
const LAMP_CAP: f32 = 3.0;
// How bright the room is in metal, away from the light and how much more towards it, and its highlights against plastic's.
const METAL_ROOM: vec2<f32> = vec2<f32>(1.3, 3.0);
const METAL_SHINE: f32 = 6.0;
const SCREEN_SHINE: f32 = 0.05;
// How glossy paper is that shines as plastic does, as in `book.rs`.
const PAPER: f32 = 0.3;
// How much of its colour newsprint has, the mattest paper, and the grey of its ink.
const NEWSPRINT: vec2<f32> = vec2<f32>(0.68, 0.045);

fn gloss_of(tinted: f32) -> f32 {
    return select(PAPER, clamp(-2.0 * tinted - 1.0, 0.0, 1.0), tinted < 0.0);
}

// Cheaper than `pow`: up close this is for half of what is seen.
fn pow4(x: f32) -> f32 {
    let y = x * x;
    return y * y;
}

// What a surface mirrors: the light around it, more at a slant, and a highlight of the lamp and of the screen.
fn shine(in: Object, normal: vec3<f32>, color: vec3<f32>) -> vec3<f32> {
    let view = normalize(u.eye.xyz - in.at);
    let facing = max(dot(normal, view), 0.0);
    let fresnel = F0 + (F90 - F0) * pow4(1.0 - facing) * (1.0 - facing);
    let gloss = gloss_of(in.tinted);
    var lamp = pow4(pow4(pow4(max(dot(normal, normalize(view + normalize(u.bulb.xyz - in.at))), 0.0))));
    // More of it in less room.
    lamp = mix(lamp, pow4(lamp), max(gloss - PAPER, 0.0) / (1.0 - PAPER));
    let to_screen = normalize(u.screen_at.xyz - in.at);
    let lit = smoothstep(0.0, 0.2, dot(normal, to_screen));
    let screen = pow4(pow4(max(dot(normal, normalize(view + to_screen)), 0.0))) * lit;
    // What is lit brightly does not have as bright a room to mirror.
    let lamp_light = in.lamp / (1.0 + LAMP_CAP * dot(in.lamp, vec3<f32>(0.3, 0.6, 0.1)));
    let around = in.light - in.lamp + lamp_light;
    let highlights = lamp * LAMP_SHINE * lamp_light + screen * SCREEN_SHINE * u.picture.rgb;
    // Glossier than plastic, it mirrors only the lights more, or all would be grey.
    let plastic = fresnel * around * min(gloss / PAPER, 1.0) + highlights * gloss / PAPER;
    if in.metal == 0.0 {
        return plastic;
    }
    // Metal mirrors in its own colour, and the room is brighter where the light comes from.
    let room = METAL_ROOM.x + METAL_ROOM.y * pow4(max(dot(reflect(-view, normal), normalize(u.towards.xyz)), 0.0));
    let metal = color * (room * around + METAL_SHINE * highlights);
    return mix(plastic, metal, in.metal);
}

// Mip levels finer than usual, for the legends of the C64's keys.
const SHARPEN: f32 = -0.75;

@fragment
fn object_fragment(in: Object) -> @location(0) vec4<f32> {
    let color = textureSampleBias(colors, dirt_sampler, in.uv, SHARPEN);
    let bump = textureSample(normals, dirt_sampler, in.uv).ra * 2.0 - 1.0;
    let normal = normalize(in.normal);
    let bitangent = cross(in.normal, in.tangent.xyz) * in.tangent.w;
    let up = sqrt(max(1.0 - dot(bump, bump), 0.0));
    let bumped = normalize(bump.x * in.tangent.xyz + bump.y * bitangent + up * normal);
    // The light of a vertex is for its own normal, so this only tells it from the texture's.
    let relief = (1.0 + dot(bumped, u.towards.xyz)) / (1.0 + dot(normal, u.towards.xyz));
    let printed = color.rgb * mix(vec3<f32>(1.0), u.tint.rgb, max(in.tinted, 0.0));
    let matt = max(1.0 - gloss_of(in.tinted) / PAPER, 0.0);
    let own = mix(printed, printed * NEWSPRINT.x + NEWSPRINT.y, matt);
    let matte = own * relief * in.light * (1.0 - in.metal);
    return surface(color.a * (matte + shine(in, bumped, own)) + in.glow + pointed(own), in.position.xy);
}

@group(1) @binding(1) var lightmap: texture_2d<f32>;
// A hall's, which is not used.
@group(1) @binding(2) var night: texture_2d<f32>;

struct Interior {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) baked_uv: vec2<f32>,
    // The screen's, and how much of the lightmap's is left.
    @location(2) light: vec4<f32>,
    @location(3) at: vec3<f32>,
};

@vertex
fn room_vertex(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) baked_uv: vec2<f32>,
    @location(3) a: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) c: vec4<f32>,
    @location(6) lamp: vec2<f32>,
) -> Interior {
    let light = from_screen(a, b, c);
    let at = u.view_projection * vec4<f32>(position, 1.0);
    return Interior(at, uv, baked_uv, vec4<f32>(light, lamp.x), position);
}

// What 1 in the lightmap stands for, from `models/room/build_room.py`.
const LIGHT_MAX: f32 = 4.0;

fn room(in: Interior, color: vec4<f32>, lamp: f32) -> vec4<f32> {
    if u.hall.w == 0.0 {
        // The last is kept as its root.
        let lit = textureSample(lightmap, repeat_sampler, in.baked_uv);
        let baked = lit.r * lamp * u.lamps[0].rgb + lit.g * u.lamps[1].rgb + lit.b * u.lamps[2].rgb
            + lit.a * lit.a * u.lamps[3].rgb;
        return surface(color.rgb * (baked * LIGHT_MAX + color.a * in.light.rgb), in.position.xy);
    }
    let level = u.dirt_light.w;
    var map = vec4<f32>(0.0);
    // Only a dimmed lamp needs both.
    if level > 0.0 {
        let lit = textureSample(lightmap, repeat_sampler, in.baked_uv);
        map = vec4<f32>(lit.rgb * lamp * level, lit.a * min(level, 1.0));
    }
    // The street's has none of these shadows.
    if level < 1.0 {
        map += textureSample(night, repeat_sampler, in.baked_uv) * (1.0 - level);
    }
    // A hall's has the share of the screen's light that gets there, as its root.
    let baked = map.rgb * LIGHT_MAX + map.a * map.a * u.hall.rgb;
    return surface(color.rgb * (baked + color.a * in.light.rgb), in.position.xy);
}

@fragment
fn room_fragment(in: Interior) -> @location(0) vec4<f32> {
    return room(in, textureSample(colors, repeat_sampler, in.uv), in.light.a);
}

// Its opposite edges must not mix.
@fragment
fn poster_fragment(in: Interior) -> @location(0) vec4<f32> {
    return room(in, textureSample(colors, dirt_sampler, in.uv), in.light.a);
}

@fragment
fn desk_fragment(in: Interior) -> @location(0) vec4<f32> {
    let shade = textureSample(desk_shade, dirt_sampler, (in.at.xz - u.desk.xz) / u.desk_size.xz).r;
    let color = textureSample(colors, repeat_sampler, in.uv);
    return room(in, color, select(in.light.a, shade, in.at.y > u.desk.y - 0.004));
}

// The street: as it looks.
@fragment
fn unlit_fragment(in: Interior) -> @location(0) vec4<f32> {
    return vec4<f32>(dither(textureSample(colors, repeat_sampler, in.uv).rgb, in.position.xy), 1.0);
}

@fragment
fn bulb_fragment(in: Interior) -> @location(0) vec4<f32> {
    let color = textureSample(colors, repeat_sampler, in.uv).rgb * min(sqrt(u.dirt_light.w), 1.0);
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
    let corner = u.screen.x * mix(0.04, 0.002, u.hall.w);
    let d = abs(in.at) - u.screen.xy * 0.5 + corner;
    let edge = length(max(d, vec2<f32>(0.0))) - corner;
    let inside = 1.0 - smoothstep(-0.001, 0.0, edge);
    return vec4<f32>(GLASS * inside * u.screen.w * u.dirt_light.w, 1.0 - inside * u.screen.z);
}

const NOTE: vec3<f32> = vec3<f32>(0.01, 0.012, 0.016);

// Text on a dark plate, the red and the alpha of its picture, where `at` is.
@fragment
fn note_fragment(in: Glass) -> @location(0) vec4<f32> {
    let color = textureSample(colors, dirt_sampler, in.at);
    let cover = color.a * mix(0.85, 1.0, color.r);
    return vec4<f32>(mix(NOTE, vec3<f32>(0.85), color.r) * cover, cover);
}

// A hole to see the UI's layer through.
@fragment
fn hole_fragment(in: Glass) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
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
    let room = mix(vec3<f32>(0.02), vec3<f32>(0.5 + 0.3 * view.y) * u.dirt_light.w, u.eye.w);
    let color = DIRT * u.dirt_light.rgb * cover + room * shine * (1.0 - cover);
    return vec4<f32>(dither(color, in.position.xy), 1.0 - (1.0 - cover) * (1.0 - shine));
}

struct Hand {
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) at: vec3<f32>,
};

@vertex
fn hand_vertex(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>) -> Hand {
    return Hand(u.view_projection * vec4<f32>(position, 1.0), normal, position);
}

const HAND: vec3<f32> = vec3<f32>(0.12, 0.15, 0.2);
const HAND_EDGE: vec3<f32> = vec3<f32>(0.65, 0.8, 1.0);

// As bright in the dark, and see-through but for its outline.
@fragment
fn hand_fragment(in: Hand) -> @location(0) vec4<f32> {
    let facing = abs(dot(normalize(in.normal), normalize(u.eye.xyz - in.at)));
    let edge = smoothstep(0.35, 0.75, 1.0 - facing);
    let color = mix(HAND * (0.4 + 0.6 * facing), HAND_EDGE, edge);
    let cover = mix(0.55, 0.95, edge);
    return vec4<f32>(color * cover, cover);
}

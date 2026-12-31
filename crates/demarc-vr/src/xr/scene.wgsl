// `render.rs` makes it f16 where the GPU has that, which the headset's does twice as fast.
alias half = f32;
alias half3 = vec3<half>;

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
    // The lamp's bulb, and the middle of the screen, as the thing that is drawn sees them, with how bright their highlights are.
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

fn noise(pos: vec2<f32>) -> half {
    return half(fract(52.9829189 * fract(dot(pos, vec2<f32>(0.06711056, 0.00583715)))) - 0.5);
}

// Keeps dark gradients from banding: less than one step of sRGB.
fn dither(color: half3, pos: vec2<f32>) -> vec3<f32> {
    let c = max(sqrt(color) + noise(pos) / 255.0, half3(0.0));
    return vec3<f32>(c * c);
}

fn surface(lit: half3, pos: vec2<f32>) -> vec4<f32> {
    // Keeps what is next to the screen from outshining it: the root of lit / (1 + 0.6 lit), then `dither`.
    let some = max(lit, half3(1e-4));
    let c = max(lit * inverseSqrt(some + 0.6 * some * some) + noise(pos) / 255.0, half3(0.0));
    return vec4<f32>(vec3<f32>(c * c), 1.0);
}

@group(1) @binding(0) var colors: texture_2d<f32>;
@group(1) @binding(1) var normals: texture_2d<f32>;

// The directions are as the normal map has them, and not of length 1.
struct Object {
    // A part that is pointed at is drawn by another pipeline than the rest.
    @invariant @builtin(position) position: vec4<f32>,
    // With `tinted`: 1 where `Uniforms::tint` colours it, of paper from -0.5 to -1, by how glossy it is. And how
    // much it is metal.
    @location(0) uv: vec4<f32>,
    // To the eye, and what makes the relief 1 where the texture is flat.
    @location(1) view: vec4<f32>,
    @location(2) to_lamp: vec3<f32>,
    @location(3) to_screen: vec3<f32>,
    @location(4) towards: vec3<f32>,
    @location(5) light: vec3<f32>,
    // The same as it is mirrored, and the lamp's share of that.
    @location(6) around: vec3<f32>,
    @location(7) lamp: vec3<f32>,
    @location(8) glow: vec3<f32>,
};

// The axes of the normal map. Where a tangent goes along the normal the map is flat, and any will do.
fn frame(normal: vec3<f32>, tangent: vec4<f32>) -> mat3x3<f32> {
    let flat = tangent.xyz - normal * dot(normal, tangent.xyz);
    let other = cross(normal, select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(normal.x) > 0.7));
    let along = normalize(select(other, flat, dot(flat, flat) > 0.01));
    return mat3x3<f32>(along, cross(normal, along) * tangent.w, normal);
}

// What is lit brightly does not have as bright a room to mirror.
fn mirrored_lamp(lamp: vec3<f32>) -> vec3<f32> {
    return lamp / (1.0 + LAMP_CAP * dot(lamp, vec3<f32>(0.3, 0.6, 0.1)));
}

// `lamp` is the lamp's share of `light`.
fn object(position: vec3<f32>, normal: vec4<f32>, tangent: vec4<f32>, uv: vec2<f32>, glow: vec4<f32>,
          light: vec3<f32>, lamp: vec3<f32>) -> Object {
    let axes = frame(normal.xyz, tangent);
    let towards = u.towards.xyz * axes;
    let mirrored = mirrored_lamp(lamp);
    return Object(
        u.view_projection * vec4<f32>(position, 1.0),
        vec4<f32>(uv, normal.w, glow.a),
        vec4<f32>((u.eye.xyz - position) * axes, 1.0 / (1.0 + towards.z)),
        (u.bulb.xyz - position) * axes,
        (u.screen_at.xyz - position) * axes,
        towards,
        light,
        light - lamp + mirrored,
        mirrored,
        glow.rgb,
    );
}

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
    let window = u.lamps[3].rgb * ambient.a * AMBIENT_MAX;
    let light = u.night.rgb + own + window + tint.rgb * from_screen(a, b, c);
    var out = object(position, normal, tangent, uv, glow, light, own);
    out.lamp *= u.bulb.w;
    return out;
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
    return object(position, normal, tangent, uv, glow, light[0], light[1]);
}

const STAND: vec3<f32> = vec3<f32>(0.16, 0.16, 0.17);

// The box that the computer or monitor stands on.
@vertex
fn stand_vertex(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>) -> Object {
    let light = void_light(position, normal);
    let flat = vec4<f32>(normal, 0.0);
    return object(position, flat, vec4<f32>(), vec2<f32>(), vec4<f32>(STAND, 0.0), light[0], light[1]);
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

fn pointed(color: half3) -> half3 {
    return half3(u.tint.w * POINTED) * (color + 0.1);
}

// It has no textures: `glow` is its colour.
@fragment
fn plain_fragment(in: Object) -> @location(0) vec4<f32> {
    return surface(half3(in.glow) * half3(in.light) + pointed(half3(in.glow)), in.position.xy);
}

// How much of what is behind it a disk box's lid hides.
const SMOKE: f32 = 0.5;

// Seen from both sides, with `glow` as its colour.
@fragment
fn smoke_fragment(in: Object) -> @location(0) vec4<f32> {
    let slant = 1.0 - abs(normalize(in.view.xyz).z);
    let mirrored = (F0 + (F90 - F0) * slant * slant * slant * slant * slant) * ROOM * in.light;
    let color = surface(half3(in.glow * in.light * SMOKE + mirrored) + pointed(half3(in.glow)), in.position.xy);
    return vec4<f32>(color.rgb, SMOKE);
}

// What plastic mirrors seen from straight on, and along it: it is not smooth.
const F0 = 0.04;
const F90 = 0.2;
// How bright the room is in it, against the light on it. A fixed share, or dark rooms turn everything grey.
const ROOM = 0.12;
// How strong the lamp's highlight is, and the screen's, which is wider.
const LAMP_SHINE = 2.0;
const LAMP_CAP: f32 = 3.0;
// How bright the room is in metal, away from the light and how much more towards it, and its highlights against plastic's.
const METAL_ROOM = vec2(1.3, 3.0);
const METAL_SHINE = 6.0;
const SCREEN_SHINE: f32 = 0.05;
// How glossy paper is that shines as plastic does, as in `book.rs`.
const PAPER = 0.3;
// How much of its colour newsprint has, the mattest paper, and the grey of its ink.
const NEWSPRINT = vec2(0.68, 0.045);

fn gloss_of(tinted: f32) -> f32 {
    return select(PAPER, clamp(-2.0 * tinted - 1.0, 0.0, 1.0), tinted < 0.0);
}

fn printed(ink: half3, mirrors: half) -> half3 {
    return mix(ink * NEWSPRINT.x + NEWSPRINT.y, ink, mirrors);
}

fn bumped(in: Object) -> half3 {
    let bump = vec2<half>(textureSample(normals, dirt_sampler, in.uv.xy).ra) * 2.0 - 1.0;
    return half3(bump, sqrt(max(1.0 - dot(bump, bump), 0.0)));
}

// Cheaper than `pow`: up close this is for half of what is seen.
fn pow4(x: half) -> half {
    let y = x * x;
    return y * y;
}

// Mip levels finer than usual, for the legends of the C64's keys.
const SHARPEN: f32 = -0.75;

const PLASTIC: i32 = 0;
const METAL: i32 = 1;
const IS_PAPER: i32 = 2;

// Lit, with what it mirrors: the light around it, more at a slant, and a highlight of the lamp and of the screen.
fn lit_object(in: Object, kind: i32, normal: half3) -> vec4<f32> {
    let color = vec4<half>(textureSampleBias(colors, dirt_sampler, in.uv.xy, SHARPEN));
    let view = half3(in.view.xyz);
    let lamp_way = half3(in.to_lamp);
    let screen_way = half3(in.to_screen);
    let towards = half3(in.towards);
    // The light of a vertex is for its own normal, so this only tells it from the texture's.
    let turned = dot(normal, towards);
    let relief = half(in.view.w) * (1.0 + turned);

    // With h between a and b, dot(n, h) is dot(n, a + b) / length(a + b), whose square is 2 + 2 dot(a, b).
    // That is 0 with the thing right between the eye and the light, which made NaN of it.
    let by_view = inverseSqrt(dot(view, view));
    let by_lamp = inverseSqrt(dot(lamp_way, lamp_way));
    let by_screen = inverseSqrt(dot(screen_way, screen_way));
    let to_view = dot(normal, view) * by_view;
    let to_lamp = max(to_view + dot(normal, lamp_way) * by_lamp, 0.0);
    let facing_screen = dot(normal, screen_way) * by_screen;
    let to_screen = max(to_view + facing_screen, 0.0);
    let lamp_h = to_lamp * to_lamp / max(2.0 + 2.0 * dot(view, lamp_way) * by_view * by_lamp, 0.01);
    let screen_h = to_screen * to_screen / max(2.0 + 2.0 * dot(view, screen_way) * by_view * by_screen, 0.01);
    let slant = 1.0 - max(to_view, 0.0);
    let fresnel = F0 + (F90 - F0) * pow4(slant) * slant;
    var lamp = pow4(pow4(lamp_h * lamp_h));
    let screen = pow4(screen_h * screen_h) * smoothstep(0.0, 0.2, facing_screen);

    var own = color.rgb;
    var mirrors = half(1.0);
    var shine = half(1.0);
    if kind == IS_PAPER {
        let gloss = half(gloss_of(in.uv.z));
        // More of it in less room.
        lamp = mix(lamp, pow4(lamp), max(gloss - PAPER, 0.0) / (1.0 - PAPER));
        shine = gloss / PAPER;
        // Glossier than plastic, it mirrors only the lights more, or all would be grey.
        mirrors = min(shine, 1.0);
        own = printed(own, mirrors);
    } else {
        own *= mix(half3(1.0), half3(u.tint.rgb), half(in.uv.z));
    }
    let around = half3(in.around);
    let highlights = shine * (lamp * LAMP_SHINE * half3(in.lamp) + screen * half3(SCREEN_SHINE * u.screen_at.w * u.picture.rgb));
    var lit = own * relief * half3(in.light) + fresnel * mirrors * ROOM * half3(in.light) + highlights;
    if kind == METAL {
        // Metal mirrors in its own colour, and the room is brighter where the light comes from.
        let mirrored = 2.0 * to_view * turned - dot(view, towards) * by_view;
        let strongest = half(inverseSqrt(dot(u.towards.xyz, u.towards.xyz)));
        let room = METAL_ROOM.x + METAL_ROOM.y * pow4(max(mirrored * strongest, 0.0));
        lit = mix(lit, own * (room * around + METAL_SHINE * highlights), half(in.uv.w));
    }
    return surface(color.a * lit + half3(in.glow) + pointed(own), in.position.xy);
}

@fragment
fn object_fragment(in: Object) -> @location(0) vec4<f32> {
    return lit_object(in, PLASTIC, bumped(in));
}

@fragment
fn metal_fragment(in: Object) -> @location(0) vec4<f32> {
    return lit_object(in, METAL, bumped(in));
}

@fragment
fn paper_fragment(in: Object) -> @location(0) vec4<f32> {
    return lit_object(in, IS_PAPER, half3(0.0, 0.0, 1.0));
}

// Paper without highlights: the pages inside, and what is in a holder.
@fragment
fn page_fragment(in: Object) -> @location(0) vec4<f32> {
    let color = vec4<half>(textureSampleBias(colors, dirt_sampler, in.uv.xy, SHARPEN));
    let mirrors = min(half(gloss_of(in.uv.z)) / PAPER, 1.0);
    let own = printed(color.rgb, mirrors);
    let lit = (own + F0 * ROOM * mirrors) * half3(in.light);
    return surface(color.a * lit + pointed(own), in.position.xy);
}

struct Cheap {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // What the texture's colour is multiplied by, and what comes on top of that where it is open to the light.
    @location(1) light: vec3<f32>,
    @location(2) shine: vec3<f32>,
    @location(3) glow: vec3<f32>,
};

// For a slower GPU: `object_vertex` and `lit_object` without the normal map, the highlights and newsprint.
@vertex
fn cheap_vertex(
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
) -> Cheap {
    let own = ambient.rgb * AMBIENT_MAX * u.dirt_light.w;
    let window = u.lamps[3].rgb * ambient.a * AMBIENT_MAX;
    let light = u.night.rgb + own + window + tint.rgb * from_screen(a, b, c);
    let around = light - own + mirrored_lamp(own);
    let view = normalize(u.eye.xyz - position);
    let facing = dot(normal.xyz, view);
    let slant = 1.0 - max(facing, 0.0);
    let gloss = gloss_of(normal.w);
    let fresnel = (F0 + (F90 - F0) * slant * slant * slant * slant * slant) * min(gloss / PAPER, 1.0);
    let towards = dot(reflect(-view, normal.xyz), normalize(u.towards.xyz));
    let room = METAL_ROOM.x + METAL_ROOM.y * pow(max(towards, 0.0), 4.0);
    let color = mix(vec3<f32>(1.0), u.tint.rgb, max(normal.w, 0.0));
    return Cheap(
        u.view_projection * vec4<f32>(position, 1.0),
        uv,
        color * mix(light, room * around, glow.a),
        fresnel * ROOM * light * (1.0 - glow.a),
        glow.rgb + u.tint.w * POINTED * 0.3,
    );
}

@fragment
fn cheap_fragment(in: Cheap) -> @location(0) vec4<f32> {
    let color = vec4<half>(textureSampleBias(colors, dirt_sampler, in.uv, SHARPEN));
    let lit = color.a * (color.rgb * half3(in.light) + half3(in.shine)) + half3(in.glow);
    return vec4<f32>(vec3<f32>(lit / (1.0 + 0.6 * lit)), 1.0);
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
        return surface(half3(color.rgb * (baked * LIGHT_MAX + color.a * in.light.rgb)), in.position.xy);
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
    return surface(half3(color.rgb * (baked + color.a * in.light.rgb)), in.position.xy);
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
    return vec4<f32>(dither(half3(textureSample(colors, repeat_sampler, in.uv).rgb), in.position.xy), 1.0);
}

@fragment
fn bulb_fragment(in: Interior) -> @location(0) vec4<f32> {
    let color = textureSample(colors, repeat_sampler, in.uv).rgb * min(sqrt(u.dirt_light.w), 1.0);
    return vec4<f32>(dither(half3(color), in.position.xy), 1.0);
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
    return vec4<f32>(dither(half3(color), in.position.xy), 1.0 - (1.0 - cover) * (1.0 - shine));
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

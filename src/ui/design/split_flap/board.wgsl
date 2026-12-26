const PI: f32 = 3.14159265;
const NO_PLATE: vec3<f32> = vec3<f32>(0.0392, 0.0392, 0.0431);
const NO_FLAP: u32 = 255u;
const TEXELS_OF_A_FLAP: u32 = 8u;

fn texel(place: u32) -> vec3<u32> {
    let slot = u_rune.tex[0];
    let wide = u32(slot.size.x);
    let at = vec2<i32>(i32(place % wide), i32(place / wide));
    let stored = textureLoad(t_tex0, vec2<i32>(slot.atlas_uv.xy) + at, 0).rgb;
    return vec3<u32>(round(rune_linear_to_srgb(stored) * 255.0));
}

fn number(texel: vec3<u32>) -> f32 {
    return f32(texel.r + texel.g * 256u);
}

struct Flap {
    left: f32,
    right: f32,
    top: f32,
    tall: f32,
    tones: vec2<u32>,
    has_corner: vec2<bool>,
    start: f32,
    turns: f32,
    inks: vec2<u32>,
    signs: u32,
    first_sign: f32,
    sign_wide: f32,
    seed: u32,
    first_of_the_signs: u32,
};

fn read_flap(at: u32) -> Flap {
    var flap: Flap;
    let a = texel(at);
    let b = texel(at + 1u);
    flap.left = number(a);
    flap.right = number(b);
    flap.top = number(texel(at + 2u));
    flap.tall = number(texel(at + 3u));
    flap.tones = vec2<u32>(b.b, a.b & 15u);
    flap.has_corner = vec2<bool>((a.b & 16u) != 0u, (a.b & 32u) != 0u);
    if (rune_param(IS_TURNING) > 0.5) {
        let c = texel(at + 4u);
        let d = texel(at + 5u);
        let e = texel(at + 6u);
        let f = texel(at + 7u);
        flap.start = number(c) / 1000.0;
        flap.turns = f32(c.b);
        flap.inks = d.rg;
        flap.signs = d.b;
        flap.first_sign = number(e) - 1000.0;
        flap.sign_wide = f32(e.b);
        flap.seed = f.r;
        flap.first_of_the_signs = f.g;
    }
    return flap;
}

fn shades(tone: u32) -> array<vec3<f32>, 4> {
    switch tone {
        case DARK: { return array<vec3<f32>, 4>(vec3<f32>(0.137, 0.137, 0.145), vec3<f32>(0.114, 0.114, 0.122), vec3<f32>(0.086, 0.086, 0.090), vec3<f32>(0.102, 0.102, 0.110)); }
        case LIGHT, LIT: { return array<vec3<f32>, 4>(vec3<f32>(0.957, 0.957, 0.949), vec3<f32>(0.914, 0.914, 0.902), vec3<f32>(0.855, 0.855, 0.843), vec3<f32>(0.894, 0.894, 0.882)); }
        case SIGNAL, ALARM: { return array<vec3<f32>, 4>(vec3<f32>(1.000, 0.416, 0.239), vec3<f32>(1.000, 0.416, 0.239), vec3<f32>(0.914, 0.341, 0.173), vec3<f32>(0.914, 0.341, 0.173)); }
        case LIKELY: { return array<vec3<f32>, 4>(vec3<f32>(0.467, 0.467, 0.478), vec3<f32>(0.424, 0.424, 0.435), vec3<f32>(0.388, 0.388, 0.400), vec3<f32>(0.388, 0.388, 0.400)); }
        case BLANK: { return array<vec3<f32>, 4>(vec3<f32>(0.118, 0.118, 0.125), vec3<f32>(0.102, 0.102, 0.110), vec3<f32>(0.082, 0.082, 0.086), vec3<f32>(0.082, 0.082, 0.086)); }
        case BLANK_ON_LIGHT: { return array<vec3<f32>, 4>(vec3<f32>(0.851, 0.851, 0.839), vec3<f32>(0.812, 0.812, 0.800), vec3<f32>(0.776, 0.776, 0.765), vec3<f32>(0.776, 0.776, 0.765)); }
        case CARD: { return array<vec3<f32>, 4>(vec3<f32>(0.957, 0.957, 0.949), vec3<f32>(0.929, 0.929, 0.918), vec3<f32>(0.886, 0.886, 0.875), vec3<f32>(0.918, 0.918, 0.906)); }
        case FACT: { return array<vec3<f32>, 4>(vec3<f32>(0.184, 0.184, 0.200), vec3<f32>(0.157, 0.157, 0.169), vec3<f32>(0.122, 0.122, 0.129), vec3<f32>(0.145, 0.145, 0.153)); }
        default: { return array<vec3<f32>, 4>(NO_PLATE, NO_PLATE, NO_PLATE, NO_PLATE); }
    }
}

fn ink(kind: u32) -> vec3<f32> {
    let at = INKS + kind * 3u;
    return as_blended(vec3<f32>(rune_param(at), rune_param(at + 1u), rune_param(at + 2u)));
}

fn as_blended(shade: vec3<f32>) -> vec3<f32> {
    return rune_from_srgb(vec4<f32>(shade, 1.0)).rgb;
}

fn is_light(tone: u32) -> bool {
    return tone == LIGHT || tone == BLANK_ON_LIGHT || tone == CARD || tone == LIT;
}

fn is_strip(tone: u32) -> bool {
    return tone == SIGNAL || tone == LIKELY || tone == BLANK || tone == BLANK_ON_LIGHT || tone == LIT;
}

fn is_hinge(tone: u32, y: f32, half: f32) -> bool {
    let is_tall = half > 28.0 * u_rune.scale;
    return (is_tall || is_strip(tone)) && abs(y) < select(0.33, 0.5, is_tall) * u_rune.scale;
}

fn ground(flap: Flap, tone: u32, x: f32, y: f32, half: f32) -> vec3<f32> {
    let point = u_rune.scale;
    var all = shades(tone);
    let down = clamp(abs(y) / half, 0.0, 1.0);
    let shade = select(mix(all[2], all[3], down), mix(all[1], all[0], down), y < 0.0);
    var color = as_blended(shade);
    let from_the_sides = vec2<f32>(x - flap.left, flap.right - x);
    if (is_hinge(tone, y, half)) {
        color = select(vec3<f32>(0.0), color * 0.28, tone == BLANK_ON_LIGHT || tone == CARD);
    }
    if (!is_strip(tone) && tone != NOTHING && abs(y) < 2.0 * point && half <= 28.0 * point) {
        let is_notch = (flap.has_corner.x && from_the_sides.x < 2.0 * point) || (flap.has_corner.y && from_the_sides.y < 2.0 * point);
        color = select(color, vec3<f32>(0.0), is_notch);
    }
    let corner = select(2.0, 1.0, is_strip(tone)) * point;
    let near = select(vec2<f32>(corner), from_the_sides, flap.has_corner);
    let inside = max(vec2<f32>(corner) - vec2<f32>(min(near.x, near.y), half - abs(y)), vec2<f32>(0.0));
    return color * clamp(corner + 0.5 - length(inside), 0.0, 1.0);
}

fn sign_between(flap: Flap, turn: u32, x: f32, y: f32) -> f32 {
    let place = floor((x - flap.first_sign) / flap.sign_wide);
    if (flap.signs == 0u || place < 0.0 || place >= f32(flap.signs)) {
        return 0.0;
    }
    let size = flap.sign_wide / WIDTH_OF_A_FLAP_FOR_EACH_POINT;
    let drawn_larger = size / SIZE_ON_THE_SHEET;
    let from_the_middle = x - flap.first_sign - (place + 0.5) * flap.sign_wide;
    let inside = vec2<f32>(CELL_WIDE / 2.0 + from_the_middle / drawn_larger, BASELINE_ON_THE_SHEET + (y - HALF_A_CAPITAL * size) / drawn_larger);
    if (any(inside < vec2<f32>(1.0)) || inside.x > CELL_WIDE - 1.0 || inside.y > CELL_TALL - 1.0) {
        return 0.0;
    }
    let mixed = flap.seed * 37u + turn * 101u + u32(place) * 59u + (flap.seed >> 3u) * turn * 13u;
    let count = select(10u, 22u, flap.first_of_the_signs > 0u);
    let sign = flap.first_of_the_signs + mixed % count;
    let cell = vec2<f32>(f32(sign % 8u) * CELL_WIDE, f32(sign / 8u) * CELL_TALL);
    let slot = u_rune.tex[1];
    let uv = (slot.atlas_uv.xy + cell + inside) / vec2<f32>(textureDimensions(t_tex1));
    let coverage = textureSampleLevel(t_tex1, s_src, uv, 0.0).a;
    return clamp((coverage - 0.5) * max(drawn_larger, 1.0) + 0.5, 0.0, 1.0);
}

fn face(flap: Flap, turn: f32, x: f32, y: f32) -> vec3<f32> {
    let half = flap.tall / 2.0;
    let is_first = turn < 0.5;
    let is_last = turn > flap.turns - 0.5;
    let tone = select(flap.tones.x, flap.tones.y, turn * 2.0 >= flap.turns);
    let kind = select(flap.inks.x, flap.inks.y, turn * 2.0 >= flap.turns);
    let color = ground(flap, tone, x, y, half);
    var coverage: f32;
    if (is_first || is_last) {
        let drawn = rune_sample(vec2<f32>(x, flap.top + half + y) / u_rune.pixel_size);
        coverage = select(drawn.r, drawn.g, is_last);
    } else {
        coverage = sign_between(flap, u32(turn), x, y);
    }
    return mix(color, ink(kind), select(coverage, 0.0, is_hinge(tone, y, half)));
}

fn angle(time: f32) -> f32 {
    if (time <= 1.0) {
        return PI * time * (0.3 + 0.7 * time);
    }
    let after = (time - 1.0) / SETTLES_FOR_TURNS;
    return PI - 0.42 * abs(sin(after * PI * 1.5)) * (1.0 - after) * (1.0 - after);
}

fn turning(flap: Flap, x: f32, y: f32) -> vec3<f32> {
    const NEARNESS: f32 = 0.30;
    let time = (rune_param(NOW) - flap.start) / rune_param(SECONDS_OF_A_TURN);
    if (flap.turns < 0.5 || time >= flap.turns + SETTLES_FOR_TURNS) {
        return face(flap, flap.turns, x, y);
    }
    if (time <= 0.0) {
        return face(flap, 0.0, x, y);
    }
    let half = flap.tall / 2.0;
    let turn = min(floor(time), flap.turns - 1.0);
    let theta = angle(time - turn);
    let out = sin(theta);
    let up = cos(theta);
    let is_above = y < 0.0;
    let v = abs(y) / half;
    let is_front = up > 0.0;
    let strength = select(1.0, 0.12, is_light(flap.tones.x) && is_light(flap.tones.y));

    if (is_above == is_front) {
        let along = v / max(abs(up) + NEARNESS * v * out, 0.0001);
        if (along <= 1.0) {
            let middle = (flap.left + flap.right) / 2.0;
            let at = vec2<f32>(middle + (x - middle) * (1.0 - NEARNESS * along * out), along * half);
            let drawn = face(flap, turn + select(1.0, 0.0, is_front), at.x, select(at.y, -at.y, is_front));
            let light = select(mix(1.0, 1.25, out), mix(1.0, 0.35, out), is_front);
            let gleam = select(0.055, 0.012, is_front) * out * (0.4 + 0.6 * along);
            let edge = smoothstep(half - 1.5 * u_rune.scale, half - 0.5 * u_rune.scale, along * half) * out;
            return drawn * mix(1.0, light, strength) + gleam + edge * vec3<f32>(0.10, 0.10, 0.105);
        }
    }
    if (is_above) {
        let still = face(flap, turn + 1.0, x, y);
        return still * mix(1.0, mix(0.35, 1.0, smoothstep(0.0, 0.8, 1.0 - up)), strength);
    }
    let still = face(flap, turn, x, y);
    let reach = max(-up, 0.0) + 0.75 * out;
    let shadow = (1.0 - smoothstep(reach - 0.45, reach + 0.1, v)) * smoothstep(0.0, 0.5, out);
    return still * (1.0 - 0.72 * strength * shadow);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let at = floor(in.uv * u_rune.pixel_size);
    if (any(at < vec2<f32>(0.0)) || any(at >= vec2<f32>(rune_param(BOARD), rune_param(BOARD + 1u)))) {
        return vec4<f32>(0.0);
    }
    let band = texel(u32(at.y)).r;
    if (band == NO_FLAP) {
        return vec4<f32>(0.0);
    }
    let across = u32(rune_param(BOARD));
    let first = texel(u32(rune_param(BOARD + 1u)) + band);
    let place = texel(u32(rune_param(FIRST_COLUMN)) + first.b * across + u32(at.x)).r;
    if (place == NO_FLAP) {
        return vec4<f32>(0.0);
    }
    let flap = read_flap(u32(rune_param(FIRST_FLAP)) + (u32(number(first)) + place) * TEXELS_OF_A_FLAP);
    let x = at.x + 0.5;
    let y = at.y + 0.5 - flap.top - flap.tall / 2.0;
    if (rune_param(IS_TURNING) > 0.5) {
        return vec4<f32>(turning(flap, x, y), 1.0);
    }
    return vec4<f32>(ground(flap, flap.tones.y, x, y, flap.tall / 2.0), 1.0);
}

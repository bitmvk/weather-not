const PI: f32 = 3.14159265;
const HALF_A_GAP: f32 = 0.5;
const CORNER: f32 = 1.3;
const HALF_A_HINGE: f32 = 0.33;

fn bytes(stored: vec3<f32>) -> vec3<u32> {
    return vec3<u32>(round(rune_linear_to_srgb(stored) * 255.0));
}

fn texel(place: u32) -> vec3<u32> {
    let slot = u_rune.tex[0];
    let wide = u32(slot.size.x);
    let at = vec2<i32>(i32(place % wide), i32(place / wide));
    return bytes(textureLoad(t_tex0, vec2<i32>(slot.atlas_uv.xy) + at, 0).rgb);
}

fn number(texel: vec3<u32>) -> u32 {
    return texel.r + texel.g * 256u;
}

fn flap_size() -> vec2<f32> {
    return vec2<f32>(1.0, 2.0) * rune_param(WIDTH_OF_A_FLAP);
}

struct Face {
    top: vec3<f32>,
    foot: vec3<f32>,
    ink: vec3<f32>,
    sign: u32,
};

fn read_face(at: u32) -> Face {
    var face: Face;
    face.top = vec3<f32>(texel(at)) / 255.0;
    face.foot = vec3<f32>(texel(at + 1u)) / 255.0;
    face.ink = vec3<f32>(texel(at + 2u)) / 255.0;
    face.sign = number(texel(at + 3u));
    return face;
}

fn ink_of_the_sign(sign: u32, at: vec2<f32>) -> f32 {
    if (sign == 0u) {
        return 0.0;
    }
    let tile = sign / SIGNS_IN_A_TILE;
    let corner = vec2<f32>(f32(tile % TILES_ACROSS), f32(tile / TILES_ACROSS)) * flap_size();
    let inside = clamp(floor(at), vec2<f32>(0.0), flap_size() - 1.0);
    let slot = u_rune.tex[1];
    let stored = textureLoad(t_tex1, vec2<i32>(slot.atlas_uv.xy + corner + inside), 0).rgb;
    let inks = rune_linear_to_srgb(stored);
    return inks[sign % SIGNS_IN_A_TILE];
}

fn plate(face: Face, at: vec2<f32>) -> vec3<f32> {
    const LOSES_TOWARDS_THE_HINGE: f32 = 0.042;
    const GAINS_BELOW_THE_HINGE: f32 = 0.034;
    let half = rune_param(WIDTH_OF_A_FLAP);
    let away = abs(at.y - half);
    let down = at.y / half;
    let upper = face.top - LOSES_TOWARDS_THE_HINGE * (0.5 + 0.5 * face.top) * down;
    let lower = face.foot + GAINS_BELOW_THE_HINGE * (0.5 + 0.5 * face.foot) * (down - 1.0);
    let ground = select(lower, upper, at.y < half);
    let printed = mix(ground, face.ink, ink_of_the_sign(face.sign, at));
    let hinge = clamp(HALF_A_HINGE * u_rune.scale + 0.5 - away, 0.0, 1.0);
    return printed * mix(1.0, rune_param(LIGHT_LEFT_ON_THE_HINGE), hinge);
}

fn inside_the_flap(at: vec2<f32>) -> f32 {
    let corner = CORNER * u_rune.scale;
    let half = flap_size() / 2.0 - HALF_A_GAP * u_rune.scale;
    let beyond = abs(at - flap_size() / 2.0) - half + corner;
    let far = length(max(beyond, vec2<f32>(0.0))) + min(max(beyond.x, beyond.y), 0.0) - corner;
    return clamp(0.5 - far, 0.0, 1.0);
}

struct Turn {
    starts: f32,
    seconds: f32,
    count: f32,
    seed: u32,
    first_sign: u32,
    count_of_signs: u32,
};

fn read_turn(at: u32) -> Turn {
    var turn: Turn;
    let when = texel(at);
    let how = texel(at + 1u);
    turn.starts = (f32(number(when)) - NOW_IN_MILLISECONDS) / 1000.0;
    turn.count = f32(when.b);
    turn.seconds = f32(how.r) / 1000.0;
    turn.seed = how.g;
    turn.first_sign = select(FIRST_LETTER, FIRST_DIGIT, how.b == 1u);
    turn.count_of_signs = select(COUNT_OF_LETTERS, COUNT_OF_DIGITS, how.b == 1u);
    return turn;
}

struct Pair {
    before: Face,
    after: Face,
};

fn face_after(faces: Pair, turn: Turn, turns: f32) -> Face {
    if (turns < 0.5) {
        return faces.before;
    }
    if (turns > turn.count - 0.5) {
        return faces.after;
    }
    var between = faces.after;
    if (turns * 2.0 < turn.count) {
        between.top = faces.before.top;
        between.foot = faces.before.foot;
        between.ink = faces.before.ink;
    }
    let mixed = turn.seed * 37u + u32(turns) * 101u + (turn.seed >> 3u) * u32(turns) * 13u;
    between.sign = turn.first_sign + mixed % turn.count_of_signs;
    return between;
}

fn angle(time: f32) -> f32 {
    if (time <= 1.0) {
        return PI * time * (0.3 + 0.7 * time);
    }
    let after = (time - 1.0) / SETTLES_FOR_TURNS;
    return PI - 0.42 * abs(sin(after * PI * 1.5)) * (1.0 - after) * (1.0 - after);
}

fn is_light(face: Face) -> bool {
    return face.foot.g > 0.6;
}

fn light_in_the_gap(ground: vec3<f32>) -> f32 {
    const BRIGHTEST_WITH_A_DARK_GAP: f32 = 0.6;
    const DARKEST_WITH_THE_SOFTEST_GAP: f32 = 0.9;
    const SOFTEST: f32 = 0.55;
    let brightest = max(ground.r, max(ground.g, ground.b));
    return SOFTEST * smoothstep(BRIGHTEST_WITH_A_DARK_GAP, DARKEST_WITH_THE_SOFTEST_GAP, brightest);
}

fn seen(face: Face, at: vec2<f32>) -> vec4<f32> {
    let light_left_in_a_gap = rune_param(LIGHT_LEFT_IN_A_GAP);
    if (light_left_in_a_gap > 0.0) {
        return vec4<f32>(plate(face, at) * mix(light_left_in_a_gap, 1.0, inside_the_flap(at)), 1.0);
    }
    let ground = select(face.foot, face.top, at.y < rune_param(WIDTH_OF_A_FLAP));
    let covers = mix(light_in_the_gap(ground), 1.0, inside_the_flap(at));
    return vec4<f32>(plate(face, at), covers);
}

fn turning(faces: Pair, turn: Turn, at: vec2<f32>) -> vec4<f32> {
    const NEARNESS: f32 = 0.30;
    let time = (rune_param(NOW) - turn.starts) / turn.seconds;
    if (time <= 0.0) {
        return seen(faces.before, at);
    }
    if (time >= turn.count + SETTLES_FOR_TURNS) {
        return seen(faces.after, at);
    }
    let half = rune_param(WIDTH_OF_A_FLAP);
    let middle = flap_size().x / 2.0;
    let y = at.y - half;
    let turns = min(floor(time), turn.count - 1.0);
    let theta = angle(time - turns);
    let out = sin(theta);
    let up = cos(theta);
    let is_above = y < 0.0;
    let v = abs(y) / half;
    let is_front = up > 0.0;
    let strength = select(rune_param(SHADE_OF_A_TURNING_LEAF), 0.12, is_light(faces.before) && is_light(faces.after));

    var still: vec4<f32>;
    if (is_above) {
        still = seen(face_after(faces, turn, turns + 1.0), at);
        still *= vec4<f32>(vec3<f32>(mix(1.0, mix(0.35, 1.0, smoothstep(0.0, 0.8, 1.0 - up)), strength)), 1.0);
    } else {
        still = seen(face_after(faces, turn, turns), at);
        let reach = max(-up, 0.0) + 0.75 * out;
        let shadow = (1.0 - smoothstep(reach - 0.45, reach + 0.1, v)) * smoothstep(0.0, 0.5, out);
        still *= vec4<f32>(vec3<f32>(1.0 - 0.72 * strength * shadow), 1.0);
    }
    if (is_above != is_front) {
        return still;
    }
    let along = v / max(abs(up) + NEARNESS * v * out, 0.0001);
    if (along > 1.0) {
        return still;
    }
    let on_the_leaf = vec2<f32>(
        middle + (at.x - middle) * (1.0 - NEARNESS * along * out),
        half + select(along, -along, is_front) * half,
    );
    let leaf = seen(face_after(faces, turn, turns + select(1.0, 0.0, is_front)), on_the_leaf);
    let light = select(mix(1.0, 1.25, out), mix(1.0, 0.35, out), is_front);
    let gleam = select(0.055, 0.012, is_front) * out * (0.4 + 0.6 * along);
    let edge = smoothstep(half - 1.5 * u_rune.scale, half - 0.5 * u_rune.scale, along * half) * out;
    let lit = leaf.rgb * mix(1.0, light, strength) + gleam + edge * vec3<f32>(0.10, 0.10, 0.105);
    let still_covers = inside_the_flap(at);
    let still_in_sight = still_covers * (1.0 - inside_the_flap(on_the_leaf));
    return vec4<f32>(mix(lit, still.rgb, still_in_sight), max(still_covers, leaf.a));
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let at = floor(in.uv * u_rune.pixel_size) + 0.5;
    let flap = floor(at / flap_size());
    let columns = rune_param(COLUMNS);
    if (any(at < vec2<f32>(0.0)) || flap.x >= columns || flap.y >= rune_param(LINES)) {
        return vec4<f32>(0.0);
    }
    let texels_of_a_flap = texel(0u).r;
    let first = 1u + (u32(flap.y) * u32(columns) + u32(flap.x)) * texels_of_a_flap;
    let is_bare = texel(first + 3u).b == 0u;
    if (is_bare) {
        return vec4<f32>(0.0);
    }
    let inside = at - flap * flap_size();
    let after = read_face(first);
    var color: vec4<f32>;
    if (texels_of_a_flap == TEXELS_OF_A_FACE || texel(first + TEXELS_OF_A_FACE).b == 0u) {
        color = seen(after, inside);
    } else {
        let before = read_face(first + TEXELS_OF_A_FACE + 2u);
        color = turning(Pair(before, after), read_turn(first + TEXELS_OF_A_FACE), inside);
    }
    let seen_by_eyes = clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return rune_from_srgb(vec4<f32>(seen_by_eyes, 1.0)) * color.a;
}

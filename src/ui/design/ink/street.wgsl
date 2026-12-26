const DOTS_IN_A_POINT: f32 = 3.0;
const DOTS_IN_A_TEXEL: i32 = 2;

fn moment() -> f32 {
    const SINCE_THE_FIRST_DROPS_FELL: f32 = 8.0;
    return u_rune.time + SINCE_THE_FIRST_DROPS_FELL;
}

fn pixels_per_point() -> f32 {
    return u_rune.scale * rune_param(ZOOM);
}

fn covered(inside: f32) -> f32 {
    return clamp(inside * pixels_per_point() + 0.5, 0.0, 1.0);
}

fn printed(at: vec2<i32>) -> vec3<f32> {
    let slot = u_rune.tex[0].atlas_uv;
    let within = clamp(at, vec2<i32>(0), vec2<i32>(slot.zw) * vec2<i32>(DOTS_IN_A_TEXEL, 1) - 1);
    let texel = textureLoad(t_tex0, vec2<i32>(slot.xy) + within / vec2<i32>(DOTS_IN_A_TEXEL, 1), 0).rgb;
    let bytes = vec3<u32>(round(rune_linear_to_srgb(texel) * 255.0));
    let left = (bytes.r << 4u) | (bytes.g >> 4u);
    let right = ((bytes.g & 15u) << 8u) | bytes.b;
    let dot = select(right, left, within.x % DOTS_IN_A_TEXEL == 0);
    let levels = vec3<f32>(vec3<u32>(dot >> 6u, (dot >> 3u) & 7u, dot & 7u));
    return rune_srgb_to_linear(levels / vec3<f32>(rune_param(SHADES), rune_param(STEPS), rune_param(STEPS)));
}

fn between_dots(at: vec2<f32>) -> vec3<f32> {
    let from = at - 0.5;
    let first = vec2<i32>(floor(from));
    let part = fract(from);
    let above = mix(printed(first), printed(first + vec2<i32>(1, 0)), part.x);
    let below = mix(printed(first + vec2<i32>(0, 1)), printed(first + vec2<i32>(1, 1)), part.x);
    return mix(above, below, part.y);
}

fn drawing(p: vec2<f32>) -> vec3<f32> {
    let dots_in_a_pixel = DOTS_IN_A_POINT / pixels_per_point();
    let at = p * DOTS_IN_A_POINT;
    var light = vec3<f32>(0.0);
    if (dots_in_a_pixel > 1.2) {
        let apart = dots_in_a_pixel * 0.25;
        for (var i = 0; i < 4; i++) {
            let side = vec2<f32>(f32(i % 2), f32(i / 2)) * 2.0 - 1.0;
            light += 0.25 * between_dots(at + side * apart);
        }
    } else {
        light = between_dots(at);
    }
    return rune_linear_to_srgb(light);
}

fn hills_of_chance(at: vec2<f32>) -> f32 {
    let corner = floor(at);
    let part = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), at - corner);
    let above = mix(chance(corner), chance(corner + vec2<f32>(1.0, 0.0)), part.x);
    let below = mix(chance(corner + vec2<f32>(0.0, 1.0)), chance(corner + vec2<f32>(1.0, 1.0)), part.x);
    return mix(above, below, part.y);
}

fn from_the_middle_of_a_line(y: f32, between: f32) -> f32 {
    return abs(fract(y / between) - 0.5) * between;
}

fn clear_of_the_temperature(p: vec2<f32>) -> f32 {
    const NEVER_NEARER: f32 = 4.0;
    const SOFTLY_OVER: f32 = 9.0;
    let left_and_top = vec2<f32>(rune_param(TEMPERATURE), rune_param(TEMPERATURE + 1u));
    let right_and_foot = vec2<f32>(rune_param(TEMPERATURE + 2u), rune_param(TEMPERATURE + 3u));
    let outside = max(max(left_and_top - p, p - right_and_foot), vec2<f32>(0.0));
    return smoothstep(NEVER_NEARER, NEVER_NEARER + SOFTLY_OVER, length(outside));
}

fn streak(p: vec2<f32>) -> f32 {
    const BETWEEN: f32 = 4.6;
    let drifting = vec2<f32>(p.x - moment() * 1.6, p.y);
    let thick = 0.65 * hills_of_chance(drifting / vec2<f32>(74.0, 19.0) + 7.0) + 0.35 * hills_of_chance(drifting / vec2<f32>(31.0, 9.0) + 90.0);
    let half_thick = 2.3 * smoothstep(0.36, 0.82, thick) * clear_of_the_temperature(p);
    let by_hand = 1.5 * sin(p.x / 41.0) + 0.5 * sin(p.x / 11.0 + p.y);
    return covered(half_thick - from_the_middle_of_a_line(p.y + by_hand, BETWEEN)) * step(0.22, half_thick);
}

fn bank(p: vec2<f32>, middle: vec2<f32>, half: vec2<f32>) -> f32 {
    const BETWEEN: f32 = 4.2;
    let from = (p - middle) / half;
    let within = 1.0 - dot(from, from);
    let ragged = 0.9 * hills_of_chance(vec2<f32>((p.x - middle.x) / 17.0, floor((p.y - middle.y) / BETWEEN + 0.5) * 3.7) + 40.0);
    let half_thick = 0.5 * BETWEEN * clamp(1.8 * (within - ragged) + 0.62, 0.0, 0.84);
    let by_hand = 0.8 * sin((p.x - middle.x) / 19.0);
    return covered(half_thick - abs(fract((p.y - middle.y + by_hand) / BETWEEN + 0.5) - 0.5) * BETWEEN) * step(0.25, half_thick) * step(0.0, within);
}

fn gloom(p: vec2<f32>) -> f32 {
    const BETWEEN: f32 = 4.4;
    const FADES_OVER: f32 = 74.0;
    let x = p.x - moment() * 1.2;
    let foot = 117.0 + 9.0 * sin(x / 27.0) + 5.0 * sin(x / 10.0 + 2.0);
    let half_thick = 0.5 * BETWEEN * clamp(1.0 - (p.y - foot) / FADES_OVER, 0.0, 1.0) * (0.55 + 0.6 * hills_of_chance(vec2<f32>(x / 40.0, p.y / 21.0)));
    let hatch = covered(half_thick - from_the_middle_of_a_line(p.y + 1.4 * sin(x / 33.0), BETWEEN)) * step(0.2, half_thick);
    return max(covered(foot - p.y), hatch);
}

fn from_a_stroke(p: vec2<f32>, start: vec2<f32>, end: vec2<f32>, half_wide: vec2<f32>) -> f32 {
    let along = end - start;
    let share = clamp(dot(p - start, along) / dot(along, along), 0.0, 1.0);
    return mix(half_wide.x, half_wide.y, share) - distance(p, start + along * share);
}

fn bolt(p: vec2<f32>) -> f32 {
    let corners = array<vec2<f32>, 7>(
        vec2<f32>(203.0, 138.0), vec2<f32>(188.0, 163.0), vec2<f32>(201.0, 170.0), vec2<f32>(176.0, 201.0),
        vec2<f32>(188.0, 208.0), vec2<f32>(164.0, 240.0), vec2<f32>(153.0, 284.0)
    );
    var inside = -1000.0;
    for (var i = 0; i < 6; i++) {
        let wide = select(vec2<f32>(f32(6 - i), f32(5 - i)) * 0.42 + 0.35, vec2<f32>(0.2, 2.45), i == 0);
        inside = max(inside, from_a_stroke(p, corners[i], corners[i + 1], wide));
    }
    inside = max(inside, from_a_stroke(p, corners[3], vec2<f32>(158.0, 214.0), vec2<f32>(1.2, 0.7)));
    inside = max(inside, from_a_stroke(p, vec2<f32>(158.0, 214.0), vec2<f32>(146.0, 221.0), vec2<f32>(0.7, 0.2)));
    return covered(inside);
}

fn gust(p: vec2<f32>) -> f32 {
    var inside = -1000.0;
    for (var i = 0.0; i < 4.0; i += 1.0) {
        let start = fract(chance(vec2<f32>(i, 5.0)) + moment() * (0.05 + 0.012 * i)) * 620.0 - 260.0;
        let share = (p.x - start) / (150.0 + 40.0 * i);
        let y = 138.0 + 30.0 * i - 12.0 * i * i / 3.0 + 7.0 * sin(p.x / 38.0 + 2.0 * i) - 0.10 * p.x;
        let half_wide = 1.5 * sin(3.14159 * clamp(share, 0.0, 1.0));
        inside = max(inside, select(-1000.0, half_wide - abs(p.y - y), half_wide > 0.12));
    }
    return covered(inside);
}

fn leaf(p: vec2<f32>) -> vec2<f32> {
    var paper = 0.0;
    var vein = 0.0;
    for (var i = 0.0; i < 9.0; i += 1.0) {
        let own = vec2<f32>(chance(vec2<f32>(i, 21.0)), chance(vec2<f32>(i, 22.0)));
        let t = moment() * (0.16 + 0.10 * own.x) + own.y * 7.0;
        let at = vec2<f32>(fract(t) * 420.0 - 38.0, 175.0 + 210.0 * own.x + 26.0 * sin(t * 5.0 + 6.0 * own.y) - 40.0 * fract(t));
        let turn = moment() * (1.2 + own.y) + 6.0 * own.x;
        let from = mat2x2<f32>(cos(turn), -sin(turn), sin(turn), cos(turn)) * (p - at);
        let size = 3.4 + 3.6 * own.y;
        let width = size * 0.46 * (0.35 + 0.65 * abs(cos(turn * 0.7)));
        let inside = width * (1.0 - from.x * from.x / (size * size)) - abs(from.y);
        paper = max(paper, covered(inside * 0.8));
        vein = max(vein, covered(0.35 - abs(from.y)) * covered(inside * 0.8));
    }
    return vec2<f32>(paper, vein);
}

fn sky_over_the_street(p: vec2<f32>, q: vec2<f32>) -> vec3<f32> {
    var sky = three(SKY);
    let paper = three(PAPER);
    let sun = vec3<f32>(rune_param(SUN), rune_param(SUN + 1u), rune_param(SUN + 2u));
    if (rune_param(STARS) > 0.0) {
        let middle = middle_of_the_star_in(cell_of_a_star(p));
        let is_seen_whole = step(0.5, clear_of_the_temperature(middle)) * step(sun.z + 14.0, distance(middle, sun.xy));
        sky = mix(sky, paper, star(p, pixels_per_point()) * is_seen_whole);
    }
    if (rune_param(STREAKS) > 0.0) {
        sky = mix(sky, three(LINES_IN_THE_SKY), streak(q));
    }
    if (rune_param(WIND) > 0.0) {
        sky = mix(sky, three(LINES_IN_THE_SKY), gust(p));
    }
    let from_the_sun = distance(p, sun.xy);
    for (var i = 1.0; i <= rune_param(RINGS); i += 1.0) {
        let ring = sun.z + rune_param(FIRST_RING) + 14.0 * (i - 1.0);
        let around = atan2(p.y - sun.y, p.x - sun.x) * 3.0;
        let breaks = smoothstep(0.34, 0.5, hills_of_chance(vec2<f32>(around + 20.0, 3.0)));
        let half_thick = select(1.7 / i, 0.75 * breaks, rune_param(IS_A_BROKEN_HALO) > 0.0);
        sky = mix(sky, paper, covered(half_thick - abs(from_the_sun - ring)) * step(0.1, half_thick));
    }
    sky = mix(sky, paper, covered(sun.z - from_the_sun) * step(0.1, sun.z));
    if (rune_param(BANKS) > 0.0) {
        let sway = 7.0 * sin(moment() / 23.0);
        let foot = sun.y + sun.z + 13.0;
        let lines = max(bank(p, vec2<f32>(208.0 + sway, 138.0), vec2<f32>(80.0, 13.0)), bank(p, vec2<f32>(146.0 - sway, foot), vec2<f32>(70.0, 11.0)));
        sky = mix(sky, three(LINES_IN_THE_SKY), lines);
    }
    if (rune_param(GLOOM) > 0.0) {
        sky = mix(sky, three(INK), gloom(p));
    }
    if (rune_param(BOLT) > 0.0) {
        sky = mix(sky, paper, bolt(p));
    }
    return sky;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let from_the_corner = in.uv * u_rune.pixel_size / pixels_per_point();
    let p = from_the_corner + vec2<f32>(rune_param(SEEN_FROM), rune_param(SEEN_FROM + 1u));
    let q = from_the_corner + vec2<f32>(rune_param(DRAWN_FROM), rune_param(DRAWN_FROM + 1u));
    let paper = three(PAPER);
    let drawn = drawing(q);
    var color = mix(mix(three(INK), paper, drawn.r), three(SPOT), drawn.b);
    if (drawn.g > 0.0) {
        color = mix(color, sky_over_the_street(p, q), drawn.g);
    }
    if (rune_param(MIST) > 0.0) {
        let drifting = p + vec2<f32>(moment() * 2.0, 0.0);
        let low = smoothstep(120.0, 330.0, p.y) * smoothstep(0.42, 0.8, hills_of_chance(drifting / vec2<f32>(110.0, 26.0)));
        color = mix(color, three(SKY), low * rune_param(MIST) * (1.0 - drawn.g));
    }
    let clear = clear_of_the_temperature(p);
    if (rune_param(RAIN) > 0.0) {
        var strokes = 0.0;
        for (var layer = 0.0; layer < 3.0; layer += 1.0) {
            strokes = max(strokes, strip_of_rain(q + vec2<f32>(q.y * 0.05, 0.0), layer, rune_param(SIZE_OF_THE_RAIN), moment(), pixels_per_point()));
        }
        color = mix(color, paper, strokes * clear * rune_param(RAIN) * mix(0.55, 1.0, drawn.g));
    }
    if (rune_param(SNOW) > 0.0) {
        for (var layer = 0.0; layer < 3.0; layer += 1.0) {
            color = mix(color, paper, flake_and_its_shade(q, layer, moment(), pixels_per_point()).x * clear);
        }
    }
    if (rune_param(WIND) > 0.0) {
        let blown = leaf(p);
        color = mix(mix(color, paper, blown.x), three(INK), blown.y);
    }
    return rune_from_srgb(vec4<f32>(color, 1.0));
}

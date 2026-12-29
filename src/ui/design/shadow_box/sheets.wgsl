const START_OF_THE_RAIN: f32 = 225.0;
const START_OF_THE_SNOW: f32 = 120.0;
const PI: f32 = 3.14159265;
const EYE_LEVEL: f32 = 400.0;
const SHEETS_THAT_THROW_A_SHADOW: i32 = 3;
const LIGHT_THAT_BOUNCES_INTO_THE_CRACKS: f32 = 0.22;
const SOFTLY_ROUND_THE_WORDS: f32 = 26.0;

fn now() -> f32 {
    const AFTER_THE_FIRST_SHEETS_HAVE_FALLEN: f32 = 8.0;
    return u_rune.time + AFTER_THE_FIRST_SHEETS_HAVE_FALLEN;
}

fn pixels_per_point() -> f32 {
    return u_rune.scale * rune_param(ZOOM);
}

fn cut_of(sheet: i32) -> u32 {
    return u32(rune_param(CUTS_AND_DEPTHS + u32(sheet)) / 10000.0);
}

fn depth_of(sheet: i32) -> f32 {
    return rune_param(CUTS_AND_DEPTHS + u32(sheet)) % 10000.0;
}

fn fibre(p: vec2<f32>) -> f32 {
    let at = vec2<i32>(p * TEXELS_IN_A_POINT + 1024.0) & vec2<i32>(i32(SIDE) - 1);
    return textureLoad(t_tex1, vec2<i32>(u_rune.tex[1].atlas_uv.xy) + at, 0).a - 0.5;
}

fn from_a_circle(sheet: i32, first: i32, p: vec2<f32>) -> f32 {
    let middle = vec2<f32>(number(sheet, first) - 180.0, number(sheet, first + 1));
    return number(sheet, first + 2) - distance(p, middle);
}

fn wavers(at: f32, own: f32) -> f32 {
    let left = floor(at);
    return mix(chance(vec2<f32>(left, own)), chance(vec2<f32>(left + 1.0, own)), at - left) - 0.5;
}

fn from_the_tear(sheet: i32, straight: vec2<f32>) -> f32 {
    let p = straight + vec2<f32>(9.0 * wavers(straight.y / 11.0, 3.0) + 3.6 * wavers(straight.y / 3.1, 9.0), 0.0);
    const CORNERS: i32 = 6;
    const HALF_AT_THE_TOP: f32 = 2.6;
    const HALF_AT_THE_FOOT: f32 = 0.35;
    var nearest = 1.0e9;
    var before = vec2<f32>(number(sheet, 2) - 180.0, number(sheet, 3));
    for (var i = 1; i < CORNERS; i++) {
        let corner = vec2<f32>(number(sheet, 2 + 2 * i) - 180.0, number(sheet, 3 + 2 * i));
        let along = corner - before;
        let past_the_corner = p - before;
        let share = clamp(dot(past_the_corner, along) / dot(along, along), 0.0, 1.0);
        let half_wide = mix(HALF_AT_THE_TOP, HALF_AT_THE_FOOT, (f32(i - 1) + share) / f32(CORNERS - 1));
        nearest = min(nearest, distance(past_the_corner, along * share) - half_wide);
        before = corner;
    }
    return nearest;
}

fn from_the_paper(sheet: i32, p: vec2<f32>) -> f32 {
    let kind = cut_of(sheet);
    switch kind {
        case BELOW, ABOVE, RIBBON, MIST: {
            let column = clamp((p.x + HALF_OF_THE_OUTLINE) / BETWEEN_COLUMNS, 0.0, 2.0 * HALF_OF_THE_OUTLINE / BETWEEN_COLUMNS - 1.001);
            let read = texel(sheet, i32(TEXELS_BEFORE_THE_OUTLINE) + i32(column));
            let climb = (read.b - LEVEL) * STEEPEST;
            let y = number_in(read) + climb * fract(column) * BETWEEN_COLUMNS;
            let above = (y - p.y) * inverseSqrt(1.0 + climb * climb);
            if (kind == RIBBON) {
                const LONG: f32 = 78.0;
                return abs(above) - number(sheet, 2) * (0.62 + 0.38 * sin(p.x / LONG + 0.03 * number(sheet, 2)));
            }
            if (kind == MIST) {
                return abs(above) - number(sheet, 2);
            }
            return select(-above, above, kind == BELOW);
        }
        case ROUND_HOLE: { return from_a_circle(sheet, 2, p); }
        case CRESCENT: { return min(from_a_circle(sheet, 2, p), -from_a_circle(sheet, 5, p)); }
        case TORN: { return -from_the_tear(sheet, p); }
        default: { return -900.0; }
    }
}

fn from_a_circle_of_the_moon(p: vec2<f32>) -> f32 {
    return distance(p, vec2<f32>(number(0, 2) - 180.0, number(0, 3)));
}

fn light_past_the_edge(sheet: i32, p: vec2<f32>, open: f32, gap: f32, to_the_lamp: vec3<f32>, wide: f32) -> f32 {
    let share = gap / to_the_lamp.z;
    let half_shade = wide * share;
    let aside = to_the_lamp.xy * share;
    let reach = length(aside) + half_shade;
    if (open > reach) {
        return 1.0;
    }
    if (open < -reach) {
        return 0.0;
    }
    let past = clamp(0.5 + from_the_paper(sheet, p + aside) / half_shade, 0.0, 1.0);
    return past * (0.5 + past * (1.5 - past));
}

fn lit(sheet: i32, p: vec2<f32>, depth: f32) -> vec3<f32> {
    let last = min(sheet + SHEETS_THAT_THROW_A_SHADOW, i32(rune_param(COUNT)) - 1);
    var sky = 1.0;
    var seen = vec2<f32>(1.0);
    var to_the_lamp: array<vec3<f32>, 2>;
    for (var l = 0u; l < 2u; l++) {
        to_the_lamp[l] = three(LAMPS + l * 10u) - vec3<f32>(p, -depth);
    }
    for (var i = sheet + 1; i <= last; i++) {
        if (cut_of(i) == MIST) {
            continue;
        }
        let gap = depth - depth_of(i);
        let open = from_the_paper(i, p);
        sky = min(sky, 0.5 + 0.5 * open * inverseSqrt(open * open + gap * gap));
        seen.x = min(seen.x, light_past_the_edge(i, p, open, gap, to_the_lamp[0], rune_param(LAMPS + 6u)));
        if (i <= sheet + 2) {
            seen.y = min(seen.y, light_past_the_edge(i, p, open, gap, to_the_lamp[1], rune_param(LAMPS + 16u)));
        }
    }
    let air = three(AIR);
    var light = air * sky;
    var open_light = air;
    for (var l = 0u; l < 2u; l++) {
        let away = to_the_lamp[l] / 100.0;
        let near = inverseSqrt(dot(away, away));
        let facing = max(-dot(away, three(LAMPS + l * 10u + 3u)) * near, 0.0) * away.z * near;
        let from_the_lamp = three(LAMPS + l * 10u + 7u) * facing * near * near;
        light += from_the_lamp * seen[l];
        open_light += from_the_lamp;
    }
    let paper = texel(sheet, 0).rgb;
    return paper * (light + open_light * paper * LIGHT_THAT_BOUNCES_INTO_THE_CRACKS * (1.0 - sky)) + texel(sheet, 1).rgb;
}

fn strips_of_rain(p: vec2<f32>, layer: f32) -> f32 {
    let falls = smoothstep(START_OF_THE_RAIN, START_OF_THE_RAIN + 40.0, p.y) * rune_param(RAIN);
    return strip_of_rain(p, layer, rune_param(SIZE_OF_THE_RAIN), now(), pixels_per_point()) * falls;
}

fn flakes(p: vec2<f32>, layer: f32) -> vec2<f32> {
    let falls = smoothstep(START_OF_THE_SNOW, START_OF_THE_SNOW + 70.0, p.y) * rune_param(SNOW);
    return flake_and_its_shade(p, layer, now(), pixels_per_point()) * falls;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let points = in.uv * u_rune.pixel_size / pixels_per_point() + vec2<f32>(rune_param(FROM), rune_param(FROM + 1u));
    let eye = vec2<f32>(180.0, EYE_LEVEL + rune_param(SCROLLED) / rune_param(ZOOM));
    let from_the_eye = points - eye;
    var color = vec3<f32>(0.0);
    var rest = 1.0;
    let beside_the_words = points - vec2<f32>(rune_param(WORDS), rune_param(WORDS + 1u));
    let clear_of_the_words = smoothstep(0.0, SOFTLY_ROUND_THE_WORDS, max(beside_the_words.x, beside_the_words.y));
    let is_above_the_hills = points.y < rune_param(HIGHEST_HILL);
    let nearest = i32(select(rune_param(COUNT) - 1.0, rune_param(NEAREST_THAT_IS_NO_HILL), is_above_the_hills));
    for (var i = nearest; i >= 0 && rest > 0.004; i--) {
        if (is_above_the_hills && cut_of(i) == BELOW) {
            continue;
        }
        let depth = depth_of(i);
        let shrinks = (EYE + depth) / EYE;
        let p = vec2<f32>(0.0, eye.y) + from_the_eye * shrinks;
        let outside = from_the_paper(i, p) / shrinks;
        let is_mist = cut_of(i) == MIST;
        let covered = select(clamp(0.5 - outside * pixels_per_point(), 0.0, 1.0), 0.85 * smoothstep(0.0, 26.0, -outside), is_mist);
        if (covered > 0.0) {
            let edge = clamp(1.0 + (outside + 0.4) * 1.4, 0.0, 1.0) * f32(depth > 0.0 && !is_mist);
            var shade = lit(i, p, depth) * (1.0 + STRENGTH * fibre(p + 37.0 * f32(i)));
            if (rune_param(FROST) > 0.0 && cut_of(i) == BELOW) {
                shade = mix(shade, three(FALLING), rune_param(FROST) * edge);
            } else {
                shade *= 1.0 - 0.16 * edge;
            }
            if (cut_of(0) == TORN) {
                let away = max(from_the_tear(0, p), 0.0) + 0.12 * depth_of(0) - 0.12 * depth;
                shade += texel(i, 0).rgb * three(LIGHT_BEHIND) * (0.34 * exp(-away / 26.0) + 0.8 * exp(-away / 1.6));
            }
            if (i == 0 && rune_param(STARS) > 0.0) {
                shade = mix(shade, three(LIGHT_BEHIND), star(p, pixels_per_point()) * step(74.0, from_a_circle_of_the_moon(p)) * clear_of_the_words);
            }
            if (rune_param(RAIN) > 0.0 && points.y > START_OF_THE_RAIN - 20.0 || rune_param(SNOW) > 0.0 && points.y > START_OF_THE_SNOW - 20.0) {
                for (var layer = 0.0; layer < 3.0; layer += 1.0) {
                    let depth_of_the_rain = 400.0 - 90.0 * layer;
                    if (depth_of_the_rain < depth) {
                        let there = vec2<f32>(0.0, eye.y) + from_the_eye * (EYE + depth_of_the_rain) / EYE;
                        if (rune_param(SNOW) > 0.0) {
                            let flake = flakes(there, layer);
                            shade = mix(shade * (1.0 - flake.y * clear_of_the_words), three(FALLING), flake.x * clear_of_the_words);
                        } else {
                            shade = mix(shade, three(FALLING), strips_of_rain(there, layer) * 0.85 * clear_of_the_words);
                        }
                    }
                }
            }
            color += rest * covered * shade;
            rest *= 1.0 - covered;
        }
    }
    color += rest * three(LIGHT_BEHIND);
    let shade = rune_linear_to_srgb(color) + (chance(in.uv * u_rune.pixel_size) - 0.5) * 0.012;
    return rune_from_srgb(vec4<f32>(shade, 1.0));
}

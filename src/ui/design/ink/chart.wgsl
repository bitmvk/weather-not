fn covered(inside: f32) -> f32 {
    return clamp(inside * u_rune.scale + 0.5, 0.0, 1.0);
}

fn stroke_of_rain(p: vec2<f32>, share: f32) -> f32 {
    const ROOM: vec2<f32> = vec2<f32>(4.6, 15.0);
    const SLANT: f32 = 0.14;
    let across = p.x + p.y * SLANT;
    let column = floor(across / ROOM.x);
    let down = p.y + 40.0 * chance(vec2<f32>(column, 3.0));
    let cell = vec2<f32>(column, floor(down / ROOM.y));
    let long = 5.0 + 8.0 * chance(cell + 30.0);
    let middle = (column + 0.5 + 0.4 * (chance(cell + 60.0) - 0.5)) * ROOM.x;
    let along = down - cell.y * ROOM.y;
    let falls = step(chance(cell), 0.7 * share);
    return falls * covered(0.55 - abs(across - middle)) * covered(along) * covered(long - along);
}

fn within(x: f32, from: u32) -> f32 {
    return min(x - rune_param(from), rune_param(from + 1u) - x);
}

struct Turn {
    begins: f32,
    ends: f32,
    is_into_the_dark: bool,
}

const REACH_INTO_A_ROW: f32 = 7.0;

fn turn(i: u32) -> Turn {
    let first = TURNS + 3u * i;
    return Turn(rune_param(first), rune_param(first + 1u), rune_param(first + 2u) > 0.5);
}

fn dry_brush(p: vec2<f32>, turn: Turn) -> f32 {
    const WIDTH_OF_A_HAIR: f32 = 0.95;
    const HAIRS_IN_A_LOCK: f32 = 5.0;
    const BESIDE_THE_WORDS: f32 = 6.0;
    const FROM_DRY_TO_WET: f32 = 40.0;
    let start = rune_param(END_OF_THE_WORDS) + 10.0;
    let part = (p.x - start) / max(rune_param(PANEL + 1u) - start, 1.0);
    let clear_of_the_words = (p.x - rune_param(END_OF_THE_WORDS) - BESIDE_THE_WORDS) / FROM_DRY_TO_WET;
    let ink = select(0.68 - part, min(0.22 + part, clear_of_the_words), turn.is_into_the_dark);
    let y = p.y + 1.3 * sin(p.x / 53.0 + turn.begins) + 0.4 * sin(p.x / 17.0);
    let hair = floor(y / WIDTH_OF_A_HAIR);
    let from_the_middle = abs(2.0 * (y - turn.begins) / max(turn.ends - turn.begins, 1.0) - 1.0);
    let runs_dry_at = 0.30 * hills_of_chance(vec2<f32>(hair / HAIRS_IN_A_LOCK, 6.0)) + 0.16 * chance(vec2<f32>(hair, 5.0)) + 0.10 * from_the_middle * from_the_middle;
    let wet = ink - runs_dry_at;
    let skips = 0.7 * hills_of_chance(vec2<f32>(p.x / 34.0, hair * 0.61)) + 0.3 * hills_of_chance(vec2<f32>(p.x / 9.0, hair * 5.1));
    let thick = smoothstep(0.0, 0.14, wet) * smoothstep(0.30, 0.62, wet * 1.5 + 0.62 - 0.75 * skips);
    let from_the_middle_of_the_hair = abs(fract(y / WIDTH_OF_A_HAIR) - 0.5) * WIDTH_OF_A_HAIR;
    return max(covered(0.72 * WIDTH_OF_A_HAIR * thick - from_the_middle_of_the_hair) * step(0.10, thick), step(0.70, thick));
}

fn share_of_the_night(p: vec2<f32>, turn: Turn) -> f32 {
    let swell = 1.6 * (hills_of_chance(vec2<f32>(p.x / 38.0, turn.begins)) - 0.5) + 0.7 * (hills_of_chance(vec2<f32>(p.x / 13.0, turn.begins + 9.0)) - 0.5);
    let has_begun = covered(p.y - turn.begins - 1.0 - 2.0 * swell);
    let has_ended = covered(p.y - turn.ends + 1.0 - 2.4 * swell);
    let stroke = dry_brush(p, turn);
    if (turn.is_into_the_dark) {
        return max(has_ended, stroke * has_begun);
    }
    let behind_the_words = covered(rune_param(END_OF_THE_WORDS) + 8.0 - p.x);
    return max(1.0 - has_begun, max(stroke, behind_the_words) * (1.0 - has_ended));
}

fn is_dark_beside_the_line(p: vec2<f32>, from_the_line: f32, turn: Turn) -> f32 {
    const SLANT: f32 = 1.3;
    let words_give_way = smoothstep(rune_param(END_OF_THE_WORDS), rune_param(END_OF_THE_WORDS) + 54.0, p.x);
    let middle = mix(turn.ends + 1.0, mix(turn.begins, turn.ends, 0.5), words_give_way);
    let is_past = covered(p.y + SLANT * from_the_line - middle);
    return select(1.0 - is_past, is_past, turn.is_into_the_dark);
}

fn is_clear_of_the_words(x: f32, in_the_row: f32) -> f32 {
    const HALF_OF_A_WORD: f32 = 11.0;
    const BESIDE_A_WORD: f32 = 3.0;
    var is_clear = 1.0;
    for (var i = 0u; i < u32(MOST_FACTS); i++) {
        let words = WORDS_IN_THE_RAIN + 4u * i;
        let from_the_middle = abs(in_the_row - 0.5 * (rune_param(words + 2u) + rune_param(words + 3u)));
        let is_in_the_words = step(-BESIDE_A_WORD, within(x, words)) * step(from_the_middle, HALF_OF_A_WORD);
        is_clear = min(is_clear, 1.0 - is_in_the_words);
    }
    return is_clear;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    const HALO: f32 = 1.7;
    const OUT_TO_THE_EDGE: vec2<f32> = vec2<f32>(1.0, 0.55);
    let p = in.uv * u_rune.pixel_size / u_rune.scale;
    let at = i32(p.y / rune_param(BETWEEN));
    let row = rune_linear_to_srgb(texel(3, at).rgb);
    let from_the_line = inside_the_edge(0, p);
    let half_wide = 2.1 + 0.9 * sin(p.y * 0.031) + 0.35 * sin(p.y * 0.21);
    let is_beside_the_line = covered(within(p.y, SINCE_AND_UNTIL));
    var night = step(0.5, row.r);
    for (var i = 0u; i < u32(MOST_TURNS); i++) {
        let turn = turn(i);
        if (turn.ends > 0.0 && p.y > turn.begins - REACH_INTO_A_ROW && p.y < turn.ends + REACH_INTO_A_ROW) {
            let halo = covered(half_wide + HALO - abs(from_the_line)) * is_beside_the_line;
            night = mix(share_of_the_night(p, turn), is_dark_beside_the_line(p, from_the_line, turn), halo);
        }
    }
    let is_dark = night > 0.5;
    let ground = mix(three(PAPER), three(INK), night);
    let ink = select(three(INK), three(PAPER), is_dark);
    let rain = stroke_of_rain(p, row.g) * step(0.0, within(p.x, WHERE_IT_RAINS)) * is_clear_of_the_words(p.x, (1.0 - row.b) * rune_param(TALL_OF_AN_HOUR));
    var color = mix(ground, select(three(RAIN_ON_PAPER), three(RAIN_ON_INK), is_dark), rain);
    let from_the_edges = vec2<f32>(inside_the_edge(1, p), inside_the_edge(2, p));
    for (var i = 0; i < 2; i++) {
        for (var side = 0; side < 2; side++) {
            let fine = covered(0.45 - abs(mix(from_the_line, from_the_edges[side], OUT_TO_THE_EDGE[i])));
            color = mix(color, ink, fine * 0.85 * is_beside_the_line);
        }
    }
    let ink_of_the_line = mix(three(INK), three(PAPER), night);
    color = mix(color, ink_of_the_line, covered(half_wide - abs(from_the_line)) * is_beside_the_line);
    return rune_from_srgb(vec4<f32>(color, covered(within(p.x, PANEL))));
}

fn covered(inside: f32) -> f32 {
    return clamp(inside * u_rune.scale + 0.5, 0.0, 1.0);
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

fn row_at(p: vec2<f32>) -> vec3<f32> {
    return rune_linear_to_srgb(texel(3, i32(p.y / rune_param(BETWEEN))).rgb);
}

fn night_at(p: vec2<f32>, from_the_line: f32, share_of_the_line: f32) -> f32 {
    var night = step(0.5, row_at(p).r);
    for (var i = 0u; i < u32(MOST_TURNS); i++) {
        let turn = turn(i);
        if (turn.ends > 0.0 && p.y > turn.begins - REACH_INTO_A_ROW && p.y < turn.ends + REACH_INTO_A_ROW) {
            night = mix(share_of_the_night(p, turn), is_dark_beside_the_line(p, from_the_line, turn), share_of_the_line);
        }
    }
    return night;
}

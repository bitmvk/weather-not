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

fn within(x: f32, first_edge: u32) -> f32 {
    return min(x - rune_param(first_edge), rune_param(first_edge + 1u) - x);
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
    let row = row_at(p);
    let from_the_line = inside_the_edge(0, p);
    let half_wide = 2.1 + 0.9 * sin(p.y * 0.031) + 0.35 * sin(p.y * 0.21);
    let is_beside_the_line = covered(within(p.y, SINCE_AND_UNTIL));
    let halo = covered(half_wide + HALO - abs(from_the_line)) * is_beside_the_line;
    let night = night_at(p, from_the_line, halo);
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

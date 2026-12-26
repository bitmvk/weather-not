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

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    const HALF_OF_A_WORD: f32 = 11.0;
    const OUT_TO_THE_EDGE: vec2<f32> = vec2<f32>(1.0, 0.55);
    let p = in.uv * u_rune.pixel_size / u_rune.scale;
    let at = i32(p.y / rune_param(BETWEEN));
    let row = rune_linear_to_srgb(texel(3, at).rgb);
    let is_dark = row.r > 0.5;
    let ground = select(three(PAPER), three(INK), is_dark);
    let ink = select(three(INK), three(PAPER), is_dark);
    let from_the_middle_of_the_hour = abs(row.b - 0.5) * rune_param(TALL_OF_AN_HOUR);
    let is_clear_of_the_words = min(step(HALF_OF_A_WORD, from_the_middle_of_the_hour) + step(0.0, min(-within(p.x, CHANCE), -within(p.x, WIND))), 1.0);
    let rain = stroke_of_rain(p, row.g) * step(0.0, within(p.x, WHERE_IT_RAINS)) * is_clear_of_the_words;
    var color = mix(ground, select(three(RAIN_ON_PAPER), three(RAIN_ON_INK), is_dark), rain);
    let from_the_line = inside_the_edge(0, p);
    let from_the_edges = vec2<f32>(inside_the_edge(1, p), inside_the_edge(2, p));
    let is_beside_the_line = covered(within(p.y, SINCE_AND_UNTIL));
    for (var i = 0; i < 2; i++) {
        for (var side = 0; side < 2; side++) {
            let fine = covered(0.45 - abs(mix(from_the_line, from_the_edges[side], OUT_TO_THE_EDGE[i])));
            color = mix(color, ink, fine * 0.85 * is_beside_the_line);
        }
    }
    let half_wide = 2.1 + 0.9 * sin(p.y * 0.031) + 0.35 * sin(p.y * 0.21);
    color = mix(color, ink, covered(half_wide - abs(from_the_line)) * is_beside_the_line);
    return rune_from_srgb(vec4<f32>(color, covered(within(p.x, PANEL))));
}

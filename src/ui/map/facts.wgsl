struct Facts {
    points_inland: f32,
    green: f32,
    strongest_border: f32,
    street: f32,
};

fn fact_at(p: vec2<f32>) -> vec3<f32> {
    let color = textureSampleLevel(t_src, s_src, rune_src_uv(p / u_rune.size), 0.0);
    return rune_srgb_to_linear(rune_to_srgb(color).rgb);
}

fn points_inland(part: f32) -> f32 {
    let from_the_coast = part * 2.0 - 1.0;
    let doublings = abs(from_the_coast) * DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE;
    let widths_of_the_world = (exp2(doublings) - 1.0) * SHORTEST_DISTANCE_TOLD_APART;
    return sign(from_the_coast) * widths_of_the_world * rune_param(ZOOM);
}

fn facts_around(middle: vec2<f32>, side: f32) -> Facts {
    let reach = vec2<f32>(side * 0.25);
    let a = fact_at(middle - reach);
    let b = fact_at(middle + reach);
    let c = fact_at(middle + vec2<f32>(reach.x, -reach.y));
    let d = fact_at(middle + vec2<f32>(-reach.x, reach.y));
    let strongest = max(max(a, b), max(c, d));
    let mean = (a + b + c + d) * 0.25;
    return Facts(points_inland(fact_at(middle).x), mean.y, strongest.y, strongest.z);
}

fn least_inland_across(middle: vec2<f32>, reach: vec2<f32>) -> f32 {
    return min(fact_at(middle - reach).x, fact_at(middle + reach).x);
}

fn has_sea_within(middle: vec2<f32>, reach: f32) -> bool {
    const COAST: f32 = 0.5;
    let slant = reach * 0.7071;
    let straight = min(
        least_inland_across(middle, vec2<f32>(reach, 0.0)),
        least_inland_across(middle, vec2<f32>(0.0, reach)),
    );
    let slanted = min(
        least_inland_across(middle, vec2<f32>(slant, slant)),
        least_inland_across(middle, vec2<f32>(slant, -slant)),
    );
    return min(straight, slanted) < COAST;
}

fn part_of_the_world_down(p: vec2<f32>) -> f32 {
    return (p.y - rune_param(TOP_OF_THE_WORLD)) / rune_param(ZOOM);
}

fn weather_over(p: vec2<f32>) -> vec4<f32> {
    const POINTS_TO_BLEND: f32 = 24.0;
    let corner = vec2<f32>(rune_param(LEFT_OF_THE_WEATHER), rune_param(TOP_OF_THE_WEATHER));
    let size = vec2<f32>(rune_param(WIDTH_OF_THE_WEATHER), rune_param(HEIGHT_OF_THE_WEATHER));
    let from_the_edge = min(p - corner, corner + size - p);
    let is_near = clamp(min(from_the_edge.x, from_the_edge.y) / POINTS_TO_BLEND, 0.0, 1.0);
    var weather = vec4<f32>(0.0);
    if (is_near > 0.0) {
        weather = rune_tex0((p - corner) / size) * is_near;
    }
    if (is_near < 1.0) {
        let across = fract((p.x - rune_param(LEFT_OF_THE_WORLD)) / rune_param(ZOOM));
        weather += rune_tex1(vec2<f32>(across, part_of_the_world_down(p))) * (1.0 - is_near);
    }
    return rune_to_srgb(weather);
}

struct Colors {
    under_the_weather: vec3<f32>,
    over_the_weather: vec4<f32>,
};

struct Seen {
    parameters: array<vec4<f32>, 16>,
    size: vec2<f32>,
    pixels_to_a_point: f32,
};

@group(0) @binding(0) var<uniform> seen: Seen;
@group(0) @binding(1) var smoothly: sampler;
@group(0) @binding(2) var facts_about_the_land: texture_2d<f32>;
@group(0) @binding(3) var lines_on_the_land: texture_2d<f32>;
@group(0) @binding(4) var weather_around_the_screen: texture_2d<f32>;
@group(0) @binding(5) var next_weather_around_the_screen: texture_2d<f32>;
@group(0) @binding(6) var weather_of_the_world: texture_2d<f32>;
@group(0) @binding(7) var next_weather_of_the_world: texture_2d<f32>;
@group(0) @binding(8) var first_of_its_own: texture_2d<f32>;
@group(0) @binding(9) var second_of_its_own: texture_2d<f32>;

fn rune_param(index: u32) -> f32 {
    return seen.parameters[index / 4u][index % 4u];
}

fn two(first: u32) -> vec2<f32> {
    return vec2<f32>(rune_param(first), rune_param(first + 1u));
}

fn on_the_sheet_of_facts(p: vec2<f32>) -> vec2<f32> {
    return (p - two(CORNER_OF_THE_FACTS)) / two(SIZE_OF_THE_FACTS);
}

fn land_at(p: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(facts_about_the_land, smoothly, on_the_sheet_of_facts(p), 0.0).rgb;
}

fn lines_at(p: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(lines_on_the_land, smoothly, on_the_sheet_of_facts(p), 0.0).rgb;
}

fn part_of_the_world_down(p: vec2<f32>) -> f32 {
    return (p.y - two(CORNER_OF_THE_WORLD).y) / rune_param(ZOOM);
}

fn weather_between(first: texture_2d<f32>, next: texture_2d<f32>, part_of_the_next: f32, at: vec2<f32>) -> vec4<f32> {
    let weather = textureSampleLevel(first, smoothly, at, 0.0);
    if (part_of_the_next <= 0.0) {
        return weather;
    }
    return mix(weather, textureSampleLevel(next, smoothly, at, 0.0), part_of_the_next);
}

fn weather_over(p: vec2<f32>) -> vec4<f32> {
    const POINTS_TO_BLEND: f32 = 24.0;
    let corner = two(CORNER_OF_THE_WEATHER);
    let size = two(SIZE_OF_THE_WEATHER);
    let from_the_edge = min(p - corner, corner + size - p);
    let is_near = clamp(min(from_the_edge.x, from_the_edge.y) / POINTS_TO_BLEND, 0.0, 1.0);
    var weather = vec4<f32>(0.0);
    if (is_near > 0.0) {
        let part = rune_param(PART_OF_THE_NEXT_WEATHER);
        let at = (p - corner) / size;
        weather = weather_between(weather_around_the_screen, next_weather_around_the_screen, part, at) * is_near;
    }
    if (is_near < 1.0) {
        let across = fract((p.x - two(CORNER_OF_THE_WORLD).x) / rune_param(ZOOM));
        let at = vec2<f32>(across, part_of_the_world_down(p));
        let part = rune_param(PART_OF_THE_NEXT_WEATHER_OF_THE_WORLD);
        weather += weather_between(weather_of_the_world, next_weather_of_the_world, part, at) * (1.0 - is_near);
    }
    return weather;
}

struct Pixel {
    @builtin(position) on_the_target: vec4<f32>,
    @location(0) p: vec2<f32>,
};

@vertex
fn over_the_whole_slot(@builtin(vertex_index) i: u32) -> Pixel {
    let p = corner_of_a_quad(i) * seen.size;
    return Pixel(on_the_target(p), p);
}

@fragment
fn seen_through_the_lens(pixel: Pixel) -> @location(0) vec4<f32> {
    let p = pixel.p;
    let down = part_of_the_world_down(p);
    if (down < 0.0 || down > 1.0) {
        return vec4<f32>(three(SPACE_PAST_THE_POLES), 1.0);
    }
    let color = colors_at(p);
    let weather = weather_over(p);
    let ground = color.under_the_weather * (1.0 - weather.a) + weather.rgb;
    let lines = color.over_the_weather;
    return vec4<f32>(ground * (1.0 - lines.a) + lines.rgb, 1.0);
}

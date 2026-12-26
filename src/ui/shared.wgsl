fn three(first: u32) -> vec3<f32> {
    return vec3<f32>(rune_param(first), rune_param(first + 1u), rune_param(first + 2u));
}

fn chance(at: vec2<f32>) -> f32 {
    var v = vec2<u32>(vec2<i32>(floor(at)) + 4096) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2<u32>(16u);
    v.x += v.y * 1664525u;
    return f32((v.x ^ v.y) >> 8u) / 16777216.0;
}

fn strip_of_rain(p: vec2<f32>, layer: f32, size: f32, moment: f32, pixels: f32) -> f32 {
    const BETWEEN: f32 = 15.0;
    const SLANT: f32 = 0.10;
    const ROOM_FOR_ONE: f32 = 150.0;
    let room = ROOM_FOR_ONE * size;
    let across = p.x + p.y * SLANT + 1000.0;
    let column = floor(across / BETWEEN);
    let speed = 250.0 + 70.0 * layer + 60.0 * chance(vec2<f32>(column, layer));
    let down = p.y - moment * speed * size + 700.0 * chance(vec2<f32>(column, layer + 40.0));
    let cell = floor(down / room);
    let own = chance(vec2<f32>(column, cell * 7.0 + layer + 80.0));
    let long = (14.0 + 46.0 * own * own) * size;
    let along = down - cell * room - 60.0 * size * chance(vec2<f32>(column, cell * 7.0 + layer + 120.0));
    let middle = (column + 0.15 + 0.7 * chance(vec2<f32>(column, cell * 7.0 + layer + 160.0))) * BETWEEN;
    let half_wide = (0.24 + 0.14 * own) * (0.5 + 0.5 * size);
    let covered = clamp((half_wide - abs(across - middle)) * pixels + 0.5, 0.0, 1.0);
    return covered * step(0.0, along) * step(along, long);
}

fn flake_and_its_shade(p: vec2<f32>, layer: f32, moment: f32, pixels: f32) -> vec2<f32> {
    let between = 30.0 + 13.0 * layer * layer;
    let drifts = (5.0 + 5.0 * layer) * sin(moment * 0.5 + p.y / 90.0 + 2.0 * layer);
    let q = vec2<f32>(p.x + 1000.0 + drifts, p.y - moment * (14.0 + 15.0 * layer) + 4000.0);
    let cell = floor(q / between);
    let own = chance(cell + layer * 31.0);
    let size = chance(cell + layer * 31.0 + 40.0);
    let flurry = chance(floor(cell / 3.0) + layer * 31.0 + 170.0);
    let radius = (0.55 + 0.7 * size) * (1.0 + 1.3 * layer);
    let soft = 0.35 * layer * radius;
    let room = vec2<f32>(radius + soft + 2.5 * layer);
    let middle = cell * between + room + (between - 2.0 * room) * vec2<f32>(chance(cell + layer * 31.0 + 130.0), chance(cell + layer * 31.0 + 90.0));
    let shown = step(own, 0.25 + 0.75 * flurry);
    let away = distance(q, middle);
    let paper = clamp((radius - away) / (soft + 1.0 / pixels) + 0.5, 0.0, 1.0);
    let shade = 1.0 - smoothstep(radius * 0.4, radius + 1.0 + 2.0 * layer, distance(q, middle + vec2<f32>(1.6, -1.2) * layer));
    return vec2<f32>(paper * (0.6 + 0.2 * layer), shade * 0.07 * layer) * shown;
}

const BETWEEN_STARS: f32 = 27.0;

fn cell_of_a_star(p: vec2<f32>) -> vec2<f32> {
    return floor((p + 1080.0) / BETWEEN_STARS);
}

fn middle_of_the_star_in(cell: vec2<f32>) -> vec2<f32> {
    return (cell + 0.12 + 0.76 * vec2<f32>(chance(cell + 100.0), chance(cell + 150.0))) * BETWEEN_STARS - 1080.0;
}

fn star(p: vec2<f32>, pixels: f32) -> f32 {
    let cell = cell_of_a_star(p);
    let own = chance(cell);
    let radius = 0.45 + 1.25 * pow(chance(cell + 50.0), 4.0);
    return step(own, 0.55) * clamp((radius - distance(p, middle_of_the_star_in(cell))) * pixels + 0.5, 0.0, 1.0);
}

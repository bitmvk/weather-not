const HAS_A_PATTERN: bool = true;
const DEEP: i32 = 1;
const QUIET: i32 = 2;
const BRIGHT: i32 = 3;
const SIDE_OF_A_DOT: f32 = 2.197265625;
const DOTS_ACROSS_A_COAST: f32 = 1.0;
const DOTS_ACROSS_A_COAST_AMONG_STREETS: f32 = 0.73;
const DOTS_FROM_A_BORDER: f32 = 0.5;

struct Dot {
    color: i32,
    is_line: bool,
};

fn order_in_a_square_of_four(x: u32, y: u32) -> u32 {
    return (x ^ y) * 2u + (y & (1u - x)) + (x & y);
}

fn threshold(cell: Cell) -> f32 {
    const TIMES_DIVIDED: u32 = 6u;
    let x = bitcast<u32>(i32(cell.index.x));
    let y = bitcast<u32>(i32(cell.index.y));
    var order = 0u;
    for (var bit = 0u; bit < TIMES_DIVIDED; bit++) {
        order = order * 4u + order_in_a_square_of_four((x >> bit) & 1u, (y >> bit) & 1u);
    }
    return (f32(order) + 0.5) / f32(1u << (2u * TIMES_DIVIDED));
}

fn wave(cell: Cell) -> f32 {
    const DOTS_TO_A_WAVE: vec2<f32> = vec2<f32>(32.0, 8.0);
    let at = (cell.index + 0.5) / DOTS_TO_A_WAVE;
    return 0.66 * noise(at) + 0.34 * noise(at * 2.0);
}

fn has_a_long_wave(cell: Cell, least: f32) -> bool {
    const ROWS_BETWEEN: f32 = 4.0;
    return fract(cell.index.y / ROWS_BETWEEN) == 0.0 && wave(cell) > least;
}

fn dithered(tone: f32, limit: f32) -> Dot {
    return Dot(clamp(i32(floor(tone + limit)), 0, BRIGHT), false);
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

fn least_inland_across(middle: vec2<f32>, reach: vec2<f32>) -> f32 {
    return min(land_at(middle - reach).x, land_at(middle + reach).x);
}

fn is_on_the_coast(cell: Cell, far_inland: f32, dots_across: f32) -> bool {
    let width = dots_across * cell.size.x;
    return far_inland < width && has_sea_within(cell.middle, width);
}

fn dot_from_afar(cell: Cell, limit: f32) -> Dot {
    let far_inland = points_inland(cell.middle);
    if (far_inland > 0.0) {
        if (is_on_the_coast(cell, far_inland, DOTS_ACROSS_A_COAST)) {
            return Dot(BRIGHT, true);
        }
        if (points_to_a_border(cell.middle) < DOTS_FROM_A_BORDER * cell.size.x) {
            let part_left_out = mix(0.67, 0.33, step(strength_of_a_border(cell.middle), 0.9));
            return Dot(select(BRIGHT, DEEP, limit > part_left_out), true);
        }
        return dithered(1.02 + 0.5 * rises(26.0, 2.0, far_inland) + 0.7 * (wave(cell) - 0.42), limit);
    }
    if (far_inland < -9.0 && has_a_long_wave(cell, 0.6)) {
        return Dot(DEEP, false);
    }
    return dithered(0.03 + 0.62 * rises(-16.0, -1.0, far_inland), limit);
}

fn strongest_streets_on(cell: Cell) -> Streets {
    let reach = cell.size * 0.25;
    let aside = vec2<f32>(reach.x, -reach.y);
    let down = max(covers_at(cell.middle - reach), covers_at(cell.middle + reach));
    let up = max(covers_at(cell.middle - aside), covers_at(cell.middle + aside));
    return streets_of(max(down, up));
}

fn dot_among_streets(cell: Cell, limit: f32) -> Dot {
    const LEAST_OF_A_STREET: f32 = 0.2;
    let far_inland = points_inland(cell.middle);
    if (far_inland <= 0.0) {
        if (has_a_long_wave(cell, 0.56)) {
            return Dot(QUIET, false);
        }
        return dithered(0.12, limit);
    }
    let streets = strongest_streets_on(cell);
    if (max(streets.main, streets.motorway) > LEAST_OF_A_STREET) {
        return Dot(BRIGHT, true);
    }
    if (streets.side > LEAST_OF_A_STREET) {
        return Dot(QUIET, true);
    }
    if (streets.small > LEAST_OF_A_STREET) {
        return Dot(select(QUIET, DEEP, limit > 0.5), true);
    }
    if (is_on_the_coast(cell, far_inland, DOTS_ACROSS_A_COAST_AMONG_STREETS)) {
        return Dot(QUIET, true);
    }
    return dithered(0.92 + 0.62 * cover_at(cell.middle).green, limit);
}

fn tone(color: i32) -> vec3<f32> {
    return three(FROM_DARK_TO_LIGHT_1 + 3u * u32(color));
}

fn colors_of(cell: Cell, is_among_streets: bool) -> Colors {
    const COVER_OF_A_LINE: f32 = 0.95;
    let limit = threshold(cell);
    var dot: Dot;
    if (is_among_streets) {
        dot = dot_among_streets(cell, limit);
    } else {
        dot = dot_from_afar(cell, limit);
    }
    if (dot.is_line) {
        return Colors(tone(DEEP), vec4<f32>(tone(dot.color), 1.0) * COVER_OF_A_LINE);
    }
    return Colors(tone(dot.color), vec4<f32>(0.0));
}

fn beside(cell: Cell, dots: vec2<f32>) -> Cell {
    return Cell(cell.index + dots, cell.inside - dots * cell.size, cell.middle + dots * cell.size, cell.size);
}

fn colors_with_even_edges(at: At, is_among_streets: bool) -> Colors {
    let half_a_pixel = 0.5 / u_rune.scale;
    let moved = At(at.p - half_a_pixel, at.home - half_a_pixel / at.grown, at.grown);
    let cell = cell_under(moved, vec2<f32>(SIDE_OF_A_DOT));
    let past_the_edge = clamp((cell.inside + 2.0 * half_a_pixel - cell.size) / (2.0 * half_a_pixel), vec2<f32>(0.0), vec2<f32>(1.0));
    var colors = colors_of(cell, is_among_streets);
    if (past_the_edge.x > 0.0) {
        colors = blend(colors, colors_of(beside(cell, vec2<f32>(1.0, 0.0)), is_among_streets), past_the_edge.x);
    }
    if (past_the_edge.y > 0.0) {
        var below = colors_of(beside(cell, vec2<f32>(0.0, 1.0)), is_among_streets);
        if (past_the_edge.x > 0.0) {
            below = blend(below, colors_of(beside(cell, vec2<f32>(1.0, 1.0)), is_among_streets), past_the_edge.x);
        }
        colors = blend(colors, below, past_the_edge.y);
    }
    return colors;
}

fn colors_from_afar(at: At) -> Colors {
    return colors_with_even_edges(at, false);
}

fn colors_among_streets(at: At) -> Colors {
    return colors_with_even_edges(at, true);
}

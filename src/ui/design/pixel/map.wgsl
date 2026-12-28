const DEEP: i32 = 1;
const QUIET: i32 = 2;
const BRIGHT: i32 = 3;
const DOTS_ACROSS_A_COAST: f32 = 1.0;
const LEAST_OF_A_BORDER: f32 = 0.42;
const DOTS_ACROSS_A_COAST_AMONG_STREETS: f32 = 0.73;

struct Along {
    index: f32,
    middle: f32,
};

struct Cell {
    index: vec2<f32>,
    middle: vec2<f32>,
    side: f32,
    cells_around_the_world: f32,
};

struct Dot {
    color: i32,
    is_line: bool,
};

fn cell_along(at: f32, first: f32, inside: f32, times_split: f32) -> Along {
    let cells = (inside + at / rune_param(SIDE_OF_A_DOT)) * times_split;
    let to_the_middle = (0.5 - fract(cells)) * rune_param(SIDE_OF_A_DOT) / times_split;
    return Along(first * times_split + floor(cells), at + to_the_middle);
}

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

fn grain(x: f32, y: f32, around_the_world: f32) -> f32 {
    return chance(vec2<f32>(x - floor(x / around_the_world) * around_the_world, y));
}

fn noise(at: vec2<f32>, around_the_world: f32) -> f32 {
    let i = floor(at);
    let part = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), at - i);
    let above = mix(grain(i.x, i.y, around_the_world), grain(i.x + 1.0, i.y, around_the_world), part.x);
    let below = mix(grain(i.x, i.y + 1.0, around_the_world), grain(i.x + 1.0, i.y + 1.0, around_the_world), part.x);
    return mix(above, below, part.y);
}

fn wave(cell: Cell) -> f32 {
    const CELLS_TO_A_WAVE: vec2<f32> = vec2<f32>(32.0, 8.0);
    let at = (cell.index + 0.5) / CELLS_TO_A_WAVE;
    let around = cell.cells_around_the_world / CELLS_TO_A_WAVE.x;
    return 0.66 * noise(at, around) + 0.34 * noise(at * 2.0, around * 2.0);
}

fn has_a_long_wave(cell: Cell, least: f32) -> bool {
    const ROWS_BETWEEN: f32 = 4.0;
    return fract(cell.index.y / ROWS_BETWEEN) == 0.0 && wave(cell) > least;
}

fn dithered(tone: f32, limit: f32) -> Dot {
    return Dot(clamp(i32(floor(tone + limit)), 0, BRIGHT), false);
}

fn rises(start: f32, end: f32, value: f32) -> f32 {
    let part = clamp((value - start) / (end - start), 0.0, 1.0);
    return part * part * (3.0 - 2.0 * part);
}

fn is_on_the_coast(cell: Cell, facts: Facts, dots_across: f32) -> bool {
    let width = dots_across * cell.side;
    return facts.points_inland < width && has_sea_within(cell.middle, width);
}

fn dot_from_afar(cell: Cell, facts: Facts, limit: f32) -> Dot {
    if (facts.points_inland > 0.0) {
        if (is_on_the_coast(cell, facts, DOTS_ACROSS_A_COAST)) {
            return Dot(BRIGHT, true);
        }
        if (facts.strongest_border > LEAST_OF_A_BORDER) {
            return Dot(select(BRIGHT, DEEP, limit > 0.67), true);
        }
        return dithered(1.02 + 0.5 * rises(26.0, 2.0, facts.points_inland) + 0.7 * (wave(cell) - 0.42), limit);
    }
    if (facts.points_inland < -9.0 && has_a_long_wave(cell, 0.6)) {
        return Dot(DEEP, false);
    }
    return dithered(0.03 + 0.62 * rises(-16.0, -1.0, facts.points_inland), limit);
}

fn dot_among_streets(cell: Cell, facts: Facts, limit: f32) -> Dot {
    const HALF_A_KIND_OF_STREET: f32 = 0.125;
    if (facts.points_inland <= 0.0) {
        if (has_a_long_wave(cell, 0.56)) {
            return Dot(QUIET, false);
        }
        return dithered(0.12, limit);
    }
    if (facts.street > WIDE_STREET - HALF_A_KIND_OF_STREET) {
        return Dot(BRIGHT, true);
    }
    if (facts.street > SIDE_STREET - HALF_A_KIND_OF_STREET) {
        return Dot(QUIET, true);
    }
    if (facts.street > SMALL_STREET - HALF_A_KIND_OF_STREET) {
        return Dot(select(QUIET, DEEP, limit > 0.5), true);
    }
    if (is_on_the_coast(cell, facts, DOTS_ACROSS_A_COAST_AMONG_STREETS)) {
        return Dot(QUIET, true);
    }
    return dithered(0.92 + 0.62 * facts.green, limit);
}

struct Colors {
    under_the_weather: vec3<f32>,
    over_the_weather: vec4<f32>,
};

fn blend(a: Colors, b: Colors, part: f32) -> Colors {
    return Colors(
        mix(a.under_the_weather, b.under_the_weather, part),
        mix(a.over_the_weather, b.over_the_weather, part),
    );
}

fn colors_of(cell: Cell) -> Colors {
    const COVER_OF_A_LINE: f32 = 0.95;
    let facts = facts_around(cell.middle, cell.side);
    let limit = threshold(cell);
    var dot: Dot;
    if (facts.street > BESIDE_THE_STREETS * 0.5) {
        dot = dot_among_streets(cell, facts, limit);
    } else {
        dot = dot_from_afar(cell, facts, limit);
    }
    if (dot.is_line) {
        return Colors(tone(DEEP), vec4<f32>(tone(dot.color), 1.0) * COVER_OF_A_LINE);
    }
    return Colors(tone(dot.color), vec4<f32>(0.0));
}

fn tone(color: i32) -> vec3<f32> {
    return three(FROM_DARK_TO_LIGHT + 3u * u32(color));
}

fn colors_at(p: vec2<f32>, times_split: f32) -> Colors {
    let half_a_pixel = 0.5 / u_rune.scale;
    let side = rune_param(SIDE_OF_A_DOT) / times_split;
    let around = rune_param(DOTS_AROUND_THE_WORLD) * times_split;
    let first = vec2<f32>(rune_param(FIRST_COLUMN), rune_param(FIRST_ROW));
    let inside = vec2<f32>(rune_param(INSIDE_THE_FIRST_COLUMN), rune_param(INSIDE_THE_FIRST_ROW));
    let left = cell_along(p.x - half_a_pixel, first.x, inside.x, times_split);
    let right = cell_along(p.x + half_a_pixel, first.x, inside.x, times_split);
    let top = cell_along(p.y - half_a_pixel, first.y, inside.y, times_split);
    let bottom = cell_along(p.y + half_a_pixel, first.y, inside.y, times_split);
    let edge = vec2<f32>(left.middle, top.middle) + side * 0.5;
    let past_the_edge = clamp((p + half_a_pixel - edge) / (2.0 * half_a_pixel), vec2<f32>(0.0), vec2<f32>(1.0));
    let is_one_column = left.index == right.index;
    var colors = colors_of(cell_of(left, top, side, around));
    if (!is_one_column) {
        colors = blend(colors, colors_of(cell_of(right, top, side, around)), past_the_edge.x);
    }
    if (top.index != bottom.index) {
        var below = colors_of(cell_of(left, bottom, side, around));
        if (!is_one_column) {
            below = blend(below, colors_of(cell_of(right, bottom, side, around)), past_the_edge.x);
        }
        colors = blend(colors, below, past_the_edge.y);
    }
    return colors;
}

fn cell_of(x: Along, y: Along, side: f32, around_the_world: f32) -> Cell {
    return Cell(vec2<f32>(x.index, y.index), vec2<f32>(x.middle, y.middle), side, around_the_world);
}

fn colors_while_dots_split(p: vec2<f32>) -> Colors {
    const WHOLE: f32 = 1.0;
    const SPLIT_IN_FOUR: f32 = 2.0;
    let split = rune_param(SPLIT);
    if (split <= 0.0) {
        return colors_at(p, WHOLE);
    }
    if (split >= 1.0) {
        return colors_at(p, SPLIT_IN_FOUR);
    }
    return blend(colors_at(p, WHOLE), colors_at(p, SPLIT_IN_FOUR), split);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size;
    let down = part_of_the_world_down(p);
    if (down < 0.0 || down > 1.0) {
        return rune_from_srgb(vec4<f32>(three(SPACE_PAST_THE_POLES), 1.0));
    }
    let color = colors_while_dots_split(p);
    let weather = weather_over(p);
    let ground = mix(color.under_the_weather, weather.rgb, weather.a);
    let lines = color.over_the_weather;
    return rune_from_srgb(vec4<f32>(ground * (1.0 - lines.a) + lines.rgb, 1.0));
}

struct At {
    p: vec2<f32>,
    home: vec2<f32>,
    grown: f32,
};

struct Cover {
    built: f32,
    green: f32,
};

struct Streets {
    small: f32,
    side: f32,
    main: f32,
    motorway: f32,
};

struct Slope {
    inland: f32,
    steepness: vec2<f32>,
};

struct Cell {
    index: vec2<f32>,
    inside: vec2<f32>,
    middle: vec2<f32>,
    size: vec2<f32>,
};

fn points(part: f32) -> f32 {
    let widths_of_the_world = (exp2(part * DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE) - 1.0) * SHORTEST_DISTANCE_TOLD_APART;
    return widths_of_the_world * rune_param(ZOOM);
}

fn points_inland(p: vec2<f32>) -> f32 {
    let from_the_coast = land_at(p).x * 2.0 - 1.0;
    return sign(from_the_coast) * points(abs(from_the_coast));
}

fn slope_around(p: vec2<f32>, reach: f32) -> Slope {
    let east = points_inland(p + vec2<f32>(reach, 0.0));
    let west = points_inland(p - vec2<f32>(reach, 0.0));
    let south = points_inland(p + vec2<f32>(0.0, reach));
    let north = points_inland(p - vec2<f32>(0.0, reach));
    return Slope((east + west + south + north) * 0.25, vec2<f32>(east - west, south - north) / (2.0 * reach));
}

fn inland_told_apart_within(points_from_the_coast: f32, p: vec2<f32>, reach: f32) -> f32 {
    let here = points_inland(p);
    if (abs(here) > points_from_the_coast + reach) {
        return here;
    }
    return slope_around(p, reach).inland;
}

fn slope_far_from_a_coast(p: vec2<f32>) -> Slope {
    const PLACES: i32 = 16;
    const TURN_BETWEEN_PLACES: f32 = 2.399963;
    const REACH_OF_ITS_DISTANCE: f32 = 0.3;
    const NEAREST_REACH: f32 = 2.5;
    const FURTHEST_REACH: f32 = 7.4;
    let reach = clamp(abs(points_inland(p)) * REACH_OF_ITS_DISTANCE, NEAREST_REACH, FURTHEST_REACH);
    var sum = 0.0;
    var leaning = vec2<f32>(0.0);
    for (var i = 0; i < PLACES; i++) {
        let turn = f32(i) * TURN_BETWEEN_PLACES;
        let aside = vec2<f32>(cos(turn), sin(turn)) * sqrt((f32(i) + 0.5) / f32(PLACES));
        let inland = points_inland(p + aside * reach);
        sum += inland;
        leaning += aside * inland;
    }
    const MEAN_SQUARE_ALONG_AN_AXIS: f32 = 0.25;
    return Slope(sum / f32(PLACES), leaning / (f32(PLACES) * MEAN_SQUARE_ALONG_AN_AXIS * reach));
}

fn points_to_a_border(p: vec2<f32>) -> f32 {
    const BESIDE: f32 = 1.5;
    let here = points(land_at(p).y);
    if (here > 2.0 * BESIDE) {
        return here;
    }
    let across = points(land_at(p + vec2<f32>(BESIDE, 0.0)).y) - points(land_at(p - vec2<f32>(BESIDE, 0.0)).y);
    let down = points(land_at(p + vec2<f32>(0.0, BESIDE)).y) - points(land_at(p - vec2<f32>(0.0, BESIDE)).y);
    return max(abs(across), abs(down)) * 0.5;
}

fn strength_of_a_border(p: vec2<f32>) -> f32 {
    const DISPUTED: f32 = 0.45;
    let from_a_disputed_one = abs(land_at(p).z - NO_STREETS_KNOWN_BESIDE_A_DISPUTED_BORDER);
    return select(1.0, DISPUTED, from_a_disputed_one < 0.05);
}

fn border(p: vec2<f32>, half_its_width: f32) -> f32 {
    let cover = line(points_to_a_border(p), half_its_width);
    if (cover <= 0.0) {
        return 0.0;
    }
    return cover * strength_of_a_border(p);
}

fn cover_at(p: vec2<f32>) -> Cover {
    let cover = land_at(p).z;
    let is_known = rises(0.6 * BUILT_UP, 0.9 * BUILT_UP, cover);
    return Cover(
        is_known * clamp((OPEN_COUNTRY - cover) / (OPEN_COUNTRY - BUILT_UP), 0.0, 1.0),
        clamp((cover - OPEN_COUNTRY) / (GREEN - OPEN_COUNTRY), 0.0, 1.0),
    );
}

fn streets_of(covers: vec3<f32>) -> Streets {
    return Streets(min(covers.x * 2.0, 1.0), max(covers.x * 2.0 - 1.0, 0.0), covers.y, covers.z);
}

fn covers_at(p: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(lines_on_the_land, smoothly, p / seen.size, 0.0).rgb;
}

fn streets_at(p: vec2<f32>) -> Streets {
    return streets_of(covers_at(p));
}

fn streets_across(middle: vec2<f32>, size: vec2<f32>) -> Streets {
    const EACH_WAY: i32 = 1;
    const ALL: f32 = 9.0;
    var sum = vec4<f32>(0.0);
    for (var y = -EACH_WAY; y <= EACH_WAY; y++) {
        for (var x = -EACH_WAY; x <= EACH_WAY; x++) {
            let here = streets_at(middle + vec2<f32>(f32(x), f32(y)) * size / 3.0);
            sum += vec4<f32>(here.small, here.side, here.main, here.motorway);
        }
    }
    let mean = sum / ALL;
    return Streets(mean.x, mean.y, mean.z, mean.w);
}

fn at_once(p: vec2<f32>) -> At {
    let grown = rune_param(GROWN);
    return At(p, two(CORNER_OF_THE_PATTERN) + p / grown, grown);
}

fn at_twice_as_fine(p: vec2<f32>) -> At {
    let grown = rune_param(GROWN) * 0.5;
    return At(p, two(CORNER_ONCE_TWICE_AS_FINE) + p / grown, grown);
}

fn cell_under(at: At, size_at_home: vec2<f32>) -> Cell {
    let cells = at.home / size_at_home;
    let index = floor(cells);
    let size = size_at_home * at.grown;
    let inside = (cells - index) * size;
    return Cell(index, inside, at.p - inside + size * 0.5, size);
}

fn within(cell: Cell, points_around_it: f32) -> f32 {
    let from_the_edge = min(cell.inside, cell.size - cell.inside) - points_around_it;
    let cover = clamp(from_the_edge * seen.pixels_to_a_point + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    return cover.x * cover.y;
}

fn rises(start: f32, end: f32, value: f32) -> f32 {
    let part = clamp((value - start) / (end - start), 0.0, 1.0);
    return part * part * (3.0 - 2.0 * part);
}

fn edge(points_inside: f32) -> f32 {
    return clamp(points_inside * seen.pixels_to_a_point + 0.5, 0.0, 1.0);
}

fn line(points_from_its_middle: f32, half_its_width: f32) -> f32 {
    return edge(half_its_width - abs(points_from_its_middle));
}

fn stripe(lines_along: f32, points_apart: f32, half_its_width: f32) -> f32 {
    return line((fract(lines_along) - 0.5) * points_apart, half_its_width);
}

fn noise(at: vec2<f32>) -> f32 {
    let i = floor(at);
    let part = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), at - i);
    let above = mix(chance(i), chance(i + vec2<f32>(1.0, 0.0)), part.x);
    let below = mix(chance(i + vec2<f32>(0.0, 1.0)), chance(i + vec2<f32>(1.0, 1.0)), part.x);
    return mix(above, below, part.y);
}

fn noise_with_smaller_waves(at: vec2<f32>) -> f32 {
    let smaller = noise(at * 2.1 + vec2<f32>(7.0, 3.0)) * 0.28 + noise(at * 4.3 + vec2<f32>(3.0, 0.0)) * 0.12;
    return noise(at) * 0.6 + smaller;
}

fn painted(below: vec4<f32>, color: vec3<f32>, cover: f32) -> vec4<f32> {
    let part = clamp(cover, 0.0, 1.0);
    return below * (1.0 - part) + vec4<f32>(color, 1.0) * part;
}

const NO_COLORS: Colors = Colors(vec3<f32>(0.0), vec4<f32>(0.0));

fn with_a_part_of(all: Colors, colors: Colors, part: f32) -> Colors {
    return Colors(
        all.under_the_weather + colors.under_the_weather * part,
        all.over_the_weather + colors.over_the_weather * part,
    );
}

fn at_a_pattern(p: vec2<f32>, is_twice_as_fine: bool) -> At {
    if (is_twice_as_fine) {
        return at_twice_as_fine(p);
    }
    return at_once(p);
}

fn part_of(is_the_next: bool, how_far_it_has_come: f32) -> f32 {
    return select(1.0 - how_far_it_has_come, how_far_it_has_come, is_the_next);
}

fn colors_at(p: vec2<f32>) -> Colors {
    const LOOKS_IN_EVERY_PATTERN: i32 = 4;
    let has_streets = rises(rune_param(ZOOMS_WHERE_STREETS_APPEAR), rune_param(ZOOMS_WHERE_STREETS_APPEAR + 1u), rune_param(ZOOM));
    let becomes_finer = select(0.0, rune_param(BECOMES_TWICE_AS_FINE), HAS_A_PATTERN);
    var colors = NO_COLORS;
    for (var i = 0; i < LOOKS_IN_EVERY_PATTERN; i++) {
        let is_among_streets = i % 2 == 1;
        let is_twice_as_fine = i >= 2;
        let part = part_of(is_among_streets, has_streets) * part_of(is_twice_as_fine, becomes_finer);
        if (part <= 0.0) {
            continue;
        }
        let at = at_a_pattern(p, is_twice_as_fine);
        if (is_among_streets) {
            colors = with_a_part_of(colors, colors_among_streets(at), part);
        } else {
            colors = with_a_part_of(colors, colors_from_afar(at), part);
        }
    }
    return colors;
}

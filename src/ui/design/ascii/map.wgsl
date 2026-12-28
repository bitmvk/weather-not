const HAS_A_PATTERN: bool = true;
const LETTER: vec2<f32> = vec2<f32>(4.0, 8.0);

fn printed(cell: Cell, sign: u32, ink: vec3<f32>, strength: f32) -> vec4<f32> {
    let signs = vec2<f32>(rune_param(SIGNS_IN_A_ROW), rune_param(ROWS_OF_SIGNS));
    let place = vec2<f32>(f32(sign) % signs.x, floor(f32(sign) / signs.x));
    let half_a_texel = 0.5 / vec2<f32>(rune_param(WIDTH_OF_A_SIGN), rune_param(HEIGHT_OF_A_SIGN));
    let inside = clamp(cell.inside / cell.size, half_a_texel, 1.0 - half_a_texel);
    let cover = textureSampleLevel(first_of_its_own, smoothly, (place + inside) / signs, 0.0).r;
    return painted(vec4<f32>(0.0), ink, cover * strength);
}

fn density_of_the_country(at: At, p: vec2<f32>) -> f32 {
    let far_inland = points_inland(p);
    if (far_inland < 0.0) {
        return 0.0;
    }
    let home = at.home + (p - at.p) / at.grown;
    let height = rises(0.42, 0.75, noise_with_smaller_waves(home / 46.0));
    let country = 0.10 + 0.18 * rises(40.0, 2.0, far_inland) + 0.34 * height;
    return max(country, 0.95 * rises(3.0, 0.8, far_inland));
}

fn level_at(at: At, p: vec2<f32>) -> f32 {
    return round(density_of_the_country(at, p) * (rune_param(LEVELS) - 1.0));
}

fn sign_that_looks_like_the_country(at: At, cell: Cell) -> u32 {
    let quarter = cell.size * 0.25;
    let aside = vec2<f32>(quarter.x, -quarter.y);
    let levels = rune_param(LEVELS);
    let above = vec2<f32>(level_at(at, cell.middle - quarter), level_at(at, cell.middle + aside));
    let below = vec2<f32>(level_at(at, cell.middle - aside), level_at(at, cell.middle + quarter));
    let place = vec2<f32>(above.x * levels + above.y, below.x * levels + below.y);
    return u32(round(textureSampleLevel(second_of_its_own, smoothly, (place + 0.5) / (levels * levels), 0.0).r * 255.0));
}

fn sign_of_the_sea(cell: Cell, far_inland: f32) -> u32 {
    let wave = noise_with_smaller_waves(cell.index * vec2<f32>(1.0 / 13.0, 0.9));
    if (wave > 0.58) {
        return WAVE;
    }
    if (far_inland > -14.0) {
        return DASH;
    }
    return select(BLANK, DOT, fract((cell.index.x + 2.0 * cell.index.y) * 0.25) == 0.0);
}

fn striped_paper(at: At, cell: Cell) -> vec3<f32> {
    const ROWS_OF_A_STRIPE: f32 = 3.0;
    let is_striped = fract(floor(cell.index.y / ROWS_OF_A_STRIPE) * 0.5) == 0.0;
    let paper = select(three(PAPER), three(STRIPE), is_striped);
    return mix(paper, three(HIGH_GROUND), edge(points_inland(at.p)) * 0.85);
}

fn colors_from_afar(at: At) -> Colors {
    const NEAR_THE_COAST: f32 = 5.0;
    let cell = cell_under(at, LETTER);
    let paper = striped_paper(at, cell);
    let far_inland = points_inland(cell.middle);
    if (far_inland < -0.3 * cell.size.x) {
        return Colors(paper, printed(cell, sign_of_the_sea(cell, far_inland), three(BLUE), 0.62));
    }
    if (points_to_a_border(cell.middle) < cell.size.x * 0.6) {
        return Colors(paper, printed(cell, PLUS, three(RED), strength_of_a_border(cell.middle)));
    }
    let strength = select(0.5, 0.95, far_inland < NEAR_THE_COAST);
    return Colors(paper, printed(cell, sign_that_looks_like_the_country(at, cell), three(BLACK), strength));
}

fn side_street_at(cell: Cell, across: f32, down: f32) -> f32 {
    return covers_at(cell.middle + vec2<f32>(across, down) * cell.size).x;
}

fn sign_that_runs_like_a_side_street(cell: Cell) -> u32 {
    let upright = side_street_at(cell, 0.0, -0.35) + side_street_at(cell, 0.0, 0.35);
    let level = side_street_at(cell, -0.35, 0.0) + side_street_at(cell, 0.35, 0.0);
    let rising = side_street_at(cell, -0.25, 0.35) + side_street_at(cell, 0.25, -0.35);
    let falling = side_street_at(cell, -0.25, -0.35) + side_street_at(cell, 0.25, 0.35);
    let most = max(max(upright, level), max(rising, falling));
    if (most == upright) {
        return UPRIGHT;
    }
    if (most == level) {
        return DASH;
    }
    return select(FALLING, RISING, most == rising);
}

fn blade_of_grass(cell: Cell) -> u32 {
    let which = chance(cell.index);
    return select(select(APOSTROPHE, COMMA, which < 0.75), QUOTE, which < 0.5);
}

fn colors_among_streets(at: At) -> Colors {
    let cell = cell_under(at, LETTER);
    let paper = three(PAPER);
    if (points_inland(cell.middle) < -0.3 * cell.size.x) {
        let is_every_second = fract((cell.index.x + cell.index.y) * 0.5) == 0.0;
        return Colors(paper, printed(cell, select(BLANK, WAVE, is_every_second), three(BLUE), 0.8));
    }
    let streets = streets_across(cell.middle, cell.size);
    if (streets.motorway > 0.11) {
        return Colors(paper, printed(cell, HASH, three(RED), 1.0));
    }
    if (streets.main > 0.11) {
        return Colors(paper, printed(cell, HASH, three(BLACK), 1.0));
    }
    if (streets.side > 0.08) {
        return Colors(paper, printed(cell, sign_that_runs_like_a_side_street(cell), three(BLACK), 0.75));
    }
    if (cover_at(cell.middle).green > 0.5) {
        return Colors(paper, printed(cell, blade_of_grass(cell), three(QUIET), 0.4));
    }
    return Colors(paper, vec4<f32>(0.0));
}

const HAS_A_PATTERN: bool = true;
const HALF_A_FLAP: vec2<f32> = vec2<f32>(7.0, 4.0);
const POINTS_BETWEEN_FLAPS: f32 = 0.5;

fn wear(cell: Cell) -> f32 {
    return 0.05 * (chance(cell.index) - 0.5);
}

fn share_of_land(cell: Cell) -> f32 {
    let half = 0.5 * (cell.size.x + cell.size.y) * 0.5;
    return clamp(0.5 + 0.5 * inland_told_apart_within(half, cell.middle, 0.5 * half) / half, 0.0, 1.0);
}

fn flap(cell: Cell, color: vec3<f32>, is_raised: bool) -> Colors {
    let is_lower = fract(cell.index.y * 0.5) > 0.25;
    let down = cell.inside.y / cell.size.y;
    let light = select(1.0 + 0.10 * (1.0 - down), 0.86, is_lower);
    let worn = mix(color, vec3<f32>(1.0), max(wear(cell), 0.0));
    let aside = min(cell.inside.x, cell.size.x - cell.inside.x);
    let from_the_top = select(cell.inside.y, cell.inside.y + cell.size.y, is_lower);
    let from_the_bottom = select(cell.size.y * 2.0 - cell.inside.y, cell.size.y - cell.inside.y, is_lower);
    let gap = edge(POINTS_BETWEEN_FLAPS - min(aside, min(from_the_top, from_the_bottom)));
    let hinge = select(edge(cell.inside.y - cell.size.y + POINTS_BETWEEN_FLAPS), 0.0, is_lower);
    let upper_edge = edge(2.0 * POINTS_BETWEEN_FLAPS - from_the_top);
    let shine = select(0.0, select(0.17, 0.10, is_lower), is_raised);
    let shine_of_the_edge = select(0.12, 0.34, is_raised);
    let white = vec3<f32>(1.0);
    var over = painted(vec4<f32>(0.0), white, mix(shine, shine_of_the_edge, upper_edge)) * (1.0 - max(gap, hinge));
    over += vec4<f32>(three(BEHIND_THE_FLAPS), 1.0) * max(gap * 0.55, hinge * 0.45);
    return Colors(min(worn * light, vec3<f32>(1.0)), over);
}

fn colors_from_afar(at: At) -> Colors {
    let cell = cell_under(at, HALF_A_FLAP);
    let share = share_of_land(cell);
    let land = rises(0.25, 0.75, share);
    var color = mix(three(SEA), three(PLAIN_LAND), clamp(land * (1.0 + 3.0 * wear(cell)), 0.0, 1.0));
    if (points_to_a_border(cell.middle) < cell.size.x * 0.4) {
        color = mix(color, three(BORDER), 0.6 * strength_of_a_border(cell.middle));
    }
    return flap(cell, color, share > 0.5);
}

fn colors_among_streets(at: At) -> Colors {
    let cell = cell_under(at, HALF_A_FLAP);
    let share = share_of_land(cell);
    if (share <= 0.5) {
        return flap(cell, three(RIVER), false);
    }
    let streets = streets_across(cell.middle, cell.size);
    var color = mix(three(SHORE), three(CITY), rises(0.25, 0.75, share));
    color = mix(color, three(PARK), cover_at(cell.middle).green);
    color = mix(color, three(SIDE_STREET), min(streets.side * 2.0, 1.0) * 0.6);
    color = mix(color, three(MAIN_STREET), min(streets.main * 2.4, 1.0));
    return flap(cell, mix(color, three(SIGNAL), min(streets.motorway * 2.4, 1.0)), false);
}

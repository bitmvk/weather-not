const HAS_A_PATTERN: bool = true;
const BLOCK: vec2<f32> = vec2<f32>(4.5, 5.0);
const AROUND_A_FULL_BLOCK: f32 = 0.5;
const AROUND_A_SMALLER_BLOCK: f32 = 1.0;
const AROUND_A_POINT: f32 = 1.5;

fn block(cell: Cell, ground: u32, ink: u32, around_it: f32, strength: f32) -> Colors {
    return Colors(three(ground), painted(vec4<f32>(0.0), three(ink), within(cell, around_it * cell.size.x / BLOCK.x) * strength));
}

fn is_land(middle: vec2<f32>) -> bool {
    return points_inland(middle) > 0.0;
}

fn is_at_a_coast(cell: Cell) -> bool {
    let beside = vec2<f32>(cell.size.x, 0.0);
    let below = vec2<f32>(0.0, cell.size.y);
    let is_among_land = is_land(cell.middle - beside) && is_land(cell.middle + beside) && is_land(cell.middle - below) && is_land(cell.middle + below);
    return !is_among_land;
}

fn colors_from_afar(at: At) -> Colors {
    let cell = cell_under(at, BLOCK);
    let far_inland = points_inland(cell.middle);
    if (far_inland <= 0.0) {
        return Colors(three(PAGE), vec4<f32>(0.0));
    }
    if (far_inland < 2.0 * cell.size.y && is_at_a_coast(cell)) {
        return block(cell, PAGE, GREEN_BLOCK, AROUND_A_FULL_BLOCK, 1.0);
    }
    if (points_to_a_border(cell.middle) < cell.size.x * 0.5) {
        return block(cell, PAGE, LINES, AROUND_A_SMALLER_BLOCK, strength_of_a_border(cell.middle));
    }
    return block(cell, PAGE, GREEN_BLOCK, AROUND_A_POINT, 0.75);
}

fn colors_among_streets(at: At) -> Colors {
    let cell = cell_under(at, BLOCK);
    if (inland_told_apart_within(0.0, cell.middle, 0.25 * cell.size.x) <= 0.0) {
        return Colors(three(WATER), vec4<f32>(0.0));
    }
    let streets = streets_across(cell.middle, cell.size);
    if (streets.motorway > 0.1) {
        return block(cell, PAGE, MOTORWAY, AROUND_A_FULL_BLOCK, 1.0);
    }
    if (streets.main > 0.1) {
        return block(cell, PAGE, LINES, AROUND_A_SMALLER_BLOCK, 1.0);
    }
    if (streets.side > 0.1) {
        return block(cell, PAGE, SIDE_STREET, AROUND_A_POINT, 1.0);
    }
    if (cover_at(cell.middle).green > 0.5) {
        return block(cell, PAGE, GREEN_BLOCK, AROUND_A_POINT, 1.0);
    }
    return Colors(three(PAGE), vec4<f32>(0.0));
}

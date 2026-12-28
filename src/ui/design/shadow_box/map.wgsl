const HAS_A_PATTERN: bool = false;
const TOP_SHEET: i32 = 4;
const FURTHEST_A_SHADOW_REACHES: f32 = 9.0;
const DEEPEST_A_SHEET_IS_SEEN: f32 = 50.0;

struct Sheet {
    inside: f32,
    inside_near_the_lamp: f32,
    inside_nearer_the_lamp: f32,
};

fn towards_the_lamp(sheet: i32, share: f32) -> vec2<f32> {
    return -vec2<f32>(0.8, 1.0) * select(2.6, 3.4, sheet == TOP_SHEET) * share;
}

const FAR: f32 = 1.0;
const NEAR: f32 = 0.45;

fn sheet_on_a_slope(sheet: i32, slope: Slope) -> Sheet {
    let inside = slope.inland + points_further_out(sheet);
    let far = inside + dot(slope.steepness, towards_the_lamp(sheet, FAR));
    let near = inside + dot(slope.steepness, towards_the_lamp(sheet, NEAR));
    return Sheet(inside, near, far);
}

fn top_sheet(p: vec2<f32>, sharpness: f32) -> Sheet {
    let near = points_inland(p + towards_the_lamp(TOP_SHEET, NEAR));
    let far = slope_around(p + towards_the_lamp(TOP_SHEET, FAR), sharpness).inland;
    return Sheet(slope_around(p, sharpness).inland, near, far);
}

fn points_further_out(sheet: i32) -> f32 {
    return select(select(34.0, 18.0, sheet == 2), 7.0, sheet == 3);
}

fn shade_under(sheet: Sheet) -> f32 {
    return 0.65 * rises(-2.8, 1.6, sheet.inside_nearer_the_lamp) + 0.35 * rises(-1.2, 0.8, sheet.inside_near_the_lamp);
}

fn fibre(p: vec2<f32>) -> f32 {
    return mix(fibre_of(at_once(p)), fibre_of(at_twice_as_fine(p)), rune_param(BECOMES_TWICE_AS_FINE));
}

fn fibre_of(at: At) -> f32 {
    return (noise(at.home / vec2<f32>(2.2, 9.0)) - 0.5) * 0.022 + (chance(at.home * 2.0) - 0.5) * 0.018;
}

struct Stack {
    color: vec3<f32>,
    shadow: f32,
    coast: f32,
};

fn stack_at(p: vec2<f32>, top_paper: vec3<f32>, sharpness: f32) -> Stack {
    let top = top_sheet(p, sharpness);
    if (edge(top.inside) >= 1.0) {
        return Stack(lit(top_paper, top), 0.0, top.inside);
    }
    var stack = Stack(three(FROM_THE_FLOOR_1), 0.0, top.inside);
    if (top.inside < -DEEPEST_A_SHEET_IS_SEEN) {
        return stack;
    }
    let slope = slope_far_from_a_coast(p);
    for (var i = 1; i < TOP_SHEET; i++) {
        stack = with_a_sheet(stack, sheet_on_a_slope(i, slope), three(FROM_THE_FLOOR_1 + 3u * u32(i)));
    }
    return with_a_sheet(stack, top, top_paper);
}

fn lit(paper: vec3<f32>, sheet: Sheet) -> vec3<f32> {
    return mix(paper, vec3<f32>(1.0), rises(1.2, 0.1, sheet.inside) * 0.5 * rune_param(LIGHT_ON_AN_EDGE));
}

fn with_a_sheet(below: Stack, sheet: Sheet, paper: vec3<f32>) -> Stack {
    let cover = edge(sheet.inside);
    let is_in_reach = sheet.inside > -FURTHEST_A_SHADOW_REACHES;
    let shade = shade_under(sheet) * rune_param(STRENGTH_OF_A_SHADOW) * f32(cover < 1.0 && is_in_reach);
    let color = mix(below.color, three(SHADOW), shade * 0.45);
    let shadow = 1.0 - (1.0 - below.shadow) * (1.0 - shade * 0.55);
    return Stack(mix(color, lit(paper, sheet), cover), shadow * (1.0 - cover), below.coast);
}

fn creased(p: vec2<f32>, shadow: f32) -> vec4<f32> {
    const HALF_THE_WIDTH: f32 = 0.5;
    let crease = border(p, HALF_THE_WIDTH);
    let crease_above = border(p - vec2<f32>(0.0, 1.0), HALF_THE_WIDTH);
    var over = painted(vec4<f32>(0.0), three(SHADOW), shadow);
    over = painted(over, three(CREASE), crease * 0.45);
    return painted(over, vec3<f32>(1.0), crease_above * (1.0 - crease) * rune_param(LIGHT_BESIDE_A_CREASE) * 0.6);
}

fn colors_from_afar(at: At) -> Colors {
    let stack = stack_at(at.p, three(FROM_THE_FLOOR_5), 0.6);
    let rim = rises(0.9, 0.0, abs(stack.coast));
    return Colors(stack.color + fibre(at.p), painted(creased(at.p, stack.shadow), three(CREASE), rim * 0.35));
}

fn width_of_grooves(streets: Streets, small: f32, side: f32) -> f32 {
    return max(max(streets.main, streets.motorway), max(streets.side * side, streets.small * small));
}

fn colors_among_streets(at: At) -> Colors {
    let moss = cover_at(at.p).green;
    let moss_towards_the_lamp = cover_at(at.p - vec2<f32>(1.8, 2.2)).green;
    let edge_of_the_moss = mix(three(FROM_THE_FLOOR_5), three(SHADOW), moss_towards_the_lamp * (1.0 - moss) * 0.16);
    let stack = stack_at(at.p, mix(edge_of_the_moss, three(MOSS), moss), 0.3);
    let groove = width_of_grooves(streets_at(at.p), 0.45, 1.0) * edge(stack.coast);
    let light_in_it = width_of_grooves(streets_at(at.p - vec2<f32>(0.8, 1.0)), 0.0, 0.8);
    let color = mix(stack.color, mix(three(DEEP_IN_A_GROOVE), three(GROOVE), light_in_it), groove);
    return Colors(color + fibre(at.p), creased(at.p, stack.shadow));
}

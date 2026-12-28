const HAS_A_PATTERN: bool = true;
const BETWEEN_WAVES: f32 = 3.4;
const BETWEEN_SHADES: f32 = 2.9;

struct Hand {
    strays_to: vec2<f32>,
    trembles: f32,
    press: f32,
};

fn hand_at(at: At) -> Hand {
    let trembles = (noise(at.home / 9.0) - 0.5) * 0.8;
    return Hand(at.p + vec2<f32>(trembles, -trembles), trembles, noise(at.home / 13.0 + vec2<f32>(4.0, 0.0)));
}

fn wave(at: At, hand: Hand, near: f32) -> f32 {
    let row = (at.home.y + hand.trembles * 1.4) / BETWEEN_WAVES;
    let widest = 0.17 + 0.27 * (0.20 + 0.75 * near);
    let breaks = noise_with_smaller_waves(vec2<f32>(at.home.x / 60.0, floor(row) * 0.77));
    let half = widest * rises(0.62, 0.42, breaks - near * 0.55);
    return stripe(row, BETWEEN_WAVES * at.grown, half) * rises(0.04, 0.25, half) * (0.42 + 0.33 * near);
}

fn dashed_border(below: vec4<f32>, at: At, hand: Hand) -> vec4<f32> {
    const FROM_DASH_TO_DASH: f32 = 9.0;
    const LENGTH_OF_A_DASH: f32 = 5.6;
    let is_dash = fract((at.home.x + at.home.y) / FROM_DASH_TO_DASH) < LENGTH_OF_A_DASH / FROM_DASH_TO_DASH;
    return painted(below, three(INK), border(hand.strays_to, 0.5) * 0.6 * f32(is_dash));
}

fn colors_from_afar(at: At) -> Colors {
    let hand = hand_at(at);
    let far_inland = slope_around(hand.strays_to, 0.45).inland;
    let soft = slope_around(hand.strays_to, 2.7);
    let is_land = rises(-0.3, 0.3, far_inland);
    var ink = vec4<f32>(0.0);
    if (is_land < 1.0) {
        let reach = 19.0 + 26.0 * noise(at.home / vec2<f32>(70.0, 40.0) + vec2<f32>(0.0, 9.0));
        let near = rises(-reach, -reach * 0.35, soft.inland);
        ink = painted(ink, three(INK), wave(at, hand, near) * (1.0 - is_land));
    } else {
        let reach = 5.0 + 6.0 * hand.press;
        let falls_to_the_south_east = dot(soft.steepness, vec2<f32>(-5.0));
        let across = (at.home.x - at.home.y) / BETWEEN_SHADES / 1.41421;
        let shade = stripe(across, BETWEEN_SHADES * at.grown, 0.52 * (1.0 - min(far_inland / reach, 1.0)));
        let is_near = f32(far_inland < reach);
        ink = painted(ink, three(INK), shade * 0.85 * is_near * rises(0.8, 1.6, falls_to_the_south_east));
    }
    ink = painted(ink, three(INK), line(far_inland, 0.38 + 0.5 * hand.press));
    return Colors(mix(three(WASH), three(PAPER), is_land), dashed_border(ink, at, hand));
}

fn wide_road(p: vec2<f32>) -> f32 {
    let covers = covers_at(p);
    return max(covers.y, covers.z);
}

fn edge_of_a_wide_road(p: vec2<f32>, wide: f32) -> f32 {
    const REACH: f32 = 0.9;
    let beside = max(wide_road(p + vec2<f32>(REACH, 0.0)), wide_road(p - vec2<f32>(REACH, 0.0)));
    let above_and_below = max(wide_road(p + vec2<f32>(0.0, REACH)), wide_road(p - vec2<f32>(0.0, REACH)));
    return max(beside, above_and_below) * (1.0 - wide);
}

fn colors_among_streets(at: At) -> Colors {
    const BETWEEN_ROOFS: f32 = 3.4;
    const INK_OF_THE_WAVES: f32 = 0.6;
    let hand = hand_at(at);
    let far_inland = points_inland(hand.strays_to);
    let is_land = rises(-0.3, 0.3, far_inland);
    let cover = cover_at(hand.strays_to);
    let streets = streets_at(hand.strays_to);
    let wide = max(streets.main, streets.motorway);
    let any_road = max(wide, max(streets.small, streets.side));
    let beside_the_roads = (1.0 - any_road) * is_land;
    let roofs = stripe((at.home.x + at.home.y) / BETWEEN_ROOFS, BETWEEN_ROOFS * at.grown, 0.26);
    let leaves = rises(0.60, 0.70, noise(at.home / 1.7));
    var ink = painted(vec4<f32>(0.0), three(INK), wave(at, hand, 1.0) * (1.0 - is_land) * INK_OF_THE_WAVES);
    ink = painted(ink, three(INK), cover.built * beside_the_roads * roofs * 0.38);
    ink = painted(ink, three(INK), cover.green * beside_the_roads * leaves * 0.34);
    ink = painted(ink, three(INK), streets.small * 0.4);
    ink = painted(ink, three(INK), streets.side * 0.62);
    ink = painted(ink, three(INK), edge_of_a_wide_road(hand.strays_to, wide));
    ink = painted(ink, three(PAPER), streets.main);
    ink = painted(ink, three(INK), streets.motorway);
    ink = painted(ink, three(INK), line(far_inland, 0.32));
    let water = mix(three(WASH), three(INK), 0.12);
    return Colors(mix(water, three(PAPER), max(is_land, any_road * is_land)), dashed_border(ink, at, hand));
}

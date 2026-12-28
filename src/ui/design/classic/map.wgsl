const HAS_A_PATTERN: bool = true;
const REACH_OF_CHALK_FROM_THE_COAST: f32 = 3.0;
const FURTHEST_THE_HAND_STRAYS: f32 = 1.6;

fn shake(at: vec2<f32>, which: f32) -> f32 {
    return (noise(at / 7.0 + vec2<f32>(which, 0.0)) - 0.5) * 2.4 + (noise(at / 2.6 + vec2<f32>(0.0, which)) - 0.5) * 0.7;
}

struct Hand {
    strays_to: vec2<f32>,
    cloud: f32,
    press: f32,
    trembles: f32,
};

fn hand_at(at: At) -> Hand {
    return Hand(
        at.p + vec2<f32>(shake(at.home, 3.0), shake(at.home, 43.0)),
        noise_with_smaller_waves(at.home / vec2<f32>(90.0, 60.0)) - 0.5,
        0.62 + 0.38 * noise(at.home / 11.0 + vec2<f32>(5.0, 0.0)),
        shake(at.home, 9.0),
    );
}

fn sea(hand: Hand) -> vec3<f32> {
    return mix(three(SEA), three(PALER_SEA), 0.28 + 0.5 * hand.cloud);
}

fn scribbled_land(at: At, hand: Hand) -> vec3<f32> {
    const STEEPNESS: f32 = 0.62;
    const BETWEEN_SCRIBBLES: f32 = 5.2;
    let slope = (at.home.x + at.home.y * STEEPNESS) / BETWEEN_SCRIBBLES + hand.trembles * 0.12;
    let scribble = stripe(slope, BETWEEN_SCRIBBLES * at.grown, 0.55);
    let along = noise(vec2<f32>((at.home.x * STEEPNESS - at.home.y) / 34.0, floor(slope) * 1.7));
    let land = mix(three(LAND_IN_CHALK), three(PALER_LAND), 0.12 + 0.25 * hand.cloud);
    return mix(land, three(CHALK), scribble * rises(0.34, 0.6, along) * 0.15);
}

fn chalked_border(below: vec4<f32>, at: At, hand: Hand) -> vec4<f32> {
    let dash = rises(0.36, 0.44, noise(at.home / 4.2));
    return painted(below, three(CHALK), border(hand.strays_to, 0.5) * 0.45 * dash);
}

fn colors_from_afar(at: At) -> Colors {
    let hand = hand_at(at);
    let far_inland = slope_around(hand.strays_to, 0.8).inland;
    let ground = mix(sea(hand), scribbled_land(at, hand), rises(-0.6, 0.6, far_inland));
    var chalk = vec4<f32>(0.0);
    if (abs(far_inland) < REACH_OF_CHALK_FROM_THE_COAST + 2.0 * FURTHEST_THE_HAND_STRAYS) {
        let breadth = 0.5 + 0.5 * noise(at.home / 16.0 + vec2<f32>(0.0, 8.0));
        chalk = painted(chalk, three(CHALK), line(far_inland, breadth) * hand.press);
        let strays_the_other_way = points_inland(at.p + (hand.strays_to - at.p).yx);
        chalk = painted(chalk, three(CHALK), line(strays_the_other_way - 1.1, 0.35) * 0.32 * hand.press);
    }
    return Colors(ground, chalked_border(chalk, at, hand));
}

fn colors_among_streets(at: At) -> Colors {
    const BETWEEN_GREEN_LINES: f32 = 4.4;
    let hand = hand_at(at);
    let far_inland = points_inland(hand.strays_to);
    let cover = cover_at(hand.strays_to);
    let streets = streets_at(hand.strays_to);
    let across = (at.home.x - at.home.y * 0.7) / BETWEEN_GREEN_LINES + hand.trembles * 0.1;
    let green_lines = stripe(across, BETWEEN_GREEN_LINES * at.grown, 0.5);
    var land = mix(scribbled_land(at, hand), three(GREEN_CHALK), cover.green * (0.10 + 0.32 * green_lines));
    land = mix(land, three(BUILT_UP_IN_CHALK), cover.built * 0.16);
    let ground = mix(sea(hand), land, rises(-0.6, 0.6, far_inland));
    let breadth = 0.5 * noise(at.home / 16.0 + vec2<f32>(0.0, 8.0));
    var chalk = painted(vec4<f32>(0.0), three(CHALK), line(far_inland, breadth) * hand.press * 0.35);
    chalk = chalked_border(chalk, at, hand);
    chalk = painted(chalk, three(CHALK), streets.small * 0.26);
    chalk = painted(chalk, three(CHALK), streets.side * 0.42 * hand.press);
    chalk = painted(chalk, three(CHALK), streets.main * 0.62 * hand.press);
    return Colors(ground, painted(chalk, three(MOTORWAY_CHALK), streets.motorway * 0.85));
}

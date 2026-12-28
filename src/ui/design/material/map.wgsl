const HAS_A_PATTERN: bool = false;

fn sea(p: vec2<f32>) -> vec3<f32> {
    const SEA_STARTS: f32 = -26.0;
    const SHALLOWS_START: f32 = -9.0;
    let depth = slope_far_from_a_coast(p).inland;
    return mix(mix(three(DEEP_SEA), three(SEA), edge(depth - SEA_STARTS)), three(SHALLOWS), edge(depth - SHALLOWS_START));
}

fn with_the_sea(p: vec2<f32>, land: vec3<f32>, is_land: f32) -> vec3<f32> {
    if (is_land >= 1.0) {
        return land;
    }
    return mix(sea(p), land, is_land);
}

fn colors_from_afar(at: At) -> Colors {
    let far_inland = slope_around(at.p, 1.9).inland;
    let over = painted(vec4<f32>(0.0), three(LINE), line(far_inland, 0.35) * 0.5);
    let ground = with_the_sea(at.p, three(PLAIN_LAND), edge(far_inland));
    return Colors(ground, painted(over, three(LINE), border(at.p, 0.5) * 0.48));
}

fn colors_among_streets(at: At) -> Colors {
    let is_land = edge(slope_around(at.p, 0.7).inland);
    let cover = cover_at(at.p);
    let streets = streets_at(at.p);
    let ground = mix(mix(three(PLAIN_LAND), three(BUILT), cover.built), three(GREENERY), cover.green);
    var over = painted(vec4<f32>(0.0), three(ROAD), streets.small * 0.8);
    over = painted(over, three(ROAD), streets.side);
    over = painted(over, three(MAIN_ROAD), streets.main * 0.75);
    over = painted(over, three(MAIN_ROAD), streets.motorway) * is_land;
    return Colors(with_the_sea(at.p, ground, is_land), painted(over, three(LINE), border(at.p, 0.5) * 0.48));
}

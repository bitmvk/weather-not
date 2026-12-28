const HAS_A_PATTERN: bool = false;

fn sea(softly_inland: f32) -> vec3<f32> {
    const SHALLOWS_START: f32 = -24.0;
    return mix(three(SEA), three(SHALLOWS), rises(SHALLOWS_START, 1.0, softly_inland));
}

fn colors_from_afar(at: At) -> Colors {
    const WIDTH_OF_THE_BRIGHT_SHORE: f32 = 22.0;
    let softly_inland = slope_far_from_a_coast(at.p).inland;
    let far_inland = slope_around(at.p, 0.4).inland;
    let land = mix(three(PLAIN_LAND), three(INLAND), rises(0.0, WIDTH_OF_THE_BRIGHT_SHORE, softly_inland));
    let over = painted(vec4<f32>(0.0), three(LINE), line(far_inland, 0.35) * 0.7);
    return Colors(mix(sea(softly_inland), land, edge(far_inland)), painted(over, three(LINE), border(at.p, 0.5) * 0.42));
}

fn colors_among_streets(at: At) -> Colors {
    let is_land = edge(slope_around(at.p, 0.4).inland);
    let cover = cover_at(at.p);
    let streets = streets_at(at.p);
    let land = mix(mix(three(PLAIN_LAND), three(INLAND), cover.built), three(GREENERY), cover.green);
    var over = painted(vec4<f32>(0.0), three(ROAD), streets.small * 0.7);
    over = painted(over, three(ROAD), streets.side);
    over = painted(over, three(MAIN_ROAD), max(streets.main, streets.motorway)) * is_land;
    let ground = mix(sea(slope_far_from_a_coast(at.p).inland), land, is_land);
    return Colors(ground, painted(over, three(LINE), border(at.p, 0.5) * 0.42));
}

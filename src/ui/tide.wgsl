const TAU: f32 = 6.2831853;
const THIS: u32 = 0u;
const LEVEL_OF_FULL_WATER: f32 = 22.0;

fn four(i: u32) -> vec4<f32> {
    return vec4<f32>(rune_param(i), rune_param(i + 1u), rune_param(i + 2u), rune_param(i + 3u));
}

fn blend(i: u32) -> f32 {
    return mix(rune_param(i), rune_param(NEXT + i), rune_param(SHARE));
}

fn blend_color(i: u32) -> vec3<f32> {
    return vec3<f32>(blend(i), blend(i + 1u), blend(i + 2u));
}

fn surface(card: u32, x: f32, size: vec2<f32>, t: f32) -> f32 {
    let level = size.y - rune_param(card + CHANCE) * (size.y - LEVEL_OF_FULL_WATER);
    let wave = four(card + WAVE);
    let rough = rune_param(card + ROUGH);
    let along = x / size.x;
    let water = level + wave.y * sin(along * wave.x * TAU - t * wave.z) - wave.w * (along - 0.5);
    let still_drift = level + (2.0 + rough * 3.0) * (sin(x / 34.0) + 0.5 * sin(x / 17.0 + 2.0));
    return mix(mix(water, still_drift, rune_param(card + SNOW)), level, rune_param(card + ICE));
}

fn cover_from_distance_to_the_edge(distance: f32) -> f32 {
    return clamp(0.5 - distance, 0.0, 1.0);
}

fn disc(p: vec2<f32>, center: vec2<f32>, radius: f32) -> f32 {
    return cover_from_distance_to_the_edge(length(p - center) - radius);
}

fn line_with_round_ends(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, width: f32) -> f32 {
    let along = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return cover_from_distance_to_the_edge(length(p - a - (b - a) * along) - width / 2.0);
}

fn rgb(hex: u32) -> vec3<f32> {
    return vec3<f32>(f32(hex >> 16u), f32((hex >> 8u) & 255u), f32(hex & 255u)) / 255.0;
}

fn bolt(p: vec2<f32>) -> f32 {
    var at = array<vec2<f32>, 7>(
        vec2<f32>(128.0, 6.0), vec2<f32>(118.0, 24.0), vec2<f32>(126.0, 24.0), vec2<f32>(116.0, 42.0),
        vec2<f32>(138.0, 19.0), vec2<f32>(128.0, 19.0), vec2<f32>(138.0, 6.0),
    );
    var inside = false;
    var j = 6u;
    for (var i = 0u; i < 7u; i++) {
        let a = at[i];
        let b = at[j];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    return select(0.0, 1.0, inside);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size;
    let size = u_rune.size;
    let t = u_rune.time;
    let rough = blend(ROUGH);
    let ice = blend(ICE);
    let heat = blend(HEAT);
    let sunny = blend(SUNNY);
    let night = blend(NIGHT);
    let cloudy = blend(CLOUDY);
    let cold = blend(COLD);
    let storm = blend(STORM);
    let fog = blend(FOG);
    var c = blend_color(COLOR);

    c = mix(c, rgb(0xffb45cu), heat * 0.3 * disc(p, vec2<f32>(200.0, 108.0), 44.0));
    c = mix(c, rgb(0xffd27au), heat * 0.45 * disc(p, vec2<f32>(200.0, 108.0), 26.0));
    c = mix(c, rgb(0xffd98fu), sunny * 0.45 * disc(p, vec2<f32>(204.0, 106.0), 24.0));
    let moon = disc(p, vec2<f32>(200.0, 92.0), 12.0) * (1.0 - disc(p, vec2<f32>(207.0, 87.0), 11.0));
    c = mix(c, rgb(0xf4eec2u), night * 0.6 * moon);
    let oval = cover_from_distance_to_the_edge((length((p - vec2<f32>(180.0, 102.0)) / vec2<f32>(50.0, 18.0)) - 1.0) * 18.0);
    let puffs = max(disc(p, vec2<f32>(168.0, 92.0), 20.0), disc(p, vec2<f32>(196.0, 96.0), 14.0));
    c = mix(c, rgb(0xdbe8eeu), cloudy * 0.14 * max(oval, puffs));
    var flake = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let arm = 9.0 * vec2<f32>(cos(f32(i) * TAU / 6.0), sin(f32(i) * TAU / 6.0));
        let mid = vec2<f32>(204.0, 92.0);
        flake = max(flake, line_with_round_ends(p, mid - arm, mid + arm, 1.2));
    }
    c = mix(c, rgb(0xd6ecffu), cold * 0.45 * flake);

    let top = mix(surface(THIS, p.x, size, t), surface(NEXT, p.x, size, t), rune_param(SHARE));
    let opacity = blend(OPACITY);
    c = mix(c, blend_color(WATER), opacity * cover_from_distance_to_the_edge(top - p.y));
    let level = size.y - blend(CHANCE) * (size.y - LEVEL_OF_FULL_WATER);
    let frozen = ice * step(0.001, opacity);
    c = mix(c, rgb(0xe6faffu), frozen * cover_from_distance_to_the_edge(abs(p.y - level) - (1.5 + rough * 0.6) / 2.0));

    let long = 5.0 + rough * 5.0;
    var icicle = 0.0;
    var icicles = array<vec2<f32>, 3>(vec2<f32>(117.0, 0.6), vec2<f32>(129.0, 1.0), vec2<f32>(141.0, 0.45));
    for (var i = 0u; i < 3u; i++) {
        let tip = (long * icicles[i].y + 4.0) * (1.0 - abs(p.x - icicles[i].x) / 5.0);
        icicle = max(icicle, cover_from_distance_to_the_edge(p.y - tip));
    }
    c = mix(c, rgb(0xcdefffu), ice * 0.5 * icicle);

    let beat = fract(t / 3.2);
    let is_lit_at_the_start_and_when_nothing_moves = beat < 0.08;
    let flashes_again = beat > 0.125 && beat < 0.17;
    let lit = select(0.12, 0.85, is_lit_at_the_start_and_when_nothing_moves || flashes_again);
    c = mix(c, rgb(0xffe27au), storm * lit * bolt(p));

    let near = -30.0 + 14.0 * sin(t / 2.0);
    let far = 60.0 + 14.0 * sin(t / 2.0 + 2.0);
    let bands = max(
        line_with_round_ends(p, vec2<f32>(near + 6.0, 84.0), vec2<f32>(near + 184.0, 84.0), 12.0),
        line_with_round_ends(p, vec2<f32>(far + 6.0, 100.0), vec2<f32>(far + 184.0, 100.0), 12.0),
    );
    c = mix(c, rgb(0xdfe6eau), fog * 0.13 * bands);

    let corner = max(RADIUS - min(p, size - p), vec2<f32>(0.0));
    return rune_from_srgb(vec4<f32>(c, cover_from_distance_to_the_edge(length(corner) - RADIUS)));
}

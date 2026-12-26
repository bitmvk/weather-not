const PI: f32 = 3.14159265;
const HALF_OF_THE_BRIGHT_EDGE: f32 = 0.8;

fn above_the_hill(p: vec2<f32>) -> f32 {
    const HIGH: f32 = 26.0;
    let across = clamp((p.x - rune_param(FOOT)) / (rune_param(WIDTH) - rune_param(FOOT)), 0.0, 1.0);
    return rune_param(TALL) - 2.0 - HIGH * (0.5 - 0.5 * cos(across * PI)) - p.y;
}

fn shade(from_the_edge: f32, reach: f32, strength: f32) -> f32 {
    let near = 1.0 - clamp(from_the_edge / reach, 0.0, 1.0);
    return strength * near * near;
}

fn covered(inside: f32) -> f32 {
    return clamp(inside * u_rune.scale + 0.5, 0.0, 1.0);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.pixel_size / u_rune.scale;
    let front = inside_the_edge(0, p);
    let likely = inside_the_edge(1, p);
    let hill = above_the_hill(p);
    let on_the_likely = mix(three(LIKELY), three(DARK), shade(front, 13.0, 0.55 * rune_param(SHADOW)));
    let in_the_box = mix(three(BOX), three(DARK), shade(likely, 24.0, 0.72 * rune_param(SHADOW)));
    var color = mix(on_the_likely, in_the_box, covered(likely));
    color = mix(color, three(DARK), shade(hill, 16.0, 0.55 * rune_param(SHADOW)));
    let bright = covered(HALF_OF_THE_BRIGHT_EDGE - abs(front));
    color = mix(color, three(EDGE), bright);
    return rune_from_srgb(vec4<f32>(color, max(covered(front), bright) * covered(hill)));
}

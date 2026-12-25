const COUNT: u32 = GROUNDS - LIGHTS;

fn color_from_one_number(i: u32) -> vec3<f32> {
    let hex = u32(rune_param(i));
    return vec3<f32>(f32(hex >> 16u), f32((hex >> 8u) & 255u), f32(hex & 255u)) / 255.0;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(vec3<f32>(p.xyx) * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let runs_to_the_right = rune_param(RUNS_TO_THE_RIGHT);
    let uv = mix(in.uv, in.uv.yx, runs_to_the_right);
    let at = clamp(uv.y, 0.0, 1.0) * f32(COUNT - 1u);
    let i = min(u32(at), COUNT - 2u);
    let f = at - f32(i);
    let light = mix(color_from_one_number(LIGHTS + i), color_from_one_number(LIGHTS + i + 1u), f);
    let ground = mix(color_from_one_number(GROUNDS + i), color_from_one_number(GROUNDS + i + 1u), f);
    let fades_past_the_far_edge = smoothstep(-0.15, 1.2, uv.x);
    let c = mix(light, ground, fades_past_the_far_edge);
    let p = in.uv * u_rune.size;
    let noise_that_hides_bands = (hash(p * 3.0) - 0.5) / 255.0;
    let into_a_corner = max(vec2<f32>(RADIUS - min(p.x, u_rune.size.x - p.x), RADIUS - p.y), vec2<f32>(0.0));
    let inside_the_round_top = clamp((RADIUS - length(into_a_corner)) / max(fwidth(p.y), 0.001) + 0.5, 0.0, 1.0);
    return rune_from_srgb(vec4<f32>(c + noise_that_hides_bands, max(inside_the_round_top, runs_to_the_right)));
}

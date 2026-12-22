// Rain over the next two hours, drawn as a gently moving water level.
//
// params: 0..8 levels from now to two hours ahead (0 to 1), 9 steps in use minus one,
//         10..12 water colour

fn level(x: f32) -> f32 {
    let last = rune_param(9u);
    let at = clamp(x, 0.0, 1.0) * last;
    let i = floor(at);
    let f = at - i;
    let from = rune_param(u32(i));
    let to = rune_param(u32(min(i + 1.0, last)));
    return mix(from, to, f * f * (3.0 - 2.0 * f));
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size;
    let t = u_rune.time;
    let h = level(in.uv.x);
    // Dry stretches lie still.
    let wave = (2.2 * sin(p.x * 0.035 + t * 1.6) + 1.2 * sin(p.x * 0.08 - t * 1.1)) * smoothstep(0.0, 0.12, h);
    let top = u_rune.size.y - h * (u_rune.size.y - 8.0) - wave;
    let water = vec3<f32>(rune_param(10u), rune_param(11u), rune_param(12u));
    return rune_from_srgb(vec4<f32>(water, smoothstep(top - 0.7, top + 0.7, p.y) * 0.46 * step(0.001, h)));
}

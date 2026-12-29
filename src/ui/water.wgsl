fn level(x: f32) -> f32 {
    let last = rune_param(LAST_LEVEL);
    let at = clamp(x, 0.0, 1.0) * last;
    let i = floor(at);
    let f = at - i;
    let level_before = rune_param(LEVELS + u32(i));
    let level_after = rune_param(LEVELS + u32(min(i + 1.0, last)));
    return mix(level_before, level_after, f * f * (3.0 - 2.0 * f));
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size;
    let t = u_rune.time;
    let h = level(in.uv.x);
    let dry_stretches_lie_still = smoothstep(0.0, 0.12, h);
    let wave = (2.2 * sin(p.x * 0.035 + t * 1.6) + 1.2 * sin(p.x * 0.08 - t * 1.1)) * dry_stretches_lie_still;
    let top = u_rune.size.y - h * (u_rune.size.y - 8.0) - wave;
    let water = vec3<f32>(rune_param(COLOR), rune_param(COLOR + 1u), rune_param(COLOR + 2u));
    return rune_from_srgb(vec4<f32>(water, smoothstep(top - 0.7, top + 0.7, p.y) * 0.46 * step(0.001, h)));
}

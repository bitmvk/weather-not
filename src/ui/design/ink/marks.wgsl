@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let drawn = rune_sample_srgb(in.uv);
    if (drawn.a <= 0.0) {
        return vec4<f32>(0.0);
    }
    let p = in.uv * u_rune.pixel_size / u_rune.scale + vec2<f32>(rune_param(LEFT_OF_THE_MARKS), 0.0);
    let night = night_at(p, inside_the_edge(0, p), rune_param(IS_ON_THE_LINE));
    let share_of_ink = clamp((rune_param(PAPER) - drawn.r) / (rune_param(PAPER) - rune_param(INK)), 0.0, 1.0);
    let ground = mix(three(PAPER), three(INK), night);
    let ink = mix(three(INK), three(PAPER), night);
    return rune_from_srgb(vec4<f32>(mix(ground, ink, share_of_ink), drawn.a));
}

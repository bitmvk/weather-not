@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let points = in.uv * u_rune.pixel_size / u_rune.scale;
    let across = clamp(in.uv.x, 0.0, 0.9999) * (STOPS - 1.0);
    let left = u32(across);
    let color = mix(three(COLORS + left * 3u), three(COLORS + left * 3u + 3u), fract(across));
    let at = vec2<i32>(points * TEXELS_IN_A_POINT) & vec2<i32>(i32(SIDE) - 1);
    let fibre = textureLoad(t_tex0, vec2<i32>(u_rune.tex[0].atlas_uv.xy) + at, 0).a - 0.5;
    let hides_bands = (chance(in.uv * u_rune.pixel_size) - 0.5) * 0.006;
    return rune_from_srgb(vec4<f32>(color * (1.0 + STRENGTH * fibre) + hides_bands, 1.0));
}

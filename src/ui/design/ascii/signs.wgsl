fn pair(name: u32) -> vec2<f32> {
    return vec2<f32>(rune_param(name), rune_param(name + 1u));
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let at = in.uv * u_rune.pixel_size;
    let letter = pair(LETTER);
    let sheet = pair(SHEET);
    let place = floor(at / letter);
    if (any(place >= sheet) || place.y >= rune_param(PRINTED_ROWS)) {
        return vec4<f32>(0.0);
    }
    let texels = sheet * vec2<f32>(1.0, 2.0);
    let texel = place * vec2<f32>(1.0, 2.0) + 0.5;
    let sign = round(rune_tex1_srgb(texel / texels).r * 255.0);
    if (sign < 0.5) {
        return vec4<f32>(0.0);
    }
    let ink = rune_tex1_srgb((texel + vec2<f32>(0.0, 1.0)) / texels).rgb;
    let signs = pair(SIGNS);
    let place_of_the_sign = vec2<f32>(sign % signs.x, floor(sign / signs.x));
    let inside = floor(at - place * letter) + 0.5;
    let coverage = rune_tex0_srgb((place_of_the_sign * letter + inside) / (signs * letter)).r;
    return rune_from_srgb(vec4<f32>(ink, coverage));
}

const WORTH_OF_OPACITY_AND_RED: vec2<f32> = vec2<f32>(WORTH_OF_OPACITY, WORTH_OF_RED);

fn texel(line: i32, at: i32) -> vec4<f32> {
    return textureLoad(t_tex0, vec2<i32>(u_rune.tex[0].atlas_uv.xy) + vec2<i32>(at, line), 0);
}

fn number_in(texel: vec4<f32>) -> f32 {
    return dot(texel.ar, WORTH_OF_OPACITY_AND_RED) + LEAST_NUMBER;
}

fn number(line: i32, at: i32) -> f32 {
    return number_in(texel(line, at));
}

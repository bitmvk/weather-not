fn colors_at(p: vec2<f32>) -> Colors {
    let cover = lines_at(p).x * rune_param(STRENGTH_OF_THE_LINES);
    return Colors(land_at(p), vec4<f32>(three(INK_OF_THE_LINES), 1.0) * cover);
}

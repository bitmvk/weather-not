fn inside_the_edge(line: i32, p: vec2<f32>) -> f32 {
    let at = clamp(p.y / rune_param(BETWEEN), 0.0, SAMPLES - 1.001);
    let left = number(line, i32(at));
    let climb = number(line, i32(at) + 1) - left;
    let slope = climb / rune_param(BETWEEN);
    return (p.x - left - climb * fract(at)) * inverseSqrt(1.0 + slope * slope);
}


fn hills_of_chance(at: vec2<f32>) -> f32 {
    let corner = floor(at);
    let part = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), at - corner);
    let above = mix(chance(corner), chance(corner + vec2<f32>(1.0, 0.0)), part.x);
    let below = mix(chance(corner + vec2<f32>(0.0, 1.0)), chance(corner + vec2<f32>(1.0, 1.0)), part.x);
    return mix(above, below, part.y);
}

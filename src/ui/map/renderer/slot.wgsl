struct Slot {
    corner: vec2<f32>,
    size_of_the_target: vec2<f32>,
    pixels_to_a_point: f32,
};

var<immediate> slot: Slot;

fn on_the_target(points: vec2<f32>) -> vec4<f32> {
    let part = (slot.corner + points * slot.pixels_to_a_point) / slot.size_of_the_target;
    return vec4<f32>(part.x * 2.0 - 1.0, 1.0 - part.y * 2.0, 0.0, 1.0);
}

fn corner_of_a_quad(i: u32) -> vec2<f32> {
    return vec2<f32>(f32(i & 1u), f32(i >> 1u));
}

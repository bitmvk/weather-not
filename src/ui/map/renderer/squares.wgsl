@group(0) @binding(0) var smoothly: sampler;
@group(0) @binding(1) var ground: texture_2d<f32>;
@group(0) @binding(2) var streets: texture_2d<f32>;

struct Square {
    @location(0) corner: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) opacity: f32,
};

struct Pixel {
    @builtin(position) on_the_target: vec4<f32>,
    @location(0) part: vec2<f32>,
    @location(1) opacity: f32,
};

struct Facts {
    @location(0) land: vec4<f32>,
    @location(1) streets: vec4<f32>,
};

@vertex
fn corner_of_a_square(@builtin(vertex_index) i: u32, square: Square) -> Pixel {
    let part = corner_of_a_quad(i);
    return Pixel(on_the_target(square.corner + part * square.size), part, square.opacity);
}

@fragment
fn picture(pixel: Pixel) -> @location(0) vec4<f32> {
    return textureSampleLevel(ground, smoothly, pixel.part, 0.0) * pixel.opacity;
}

@fragment
fn facts(pixel: Pixel) -> Facts {
    let land = vec4<f32>(textureSampleLevel(ground, smoothly, pixel.part, 0.0).rgb, 1.0);
    let covers = vec4<f32>(textureSampleLevel(streets, smoothly, pixel.part, 0.0).rgb, 1.0);
    return Facts(land * pixel.opacity, covers * pixel.opacity);
}

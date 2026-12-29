struct Air {
    offset_of_the_page: vec2<f32>,
    scale_of_the_page: f32,
    pixels_to_a_point: f32,
    ink: vec3<f32>,
};

@group(0) @binding(0) var<uniform> air: Air;

struct Streak {
    @location(0) start: vec2<f32>,
    @location(1) end: vec2<f32>,
    @location(2) width: f32,
    @location(3) strength: f32,
};

struct Pixel {
    @builtin(position) on_the_target: vec4<f32>,
    @location(0) pixels_from_the_start_and_the_middle: vec2<f32>,
    @location(1) @interpolate(flat) length_and_half_the_width: vec2<f32>,
    @location(2) @interpolate(flat) strength: f32,
};

const HALF_A_PIXEL: f32 = 0.5;

@vertex
fn corner_of_a_streak(@builtin(vertex_index) i: u32, streak: Streak) -> Pixel {
    let start = air.offset_of_the_page + streak.start * air.scale_of_the_page;
    let way = (streak.end - streak.start) * air.scale_of_the_page;
    let long = max(length(way), 0.0001);
    let along = way / long;
    let across = vec2<f32>(-along.y, along.x);
    let length_in_pixels = long * air.pixels_to_a_point;
    let half_the_width = streak.width * air.pixels_to_a_point * 0.5;
    let corner = corner_of_a_quad(i);
    let from_the_start = mix(-HALF_A_PIXEL, length_in_pixels + HALF_A_PIXEL, corner.x);
    let from_the_middle = (corner.y * 2.0 - 1.0) * (half_the_width + HALF_A_PIXEL);
    let points = start + (along * from_the_start + across * from_the_middle) / air.pixels_to_a_point;
    return Pixel(
        on_the_target(points),
        vec2<f32>(from_the_start, from_the_middle),
        vec2<f32>(length_in_pixels, half_the_width),
        streak.strength,
    );
}

fn part_of_a_pixel_within(start: f32, end: f32, middle_of_the_pixel: f32) -> f32 {
    return max(min(middle_of_the_pixel + HALF_A_PIXEL, end) - max(middle_of_the_pixel - HALF_A_PIXEL, start), 0.0);
}

@fragment
fn ink_of_a_streak(pixel: Pixel) -> @location(0) vec4<f32> {
    let at = pixel.pixels_from_the_start_and_the_middle;
    let half_the_width = pixel.length_and_half_the_width.y;
    let along = part_of_a_pixel_within(0.0, pixel.length_and_half_the_width.x, at.x);
    let across = part_of_a_pixel_within(-half_the_width, half_the_width, at.y);
    return vec4<f32>(air.ink, 1.0) * (along * across * pixel.strength);
}

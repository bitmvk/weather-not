const PLATE: f32 = 0.92;
const FLAT: f32 = -0.35;
const LEAN: f32 = 0.07;

fn swing(time: f32) -> f32 {
    let t = clamp(time, 0.0, 1.0);
    return 1.0 - pow(1.0 - t, 3.0) * cos(t * 7.0);
}

fn lamp_at(place: u32) -> vec3<f32> {
    return vec3<f32>(rune_param(place), rune_param(place + 1u), rune_param(place + 2u));
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let flaps = vec2<f32>(rune_param(FLAPS), rune_param(FLAPS + 1u));
    let at = floor(in.uv * u_rune.pixel_size) + 0.5;
    let size = u_rune.pixel_size / flaps;
    let place = floor(at / size);
    let edges = vec4<f32>(floor(place * size + 0.5), floor((place + 1.0) * size + 0.5));
    let flap = clamp(place, vec2<f32>(0.0), flaps - 1.0);
    let read = rune_tex0_srgb((flap + 0.5) / flaps).rgb;
    let wait_and_kind = u32(round(read.b * 255.0));
    let waits = f32(wait_and_kind / 2u) / 127.0 * rune_param(LATEST);
    let is_signal = (wait_and_kind & 1u) == 1u;
    let time = (rune_param(NOW) - waits) / rune_param(SECONDS);
    let falls_flat_first = rune_param(FALLS_FLAT_FIRST);
    let share = swing((time - falls_flat_first) / (1.0 - falls_flat_first));
    let falls = select(0.0, smoothstep(0.0, falls_flat_first, time), falls_flat_first > 0.0);
    let from_tip = mix(read.r, FLAT, falls);
    let tip = mix(from_tip, read.g, share);

    let inside = (at - edges.xy) / (edges.zw - edges.xy) * 2.0 - 1.0;
    let from_the_middle = (flap.x + 0.5) / flaps.x * 2.0 - 1.0;
    let theta = radians(60.0 - 66.0 * clamp(tip, -0.35, 1.06));
    let half = PLATE * cos(theta);
    let pixel_down = 2.0 / (edges.w - edges.y);
    let edge = pixel_down * (max(round(u_rune.scale * 0.75), 1.0) + 0.01);
    var light = 0.012;
    let leans = LEAN * from_the_middle * sin(theta) * inside.y / max(half, 0.01);
    if (abs(inside.x + leans) < PLATE && abs(inside.y) < half) {
        let facing = max(-sin(theta) * 0.80 + cos(theta) * 0.60, 0.0);
        let at_rest = mix(0.07, 0.17, smoothstep(0.60, 0.84, sin(theta)));
        light = at_rest + facing * (1.0 - at_rest) * (1.0 - 0.10 * (inside.y * 0.5 + 0.5));
        if (inside.y < -half + edge) {
            light += 0.10 + 0.62 * max(sin(theta), 0.0);
        }
        if (inside.y > half - pixel_down) {
            light *= 0.6;
        }
    }
    let lamp = mix(lamp_at(LAMP_BEFORE), lamp_at(LAMP), clamp(share, 0.0, 1.0));
    let tint = select(lamp, vec3<f32>(1.0, 0.36, 0.17), is_signal);
    return rune_from_srgb(vec4<f32>(pow(clamp(light * tint, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 1.45)), 1.0));
}

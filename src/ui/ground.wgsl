// The ground under the hours: a dark colour, with the light of each time of day falling in from the
// left and fading all the way across.
//
// params: 0..30 the light at the left edge, 31..61 the ground, both from the top of the page to the
//         bottom. Each is one colour as 0xRRGGBB. 62 turns it on its side when it is 1: the hours run
//         to the right, the light falls from above, and no corner is rounded.

const COUNT: u32 = 31u;
// The rounded corners at the top; the same as LIP in sheet.rs.
const RADIUS: f32 = 28.0;

fn color(i: u32) -> vec3<f32> {
    let hex = u32(rune_param(i));
    return vec3<f32>(f32(hex >> 16u), f32((hex >> 8u) & 255u), f32(hex & 255u)) / 255.0;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(vec3<f32>(p.xyx) * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let turned = rune_param(62u);
    let uv = mix(in.uv, in.uv.yx, turned);
    let at = clamp(uv.y, 0.0, 1.0) * f32(COUNT - 1u);
    let i = min(u32(at), COUNT - 2u);
    let f = at - f32(i);
    let light = mix(color(i), color(i + 1u), f);
    let ground = mix(color(COUNT + i), color(COUNT + i + 1u), f);
    // A long, even slope that only reaches the ground's own colour past the right edge.
    let c = mix(light, ground, smoothstep(-0.15, 1.2, uv.x));
    // A little noise, less than one step of colour, so the slope shows no bands.
    let p = in.uv * u_rune.size;
    let noise = (hash(p * 3.0) - 0.5) / 255.0;
    // How far into a corner this is, from the middle of the corner's circle.
    let corner = max(vec2<f32>(RADIUS - min(p.x, u_rune.size.x - p.x), RADIUS - p.y), vec2<f32>(0.0));
    let edge = clamp((RADIUS - length(corner)) / max(fwidth(p.y), 0.001) + 0.5, 0.0, 1.0);
    return rune_from_srgb(vec4<f32>(c + noise, max(edge, turned)));
}

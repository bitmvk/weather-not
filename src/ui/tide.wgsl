// The card behind an hour's details: water as high as the chance of rain, rougher the more is
// expected, and one touch of the hour's weather. It blends one hour's card into the next.
//
// params: 0..23 the card it is leaving, 24..47 the card it is going to (both as `Card::pack` in
//         sky.rs), 48 how far it has got, 0 to 1.

// The same as RADIUS in marks.rs.
const RADIUS: f32 = 18.0;
const TAU: f32 = 6.2831853;
const NEXT: u32 = 24u;
const SHARE: u32 = 48u;

fn four(i: u32) -> vec4<f32> {
    return vec4<f32>(rune_param(i), rune_param(i + 1u), rune_param(i + 2u), rune_param(i + 3u));
}

// One of the numbers both cards have, part of the way from one to the other.
fn blend(i: u32) -> f32 {
    return mix(rune_param(i), rune_param(NEXT + i), rune_param(SHARE));
}

fn blend4(i: u32) -> vec4<f32> {
    return mix(four(i), four(NEXT + i), rune_param(SHARE));
}

// How far down the water's surface is at `x`, for the card that starts at `card`.
fn surface(card: u32, x: f32, size: vec2<f32>, t: f32) -> f32 {
    // Full water stops short of the rounded top.
    let level = size.y - rune_param(card + 3u) * (size.y - 22.0);
    let wave = four(card + 8u);
    let rough = rune_param(card + 12u);
    let along = x / size.x;
    let water = level + wave.y * sin(along * wave.x * TAU - t * wave.z) - wave.w * (along - 0.5);
    // A drift lies still, and ice lies flat.
    let drift = level + (2.0 + rough * 3.0) * (sin(x / 34.0) + 0.5 * sin(x / 17.0 + 2.0));
    return mix(mix(water, drift, rune_param(card + 13u)), level, rune_param(card + 14u));
}

// How much of a pixel is inside a shape, from its distance to the edge (negative inside).
fn cover(distance: f32) -> f32 {
    return clamp(0.5 - distance, 0.0, 1.0);
}

fn disc(p: vec2<f32>, center: vec2<f32>, radius: f32) -> f32 {
    return cover(length(p - center) - radius);
}

// A bar with round ends.
fn line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, width: f32) -> f32 {
    let along = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return cover(length(p - a - (b - a) * along) - width / 2.0);
}

fn rgb(hex: u32) -> vec3<f32> {
    return vec3<f32>(f32(hex >> 16u), f32((hex >> 8u) & 255u), f32(hex & 255u)) / 255.0;
}

fn bolt(p: vec2<f32>) -> f32 {
    var at = array<vec2<f32>, 7>(
        vec2<f32>(128.0, 6.0), vec2<f32>(118.0, 24.0), vec2<f32>(126.0, 24.0), vec2<f32>(116.0, 42.0),
        vec2<f32>(138.0, 19.0), vec2<f32>(128.0, 19.0), vec2<f32>(138.0, 6.0),
    );
    var inside = false;
    var j = 6u;
    for (var i = 0u; i < 7u; i++) {
        let a = at[i];
        let b = at[j];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    return select(0.0, 1.0, inside);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = in.uv * u_rune.size;
    let size = u_rune.size;
    let t = u_rune.time;
    let first = blend4(12u);
    let second = blend4(16u);
    let third = blend4(20u);
    let rough = first.x;
    let ice = first.z;
    let heat = first.w;
    let sunny = second.x;
    let night = second.y;
    let cloudy = second.z;
    let cold = second.w;
    let storm = third.x;
    let fog = third.y;
    var c = blend4(0u).xyz;

    // What is in the sky goes under the water.
    c = mix(c, rgb(0xffb45cu), heat * 0.3 * disc(p, vec2<f32>(200.0, 108.0), 44.0));
    c = mix(c, rgb(0xffd27au), heat * 0.45 * disc(p, vec2<f32>(200.0, 108.0), 26.0));
    c = mix(c, rgb(0xffd98fu), sunny * 0.45 * disc(p, vec2<f32>(204.0, 106.0), 24.0));
    let moon = disc(p, vec2<f32>(200.0, 92.0), 12.0) * (1.0 - disc(p, vec2<f32>(207.0, 87.0), 11.0));
    c = mix(c, rgb(0xf4eec2u), night * 0.6 * moon);
    let oval = cover((length((p - vec2<f32>(180.0, 102.0)) / vec2<f32>(50.0, 18.0)) - 1.0) * 18.0);
    let puffs = max(disc(p, vec2<f32>(168.0, 92.0), 20.0), disc(p, vec2<f32>(196.0, 96.0), 14.0));
    c = mix(c, rgb(0xdbe8eeu), cloudy * 0.14 * max(oval, puffs));
    var flake = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let arm = 9.0 * vec2<f32>(cos(f32(i) * TAU / 6.0), sin(f32(i) * TAU / 6.0));
        let mid = vec2<f32>(204.0, 92.0);
        flake = max(flake, line(p, mid - arm, mid + arm, 1.2));
    }
    c = mix(c, rgb(0xd6ecffu), cold * 0.45 * flake);

    // Each card's waves move at their own pace, so it is the surfaces that are blended.
    let top = mix(surface(0u, p.x, size, t), surface(NEXT, p.x, size, t), rune_param(SHARE));
    let water = blend4(4u);
    c = mix(c, water.rgb, water.a * cover(top - p.y));
    let level = size.y - blend(3u) * (size.y - 22.0);
    let frozen = ice * step(0.001, water.a);
    c = mix(c, rgb(0xe6faffu), frozen * cover(abs(p.y - level) - (1.5 + rough * 0.6) / 2.0));

    // What is in front of the water.
    let long = 5.0 + rough * 5.0;
    var icicle = 0.0;
    var icicles = array<vec2<f32>, 3>(vec2<f32>(117.0, 0.6), vec2<f32>(129.0, 1.0), vec2<f32>(141.0, 0.45));
    for (var i = 0u; i < 3u; i++) {
        let tip = (long * icicles[i].y + 4.0) * (1.0 - abs(p.x - icicles[i].x) / 5.0);
        icicle = max(icicle, cover(p.y - tip));
    }
    c = mix(c, rgb(0xcdefffu), ice * 0.5 * icicle);

    // Two quick flashes, then the bolt fades. It stays lit when nothing moves.
    let beat = fract(t / 3.2);
    let lit = select(0.12, 0.85, beat < 0.08 || (beat > 0.125 && beat < 0.17));
    c = mix(c, rgb(0xffe27au), storm * lit * bolt(p));

    let near = -30.0 + 14.0 * sin(t / 2.0);
    let far = 60.0 + 14.0 * sin(t / 2.0 + 2.0);
    let bands = max(
        line(p, vec2<f32>(near + 6.0, 84.0), vec2<f32>(near + 184.0, 84.0), 12.0),
        line(p, vec2<f32>(far + 6.0, 100.0), vec2<f32>(far + 184.0, 100.0), 12.0),
    );
    c = mix(c, rgb(0xdfe6eau), fog * 0.13 * bands);

    let corner = max(RADIUS - min(p, size - p), vec2<f32>(0.0));
    return rune_from_srgb(vec4<f32>(c, cover(length(corner) - RADIUS)));
}

// The card behind an hour's details: water as high as the chance of rain, rougher the more is
// expected, and one touch of the hour's weather.
//
// params: 0 the weather (see `Tide` in sky.rs), 1 the chance of rain (0 to 1), 2 the square root of
//         the amount, 3 the card's colour and 4 the water's, each as 0xRRGGBB, 5 the water's
//         opacity.

// The same as RADIUS in marks.rs.
const RADIUS: f32 = 18.0;
const TAU: f32 = 6.2831853;

const STORM: u32 = 2u;
const SNOW: u32 = 3u;
const ICE: u32 = 4u;
const DRIZZLE: u32 = 1u;
const FOG: u32 = 5u;
const WIND: u32 = 6u;
const HEAT: u32 = 7u;
const SUNNY: u32 = 8u;
const NIGHT: u32 = 9u;
const CLOUDY: u32 = 10u;
const COLD: u32 = 11u;

fn rgb(hex: u32) -> vec3<f32> {
    return vec3<f32>(f32(hex >> 16u), f32((hex >> 8u) & 255u), f32(hex & 255u)) / 255.0;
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
    let kind = u32(rune_param(0u));
    let chance = rune_param(1u);
    let rough = rune_param(2u);
    var c = rgb(u32(rune_param(3u)));

    // What is in the sky goes under the water.
    if kind == HEAT {
        c = mix(c, rgb(0xffb45cu), 0.3 * disc(p, vec2<f32>(200.0, 108.0), 44.0));
        c = mix(c, rgb(0xffd27au), 0.45 * disc(p, vec2<f32>(200.0, 108.0), 26.0));
    } else if kind == SUNNY {
        c = mix(c, rgb(0xffd98fu), 0.45 * disc(p, vec2<f32>(204.0, 106.0), 24.0));
    } else if kind == NIGHT {
        let moon = disc(p, vec2<f32>(200.0, 92.0), 12.0) * (1.0 - disc(p, vec2<f32>(207.0, 87.0), 11.0));
        c = mix(c, rgb(0xf4eec2u), 0.6 * moon);
    } else if kind == CLOUDY {
        let oval = cover((length((p - vec2<f32>(180.0, 102.0)) / vec2<f32>(50.0, 18.0)) - 1.0) * 18.0);
        let puffs = max(disc(p, vec2<f32>(168.0, 92.0), 20.0), disc(p, vec2<f32>(196.0, 96.0), 14.0));
        c = mix(c, rgb(0xdbe8eeu), 0.14 * max(oval, puffs));
    } else if kind == COLD {
        var flake = 0.0;
        for (var i = 0u; i < 3u; i++) {
            let arm = 9.0 * vec2<f32>(cos(f32(i) * TAU / 6.0), sin(f32(i) * TAU / 6.0));
            let mid = vec2<f32>(204.0, 92.0);
            flake = max(flake, line(p, mid - arm, mid + arm, 1.2));
        }
        c = mix(c, rgb(0xd6ecffu), 0.45 * flake);
    }

    if chance > 0.0 {
        // Full water stops short of the rounded top.
        let level = size.y - chance * (size.y - 22.0);
        var waves = 4.0;
        var height = 1.0 + rough * 1.6;
        var speed = 1.0 + rough * 0.5;
        var lean = 0.0;
        if kind == DRIZZLE {
            waves = 9.0;
            height *= 0.5;
        } else if kind == STORM {
            waves = 5.0;
            height = height * 1.5 + 1.0;
            speed *= 1.6;
        } else if kind == WIND {
            waves = 2.0;
            speed *= 2.0;
            lean = 12.0;
        }
        var top = level + height * sin(p.x / size.x * waves * TAU - t * speed) - lean * (p.x / size.x - 0.5);
        if kind == SNOW {
            // A drift lies still.
            let lumps = 2.0 + rough * 3.0;
            top = level + lumps * (sin(p.x / 34.0) + 0.5 * sin(p.x / 17.0 + 2.0));
        } else if kind == ICE {
            top = level;
        }
        c = mix(c, rgb(u32(rune_param(4u))), rune_param(5u) * cover(top - p.y));
        if kind == ICE {
            c = mix(c, rgb(0xe6faffu), cover(abs(p.y - level) - (1.5 + rough * 0.6) / 2.0));
        }
    }

    // What is in front of the water.
    if kind == ICE {
        let long = 5.0 + rough * 5.0;
        var ice = 0.0;
        var icicles = array<vec2<f32>, 3>(vec2<f32>(117.0, 0.6), vec2<f32>(129.0, 1.0), vec2<f32>(141.0, 0.45));
        for (var i = 0u; i < 3u; i++) {
            let tip = (long * icicles[i].y + 4.0) * (1.0 - abs(p.x - icicles[i].x) / 5.0);
            ice = max(ice, cover(p.y - tip));
        }
        c = mix(c, rgb(0xcdefffu), 0.5 * ice);
    } else if kind == STORM {
        // Two quick flashes, then the bolt fades. It stays lit when nothing moves.
        let beat = fract(t / 3.2);
        let lit = select(0.12, 0.85, beat < 0.08 || (beat > 0.125 && beat < 0.17));
        c = mix(c, rgb(0xffe27au), lit * bolt(p));
    } else if kind == FOG {
        let first = -30.0 + 14.0 * sin(t / 2.0);
        let second = 60.0 + 14.0 * sin(t / 2.0 + 2.0);
        let bands = max(
            line(p, vec2<f32>(first + 6.0, 84.0), vec2<f32>(first + 184.0, 84.0), 12.0),
            line(p, vec2<f32>(second + 6.0, 100.0), vec2<f32>(second + 184.0, 100.0), 12.0),
        );
        c = mix(c, rgb(0xdfe6eau), 0.13 * bands);
    }

    let corner = max(RADIUS - min(p, size - p), vec2<f32>(0.0));
    return rune_from_srgb(vec4<f32>(c, cover(length(corner) - RADIUS)));
}

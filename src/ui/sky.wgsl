// The weather behind the headline. Every effect is a strength from 0 to 1, so scenes can mix.
// Colours come in and leave as sRGB.
//
// params: 0..2 sky colour, 3 sun, 4 stars, 5 cloud, 6 rain, 7 snow, 8 fog, 9 wind, 10 lightning,
//         11 slant, 12 heat

const RAIN_INK = vec3<f32>(0.84, 0.92, 0.97);

// A random number from 0 to 1 for a point. It works in whole numbers, which every graphics chip
// adds and multiplies alike. With fractions, two pixels could round the same point differently, get
// unrelated numbers for it, and leave a straight edge in the clouds.
fn hash(p: vec2<f32>) -> f32 {
    var v = vec2<u32>(vec2<i32>(floor(p * 16.0 + 0.5))) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2<u32>(16u);
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2<u32>(16u);
    return f32((v.x ^ v.y) >> 8u) / 16777216.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let top = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let low = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(top, low, u.y);
}

fn soft(p: vec2<f32>) -> f32 {
    return noise(p) * 0.6 + noise(p * 2.1 + 7.0) * 0.28 + noise(p * 4.3 + 3.0) * 0.12;
}

// One sheet of rain: a column per streak, each falling at its own speed.
fn streaks(p: vec2<f32>, t: f32, width: f32, long: f32, speed: f32, slant: f32, seed: f32) -> f32 {
    let q = vec2<f32>(p.x + p.y * slant, p.y);
    let column = floor(q.x / width);
    let own = hash(vec2<f32>(column, seed));
    let fall = q.y - t * speed * (0.8 + 0.4 * own) + own * 900.0;
    let cell = floor(fall / (long * 6.0));
    let pick = hash(vec2<f32>(column + cell * 17.0, seed + 3.0));
    let length = long * (0.6 + 0.8 * pick);
    let along = (fall - cell * long * 6.0) / length;
    let across = abs(q.x - (column + 0.2 + 0.6 * pick) * width);
    let line = 1.0 - smoothstep(0.35, 1.05, across);
    return line * step(along, 1.0) * (0.35 + 0.65 * along) * step(pick, 0.8);
}

// One sheet of flakes, swaying as they fall.
fn flakes(p: vec2<f32>, t: f32, cell: f32, size: f32, speed: f32, slant: f32, seed: f32) -> f32 {
    let q = vec2<f32>(p.x + p.y * slant * 0.5, p.y - t * speed);
    let i = floor(q / cell);
    let a = hash(i + seed);
    let b = hash(i * 1.7 + seed + 9.0);
    let sway = sin(t * 0.6 + a * 40.0) * cell * 0.12;
    let centre = (i + vec2<f32>(0.25 + 0.5 * a, 0.25 + 0.5 * b)) * cell + vec2<f32>(sway, 0.0);
    let radius = size * (0.5 + 0.7 * b);
    return (1.0 - smoothstep(radius * 0.6, radius * 1.3, distance(q, centre))) * step(a, 0.75);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = u_rune.size;
    let p = in.uv * size;
    let t = u_rune.time;
    let base = vec3<f32>(rune_param(0u), rune_param(1u), rune_param(2u));
    let slant = rune_param(11u);
    var c = base;

    let sun = rune_param(3u);
    if (sun > 0.0) {
        let centre = vec2<f32>(size.x * 0.86, 70.0 + 4.0 * sin(t * 0.4));
        let glow = pow(clamp(1.0 - distance(p, centre) / 340.0, 0.0, 1.0), 1.6);
        c = mix(c, vec3<f32>(1.0, 0.94, 0.76), glow * 0.72 * sun);
        let heat = rune_param(12u);
        let low = pow(clamp(1.0 - distance(p, vec2<f32>(size.x * 0.1, size.y * 0.75)) / 320.0, 0.0, 1.0), 1.5);
        c = mix(c, vec3<f32>(0.84, 0.41, 0.27), low * 0.3 * heat);
    }

    let stars = rune_param(4u);
    if (stars > 0.0) {
        let i = floor(p / 26.0);
        let a = hash(i);
        let b = hash(i * 1.9 + 5.0);
        let centre = (i + vec2<f32>(0.2 + 0.6 * a, 0.2 + 0.6 * b)) * 26.0;
        let twinkle = 0.65 + 0.35 * sin(t * (0.5 + b) + a * 30.0);
        let star = 1.0 - smoothstep(0.3, 0.8 + b * 0.8, distance(p, centre));
        c = mix(c, vec3<f32>(0.93, 0.95, 1.0), star * step(0.62, a) * twinkle * 0.85 * stars);
    }

    let cloud = rune_param(5u);
    if (cloud > 0.0) {
        let n = soft(vec2<f32>(p.x * 0.006 + t * 0.018, p.y * 0.012));
        c = mix(c, c + (n - 0.5) * 0.34, cloud);
    }

    let fog = rune_param(8u);
    if (fog > 0.0) {
        let n = soft(vec2<f32>(p.x * 0.004 + t * 0.03, p.y * 0.016 - t * 0.008));
        c = mix(c, vec3<f32>(0.86, 0.89, 0.91), smoothstep(0.3, 0.8, n) * 0.22 * fog);
    }

    let wind = rune_param(9u);
    if (wind > 0.0) {
        let lane = floor(p.y / 34.0);
        let own = hash(vec2<f32>(lane, 4.0));
        let y = (lane + 0.3 + 0.4 * own) * 34.0 + 5.0 * sin(p.x * 0.02 + own * 9.0 + t * 0.7);
        let x = fract((p.x / size.x - t * (0.22 + 0.25 * own)) * 0.55 + own * 5.0);
        let gust = smoothstep(0.0, 0.25, x) * (1.0 - smoothstep(0.3, 0.42, x));
        c = mix(c, vec3<f32>(1.0), gust * (1.0 - smoothstep(0.3, 1.2, abs(p.y - y))) * 0.32 * wind);
    }

    let rain = rune_param(6u);
    if (rain > 0.0) {
        let near = streaks(p, t, 21.0, 19.0, 640.0, slant, 1.0);
        let far = streaks(p, t, 13.0, 12.0, 430.0, slant, 7.0);
        c = mix(c, RAIN_INK, clamp(near * 0.36 + far * 0.2, 0.0, 1.0) * rain);
    }

    let snow = rune_param(7u);
    if (snow > 0.0) {
        let near = flakes(p, t, 62.0, 2.9, 46.0, slant, 2.0);
        let mid = flakes(p, t, 40.0, 2.0, 31.0, slant, 11.0);
        let far = flakes(p, t, 26.0, 1.2, 20.0, slant, 23.0);
        c = mix(c, vec3<f32>(0.93, 0.96, 1.0), clamp(near * 0.8 + mid * 0.55 + far * 0.35, 0.0, 1.0) * snow);
    }

    // A dim, slow flash every so often. It never strobes.
    let lightning = rune_param(10u);
    if (lightning > 0.0) {
        let turn = floor(t / 7.0);
        let since = t - turn * 7.0 - 1.0 - 3.0 * hash(vec2<f32>(turn, 2.0));
        let flash = smoothstep(0.0, 0.08, since) * exp(-max(since, 0.0) * 4.0);
        c = mix(c, vec3<f32>(0.86, 0.88, 1.0), flash * 0.3 * lightning * (1.0 - in.uv.y * 0.6));
    }

    // Settle into the plain sky colour where the hours begin.
    c = mix(c, base, smoothstep(size.y - 150.0, size.y, p.y));
    return rune_from_srgb(vec4<f32>(c, 1.0));
}

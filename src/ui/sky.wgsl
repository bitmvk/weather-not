const SECONDS_BETWEEN_FLASHES: f32 = 7.0;
const MIDDLE_OF_THE_READING: f32 = 152.0;
const FOOT_OF_THE_READING: f32 = 290.0;
const RAIN_INK = vec3<f32>(0.84, 0.92, 0.97);

fn hash_alike_on_every_chip(p: vec2<f32>) -> f32 {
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
    let top = mix(hash_alike_on_every_chip(i), hash_alike_on_every_chip(i + vec2<f32>(1.0, 0.0)), u.x);
    let low = mix(hash_alike_on_every_chip(i + vec2<f32>(0.0, 1.0)), hash_alike_on_every_chip(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(top, low, u.y);
}

fn soft_noise(p: vec2<f32>) -> f32 {
    return noise(p) * 0.6 + noise(p * 2.1 + 7.0) * 0.28 + noise(p * 4.3 + 3.0) * 0.12;
}

fn sheet_of_rain(p: vec2<f32>, t: f32, width: f32, long: f32, speed: f32, slant: f32, seed: f32) -> f32 {
    let q = vec2<f32>(p.x + p.y * slant, p.y);
    let column = floor(q.x / width);
    let own = hash_alike_on_every_chip(vec2<f32>(column, seed));
    let fall = q.y - t * speed * (0.8 + 0.4 * own) + own * 900.0;
    let cell = floor(fall / (long * 6.0));
    let pick = hash_alike_on_every_chip(vec2<f32>(column + cell * 17.0, seed + 3.0));
    let length = long * (0.6 + 0.8 * pick);
    let along = (fall - cell * long * 6.0) / length;
    let across = abs(q.x - (column + 0.2 + 0.6 * pick) * width);
    let line = 1.0 - smoothstep(0.35, 1.05, across);
    return line * step(along, 1.0) * (0.35 + 0.65 * along) * step(pick, 0.8);
}

fn sheet_of_snow(p: vec2<f32>, t: f32, cell: f32, size: f32, speed: f32, slant: f32, seed: f32) -> f32 {
    let q = vec2<f32>(p.x + p.y * slant * 0.5, p.y - t * speed);
    let i = floor(q / cell);
    let a = hash_alike_on_every_chip(i + seed);
    let b = hash_alike_on_every_chip(i * 1.7 + seed + 9.0);
    let sway = sin(t * 0.6 + a * 40.0) * cell * 0.12;
    let centre = (i + vec2<f32>(0.25 + 0.5 * a, 0.25 + 0.5 * b)) * cell + vec2<f32>(sway, 0.0);
    let radius = size * (0.5 + 0.7 * b);
    return (1.0 - smoothstep(radius * 0.6, radius * 1.3, distance(q, centre))) * step(a, 0.75);
}

fn colour(first: u32) -> vec3<f32> {
    return vec3<f32>(rune_param(first), rune_param(first + 1u), rune_param(first + 2u));
}

fn colour_at(down: f32) -> vec3<f32> {
    let top = colour(TOP);
    let middle = colour(MIDDLE);
    let upper = top + (middle - top) * smoothstep(0.0, 0.5, down);
    return upper + (colour(FOOT) - middle) * smoothstep(0.35, 1.0, down);
}

fn away_from_a_stroke(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return distance(p, mix(a, b, along));
}

fn round_cloud(p: vec2<f32>) -> f32 {
    let puffs = min(min(distance(p, vec2<f32>(-28.0, 2.0)) - 21.0, distance(p, vec2<f32>(4.0, -10.0)) - 32.0), distance(p, vec2<f32>(36.0, 4.0)) - 20.0);
    let foot = away_from_a_stroke(p, vec2<f32>(-36.0, 13.0), vec2<f32>(44.0, 13.0)) - 14.0;
    return 1.0 - smoothstep(-3.0, 4.0, min(puffs, foot));
}

fn banks_of_fog(p: vec2<f32>, t: f32) -> f32 {
    let drift = vec2<f32>(5.0 * sin(t * 0.3), 0.0);
    let upper = away_from_a_stroke(p - drift, vec2<f32>(-34.0, -26.0), vec2<f32>(26.0, -26.0));
    let middle = away_from_a_stroke(p + drift, vec2<f32>(-22.0, 0.0), vec2<f32>(46.0, 0.0));
    let lower = away_from_a_stroke(p - drift, vec2<f32>(-40.0, 26.0), vec2<f32>(18.0, 26.0));
    return 1.0 - smoothstep(4.0, 9.0, min(min(upper, middle), lower));
}

fn lightning_bolt(p: vec2<f32>) -> f32 {
    var bends = array<vec2<f32>, 6>(vec2<f32>(6.0, 0.0), vec2<f32>(-12.0, 38.0), vec2<f32>(4.0, 50.0), vec2<f32>(-16.0, 92.0), vec2<f32>(-2.0, 102.0), vec2<f32>(-20.0, 146.0));
    var away = 1000.0;
    for (var i = 0; i < 5; i++) {
        away = min(away, away_from_a_stroke(p, bends[i], bends[i + 1]) + f32(i) * 0.25);
    }
    let branch = away_from_a_stroke(p, bends[2], vec2<f32>(28.0, 88.0)) + 1.2;
    away = min(away, branch);
    let glow = pow(clamp(1.0 - away / 80.0, 0.0, 1.0), 2.5) * 0.45;
    return max(1.0 - smoothstep(1.6, 3.0, away), glow);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = u_rune.size;
    let p = in.uv * size;
    let t = u_rune.time;
    let in_sight = rune_param(SHARE_IN_SIGHT);
    let softness = rune_param(SOFTNESS);
    let base = colour_at(in.uv.y);
    let from_the_top = rune_param(BELOW_THE_CLOCK);
    let beside_the_reading = vec2<f32>(size.x * 0.79, MIDDLE_OF_THE_READING + from_the_top);
    let right_of_the_reading = smoothstep(0.56, 0.72, in.uv.x) * (1.0 - smoothstep(FOOT_OF_THE_READING - 70.0, FOOT_OF_THE_READING, p.y - from_the_top));
    let falling = in_sight * mix(1.0, right_of_the_reading, softness);
    let slant = rune_param(SLANT);
    let is_a_light_sky = smoothstep(0.4, 0.55, dot(base, vec3<f32>(0.2126, 0.7152, 0.0722)));
    var c = base;

    let sun = rune_param(SUN) * in_sight;
    if (sun > 0.0) {
        let centre = mix(vec2<f32>(size.x * 0.86, 70.0), beside_the_reading, softness) + vec2<f32>(0.0, 4.0 * sin(t * 0.4));
        let reach_of_the_glow = mix(340.0, mix(130.0, 340.0, is_a_light_sky), softness);
        let glow = pow(clamp(1.0 - distance(p, centre) / reach_of_the_glow, 0.0, 1.0), 1.6);
        c = mix(c, vec3<f32>(1.0, 0.94, 0.76), glow * 0.72 * sun);
        let soft_disc = 1.0 - smoothstep(24.0, 40.0, distance(p, centre));
        c = mix(c, vec3<f32>(1.0, 0.97, 0.84), soft_disc * smoothstep(0.3, 0.8, sun) * softness);
        let heat = rune_param(HEAT);
        let low = pow(clamp(1.0 - distance(p, vec2<f32>(size.x * 0.1, size.y * 0.75)) / 320.0, 0.0, 1.0), 1.5);
        c = mix(c, vec3<f32>(0.84, 0.41, 0.27), low * 0.3 * heat);
    }

    let stars = rune_param(STARS) * falling;
    if (stars > 0.0) {
        let i = floor(p / 26.0);
        let a = hash_alike_on_every_chip(i);
        let b = hash_alike_on_every_chip(i * 1.9 + 5.0);
        let centre = (i + vec2<f32>(0.2 + 0.6 * a, 0.2 + 0.6 * b)) * 26.0;
        let twinkle = 0.65 + 0.35 * sin(t * (0.5 + b) + a * 30.0);
        let star = 1.0 - smoothstep(0.3, 0.8 + b * 0.8, distance(p, centre));
        c = mix(c, vec3<f32>(0.93, 0.95, 1.0), star * step(0.62, a) * twinkle * 0.85 * stars);
    }

    let moon = rune_param(MOON) * in_sight * softness;
    if (moon > 0.0) {
        let centre = beside_the_reading;
        let from_the_moon = distance(p, centre);
        let halo = pow(clamp(1.0 - from_the_moon / 210.0, 0.0, 1.0), 2.0);
        let shadow = 1.0 - smoothstep(25.0, 26.5, distance(p, centre + vec2<f32>(-13.0, -7.0)));
        let disc = (1.0 - smoothstep(27.0, 28.5, from_the_moon)) * (1.0 - shadow);
        c = mix(c, vec3<f32>(1.0, 0.96, 0.84), clamp(halo * 0.22 + disc, 0.0, 1.0) * moon);
    }

    let cloud = rune_param(CLOUD) * in_sight;
    if (cloud > 0.0) {
        if (softness > 0.0) {
            let bank = soft_noise(vec2<f32>(p.x * 0.0045 + t * 0.012, p.y * 0.0085));
            let lit = c + (vec3<f32>(1.0) - c) * mix(0.18, 0.32, is_a_light_sky);
            c = mix(c, lit, smoothstep(0.42, 0.72, bank) * (1.0 - 0.8 * in.uv.y) * cloud);
        } else {
            let n = soft_noise(vec2<f32>(p.x * 0.006 + t * 0.018, p.y * 0.012));
            c = mix(c, c + (n - 0.5) * 0.34, cloud);
        }
    }

    let fog = rune_param(FOG) * in_sight;
    if (fog > 0.0) {
        let n = soft_noise(vec2<f32>(p.x * 0.004 + t * 0.03, p.y * 0.016 - t * 0.008));
        c = mix(c, vec3<f32>(0.86, 0.89, 0.91), smoothstep(0.3, 0.8, n) * mix(0.22, mix(0.1, 0.22, is_a_light_sky), softness) * fog);
    }

    let falls_or_flashes = max(max(rune_param(RAIN), rune_param(SNOW)), rune_param(LIGHTNING));
    let middle_of_the_cloud = beside_the_reading - vec2<f32>(0.0, 34.0 * step(0.01, falls_or_flashes));
    var before_what_falls = 0.0;
    if (softness > 0.0) {
        let q = p - middle_of_the_cloud;
        before_what_falls = round_cloud(q) * smoothstep(0.35, 0.8, rune_param(CLOUD)) * (1.0 - step(0.01, fog)) * in_sight;
        let lit_from_above = smoothstep(34.0, -44.0, q.y);
        let strength = mix(0.2 + 0.28 * lit_from_above, 0.5 + 0.38 * lit_from_above, is_a_light_sky);
        c = mix(c, vec3<f32>(0.95, 0.97, 1.0), before_what_falls * strength);
        c = mix(c, vec3<f32>(0.95, 0.97, 1.0), banks_of_fog(q, t) * mix(0.4, 0.7, is_a_light_sky) * fog);
    }
    let falling_below_the_cloud = falling * (1.0 - before_what_falls);

    let wind = rune_param(WIND) * in_sight;
    if (wind > 0.0) {
        let lane = floor(p.y / 34.0);
        let own = hash_alike_on_every_chip(vec2<f32>(lane, 4.0));
        let y = (lane + 0.3 + 0.4 * own) * 34.0 + 5.0 * sin(p.x * 0.02 + own * 9.0 + t * 0.7);
        let x = fract((p.x / size.x - t * (0.22 + 0.25 * own)) * 0.55 + own * 5.0);
        let gust = smoothstep(0.0, 0.25, x) * (1.0 - smoothstep(0.3, 0.42, x));
        c = mix(c, vec3<f32>(1.0), gust * (1.0 - smoothstep(0.3, 1.2, abs(p.y - y))) * 0.32 * wind);
    }

    let rain = rune_param(RAIN) * falling_below_the_cloud;
    if (rain > 0.0) {
        let near = sheet_of_rain(p, t, 21.0, 19.0, 640.0, slant, 1.0);
        let far = sheet_of_rain(p, t, 13.0, 12.0, 430.0, slant, 7.0);
        c = mix(c, RAIN_INK, clamp(near * 0.36 + far * 0.2, 0.0, 1.0) * rain);
    }

    let snow = rune_param(SNOW) * falling_below_the_cloud;
    if (snow > 0.0) {
        let near = sheet_of_snow(p, t, 62.0, 2.9, 46.0, slant, 2.0);
        let mid = sheet_of_snow(p, t, 40.0, 2.0, 31.0, slant, 11.0);
        let far = sheet_of_snow(p, t, 26.0, 1.2, 20.0, slant, 23.0);
        c = mix(c, vec3<f32>(0.93, 0.96, 1.0), clamp(near * 0.8 + mid * 0.55 + far * 0.35, 0.0, 1.0) * snow);
    }

    let lightning = rune_param(LIGHTNING) * in_sight;
    if (lightning > 0.0) {
        if (softness > 0.0) {
            let bolt = lightning_bolt((p - beside_the_reading + vec2<f32>(0.0, 14.0)) * 1.55) * (1.0 - before_what_falls);
            c = mix(c, vec3<f32>(1.0, 0.93, 0.7), bolt * lightning);
        } else {
            let turn = floor(t / SECONDS_BETWEEN_FLASHES);
            let since = t - turn * SECONDS_BETWEEN_FLASHES - 1.0 - 3.0 * hash_alike_on_every_chip(vec2<f32>(turn, 2.0));
            let dim_slow_flash = smoothstep(0.0, 0.08, since) * exp(-max(since, 0.0) * 4.0);
            c = mix(c, vec3<f32>(0.86, 0.88, 1.0), dim_slow_flash * 0.3 * lightning * (1.0 - in.uv.y * 0.6));
        }
    }

    let towards_the_hours = smoothstep(size.y - 150.0, size.y, p.y);
    c = mix(c, base, towards_the_hours);
    return rune_from_srgb(vec4<f32>(c, 1.0));
}

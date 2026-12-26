use crate::interpolation::{lerp, smoothstep};
use crate::units::ZeroToOne;
use std::sync::LazyLock;

const SIDE: i32 = 256;

static GRAIN: LazyLock<Vec<ZeroToOne>> = LazyLock::new(|| {
    const SEED_THAT_GIVES_THE_MOUNTAIN_ITS_SHAPE: f64 = 7.0;
    const LIMIT: f64 = 2_147_483_648.0;
    let next = |seed: &f64| Some((seed * 1_103_515_245.0 + 12_345.0) % LIMIT);
    let seeds = std::iter::successors(Some(SEED_THAT_GIVES_THE_MOUNTAIN_ITS_SHAPE), next);
    seeds.skip(1).take((SIDE * SIDE) as usize).map(|seed| (seed / LIMIT) as f32).collect()
});

pub fn grain(x: i32, y: i32) -> ZeroToOne {
    const WRAP: i32 = SIDE - 1;
    GRAIN[((x & WRAP) + (y & WRAP) * SIDE) as usize]
}

fn floor_without_a_slow_call(v: f32) -> i32 {
    v as i32 - i32::from(v < 0.0)
}

pub fn noise(x: f32, y: f32) -> ZeroToOne {
    let (i, j) = (floor_without_a_slow_call(x), floor_without_a_slow_call(y));
    let (across, down) = (smoothstep(x - i as f32), smoothstep(y - j as f32));
    let row = |j| lerp(grain(i, j), grain(i + 1, j), across);
    lerp(row(j), row(j + 1), down)
}

pub fn noise_with_smaller_waves(x: f32, y: f32) -> ZeroToOne {
    noise(x, y) * 0.6 + noise(x * 2.1 + 7.0, y * 2.1 + 3.0) * 0.28 + noise(x * 4.3 + 3.0, y * 4.3) * 0.12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mountain_keeps_its_shape() {
        let grains = [grain(0, 0), grain(1, 0), grain(20, 21), grain(255, 255)];
        assert_eq!(grains, [grain(256, 0), grain(257, 256), grain(-236, 21), grain(-1, -1)]);
        assert_eq!(grains.map(|grain| (grain * 10_000.0).round()), [5971.0, 2993.0, 2821.0, 8828.0]);
    }
}

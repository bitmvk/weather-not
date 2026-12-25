use crate::units::ZeroToOne;
use std::ops::{Add, Mul, Sub};

pub fn lerp<N: Copy + Add<Output = N> + Sub<Output = N> + Mul<Output = N>>(from: N, to: N, part: N) -> N {
    from + (to - from) * part
}

pub fn smoothstep(part: ZeroToOne) -> ZeroToOne {
    part * part * (3.0 - 2.0 * part)
}

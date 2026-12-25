use crate::units::ZeroToOne;

pub fn lerp(from: f32, to: f32, part: ZeroToOne) -> f32 {
    from + (to - from) * part
}

pub fn smoothstep(part: ZeroToOne) -> ZeroToOne {
    part * part * (3.0 - 2.0 * part)
}

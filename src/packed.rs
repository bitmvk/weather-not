//! Reads the numbers in the files that are built into the app. `tools/packed.py` writes them.

pub struct Packed(pub &'static [u8]);

impl Packed {
    pub fn byte(&mut self) -> u8 {
        self.0.split_off_first().copied().unwrap_or(0)
    }

    /// Seven bits a byte, the lowest first. The top bit says that more follow.
    pub fn count(&mut self) -> u32 {
        let (mut value, mut shift) = (0, 0);
        loop {
            let byte = self.byte();
            value |= u32::from(byte & 127) << shift;
            if byte < 128 {
                return value;
            }
            shift += 7;
        }
    }

    /// A difference, which may be negative. The sign is in the lowest bit.
    pub fn step(&mut self) -> i32 {
        let value = self.count();
        (value >> 1) as i32 ^ -((value & 1) as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_small_and_large_numbers() {
        let mut packed = Packed(&[5, 0xAC, 0x02, 0, 1, 2, 0xD7, 0x04]);
        assert_eq!((packed.count(), packed.count()), (5, 300));
        assert_eq!([0; 4].map(|_| packed.step()), [0, -1, 1, -300]);
        assert!(packed.0.is_empty());
    }
}

const MORE_FOLLOWS: u8 = 0b1000_0000;
const BITS_IN_A_BYTE_OF_A_COUNT: u32 = 7;

pub struct Packed(pub &'static [u8]);

impl Packed {
    pub fn byte(&mut self) -> u8 {
        *self.0.split_off_first().expect("the file built into the app is whole")
    }

    pub fn count(&mut self) -> u32 {
        let (mut value, mut shift) = (0, 0);
        loop {
            let byte = self.byte();
            value |= u32::from(byte & !MORE_FOLLOWS) << shift;
            if byte & MORE_FOLLOWS == 0 {
                return value;
            }
            shift += BITS_IN_A_BYTE_OF_A_COUNT;
        }
    }

    pub fn step(&mut self) -> i32 {
        let zigzag = self.count();
        let is_negative = zigzag & 1;
        (zigzag >> 1) as i32 ^ -(is_negative as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_tools_packed_py_writes() {
        let mut packed = Packed(&[5, 0xAC, 0x02, 0, 1, 2, 0xD7, 0x04]);
        assert_eq!((packed.count(), packed.count()), (5, 300));
        assert_eq!([0; 4].map(|_| packed.step()), [0, -1, 1, -300]);
        assert!(packed.0.is_empty());
    }
}

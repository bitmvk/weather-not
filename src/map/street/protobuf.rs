pub struct Fields<'a>(pub &'a [u8]);

pub enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    FixedSize,
}

pub fn from_zigzag(n: u64) -> i64 {
    (n >> 1) as i64 ^ -((n & 1) as i64)
}

pub fn packed_numbers(bytes: &[u8]) -> impl Iterator<Item = u32> {
    let mut fields = Fields(bytes);
    std::iter::from_fn(move || fields.number()).map(|n| n as u32)
}

pub fn text(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes).ok()
}

impl<'a> Fields<'a> {
    fn number(&mut self) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.0.split_first()?;
            self.0 = rest;
            value |= u64::from(byte & 0x7F) << shift;
            if byte < 0x80 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = (u64, Value<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let key = self.number()?;
        let value = match key & 7 {
            0 => Value::Number(self.number()?),
            1 => self.take(8).map(|_| Value::FixedSize)?,
            2 => {
                let count = self.number()?;
                Value::Bytes(self.take(count as usize)?)
            }
            5 => self.take(4).map(|_| Value::FixedSize)?,
            _ => return None,
        };
        Some((key >> 3, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_are_folded_into_the_lowest_bit() {
        assert_eq!([0, 1, 2, 3, 40, 39].map(from_zigzag), [0, -1, 1, -2, 20, -20]);
    }

    #[test]
    fn torn_files_end_early() {
        assert_eq!(Fields(&[0xFF; 40]).count(), 0);
        assert_eq!(Fields(&[1 << 3 | 2, 9, 1, 2]).count(), 0);
        assert_eq!(packed_numbers(&[5, 0xAC, 0x02, 0x80]).collect::<Vec<_>>(), [5, 300]);
    }
}

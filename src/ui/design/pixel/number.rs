use super::dots::Raster;
use crate::interpolation::lerp;
use crate::units::ZeroToOne;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub left_top: [i32; 2],
    between_the_middles_of_the_strokes: [f32; 2],
    brush: i32,
}

pub struct Turn<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub done: ZeroToOne,
}

impl<'a> Turn<'a> {
    pub fn standing_still(temperature: &'a str) -> Turn<'a> {
        Turn { from: "", to: temperature, done: 1.0 }
    }
}

impl Number {
    pub fn fitting(left_top: [i32; 2], tall: f32, room: f32, letters: usize) -> Number {
        const LEAST_HEIGHT: f32 = 8.0;
        let of = |tall: f32| Number {
            left_top,
            between_the_middles_of_the_strokes: [tall * 0.53, tall],
            brush: (tall * 0.19).round().max(2.0) as i32,
        };
        let heights = (0..).map(|smaller| tall - smaller as f32);
        let fits = |&tall: &f32| tall <= LEAST_HEIGHT || of(tall).width(letters) <= room;
        of(heights.into_iter().find(fits).expect("heights end at the least one"))
    }

    fn step(self) -> i32 {
        let gap = self.brush as f32 * 0.65;
        self.between_the_middles_of_the_strokes[0].round() as i32 + self.brush + gap.round() as i32
    }

    fn width(self, letters_with_the_degree_sign: usize) -> f32 {
        let degree_sign = self.brush as f32 * 3.2;
        (letters_with_the_degree_sign.saturating_sub(1) as i32 * self.step()) as f32 + degree_sign
    }

    pub fn height(self) -> f32 {
        self.between_the_middles_of_the_strokes[1] + self.brush as f32
    }

    pub fn y_below_it(self, raster: Raster) -> f32 {
        const GAP: f32 = 6.0;
        (self.left_top[1] as f32 + self.height() + GAP) * raster.dot
    }

    pub fn each_dot(self, turn: &Turn, mut set: impl FnMut(i32, i32)) {
        let from_the_last = |temp: &str| temp.trim_end_matches('°').chars().rev().collect::<Vec<_>>();
        let (old, new) = (from_the_last(turn.from), from_the_last(turn.to));
        let ([left, top], step) = (self.left_top, self.step());
        let row = self.between_the_middles_of_the_strokes[1].round() as i32 + self.brush + 4;
        let window = top - 1..top + row - 3;
        for (i, &digit) in new.iter().enumerate() {
            let x = left + (new.len() - 1 - i) as i32 * step;
            if turn.done >= 1.0 || old.get(i) == Some(&digit) {
                self.digit(digit, x, top, &mut set);
                continue;
            }
            let up = (row as f32 * turn.done).round() as i32;
            let mut in_the_window = |x, y| {
                if window.contains(&y) {
                    set(x, y);
                }
            };
            if let Some(&old) = old.get(i) {
                self.digit(old, x, top - up, &mut in_the_window);
            }
            self.digit(digit, x, top + row - up, &mut in_the_window);
        }
        self.degree_sign(left + new.len() as i32 * step, top, set);
    }

    fn degree_sign(self, left: i32, top: i32, mut set: impl FnMut(i32, i32)) {
        let radius = self.brush as f32 * 1.05;
        let (hole, rim) = (radius * 0.62, radius * 1.55);
        let (x, y, reach) = (left + radius.round() as i32, top + radius.round() as i32, rim.ceil() as i32);
        for (i, j) in (-reach..=reach).flat_map(|j| (-reach..=reach).map(move |i| (i, j))) {
            let away = (i as f32).hypot(j as f32);
            if away > hole && away < rim {
                set(x + i, y + j);
            }
        }
    }

    fn digit(self, digit: char, left: i32, top: i32, mut set: impl FnMut(i32, i32)) {
        let [wide, tall] = self.between_the_middles_of_the_strokes;
        for ends in strokes(digit).iter().flat_map(|stroke| stroke.windows(2)) {
            let ([x0, y0], [x1, y1]) = (ends[0], ends[1]);
            let steps = ((x1 - x0) * wide).hypot((y1 - y0) * tall).ceil().max(1.0) as i32;
            for k in 0..=steps {
                let along = k as f32 / steps as f32;
                let x = left + (lerp(x0, x1, along) * wide).round() as i32;
                let y = top + (lerp(y0, y1, along) * tall).round() as i32;
                self.round_brush(x, y, &mut set);
            }
        }
    }

    fn round_brush(self, x: i32, y: i32, set: &mut impl FnMut(i32, i32)) {
        let last = self.brush - 1;
        let is_end = |i: i32| i == 0 || i == last;
        for (i, j) in (0..=last).flat_map(|j| (0..=last).map(move |i| (i, j))) {
            let is_corner = is_end(i) && is_end(j) && last > 1;
            if !is_corner {
                set(x + i, y + j);
            }
        }
    }
}

type Point = [ZeroToOne; 2];

fn strokes(digit: char) -> &'static [&'static [Point]] {
    match digit {
        '0' => &[&[
            [0.0, 0.12],
            [0.15, 0.0],
            [0.85, 0.0],
            [1.0, 0.12],
            [1.0, 0.88],
            [0.85, 1.0],
            [0.15, 1.0],
            [0.0, 0.88],
            [0.0, 0.12],
        ]],
        '1' => &[&[[0.08, 0.14], [0.5, 0.0], [0.5, 1.0]], &[[0.05, 1.0], [0.95, 1.0]]],
        '2' => {
            &[&[[0.0, 0.14], [0.15, 0.0], [0.85, 0.0], [1.0, 0.12], [1.0, 0.4], [0.0, 0.94], [0.0, 1.0], [1.0, 1.0]]]
        }
        '3' => &[
            &[[0.0, 0.1], [0.15, 0.0], [0.85, 0.0], [1.0, 0.12], [1.0, 0.36], [0.85, 0.47], [0.35, 0.47]],
            &[[0.85, 0.47], [1.0, 0.6], [1.0, 0.88], [0.85, 1.0], [0.15, 1.0], [0.0, 0.9]],
        ],
        '4' => &[&[[0.72, 1.0], [0.72, 0.0], [0.0, 0.68], [1.0, 0.68]]],
        '5' => &[&[
            [0.95, 0.0],
            [0.05, 0.0],
            [0.02, 0.42],
            [0.85, 0.42],
            [1.0, 0.55],
            [1.0, 0.88],
            [0.85, 1.0],
            [0.15, 1.0],
            [0.0, 0.9],
        ]],
        '6' => &[&[
            [0.9, 0.0],
            [0.2, 0.0],
            [0.0, 0.14],
            [0.0, 0.88],
            [0.15, 1.0],
            [0.85, 1.0],
            [1.0, 0.88],
            [1.0, 0.55],
            [0.85, 0.43],
            [0.0, 0.43],
        ]],
        '7' => &[&[[0.0, 0.0], [1.0, 0.0], [1.0, 0.1], [0.35, 1.0]]],
        '8' => &[&[
            [0.15, 0.47],
            [0.0, 0.36],
            [0.0, 0.12],
            [0.15, 0.0],
            [0.85, 0.0],
            [1.0, 0.12],
            [1.0, 0.36],
            [0.85, 0.47],
            [0.15, 0.47],
            [0.0, 0.6],
            [0.0, 0.88],
            [0.15, 1.0],
            [0.85, 1.0],
            [1.0, 0.88],
            [1.0, 0.6],
            [0.85, 0.47],
        ]],
        '9' => &[&[
            [0.1, 1.0],
            [0.8, 1.0],
            [1.0, 0.86],
            [1.0, 0.12],
            [0.85, 0.0],
            [0.15, 0.0],
            [0.0, 0.12],
            [0.0, 0.45],
            [0.15, 0.57],
            [1.0, 0.57],
        ]],
        '−' => &[&[[0.1, 0.55], [0.9, 0.55]]],
        _ => panic!("no temperature is written with {digit:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_keeps_to_its_room() {
        for temp in ["7°", "−12°", "104°"] {
            let letters = temp.chars().count();
            let number = Number::fitting([4, 6], 32.0, 60.0, letters);
            let (mut right, mut foot) = (0, 0);
            for done in [0.0, 0.4, 1.0] {
                let turn = Turn { from: "88°", to: temp, done };
                number.each_dot(&turn, |x, y| (right, foot) = (right.max(x), foot.max(y)));
            }
            assert!(right <= 66 && foot as f32 <= 8.0 + number.height(), "{temp}: {right}, {foot}");
        }
    }
}

use super::Terrain;
use crate::interpolation::smoothstep;
use crate::map::bands::in_parallel_bands;
use crate::ui::palette::{Rgb, rgb};
use crate::units::ZeroToOne;

pub struct Drawing {
    pub under_the_weather: Vec<[u8; 4]>,
    pub over_the_weather: Vec<[u8; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub color: Rgb,
    pub cover: ZeroToOne,
}

impl Paint {
    pub const NONE: Paint = Paint { color: rgb(0), cover: 0.0 };

    pub fn solid(color: Rgb) -> Paint {
        Paint { color, cover: 1.0 }
    }

    pub fn under(self, color: Rgb, cover: ZeroToOne) -> Paint {
        let cover = cover.clamp(0.0, 1.0);
        if cover == 0.0 {
            return self;
        }
        let both = cover + self.cover * (1.0 - cover);
        Paint { color: self.color.mix(color, cover / both), cover: both }
    }

    pub fn times(self, part: ZeroToOne) -> Paint {
        Paint { cover: self.cover * part, ..self }
    }
}

impl Drawing {
    pub fn pixel_by_pixel(terrain: &Terrain, paint: impl Fn(usize, usize) -> (Rgb, Paint) + Sync) -> Drawing {
        let [width, height] = terrain.size;
        let mut both = vec![([0; 4], [0; 4]); width * height];
        in_parallel_bands(&mut both, width, |first_row, band| {
            for (i, row) in band.chunks_exact_mut(width).enumerate() {
                let y = first_row + i;
                let still_good = terrain.earlier.as_ref().and_then(|earlier| earlier.row(y));
                let columns_still_good = still_good.as_ref().map_or(0..0, |row| row.columns.clone());
                if let Some(good) = still_good {
                    let earlier = good.under_the_weather.iter().zip(good.over_the_weather);
                    row[good.columns]
                        .iter_mut()
                        .zip(earlier)
                        .for_each(|(pixel, (under, over))| *pixel = (*under, *over));
                }
                for x in (0..columns_still_good.start).chain(columns_still_good.end..width) {
                    let (under, Paint { color, cover }) = paint(x, y);
                    let ([r, g, b], [over_r, over_g, over_b]) = (under.bytes(), color.bytes());
                    row[x] = ([r, g, b, u8::MAX], [over_r, over_g, over_b, (cover.clamp(0.0, 1.0) * 255.0) as u8]);
                }
            }
        });
        let (under_the_weather, over_the_weather) = both.into_iter().unzip();
        Drawing { under_the_weather, over_the_weather }
    }
}

pub fn rises(from: f32, to: f32, value: f32) -> ZeroToOne {
    smoothstep(((value - from) / (to - from)).clamp(0.0, 1.0))
}

pub fn width_of_a_line(points_from_its_middle: f32, half_its_width: f32, pixels_per_point: f32) -> ZeroToOne {
    ((half_its_width - points_from_its_middle.abs()) * pixels_per_point + 0.5).clamp(0.0, 1.0)
}

pub fn stripe(lines_along: f32, points_apart: f32, half_its_width: f32, pixels_per_point: f32) -> ZeroToOne {
    let from_the_middle = (lines_along - lines_along.floor() - 0.5) * points_apart;
    width_of_a_line(from_the_middle, half_its_width, pixels_per_point)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::palette::WHITE;

    #[test]
    fn something_can_rise_either_way() {
        assert_eq!([0.0, 1.0, 2.0, 4.0].map(|value| rises(1.0, 3.0, value)), [0.0, 0.0, 0.5, 1.0]);
        assert_eq!([0.0, 1.0, 2.0, 4.0].map(|value| rises(3.0, 1.0, value)), [1.0, 1.0, 0.5, 0.0]);
    }

    #[test]
    fn paint_covers_what_lies_below_it() {
        let red = rgb(0xFF0000);
        assert_eq!(Paint::NONE.under(red, 0.4), Paint { color: red, cover: 0.4 });
        assert_eq!(Paint::solid(red).under(WHITE, 1.0), Paint::solid(WHITE));
        let twice = Paint::NONE.under(red, 0.5).under(red, 0.5);
        assert!((twice.cover - 0.75).abs() < 1e-6 && twice.color == red);
    }
}

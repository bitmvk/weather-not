use tiny_skia::{Path, PathSegment, Point};

pub struct PixelsToALine {
    values: Vec<f32>,
    size: [usize; 2],
    reach: f32,
}

impl PixelsToALine {
    pub const OUT_OF_REACH: f32 = f32::INFINITY;

    pub fn nowhere_near(size: [usize; 2], reach_in_pixels: f32) -> PixelsToALine {
        PixelsToALine { values: vec![PixelsToALine::OUT_OF_REACH; size[0] * size[1]], size, reach: reach_in_pixels }
    }

    pub fn at(&self, pixel: usize) -> f32 {
        self.values[pixel]
    }

    pub fn values_mut(&mut self) -> &mut [f32] {
        &mut self.values
    }

    pub fn come_near(&mut self, path: &Path) {
        let mut last = Point::zero();
        for segment in path.segments() {
            match segment {
                PathSegment::MoveTo(to) => last = to,
                PathSegment::LineTo(to) => self.come_near_a_stretch(std::mem::replace(&mut last, to), to),
                PathSegment::Close => {}
                PathSegment::QuadTo(..) | PathSegment::CubicTo(..) => {
                    unreachable!("borders are made of straight lines")
                }
            }
        }
    }

    fn come_near_a_stretch(&mut self, from: Point, to: Point) {
        const MIDDLE_OF_A_PIXEL: f32 = 0.5;
        let within_reach = |a: f32, b: f32, count: usize| {
            let first = (a.min(b) - self.reach).max(0.0) as usize;
            first.min(count)..((a.max(b) + self.reach).max(0.0).ceil() as usize).min(count)
        };
        let (columns, rows) = (within_reach(from.x, to.x, self.size[0]), within_reach(from.y, to.y, self.size[1]));
        let along = to - from;
        let length_squared = along.dot(along);
        for y in rows {
            let row = &mut self.values[y * self.size[0]..][columns.clone()];
            for (value, x) in row.iter_mut().zip(columns.clone()) {
                let at = Point::from_xy(x as f32 + MIDDLE_OF_A_PIXEL, y as f32 + MIDDLE_OF_A_PIXEL) - from;
                let part = if length_squared > 0.0 { (at.dot(along) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
                let away = (at.x - along.x * part).hypot(at.y - along.y * part);
                if away <= self.reach {
                    *value = value.min(away);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::PathBuilder;

    #[test]
    fn a_pixel_knows_how_far_it_is_from_the_nearest_stretch_of_a_line() {
        let mut line = PathBuilder::new();
        line.move_to(4.5, 4.5);
        line.line_to(14.5, 4.5);
        line.line_to(14.5, 20.5);
        let mut pixels = PixelsToALine::nowhere_near([30, 30], 6.0);
        pixels.come_near(&line.finish().unwrap());
        let at = |x: usize, y: usize| pixels.at(y * 30 + x);
        assert_eq!([at(8, 4), at(8, 7), at(17, 12), at(0, 1)], [0.0, 3.0, 3.0, 5.0]);
        assert_eq!([at(5, 14), at(29, 29)], [PixelsToALine::OUT_OF_REACH; 2]);
    }
}

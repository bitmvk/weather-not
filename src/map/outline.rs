use tiny_skia::{Path, PathBuilder};

const LEAST_STEP_IN_PIXELS: f32 = 0.7;
const PLACES_ACROSS_A_PIXEL_THAT_CAN_BE_FILLED_APART: f64 = 256.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ends {
    Open,
    Closed,
}

pub struct Outline {
    path: PathBuilder,
    ends: Ends,
}

impl Outline {
    pub fn new(ends: Ends) -> Outline {
        Outline { path: PathBuilder::new(), ends }
    }

    pub fn add(&mut self, pixels: impl ExactSizeIterator<Item = [f64; 2]>) {
        let last = pixels.len().saturating_sub(1);
        let mut drawn = [f32::NAN; 2];
        for (i, at) in pixels.map(|at| at.map(nearest_place_that_can_be_filled)).enumerate() {
            let step = (at[0] - drawn[0]).abs().max((at[1] - drawn[1]).abs());
            if i == 0 {
                self.path.move_to(at[0], at[1]);
            } else if step < LEAST_STEP_IN_PIXELS && i < last {
                continue;
            } else {
                self.path.line_to(at[0], at[1]);
            }
            drawn = at;
        }
        if self.ends == Ends::Closed {
            self.path.close();
        }
    }

    pub fn finish(self) -> Option<Path> {
        self.path.finish()
    }
}

fn nearest_place_that_can_be_filled(pixels: f64) -> f32 {
    let apart = PLACES_ACROSS_A_PIXEL_THAT_CAN_BE_FILLED_APART;
    ((pixels * apart).round() / apart) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_on_the_same_pixel_are_drawn_once() {
        let mut outline = Outline::new(Ends::Open);
        outline.add([[0.0, 0.0], [0.3, 0.2], [0.6, 0.4], [2.0, 0.0], [2.25, 0.0]].into_iter());
        let ends: Vec<_> = outline.finish().unwrap().points().iter().map(|at| [at.x, at.y]).collect();
        assert_eq!(ends, [[0.0, 0.0], [2.0, 0.0], [2.25, 0.0]], "the end of a line always counts");
    }

    #[test]
    fn a_line_keeps_its_shape_when_it_moves_by_whole_pixels() {
        const FURTHER: f64 = 1008.0;
        let points_of_a_line_from = |start: f64| -> Vec<f64> {
            let mut outline = Outline::new(Ends::Open);
            outline.add((0..2000).map(|i| f64::from(i) * 0.137).map(|v| [start + v, start + v.sin() * 40.0]));
            let path = outline.finish().unwrap();
            path.points().iter().flat_map(|at| [at.x, at.y]).map(|v| f64::from(v) - start).collect()
        };
        assert_eq!(points_of_a_line_from(0.0), points_of_a_line_from(FURTHER));
    }
}

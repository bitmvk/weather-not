use tiny_skia::{Path, PathBuilder};

const LEAST_STEP_IN_PIXELS: f32 = 0.7;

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

    pub fn add(&mut self, pixels: impl ExactSizeIterator<Item = [f32; 2]>) {
        let last = pixels.len().saturating_sub(1);
        let mut drawn = [f32::NAN; 2];
        for (i, at) in pixels.enumerate() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_on_the_same_pixel_are_drawn_once() {
        let mut outline = Outline::new(Ends::Open);
        outline.add([[0.0, 0.0], [0.3, 0.2], [0.6, 0.4], [2.0, 0.0], [2.1, 0.0]].into_iter());
        let ends: Vec<_> = outline.finish().unwrap().points().iter().map(|at| [at.x, at.y]).collect();
        assert_eq!(ends, [[0.0, 0.0], [2.0, 0.0], [2.1, 0.0]], "the end of a line always counts");
    }
}

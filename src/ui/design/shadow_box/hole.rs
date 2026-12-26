use super::look::Look;
use crate::ui::design::floating_card::x_of_the_line;
use crate::ui::design::numbers_in_pixels::{CONSTANTS, Samples};
use crate::ui::shader::{Parameters, Source};
use rune::{El, ImageFilter, Pixels, el};

static HOLE: Source = Source::new(
    concat!(
        include_str!("../numbers_in_pixels.wgsl"),
        include_str!("../edge_in_samples.wgsl"),
        include_str!("hole.wgsl")
    ),
    &[("SAMPLES", SAMPLES as f32), CONSTANTS[0], CONSTANTS[1], CONSTANTS[2]],
);

const SAMPLES: usize = 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub width: f32,
    pub tall: f32,
    pub front: Vec<[f32; 2]>,
    pub likely: Vec<[f32; 2]>,
}

impl Hole {
    fn samples(&self) -> Samples {
        Samples { count: SAMPLES, tall: self.tall }
    }

    fn sampled(&self, edge: &[[f32; 2]]) -> Vec<u8> {
        let ([first, x], [last, foot]) = (edge[0], edge[edge.len() - 1]);
        self.samples().numbers(|y| {
            if y < first {
                x + (self.width + 12.0 - x) * turned_to_the_right(1.0 - y / first)
            } else if y >= last {
                foot + self.runs_out(edge, y - last)
            } else {
                x_of_the_line(edge, y)
            }
        })
    }

    fn runs_out(&self, edge: &[[f32; 2]], further: f32) -> f32 {
        const UNTIL_IT_FALLS_STRAIGHT: f32 = 44.0;
        let ([y0, x0], [y1, x1]) = (edge[edge.len().saturating_sub(2)], edge[edge.len() - 1]);
        let rest = 1.0 - (further / UNTIL_IT_FALLS_STRAIGHT).min(1.0);
        (x1 - x0) / (y1 - y0).max(0.001) * UNTIL_IT_FALLS_STRAIGHT / 2.0 * (1.0 - rest * rest)
    }

    pub fn pixels(&self) -> Pixels {
        Pixels::from_rgba(SAMPLES as u32, 2, [self.sampled(&self.front), self.sampled(&self.likely)].concat())
    }

    pub fn view(&self, look: &Look, pixels: &Pixels) -> El {
        let colours = &look.colours;
        let shader = Parameters::default()
            .with("BETWEEN", &[self.samples().between()])
            .with("WIDTH", &[self.width])
            .with("TALL", &[self.tall])
            .with("FOOT", &[self.front[self.front.len() - 1][1] + self.runs_out(&self.front, self.tall)])
            .with("LIKELY", &colours.likely.0)
            .with("BOX", &colours.box_behind.0)
            .with("EDGE", &colours.edge.0)
            .with("DARK", &colours.dark.0)
            .with("SHADOW", &[if colours.is_dark { 1.35 } else { 1.0 }])
            .of(&HOLE)
            .texture(pixels);
        el().size(self.width, self.tall).image_filter(ImageFilter::Nearest).shader(shader)
    }
}

fn turned_to_the_right(up: f32) -> f32 {
    1.0 - (1.0 - up.powf(2.6)).max(0.0).powf(0.55)
}

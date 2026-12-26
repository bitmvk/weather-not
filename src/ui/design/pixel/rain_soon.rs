use super::dots::{Dots, Fill};
use super::lettering::print;
use super::look::{Look, SIDE};
use crate::report::NextTwoHours;
use crate::ui::app::State;
use rune::{El, col, el, row};

pub fn rain_soon(s: &State, look: Look, soon: &NextTwoHours) -> El {
    const TALL: i32 = 24;
    const LEAST_TO_FILL_THE_HEIGHT: f32 = 2.0;
    let quiet = look.colors.quiet();
    let rates = &soon.millimetres_per_hour_by_quarter;
    let most = rates.iter().copied().fold(LEAST_TO_FILL_THE_HEIGHT, f32::max);
    let wide = (look.between_the_sides() / look.raster.dot).floor();
    let step = wide / rates.len() as f32;
    let mut dots = Dots::see_through(wide as usize, TALL as usize);
    for (i, rate) in rates.iter().enumerate() {
        let tall = (rate / most * TALL as f32).round().max(1.0) as i32;
        let left = (i as f32 * step).round() as i32;
        dots.block([left, TALL - tall], [step as i32 - 2, tall], quiet, Fill::dotted_if(*rate > 0.0));
    }
    let times = ["Now", "30 min", "1 hour", "90 min"]
        .map(|time| el().grow(1.0).flex_basis(0.0).child(print(time, 12.5, 400.0, quiet)));
    col()
        .w_full()
        .px(SIDE)
        .gap(4.0)
        .child(dots.keep_in(&s.pixel.album, "rain soon", look.raster))
        .child(row().w_full().children(times))
}

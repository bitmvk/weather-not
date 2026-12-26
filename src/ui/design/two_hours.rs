use super::hours_on_a_page::Print;
use crate::report::NextTwoHours;
use crate::ui::palette::Rgb;
use crate::units::ZeroToOne;
use rune::{El, el, row};

pub fn bars_by_quarter(soon: &NextTwoHours, tallest: f32, bar: impl Fn(usize, ZeroToOne) -> El) -> El {
    let most = soon.rate_that_fills_the_height();
    let bars = soon.millimetres_per_hour_by_quarter.iter().enumerate();
    let bars = bars.map(|(quarter, &amount)| row().grow(1.0).flex_basis(0.0).child(bar(quarter, amount / most)));
    row().w_full().h(tallest).items_end().children(bars)
}

pub fn names_of_the_half_hours(soon: &NextTwoHours, width: f32, print: Print, ink: Rgb) -> El {
    const LEAST_BETWEEN: f32 = 8.0;
    const QUARTERS: f32 = 2.0;
    let half_an_hour = width * QUARTERS / soon.millimetres_per_hour_by_quarter.len() as f32;
    let widest = print.widest(NextTwoHours::HALF_HOURS.map(str::to_owned));
    let every = if widest + LEAST_BETWEEN > half_an_hour { 2 } else { 1 };
    let names = NextTwoHours::HALF_HOURS.into_iter().enumerate().step_by(every);
    let names = names.map(|(i, name)| print.say(name, ink).absolute(i as f32 * half_an_hour, 0.0));
    el().w_full().h(print.height()).children(names)
}

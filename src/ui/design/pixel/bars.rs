use super::HeldHour;
use super::dots::{Dots, Fill};
use super::lettering::print;
use super::look::{Look, SIDE};
use super::sprite::{self, Sprite};
use crate::report::{NextTwoHours, Report};
use crate::ui::app::State;
use crate::units::UnixSeconds;
use rune::{Drag, El, Haptic, Phase, Tx, col, el, row};
use std::rc::Rc;

pub const HEIGHT_OF_THE_BARS_AND_THEIR_NAMES: f32 = 128.0;
const TALL_IN_DOTS: i32 = 32;

pub fn bars_of_the_hours(s: &State, look: Look, report: &Report, shown: usize) -> El {
    const TOP_OF_THE_SHOWN_NAME: f32 = 14.0;
    const TOP_OF_THE_BARS: f32 = 28.0;
    const HOURS_FROM_NAME_TO_NAME: usize = 6;
    let (colors, hours, wide) = (look.colors, &report.ahead, look.between_the_sides());
    let dots = painted(look, report, shown);
    let step = dots.wide as f32 / hours.len() as f32 * look.raster.dot;
    let bars = s.pixel.album.draw("bars", dots, look.raster);
    let name_under = |i: usize, size, weight, ink| {
        let name = print(report.name_of(&hours[i]), size, weight, ink);
        in_the_middle_unless_near_an_end((i as f32 + 0.5) * step, wide, name)
    };
    let shown_name = name_under(shown, 14.0, 700.0, colors.ink());
    let names = (0..hours.len()).step_by(HOURS_FROM_NAME_TO_NAME).map(|i| name_under(i, 12.5, 400.0, colors.quiet()));
    let times: Rc<[UnixSeconds]> = hours.iter().map(|hour| hour.time).collect();
    let below_the_bars = TOP_OF_THE_BARS + 4.0 + TALL_IN_DOTS as f32 * look.raster.dot;
    el().w_full()
        .h(HEIGHT_OF_THE_BARS_AND_THEIR_NAMES)
        .px(SIDE)
        .label("The next 24 hours. Drag along them to see one.")
        .claims_drag_axis(true)
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| s.look_at_an_hour(&times, drag, tx))
        .child(el().absolute(SIDE, TOP_OF_THE_SHOWN_NAME).size(wide, 18.0).child(shown_name))
        .child(bars.absolute(SIDE, TOP_OF_THE_BARS))
        .child(el().absolute(SIDE, below_the_bars).size(wide, 18.0).children(names))
}

fn painted(look: Look, report: &Report, shown: usize) -> Dots {
    const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: f32 = 4.0;
    const WIDTH_OF_THE_PICTURE: i32 = sprite::SIZE + 2;
    let (colors, hours) = (look.colors, &report.ahead);
    let wide = (look.between_the_sides() / look.raster.dot).floor();
    let step = wide / hours.len() as f32;
    let degrees = (report.high - report.low).max(LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
    let mut dots = Dots::see_through(wide as usize, TALL_IN_DOTS as usize);

    let left_of_the_picture = ((shown as f32 + 0.5) * step - WIDTH_OF_THE_PICTURE as f32 / 2.0).round() as i32;
    let picture_from = left_of_the_picture.clamp(0, (wide as i32 - WIDTH_OF_THE_PICTURE).max(0));
    let picture_to = picture_from + WIDTH_OF_THE_PICTURE;
    for (i, hour) in hours.iter().enumerate() {
        let tall = (5.0 + (hour.temp - report.low) / degrees * 20.0).round() as i32;
        let left = (i as f32 * step + 1.0).round() as i32;
        let thick = (step - 2.0).max(2.0) as i32;
        let is_behind_the_picture = left + thick > picture_from && left < picture_to;
        if !is_behind_the_picture {
            let color = if i < shown { colors.quiet() } else { colors.deep() };
            dots.block([left, TALL_IN_DOTS - tall], [thick, tall], color, Fill::dotted_if(hour.is_wet()));
        }
    }
    let sky = if shown == 0 { report.now.sky } else { hours[shown].sky };
    let top_of_the_picture = TALL_IN_DOTS - sprite::SIZE - 4;
    for [x, y] in Sprite::of(sky, report.is_dark(&hours[shown])).dots() {
        dots.set(picture_from + 1 + x, top_of_the_picture + y, colors.ink());
    }
    dots
}

fn in_the_middle_unless_near_an_end(middle: f32, room: f32, name: El) -> El {
    const WIDTH: f32 = 80.0;
    let half = WIDTH / 2.0;
    let name = row().absolute((middle - half).clamp(0.0, (room - WIDTH).max(0.0)), 0.0).w(WIDTH).child(name);
    if middle < half {
        name
    } else if middle > room - half {
        name.justify_end()
    } else {
        name.justify_center()
    }
}

impl State {
    fn look_at_an_hour(&mut self, hours: &[UnixSeconds], drag: &Drag, tx: &mut Tx) {
        let along = (drag.x - SIDE) / (drag.w - 2.0 * SIDE) * hours.len() as f32;
        let before = self.pixel.held;
        let unchanged_as_it_may_be_about_to_scroll = before;
        let held = match drag.phase {
            Phase::Down => unchanged_as_it_may_be_about_to_scroll,
            Phase::Move => Some(HeldHour {
                time: hours[(along.max(0.0) as usize).min(hours.len() - 1)],
                writing_as_the_finger_came: before.map_or(self.desk.writing, |held| held.writing_as_the_finger_came),
            }),
            Phase::Up => None,
        };
        if held == before {
            tx.live_only();
            return;
        }
        self.pixel.held = held;
        if held.is_some() {
            tx.haptic(Haptic::Selection);
        }
    }
}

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
        .child(s.pixel.album.draw("rain soon", dots, look.raster))
        .child(row().w_full().children(times))
}

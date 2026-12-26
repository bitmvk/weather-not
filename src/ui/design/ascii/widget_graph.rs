use super::block::count;
use super::paper::Inks;
use super::scene::print_field;
use super::widget::{Area, Slip};
use crate::report::{greatest_chance_in, name_of_what_falls};
use crate::ui::design::chart::curve_without_overshoot;
use crate::ui::face::Face;
use crate::units::Celsius;
use rune::El;

pub fn graph(face: &Face, mut slip: Slip) -> El {
    const HOURS_ON_A_NARROW_ONE: usize = 13;
    const MOST_TAPS: usize = 6;
    const LEAST_FOR_A_FINGER: f32 = 48.0;
    slip.alarm_above_the_chart(face);
    let ahead = &face.report.ahead;
    let hours = if face.is_wide() { &ahead[..] } else { &ahead[..ahead.len().min(HOURS_ON_A_NARROW_ONE)] };
    let temps = face.temperatures_of_the_next(hours.len());
    let area = slip.free;
    let paper = slip.block.paper;
    let Inks { black, blue, .. } = paper.inks;
    let units = face.report.units;

    let facts = [
        (format!("High {}", units.temp(temps.most)), black),
        (format!("Low {}", units.temp(temps.least)), black),
        (greatest_chance_in(hours).map_or(String::new(), |rain| format!("{} {rain}", name_of_what_falls(hours))), blue),
    ];
    let mut column = area.columns[0];
    for (words, ink) in facts {
        if column + count(&words) <= area.columns[1] {
            slip.block.say([column, area.rows[0]], &words, ink);
            column += count(&words) + 2;
        }
    }

    let names = area.rows[1].saturating_sub(1);
    let plot = Area { rows: [(area.rows[0] + 1).min(names), names], ..area };
    let columns_of_an_hour = area.wide() as f32 / hours.len() as f32;
    let left_of = |hour: usize| area.columns[0] + (hour as f32 * columns_of_an_hour).round() as usize;
    if plot.tall() > 0 && plot.wide() > 0 {
        let points: Vec<_> = hours.iter().enumerate().map(|(i, hour)| [i as f32 + 0.5, hour.temp]).collect();
        const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: Celsius = 4.0;
        let degrees = temps.length().max(LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
        let field = print_field([plot.wide(), plot.tall()].map(|v| v * paper.finer()), |[across, down]| {
            const LINE_FROM_THE_TOP: f32 = 0.12;
            const LINE_OVER_THE_FOOT: f32 = 0.35;
            const HALF_OF_THE_LINE: f32 = 4.5;
            let along = across * hours.len() as f32 / (plot.wide() * paper.finer() * super::signs::ACROSS) as f32;
            let tall = (plot.tall() * paper.finer() * super::signs::DOWN) as f32;
            let hour = &hours[(along as usize).min(hours.len() - 1)];
            let warmth = (curve_without_overshoot(&points, along) - temps.least) / degrees;
            let line = tall * (1.0 - LINE_OVER_THE_FOOT - warmth * (1.0 - LINE_FROM_THE_TOP - LINE_OVER_THE_FOOT));
            let wet = tall * LINE_OVER_THE_FOOT * hour.wetness();
            match down {
                y if (y - line).abs() < HALF_OF_THE_LINE => (1.0, paper.inks.red),
                y if y > tall - wet => (0.75, blue),
                y if y > line && face.report.is_dark(hour) => (0.30, paper.inks.quiet),
                y if y > line => (0.12, paper.inks.orange),
                _ => (0.0, black),
            }
        });
        slip.print_behind(field, "plot", [plot.columns[0], plot.rows[0]]);
    }
    let apart = ((count("00:00 ") as f32 / columns_of_an_hour / 3.0).ceil() as usize * 3).max(3);
    for (i, hour) in hours.iter().enumerate().step_by(apart) {
        let name = face.report.name_of(hour);
        if left_of(i) + count(&name) <= area.columns[1] {
            slip.block.say([left_of(i), names], name, black);
        }
    }

    let [left, right] = area.columns.map(|column| paper.x(column));
    let step = (right - left) / hours.len() as f32;
    let most = (((right - left) / LEAST_FOR_A_FINGER) as usize).clamp(1, MOST_TAPS);
    let area_of = |hours: std::ops::Range<usize>| {
        slip.zone([hours.start, hours.end].map(|i| left + step * i as f32), plot.rows[0])
    };
    let taps = face.taps_on_equal_parts(hours, most, area_of);
    slip.add_zones(taps);
    slip.on_a_page_that_opens_the_app(face)
}

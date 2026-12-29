use super::BLUE;
use super::inks::Inks;
use super::picture::heat;
use super::widget::{ALARM, HEAD, PLAIN, alarm, banner_with_the_temperature, ground};
use crate::report::{greatest_chance_in, name_of_what_falls};
use crate::ui::design::chart::LEAST_DEGREES_IN_A_GRAPH;
use crate::ui::face::{Face, SPACE_AT_THE_SIDES as SIDE};
use crate::ui::palette::Rgb;
use crate::units::Extent;
use crate::weather::Hour;
use rune::{El, Shape, canvas, el, row};

const ROW: f32 = 17.0;
const BLOCK: f32 = 5.0;
const HOURS_ON_A_NARROW_ONE: usize = 13;

pub fn graph(face: &Face) -> El {
    let [width, height] = face.size;
    let ahead = &face.report.ahead;
    let hours = if face.is_wide() { &ahead[..] } else { &ahead[..ahead.len().min(HOURS_ON_A_NARROW_ONE)] };
    let temps = face.temperatures_of_the_next(hours.len());
    let (over_the_facts, below) = warning(face);
    let top = below + ROW + 9.0;
    let step = (width - 2.0 * SIDE) / hours.len() as f32;
    let inks = Inks::of_a_widget(face.widget);
    let piles = Piles { face, inks, hours, temps, step, height: height - top - ROW - 6.0 };
    let area_of = |hours: std::ops::Range<usize>| {
        let wide = hours.len() as f32 * step;
        el().absolute(SIDE + hours.start as f32 * step, top).size(wide, height - top)
    };
    face.sheet_that_opens_the_app(|| ground(inks))
        .child(banner_with_the_temperature(face))
        .children(over_the_facts)
        .child(facts(face, hours, temps).absolute(SIDE, below + 5.0))
        .child(piles.draw().absolute(SIDE, top))
        .children(names_of_the_hours(face, hours, step))
        .children(face.taps_on_three_hours_each(hours, area_of))
}

fn warning(face: &Face) -> (Option<El>, f32) {
    match face.warning() {
        Some(title) => (Some(alarm(face, title, [face.size[0], ALARM]).absolute(0.0, HEAD)), HEAD + ALARM),
        None => (None, HEAD),
    }
}

fn facts(face: &Face, hours: &[Hour], temps: Extent) -> El {
    let (width, units) = (face.size[0], face.report.units);
    let Inks { words, yellow, cyan, green, .. } = Inks::of_a_widget(face.widget);
    let fact = |name: &str, value: String, ink: Rgb| {
        let name = (width >= 300.0).then(|| PLAIN.say(name, green));
        row().gap(PLAIN.letter).children(name).child(PLAIN.say(value, ink))
    };
    let what_falls = name_of_what_falls(hours);
    let rain = greatest_chance_in(hours).filter(|_| width >= 130.0);
    row()
        .size(width - 2.0 * SIDE, ROW)
        .gap(2.0 * PLAIN.letter)
        .child(fact("High", units.temp(temps.most), yellow))
        .child(fact("Low", units.temp(temps.least), words))
        .children(rain.map(|rain| fact(what_falls, rain, cyan)))
}

fn names_of_the_hours(face: &Face, hours: &[Hour], step: f32) -> Vec<El> {
    const HOURS_APART: usize = 6;
    let Inks { yellow, .. } = Inks::of_a_widget(face.widget);
    let [width, height] = face.size;
    let name = |(i, hour): (usize, &Hour)| {
        let name = face.report.name_of(hour);
        let left = SIDE + i as f32 * step;
        let fits = left + PLAIN.x(name.chars().count() as f32) <= width - 6.0;
        fits.then(|| PLAIN.say(name, yellow).absolute(left, height - ROW - 3.0))
    };
    hours.iter().enumerate().step_by(HOURS_APART).filter_map(name).collect()
}

struct Piles<'a> {
    face: &'a Face<'a>,
    inks: Inks,
    hours: &'a [Hour],
    temps: Extent,
    step: f32,
    height: f32,
}

impl Piles<'_> {
    fn draw(&self) -> El {
        let mut shape = Shape::new();
        for (i, hour) in self.hours.iter().enumerate() {
            let left = i as f32 * self.step;
            if !self.face.report.is_dark(hour) {
                let line_of_daylight = [left, self.height + 1.0, self.step, 2.5];
                shape = shape.rounded_rect(line_of_daylight, 0.0, self.inks.yellow.into());
            }
            for (k, color) in self.blocks_from_the_ground_up(hour).into_iter().enumerate() {
                let block = [left, self.height - (k + 1) as f32 * BLOCK, self.step - 2.0, BLOCK - 1.2];
                shape = shape.rounded_rect(block, 0.0, color.into());
            }
        }
        canvas(shape).size(self.face.size[0] - 2.0 * SIDE, self.height + 4.0)
    }

    fn blocks_from_the_ground_up(&self, hour: &Hour) -> Vec<Rgb> {
        let coldest = self.temps.least;
        let most = (self.height / BLOCK).max(2.0);
        let under_the_coldest = most * 0.3;
        let span = self.temps.length().max(LEAST_DEGREES_IN_A_GRAPH);
        let degrees = span / (most * 0.7);
        let count = (under_the_coldest + (hour.temp - coldest) / degrees).round() as usize;
        let wet = (hour.wetness() * most * 0.28).ceil() as usize;
        let warmth_of = |k: usize| heat(coldest + (k as f32 + 0.5 - under_the_coldest) * degrees, self.inks);
        (0..count).map(|k| if k < wet { BLUE } else { warmth_of(k) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::inks::ON_WHITE;
    use super::*;
    use crate::ui::widget::sample;
    use crate::widget_choice::Choice;

    #[test]
    fn warmth_is_darker_on_a_light_wallpaper_and_rain_stays_blue() {
        let blocks_on = |on_light: bool| {
            let see_through = Choice { see_through: true, ..Choice::default() };
            let mut widget = sample("rain", "teletext", see_through).unwrap();
            widget.phone.has_a_light_wallpaper = on_light;
            let face = Face::once_there_is_a_forecast(&widget, [360.0, 215.0]).unwrap();
            let hours = &face.report.ahead;
            let piles = Piles {
                face: &face,
                inks: Inks::of_a_widget(&widget),
                hours,
                temps: face.temperatures_of_the_next(hours.len()),
                step: 14.0,
                height: 100.0,
            };
            hours.iter().flat_map(|hour| piles.blocks_from_the_ground_up(hour)).collect::<Vec<Rgb>>()
        };
        let (on_dark, on_light) = (blocks_on(false), blocks_on(true));
        assert!(on_dark.contains(&BLUE));
        assert!(on_dark.iter().zip(&on_light).all(|(dark, light)| match *dark {
            BLUE => *light == BLUE,
            warmth => light.contrast(ON_WHITE.page) > warmth.contrast(ON_WHITE.page),
        }));
    }
}

use super::picture::heat;
use super::widget::{
    ALARM, HEAD, HEIGHT_OF_A_PLAIN_ROW, PLAIN, alarm, banner_with_the_temperature, ground, ink, plain_rows,
    wrapped_to_the_width,
};
use super::{BLUE, CYAN, GREEN, WHITE, YELLOW};
use crate::ui::face::{Face, SPACE_AT_THE_SIDES as SIDE, on_tap};
use crate::ui::palette::Rgb;
use crate::ui::widget::Tap;
use crate::units::{Celsius, chance_worth_saying};
use crate::weather::Hour;
use rune::{El, Shape, canvas, col, el, row};

const ROW: f32 = 17.0;
const BLOCK: f32 = 5.0;
const HOURS_ON_A_NARROW_ONE: usize = 13;
const LEAST_HEIGHT_FOR_A_COMMENT: f32 = 215.0;

pub fn graph(face: &Face) -> El {
    let [width, height] = face.size;
    let ahead = &face.report.ahead;
    let hours = if face.is_wide() { &ahead[..] } else { &ahead[..ahead.len().min(HOURS_ON_A_NARROW_ONE)] };
    let extremes = Extremes::of(face, hours.len());
    let (over_the_facts, below) = warning_or_comment(face);
    let top = below + ROW + 9.0;
    let step = (width - 2.0 * SIDE) / hours.len() as f32;
    let piles = Piles { face, hours, extremes: &extremes, step, height: height - top - ROW - 6.0 };
    let area_of = |hours: std::ops::Range<usize>| {
        let wide = hours.len() as f32 * step;
        el().absolute(SIDE + hours.start as f32 * step, top).size(wide, height - top)
    };
    face.sheet_that_opens_the_app(ground)
        .child(banner_with_the_temperature(face))
        .children(over_the_facts)
        .child(facts(face, hours, &extremes).absolute(SIDE, below + 5.0))
        .child(piles.draw().absolute(SIDE, top))
        .children(names_of_the_hours(face, hours, step))
        .children(face.taps_on_three_hours_each(hours, area_of))
}

struct Extremes {
    coldest: Celsius,
    warmest: Celsius,
}

impl Extremes {
    fn of(face: &Face, count: usize) -> Extremes {
        let (report, now) = (&face.report, face.report.now.temp);
        let forecast = &report.forecast.next_24_hours(report.time)[..count];
        let temps = || forecast.iter().map(|hour| hour.temp);
        Extremes { coldest: temps().fold(now, f32::min), warmest: temps().fold(now, f32::max) }
    }
}

fn warning_or_comment(face: &Face) -> (Option<El>, f32) {
    let [width, height] = face.size;
    if let Some(title) = face.warning() {
        return (Some(alarm(title, [width, ALARM]).absolute(0.0, HEAD)), HEAD + ALARM);
    }
    if !face.is_wide() || height < LEAST_HEIGHT_FOR_A_COMMENT {
        return (None, HEAD);
    }
    let comment = &face.widget.desk.script.hours;
    let rows = wrapped_to_the_width(face, comment);
    let tall = rows.len() as f32 * HEIGHT_OF_A_PLAIN_ROW + 6.0;
    let words = col().absolute(SIDE, HEAD + 6.0).size(width - 2.0 * SIDE, tall).children(plain_rows(face, rows));
    (Some(on_tap(words, Tap::Open, comment.clone())), HEAD + tall)
}

fn facts(face: &Face, hours: &[Hour], extremes: &Extremes) -> El {
    let (width, units) = (face.size[0], face.report.units);
    let color = |color| ink(face.widget, color);
    let fact = |name: &str, value: String, ink: Rgb| {
        let name = (width >= 300.0).then(|| PLAIN.say(name, color(GREEN)));
        row().gap(PLAIN.letter).children(name).child(PLAIN.say(value, color(ink)))
    };
    let wettest = hours.iter().filter_map(|hour| hour.chance).fold(0.0, f32::max);
    let what_falls = if hours.iter().any(Hour::is_snowy) { "Snow" } else { "Rain" };
    let rain = chance_worth_saying(Some(wettest)).filter(|_| width >= 130.0);
    row()
        .size(width - 2.0 * SIDE, ROW)
        .gap(2.0 * PLAIN.letter)
        .child(fact("High", units.temp(extremes.warmest), YELLOW))
        .child(fact("Low", units.temp(extremes.coldest), WHITE))
        .children(rain.map(|rain| fact(what_falls, rain, CYAN)))
}

fn names_of_the_hours(face: &Face, hours: &[Hour], step: f32) -> Vec<El> {
    const HOURS_APART: usize = 6;
    let [width, height] = face.size;
    let name = |(i, hour): (usize, &Hour)| {
        let name = face.report.name_of(hour);
        let left = SIDE + i as f32 * step;
        let fits = left + PLAIN.x(name.chars().count() as f32) <= width - 6.0;
        fits.then(|| PLAIN.say(name, ink(face.widget, YELLOW)).absolute(left, height - ROW - 3.0))
    };
    hours.iter().enumerate().step_by(HOURS_APART).filter_map(name).collect()
}

struct Piles<'a> {
    face: &'a Face<'a>,
    hours: &'a [Hour],
    extremes: &'a Extremes,
    step: f32,
    height: f32,
}

impl Piles<'_> {
    const PART_UNDER_THE_COLDEST: f32 = 0.3;
    const PART_FOR_THE_DEGREES: f32 = 0.7;
    const PART_FOR_THE_HEAVIEST_RAIN: f32 = 0.28;
    const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: Celsius = 4.0;

    fn draw(&self) -> El {
        let mut shape = Shape::new();
        for (i, hour) in self.hours.iter().enumerate() {
            let left = i as f32 * self.step;
            if !self.face.report.is_dark(hour) {
                let line_of_daylight = [left, self.height + 1.0, self.step, 2.5];
                shape = shape.rounded_rect(line_of_daylight, 0.0, self.ink(YELLOW).into());
            }
            for (k, color) in self.blocks_from_the_ground_up(hour).into_iter().enumerate() {
                let block = [left, self.height - (k + 1) as f32 * BLOCK, self.step - 2.0, BLOCK - 1.2];
                shape = shape.rounded_rect(block, 0.0, color.into());
            }
        }
        canvas(shape).size(self.face.size[0] - 2.0 * SIDE, self.height + 4.0)
    }

    fn ink(&self, color: Rgb) -> Rgb {
        ink(self.face.widget, color)
    }

    fn blocks_from_the_ground_up(&self, hour: &Hour) -> Vec<Rgb> {
        let Extremes { coldest, warmest } = *self.extremes;
        let most = (self.height / BLOCK).max(2.0);
        let under_the_coldest = most * Self::PART_UNDER_THE_COLDEST;
        let span = (warmest - coldest).max(Self::LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
        let degrees = span / (most * Self::PART_FOR_THE_DEGREES);
        let count = (under_the_coldest + (hour.temp - coldest) / degrees).round() as usize;
        let wet = (hour.wetness() * most * Self::PART_FOR_THE_HEAVIEST_RAIN).ceil() as usize;
        let warmth_of = |k: usize| heat(coldest + (k as f32 + 0.5 - under_the_coldest) * degrees);
        (0..count).map(|k| self.ink(if k < wet { BLUE } else { warmth_of(k) })).collect()
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::ui::widget::{Widget, sample};
    use crate::widget_choice::Choice;

    #[test]
    fn rain_and_warmth_are_darker_on_a_light_wallpaper() {
        let blocks_on = |on_light: bool| {
            let see_through = Choice { see_through: true, ..Choice::default() };
            let widget = Widget { on_light, ..sample("rain", "teletext", see_through).unwrap() };
            let face = Face::once_there_is_a_forecast(&widget, [360.0, 215.0]).unwrap();
            let hours = &face.report.ahead;
            let piles =
                Piles { face: &face, hours, extremes: &Extremes::of(&face, hours.len()), step: 14.0, height: 100.0 };
            hours.iter().flat_map(|hour| piles.blocks_from_the_ground_up(hour)).collect::<Vec<Rgb>>()
        };
        let (on_dark, on_light) = (blocks_on(false), blocks_on(true));
        assert!(on_dark.contains(&BLUE));
        assert!(on_dark.iter().zip(&on_light).all(|(dark, light)| light.contrast(WHITE) > dark.contrast(WHITE)));
    }
}

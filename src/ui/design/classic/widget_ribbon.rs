use super::widget::{
    GAP_BESIDE_A_NAME, HEIGHT_OF_A_NAME, LEAST_WIDTH_OF_A_NAME, Surface, WARNING_SIZE, facts_under,
    name_of_a_chosen_place, print_a_fact, print_width, rain_rising_from_the_bottom, warning_or_comment,
    width_of_a_fact,
};
use crate::barry::Scene;
use crate::interpolation::{lerp, smoothstep};
use crate::ui::design::chart::{
    curve_without_overshoot, line_coloured_by_heat, steps_across, two_triangles, values_under_a_label,
};
use crate::ui::face::{Face, Part, SPACE_AT_THE_SIDES as EDGE, on_tap, temperatures_of};
use crate::ui::palette::Rgb;
use crate::ui::parts::{print, sky_icon};
use crate::ui::sky::{self, Look};
use crate::units::{Celsius, Extent};
use crate::weather::{Day, Hour};
use rune::{El, Shape, canvas, el, row};

const LEAST_WIDTH_OF_A_COLUMN: f32 = 44.0;
const HEIGHT_WITH_ROOM_FOR_A_COMMENT: f32 = 215.0;

pub fn week(face: &Face) -> El {
    let report = &face.report;
    let light = |day: &Day| {
        let noon = report.place.sun_at(day.noon());
        Look::of_day(report.place, report.forecast, day).mood.light_and_ground_under_the_hours(noon)
    };
    ribbon(face, face.week(), LEAST_WIDTH_OF_A_COLUMN, report.days.iter().map(light).collect(), report.about_week())
}

pub fn hours(face: &Face) -> El {
    let report = &face.report;
    let light = |hour: &Hour| {
        let sun = report.place.sun_at(hour.middle());
        let scene = Scene::most_noteworthy(hour, std::slice::from_ref(hour), sun.is_dark());
        Look::of(hour, scene, sun).mood.light_and_ground_under_the_hours(sun)
    };
    let as_forecast = report.forecast.next_24_hours(report.time);
    let least_width = face.width_of_an_hour_with_the_chosen_fact(LEAST_WIDTH_OF_A_COLUMN, width_of_a_fact);
    ribbon(face, face.hours(), least_width, as_forecast.iter().map(light).collect(), report.about_hours())
}

struct Ribbon<'a> {
    face: &'a Face<'a>,
    parts: Vec<Part>,
    ink: Rgb,
    column: f32,
    head: f32,
    top: f32,
    bottom: f32,
    warmest: Celsius,
    coldest: Celsius,
    has_lows: bool,
    has_skies: bool,
    may_rain: bool,
    facts: Option<Vec<String>>,
}

fn ribbon(face: &Face, mut parts: Vec<Part>, least_width: f32, mut lights: Vec<[Rgb; 2]>, comment: Option<&str>) -> El {
    let [width, height] = face.size;
    let that_fit = ((width / least_width) as usize).max(2);
    parts.truncate(that_fit);
    lights.truncate(that_fit);
    let count = parts.len();
    let skies_that_melt_into_each_other = || {
        let color_at = |part: f32| {
            let at = (part * count as f32 - 0.5).clamp(0.0, (count - 1) as f32);
            let (i, part) = (at.floor() as usize, smoothstep(at.fract()));
            let next = lights[(i + 1).min(count - 1)];
            [0, 1].map(|k| lights[i][k].mix(next[k], part))
        };
        sky::ground_running_right(color_at).absolute(0.0, 0.0).size(width, height)
    };
    let (title_and_name, head) = title_and_name(face, comment);
    let ribbon = Ribbon::new(face, parts, head);
    let (highs, lows) = (ribbon.line(|part| part.high), ribbon.line(|part| part.low.unwrap_or(ribbon.coldest)));
    face.sheet_that_opens_the_app(skies_that_melt_into_each_other)
        .child(canvas(ribbon.shape(&lows, &highs)).absolute(0.0, 0.0).size(width, height))
        .children(title_and_name)
        .children(ribbon.columns(&lows, &highs))
}

fn title_and_name(face: &Face, comment: Option<&str>) -> (Vec<El>, f32) {
    let (most, ink) = (face.size[0] - 2.0 * EDGE, face.ink_on_a_chart());
    let is_roomy = face.size[1] >= HEIGHT_WITH_ROOM_FOR_A_COMMENT;
    let beside_a_warning = |title| most - print_width(title, WARNING_SIZE, 700.0) - GAP_BESIDE_A_NAME;
    let room = face.warning().filter(|_| !is_roomy).map_or(most, beside_a_warning);
    let name = name_of_a_chosen_place(face.widget, room.max(LEAST_WIDTH_OF_A_NAME), ink);
    let under_the_name = if name.is_some() { HEIGHT_OF_A_NAME + 3.0 } else { 0.0 };
    let comment = comment.filter(|_| is_roomy && face.is_wide());
    let title = |at, room| warning_or_comment(face, comment, 0.92, at, room);
    let title = match &name {
        _ if is_roomy => title([EDGE, 12.0 + under_the_name], [most, 38.0]),
        Some(name) => {
            let beside = name.width + GAP_BESIDE_A_NAME;
            title([EDGE + beside, 10.0], [most - beside, HEIGHT_OF_A_NAME])
        }
        None => title([EDGE, 10.0], [most, HEIGHT_OF_A_NAME]),
    };
    let head = match title {
        Some(_) if is_roomy => under_the_name + 48.0,
        Some(_) => HEIGHT_OF_A_NAME + 3.0,
        None => under_the_name,
    };
    let name = name.map(|name| name.view.absolute(EDGE, 10.0));
    (title.into_iter().chain(name).collect(), head)
}

impl<'a> Ribbon<'a> {
    fn new(face: &'a Face<'a>, parts: Vec<Part>, head: f32) -> Ribbon<'a> {
        let [width, height] = face.size;
        let may_rain = !face.is_low() && parts.iter().any(|part| part.chance_worth_saying().is_some());
        let has_lows = parts.iter().any(|part| part.low.is_some());
        let has_skies = !face.is_low() || (!has_lows && head == 0.0);
        let facts = if face.is_low() { None } else { facts_under(&parts, width / parts.len() as f32) };
        let room_for_facts = if facts.is_some() { 28.0 } else { 8.0 };
        let room_for_lows = if has_lows { 20.0 } else { 0.0 };
        let Extent { least: coldest, most: warmest } = temperatures_of(&parts);
        let something_to_see_under_the_coldest_hour = ((warmest - coldest) * 0.5).max(2.0);
        Ribbon {
            face,
            ink: face.ink_on_a_chart(),
            column: width / parts.len() as f32,
            head,
            top: head + if has_skies { 74.0 } else { 46.0 },
            bottom: height - room_for_facts - room_for_lows,
            warmest,
            coldest: if has_lows { coldest } else { coldest - something_to_see_under_the_coldest_hour },
            has_lows,
            has_skies,
            may_rain,
            facts,
            parts,
        }
    }

    fn center(&self, i: usize) -> f32 {
        (i as f32 + 0.5) * self.column
    }

    fn y(&self, temp: Celsius) -> f32 {
        const LEAST_DEGREES: Celsius = 4.0;
        let from_the_bottom = (temp - self.coldest) / (self.warmest - self.coldest).max(LEAST_DEGREES);
        self.bottom - from_the_bottom * (self.bottom - self.top)
    }

    fn values(&self, value: impl Fn(&Part) -> f32) -> Vec<[f32; 2]> {
        self.parts.iter().enumerate().map(|(i, part)| [self.center(i), value(part)]).collect()
    }

    fn line(&self, value: impl Fn(&Part) -> Celsius) -> Vec<[f32; 2]> {
        let points = self.values(value);
        steps_across(self.face.size[0]).map(|x| [x, curve_without_overshoot(&points, x)]).collect()
    }

    fn shape(&self, lows: &[[f32; 2]], highs: &[[f32; 2]]) -> Shape {
        let mut rain = Shape::new();
        if self.may_rain {
            let deep = self.face.size[1] * 0.5;
            let chances = self.values(|part| part.chance.unwrap_or(0.0) * deep);
            let level = |x: f32| curve_without_overshoot(&chances, x);
            let surface = Surface::LeftOutWhereNumbersStandInTheWater;
            rain = rain_rising_from_the_bottom(self.face.size, self.ink, surface, level);
        }
        let edge_that_numbers_stand_on = if self.has_lows { lows } else { highs };
        let spot = |[x, temp]: [f32; 2]| [x, self.y(temp)];
        let shape = self.glow(rain, lows, highs);
        line_coloured_by_heat(shape, edge_that_numbers_stand_on, spot, 2.0, |temp| self.face.heat(temp))
    }

    fn glow(&self, shape: Shape, lows: &[[f32; 2]], highs: &[[f32; 2]]) -> Shape {
        const BANDS: usize = 36;
        const OPACITY_AT_THE_HIGH: f32 = 0.96;
        let opacity_at_the_low = if self.has_lows { 0.22 } else { 0.0 };
        let (mut mesh, mut colors) = (Vec::new(), Vec::new());
        for (low, high) in lows.windows(2).zip(highs.windows(2)) {
            for band in 0..BANDS {
                let spot = |side: usize, edge: usize| {
                    [low[side][0], self.y(lerp(low[side][1], high[side][1], edge as f32 / BANDS as f32))]
                };
                let across = |side: usize| [spot(side, band), spot(side, band + 1)];
                mesh.extend(two_triangles(across(0), across(1)));
                let share = (band as f32 + 0.5) / BANDS as f32;
                let color = self.face.heat(lerp(low[0][1], high[0][1], share));
                let color = color.alpha(lerp(opacity_at_the_low, OPACITY_AT_THE_HIGH, share));
                let one_for_each_triangle = [color, color];
                colors.extend(one_for_each_triangle);
            }
        }
        shape.triangles(mesh, colors)
    }

    fn columns(&self, lows: &[[f32; 2]], highs: &[[f32; 2]]) -> Vec<El> {
        let (ink, tall) = (self.ink, self.face.size[1] - self.head);
        let units = self.face.report.units;
        let at = |top: f32, child: El| row().absolute(0.0, top).w(self.column).justify_center().child(child);
        let column = |(i, part): (usize, &Part)| {
            let above = self.y(values_under_a_label(highs, self.center(i)).most) - self.head - 20.0;
            let below = self.y(values_under_a_label(lows, self.center(i)).least) - self.head + 3.0;
            let is_first = i == 0;
            let low = part.low.map(|low| at(below, print(units.temp(low), 13.5, 400.0, ink)));
            let sky = || at(30.0, sky_icon(part.sky, part.is_dark, 21.0, ink));
            let fact = self.facts.as_ref().map(|facts| at(tall - 23.0, print_a_fact(&facts[i], ink.into())));
            let column = el()
                .absolute(self.column * i as f32, self.head)
                .size(self.column, tall)
                .child(at(12.0, print(&part.name, 12.5, if is_first { 700.0 } else { 400.0 }, ink)))
                .child(at(above, print(units.temp(part.high), 15.0, 700.0, ink)))
                .children(low)
                .children(self.has_skies.then(sky))
                .children(fact);
            on_tap(column, part.tap, part.label.clone())
        };
        self.parts.iter().enumerate().map(column).collect()
    }
}

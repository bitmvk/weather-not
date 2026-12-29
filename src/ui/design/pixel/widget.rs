use super::colors::{Colors, Mode, Palette};
use super::dots::{Dots, Raster};
use super::lettering::{Letters, Setting, print, print_width};
use super::number::{Number, Turn};
use super::stage::{Cutout, View};
use super::widget_charts::{graph, hours, table, week};
use crate::barry::read_aloud;
use crate::report::{FactBesideTheTemperature, Headline};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::sight::{Sight, WeatherInSight};
use crate::ui::face::{
    Face, LEAST_WIDTH_OF_AN_HOUR, SPACE_AT_THE_SIDES as SIDE, WIDE_FROM, facts_as_wide_as, on_tap, sheet,
};
use crate::ui::palette::Rgb;
use crate::ui::widget::{Kind, Tap, Widget};
use rune::{El, col, el, row};

const NAME_OF_THE_PLACE: f32 = 28.0;
pub const ALARM: f32 = 34.0;

pub fn view(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    let raster = Raster::new(pixels_per_point);
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else {
        return without_a_forecast(widget, size, raster);
    };
    let brush = Brush::new(widget, &Sight::of_report(&face.report), raster);
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(&face, brush),
        Kind::Week if face.has_room_for_a_chart() => week(&face, brush),
        Kind::Hours if face.has_room_for_a_chart() && face.is_wide() => hours(&face, brush),
        Kind::Hours if face.has_room_for_a_chart() => table(&face, brush, face.hours()),
        Kind::Graph if face.has_room_for_a_chart() => graph(&face, brush),
        Kind::Barry => barry(&face, brush),
        Kind::Forecast | Kind::Week | Kind::Hours | Kind::Graph | Kind::Small => small(&face, brush),
    }
}

#[derive(Clone, Copy)]
pub enum Behind {
    TheLandscape,
    ThePage,
}

#[derive(Clone, Copy)]
pub struct Brush {
    pub mode: Mode,
    pub colors: Colors,
    landscape: Colors,
    pub ink: Rgb,
    pub quiet: Rgb,
    pub dim: Rgb,
    pub is_on_the_wallpaper: bool,
    pub raster: Raster,
}

impl Brush {
    fn new(widget: &Widget, sight: &Sight, raster: Raster) -> Brush {
        let is_on_the_wallpaper = widget.choice.see_through;
        let (mode, palette) = (Mode::of(widget.phone.appearance), Palette::under(sight));
        let landscape = palette.landscape;
        let colors = if is_on_the_wallpaper { landscape } else { palette.page(mode) };
        let Colors([ground, deep, middle, light]) = colors;
        let (ink, quiet, dim) = if widget.stands_on_a_light_wallpaper() {
            (ground, ground, deep)
        } else if is_on_the_wallpaper {
            (light, light, middle)
        } else {
            (light, middle, deep)
        };
        Brush { mode, colors, landscape, ink, quiet, dim, is_on_the_wallpaper, raster }
    }

    pub fn ground(self) -> El {
        el().absolute(0.0, 0.0).w_full().h_full().fill(self.colors.ground().into())
    }

    pub fn letters(self) -> Letters {
        Letters::Dots { pixels_per_point: self.raster.pixels_per_point }
    }

    pub fn name_of_a_chosen_place(self, widget: &Widget, width: f32, behind: Behind) -> Option<El> {
        const EDGE: [[f32; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
        let place = widget.place_to_name()?;
        let colors = match behind {
            Behind::TheLandscape => self.landscape,
            Behind::ThePage => self.colors,
        };
        let ink = if self.is_on_the_wallpaper { self.ink } else { colors.ink() };
        let mut name = print(&place.name, 14.0, 700.0, ink).grow(1.0).min_w(0.0).truncate().key("place");
        if !self.is_on_the_wallpaper {
            let ground = colors.ground().into();
            name = EDGE.into_iter().fold(name, |name, [x, y]| name.text_shadow(x, y, 0.0, ground));
        }
        Some(row().absolute(0.0, 0.0).size(width, NAME_OF_THE_PLACE).px(SIDE).items_center().child(name))
    }
}

pub fn height_of_the_name(widget: &Widget) -> f32 {
    if widget.place_to_name().is_some() { NAME_OF_THE_PLACE } else { 0.0 }
}

fn without_a_forecast(widget: &Widget, size: [f32; 2], raster: Raster) -> El {
    let brush = Brush::new(widget, &WeatherInSight::NONE.sight(), raster);
    let head = &widget.words_until_there_is_a_forecast();
    let view = View { sight: WeatherInSight::NONE.sight(), temperature: None };
    let layout = Layout::new(size, height_of_the_name(widget), &view, brush);
    on_tap(sheet(widget, size, || brush.ground()), Tap::Open, "weather not".into())
        .children(layout.landscape(&view, brush))
        .child(layout.words(head, None, brush))
        .children(brush.name_of_a_chosen_place(widget, size[0], layout.behind_the_name()))
}

struct Layout {
    size: [f32; 2],
    top: f32,
    landscape: Option<[f32; 2]>,
    are_words_beside_it: bool,
}

impl Layout {
    fn new([width, height]: [f32; 2], top: f32, view: &View, brush: Brush) -> Layout {
        const LOW: f32 = 160.0;
        const LEAST_HEIGHT_WITHOUT_A_NUMBER: f32 = 150.0;
        let has_number = view.temperature.is_some();
        let are_words_beside_it = has_number && width >= WIDE_FROM && height < LOW;
        let below_the_name = |part: f32| [width, top + (height - top) * part];
        let landscape = if are_words_beside_it {
            Some([width * 0.5, height])
        } else if has_number {
            Some(below_the_name(if height < 130.0 { 0.46 } else { 0.54 }))
        } else if height >= LEAST_HEIGHT_WITHOUT_A_NUMBER && !brush.is_on_the_wallpaper {
            Some(below_the_name(0.42))
        } else {
            None
        };
        Layout { size: [width, height], top, landscape, are_words_beside_it }
    }

    fn has_room_for_a_picture(&self, [_, tall]: [f32; 2]) -> bool {
        const LEAST_TO_SHOW_BELOW_A_NAME: f32 = 44.0;
        self.top == 0.0 || tall - self.top >= LEAST_TO_SHOW_BELOW_A_NAME
    }

    fn behind_the_name(&self) -> Behind {
        match self.landscape {
            Some(room) if self.has_room_for_a_picture(room) => Behind::TheLandscape,
            _ => Behind::ThePage,
        }
    }

    fn number(&self, temperature: &str, [wide, tall]: [usize; 2], dot: f32) -> Number {
        const CLEAR_OF_THE_ROUND_CORNER: f32 = 11.0;
        let is_beside = self.are_words_beside_it;
        let top = if self.top > 0.0 { self.top } else { CLEAR_OF_THE_ROUND_CORNER };
        let left_top = [(SIDE / dot) as i32, (top / dot).ceil() as i32];
        let high = ((tall as f32 - left_top[1] as f32) * if is_beside { 0.5 } else { 0.62 }).clamp(8.0, 26.0);
        let room = wide as f32 * if is_beside { 0.72 } else { 0.9 } - left_top[0] as f32;
        Number::fitting(left_top, high, room, temperature.chars().count())
    }

    fn landscape(&self, view: &View, brush: Brush) -> Option<El> {
        const DOTS_FOR_A_CABIN_BESIDE_THE_NUMBER: usize = 120;
        let room = self.landscape?;
        let raster = brush.raster;
        let size = room.map(|points| raster.dots_to_cover(points));
        let [wide, tall] = size;
        let temperature = view.temperature.as_deref();
        let number = temperature.map(|temperature| self.number(temperature, size, raster.dot));
        if brush.is_on_the_wallpaper || !self.has_room_for_a_picture(room) {
            let mut dots = Dots::see_through(wide, tall);
            if let Some((number, temperature)) = number.zip(temperature) {
                number.each_dot(&Turn::standing_still(temperature), |x, y| dots.set(x, y, brush.ink));
            }
            return Some(dots.draw(raster));
        }
        let cabin = match number {
            Some(_) => (wide > DOTS_FOR_A_CABIN_BESIDE_THE_NUMBER).then_some(0.6),
            None => Some(super::loch::Loch::CABIN),
        };
        let cutout = Cutout {
            mode: brush.mode,
            size,
            tall_landscape: tall * 7 / 5,
            left_out_at_the_top: tall / 8,
            number,
            cabin,
        };
        Some(cutout.draw(view, raster, |across, down| {
            if self.are_words_beside_it { ((1.0 - across) * 4.0).min((1.0 - down) * 7.0) } else { (1.0 - down) * 5.0 }
        }))
    }

    fn words(&self, head: &[String], remark: Option<&str>, brush: Brush) -> El {
        const LARGEST_LINE: f32 = 94.0;
        const MOST_FOR_THE_REMARK: f32 = 0.42;
        const LEAST_FOR_A_REMARK: [f32; 2] = [150.0, 74.0];
        const SMALLEST_REMARK: f32 = 12.0;
        const GAP: f32 = 6.0;
        let [width, height] = self.size;
        let [left, top, down, space_below] = match self.landscape {
            Some([wide, _]) if self.are_words_beside_it => {
                let top = if self.top > 0.0 { self.top } else { 8.0 };
                [wide + 6.0, top, 5.0, 10.0]
            }
            Some([_, tall]) => [SIDE, tall, 0.0, 8.0],
            None => [SIDE, if self.top > 0.0 { self.top } else { 8.0 }, 0.0, 8.0],
        };
        let (wide, high) = (width - left - SIDE, height - top - space_below);
        let has_room_for_a_remark = wide >= LEAST_FOR_A_REMARK[0] && high >= LEAST_FOR_A_REMARK[1];
        let most = high * MOST_FOR_THE_REMARK;
        let remark = remark
            .filter(|_| has_room_for_a_remark)
            .map(|remark| Setting::filling(remark, [wide, most], 14.0, Letters::Print { weight: 500.0 }))
            .filter(|remark| remark.size >= SMALLEST_REMARK && remark.height() <= most);
        let below = remark.as_ref().map_or(0.0, |remark| remark.height() + GAP);
        let line = Setting::keeping_the_rows_if_large_enough(head, [wide, high - below], LARGEST_LINE, brush.letters());
        col()
            .absolute(left, top + down)
            .size(wide, high)
            .justify_center()
            .gap(GAP)
            .child(line.draw(brush.ink))
            .children(remark.map(|remark| remark.draw(brush.quiet)))
    }
}

pub fn alarm(brush: Brush, title: &str, advice: Option<&str>, [width, height]: [f32; 2]) -> El {
    const MOST_FOR_THE_ADVICE: f32 = 0.45;
    const GAP: f32 = 6.0;
    let (ground, paper) = (brush.colors.ground(), brush.colors.ink());
    let room = width - 2.0 * SIDE;
    let most = height * MOST_FOR_THE_ADVICE;
    let advice = advice
        .filter(|_| height >= 96.0 && width >= 150.0)
        .map(|advice| Setting::filling(advice, [room, most], 14.0, Letters::Print { weight: 500.0 }))
        .filter(|advice| advice.height() <= most);
    let below = advice.as_ref().map_or(0.0, |advice| advice.height() + GAP);
    let around = if height > ALARM { 20.0 } else { 6.0 };
    let large = Setting::filling(title, [room, height - around - below], 27.0, Letters::Print { weight: 800.0 });
    let sign = col()
        .size(width, height)
        .px(SIDE)
        .gap(GAP)
        .justify_center()
        .fill(paper.into())
        .child(large.draw(ground))
        .children(advice.map(|advice| advice.draw(ground)));
    on_tap(sign, Tap::Alerts, title.into())
}

#[derive(Clone, Copy, PartialEq)]
enum Reading {
    WithTheTemperature,
    OnlyWords,
}

fn with_the_headline(page: El, face: &Face, brush: Brush, reading: Reading, size: [f32; 2]) -> El {
    let top = height_of_the_name(face.widget);
    let name = |behind| brush.name_of_a_chosen_place(face.widget, size[0], behind);
    let (rows, remark) = match face.report.headline() {
        Headline::Warning { title, remark } => {
            let alarm = alarm(brush, title, Some(remark), [size[0], size[1] - top]).absolute(0.0, top);
            return page.child(alarm).children(name(Behind::ThePage));
        }
        Headline::Barry { rows, remark } => (rows, remark),
    };
    let temperature = (reading == Reading::WithTheTemperature).then(|| face.temperature_now());
    let view = View { sight: Sight::of_report(&face.report), temperature };
    let layout = Layout::new(size, top, &view, brush);
    let headline = on_tap(el().absolute(0.0, 0.0).size(size[0], size[1]), Tap::Open, read_aloud(rows, remark))
        .children(layout.landscape(&view, brush))
        .child(layout.words(rows, Some(remark), brush));
    page.child(headline).children(name(layout.behind_the_name()))
}

fn forecast(face: &Face, brush: Brush) -> El {
    let [width, height] = face.size;
    let width_of = |fact: &str| print_width(fact, 12.5, 400.0);
    let least_width = face.width_of_an_hour_with_the_chosen_fact(LEAST_WIDTH_OF_AN_HOUR, width_of);
    let hours = face.every_third_hour_that_fits(face.size[0] - 2.0 * SIDE, least_width);
    let wide = (width - 2.0 * SIDE) / hours.len() as f32;
    let facts = facts_as_wide_as(wide, &hours, width_of).filter(|_| !face.is_low());
    let tall = if facts.is_some() { 62.0 } else { 46.0 };
    let hours = hours.into_iter().enumerate().map(|(i, hour)| {
        let fact = facts.as_ref().map(|facts| print(&facts[i], 12.5, 400.0, brush.quiet).h(16.0));
        let column = col()
            .absolute(SIDE + wide * i as f32, height - tall)
            .size(wide, tall)
            .items_center()
            .child(print(&hour.name, 12.5, 400.0, brush.quiet).h(16.0))
            .child(print(face.report.units.temp(hour.high), 17.0, 700.0, brush.ink).h(20.0))
            .children(fact);
        on_tap(column, hour.tap, hour.label)
    });
    let page = face.sheet_that_opens_the_app(|| brush.ground());
    with_the_headline(page, face, brush, Reading::WithTheTemperature, [width, height - tall - 2.0]).children(hours)
}

fn barry(face: &Face, brush: Brush) -> El {
    let page = face.sheet_that_opens_the_app(|| brush.ground());
    with_the_headline(page, face, brush, Reading::OnlyWords, face.size)
}

fn small(face: &Face, brush: Brush) -> El {
    let ([width, height], report) = (face.size, &face.report);
    let has_a_foot = face.warning().is_none() && !face.is_low();
    let foot = if has_a_foot { 26.0 } else { 0.0 };
    let words_in_the_foot = || match face.chosen_fact_beside_the_temperature() {
        Some(FactBesideTheTemperature { name, value }) => {
            [print(name, 15.0, 400.0, brush.quiet), print(value, 15.0, 700.0, brush.ink)]
        }
        None => [
            print(report.units.temp(report.high), 15.0, 700.0, brush.ink),
            print(report.units.temp(report.low), 15.0, 400.0, brush.quiet),
        ],
    };
    let foot_with_words = || {
        row()
            .absolute(SIDE, height - foot)
            .size(width - 2.0 * SIDE, 18.0)
            .gap(8.0)
            .items_center()
            .children(words_in_the_foot())
    };
    let page = face.sheet_that_opens_the_app(|| brush.ground());
    with_the_headline(page, face, brush, Reading::WithTheTemperature, [width, height - foot])
        .children(has_a_foot.then(foot_with_words))
}

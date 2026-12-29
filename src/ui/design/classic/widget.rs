use super::colours::Colours;
use super::{SIDE, sky_without_weather, widget_graph, widget_ribbon, with_a_hyphen_as_a_large_minus_leaves_a_hole};
use crate::barry::read_aloud;
use crate::report::{FactBesideTheTemperature, Headline, title_in_two_rows};
use crate::ui::design::chart::{mesh_as_a_fill_leaves_notches_in_a_tall_curve, steps_across};
use crate::ui::face::{
    Face, LEAST_WIDTH_OF_AN_HOUR, Part, SPACE_AT_THE_SIDES as EDGE, facts_as_wide_as, on_tap, sheet,
};
use crate::ui::hand::{Hand, PRINT};
use crate::ui::palette::{Paper, Rgb};
use crate::ui::parts::{Icon, family, print, style};
use crate::ui::sky::{self};
use crate::ui::widget::{Kind, Tap, Widget};
use crate::units::ZeroToOne;
use rune::text::measure;
use rune::tok::TextStyle;
use rune::{Color, El, Shape, col, el, row, text};
use std::borrow::Cow;

pub const LEAST_WIDTH_OF_A_NAME: f32 = 72.0;
pub const HEIGHT_OF_A_NAME: f32 = 19.0;
pub const WARNING_SIZE: f32 = 16.0;
pub const GAP_BESIDE_A_NAME: f32 = 14.0;
const LEAST_WARNING_SIZE: f32 = 12.0;
const LEAST_WIDTH_OF_BARRYS_LINE: f32 = 130.0;
const WIDTH_OF_THE_READING: f32 = 104.0;
const ROOM_FOR_LINES_THAT_CLIMB: f32 = 14.0;

struct Words<'a> {
    hand: &'static Hand,
    rows: Cow<'a, [String]>,
    remark: &'a str,
    tap: Tap,
}

pub fn view(widget: &Widget, size: [f32; 2]) -> El {
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else { return without_a_forecast(widget, size) };
    let face = Face { look: face.look.over(paper_under(widget)), ..face };
    let row_beside_a_name = size[0] - 2.0 * EDGE - LEAST_WIDTH_OF_A_NAME - GAP_BESIDE_A_NAME;
    let fits_in_a_row = |warning: &str| print_width(warning, LEAST_WARNING_SIZE, 700.0) <= row_beside_a_name;
    let has_room_for_a_chart = face.warning().is_none_or(fits_in_a_row);
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(&face),
        Kind::Week if has_room_for_a_chart => widget_ribbon::week(&face),
        Kind::Hours if has_room_for_a_chart => widget_ribbon::hours(&face),
        Kind::Graph if has_room_for_a_chart && (face.is_wide() || !face.is_low()) => widget_graph::view(&face),
        Kind::Barry => barry(&face),
        Kind::Forecast | Kind::Week | Kind::Hours | Kind::Graph | Kind::Small => small(&face),
    }
}

fn without_a_forecast(widget: &Widget, size: [f32; 2]) -> El {
    let look = sky_without_weather(paper_under(widget));
    let ink = if widget.choice.see_through { paper_under(widget).ink() } else { look.ink };
    let page = on_tap(sheet(widget, size, || look.draw(false)), Tap::Open, "weather not".into());
    let name = name_in_the_bottom_corner(widget, size, size[0] - 2.0 * EDGE, ink);
    let under = if name.is_some() { HEIGHT_OF_A_NAME } else { 0.0 };
    let room = [size[0], size[1] - 2.0 * ROOM_FOR_LINES_THAT_CLIMB - under];
    let (hand, writing) = if widget.place.is_some() { (widget.hand(), widget.desk.writing) } else { (&PRINT, 0) };
    let words = hand.headline(&widget.words_until_there_is_a_forecast(), "", room, ink.into(), writing);
    page.child(words.absolute(0.0, ROOM_FOR_LINES_THAT_CLIMB)).children(name.map(|name| name.view))
}

pub struct Name {
    pub view: El,
    pub width: f32,
}

pub fn name_of_a_chosen_place(widget: &Widget, room: f32, ink: Rgb) -> Option<Name> {
    const PIN: f32 = 14.0;
    const GAP: f32 = 4.0;
    let place = widget.place_to_name()?;
    let pin = place.follows_the_phone.then(|| Icon::Pin.draw(PIN, ink));
    let beside = if pin.is_some() { PIN + GAP } else { 0.0 };
    let width = (print_width(&place.name, 15.0, 800.0) + beside).min(room);
    let name = print(&place.name, 15.0, 800.0, ink).shrink().truncate();
    let view = row().key("place").size(width, HEIGHT_OF_A_NAME).items_center().gap(GAP).child(name).children(pin);
    Some(Name { view, width })
}

fn name_in_the_bottom_corner(widget: &Widget, [width, height]: [f32; 2], room: f32, ink: Rgb) -> Option<Name> {
    let Name { view, width: wide } = name_of_a_chosen_place(widget, room, ink)?;
    let view = view.absolute(width - EDGE - wide, height - HEIGHT_OF_A_NAME - 9.0);
    Some(Name { view, width: wide })
}

fn paper_under(widget: &Widget) -> Paper {
    match (widget.choice.see_through, widget.phone.has_a_light_wallpaper) {
        (false, _) => Paper::of(&widget.phone.appearance),
        (true, true) => Paper::Light,
        (true, false) => Paper::Dark,
    }
}

impl<'a> Face<'a> {
    fn ink_on_the_sky(&self) -> Rgb {
        if self.widget.choice.see_through { self.ink_on_a_chart() } else { self.look.ink }
    }

    fn faint_ink_on_the_sky(&self, wanted: ZeroToOne) -> Color {
        if self.widget.choice.see_through {
            self.ink_on_a_chart().alpha(wanted)
        } else {
            self.colours().faint_on_the_sky(&self.look, wanted)
        }
    }

    pub fn ink_on_a_chart(&self) -> Rgb {
        self.colours().ink
    }

    pub fn colours(&self) -> Colours {
        Colours::under(&self.look, paper_under(self.widget))
    }

    fn words(&self) -> Words<'a> {
        match self.report.headline() {
            Headline::Warning { title, remark } => {
                let serious_print = &PRINT;
                Words { hand: serious_print, rows: title_in_two_rows(title).into(), remark, tap: Tap::Alerts }
            }
            Headline::Barry { rows, remark } => {
                Words { hand: self.widget.hand(), rows: rows.into(), remark, tap: Tap::Open }
            }
        }
    }

    fn line(&self, words: &Words, slip: &str, room: [f32; 2], top: f32) -> El {
        let ink = self.ink_on_the_sky().into();
        words.hand.headline(&words.rows, slip, room, ink, self.widget.desk.writing).absolute(0.0, top)
    }

    fn remark(&self, words: &Words, width: f32, bottom: f32, height: f32) -> El {
        let room = [width - SIDE - EDGE, height - EDGE / 2.0];
        let remark = words.hand.remark(words.remark, room, 0.8, self.ink_on_the_sky().into());
        remark.absolute(SIDE, bottom - height)
    }

    pub fn reading_in_the_top_corner(&self, size: f32, ink: Rgb, quiet: Color, room_left_for_words: f32) -> Name {
        const MOST_FOR_A_CHOSEN_PLACE: f32 = 150.0;
        let temp = self.temperature_now();
        let number = Name { view: large_print(&temp, size, ink), width: large_print_width(&temp, size) };
        let most = self.size[0] - 2.0 * EDGE;
        let room = (most - room_left_for_words).max(LEAST_WIDTH_OF_A_NAME);
        let corner = |top: f32| col().absolute(EDGE, top).w(most).items_end().gap(3.0);
        if self.is_low() {
            let (top, Name { view, width }) = self.name_beside_or_instead_of(number, room, ink);
            return Name { view: corner(top).child(view), width };
        }
        if let Some(name) = name_of_a_chosen_place(self.widget, room.min(MOST_FOR_A_CHOSEN_PLACE), ink) {
            let width = name.width.max(number.width);
            return Name { view: corner(12.0).child(name.view).child(number.view), width };
        }
        let place = &self.report.place.name;
        let width = print_width(place, 13.0, 400.0).min(WIDTH_OF_THE_READING).max(number.width);
        let name = print(place, 13.0, 400.0, quiet).max_w(WIDTH_OF_THE_READING).truncate();
        Name { view: corner(EDGE).child(number.view).child(name), width }
    }

    fn name_beside_or_instead_of(&self, number: Name, room: f32, ink: Rgb) -> (f32, Name) {
        const GAP: f32 = 9.0;
        let Some(name) = name_of_a_chosen_place(self.widget, room, ink) else { return (EDGE, number) };
        let beside = room - GAP - number.width;
        if beside < name.width.min(LEAST_WIDTH_OF_A_NAME) {
            return (12.0, name);
        }
        let Name { view, width } = name_of_a_chosen_place(self.widget, beside, ink).unwrap_or(name);
        let both = row().items_center().gap(GAP).child(view).child(number.view);
        (10.0, Name { view: both, width: width + GAP + number.width })
    }
}

pub fn title_of_the_warning(face: &Face, [left, top]: [f32; 2], room: [f32; 2]) -> Option<El> {
    let title = face.warning()?;
    let size_that_fits = WARNING_SIZE * room[0] / print_width(title, WARNING_SIZE, 700.0);
    let size = size_that_fits.clamp(LEAST_WARNING_SIZE, WARNING_SIZE);
    let words = print(title, size, 700.0, face.ink_on_a_chart()).max_w(room[0]).truncate();
    Some(on_tap(col().absolute(left, top).size(room[0], room[1]).child(words), Tap::Alerts, title.to_owned()))
}

pub fn print_width(words: &str, size: f32, weight: f32) -> f32 {
    measure(words, &[], style(family::PRINT, size, weight), None).0.ceil() + 1.0
}

fn large(size: f32) -> TextStyle {
    TextStyle { line_height: size, ..style(family::PRINT, size, 600.0) }
}

fn large_print(temperature: &str, size: f32, ink: Rgb) -> El {
    text(with_a_hyphen_as_a_large_minus_leaves_a_hole(temperature)).font(large(size)).color(ink.into())
}

fn large_print_width(temperature: &str, size: f32) -> f32 {
    measure(&with_a_hyphen_as_a_large_minus_leaves_a_hole(temperature), &[], large(size), None).0
}

fn forecast(face: &Face) -> El {
    let [width, height] = face.size;
    let least_width = face.width_of_an_hour_with_the_chosen_fact(LEAST_WIDTH_OF_AN_HOUR, width_of_a_fact);
    let hours = face.every_third_hour_that_fits(face.size[0] - 2.0 * EDGE, least_width);
    let facts = if face.is_low() { None } else { facts_under(&hours, (width - 2.0 * EDGE) / hours.len() as f32) };
    let foot = if face.is_low() { 10.0 } else { EDGE };
    let tall = if facts.is_some() { 56.0 } else { 41.0 };
    let top_of_the_hours = height - foot - tall;

    let size = if face.is_low() { 34.0 } else { 44.0 };
    let reading = face.reading_in_the_top_corner(
        size,
        face.ink_on_the_sky(),
        face.faint_ink_on_the_sky(0.85),
        LEAST_WIDTH_OF_BARRYS_LINE,
    );
    let climb = ((height - 98.0) / 3.0).clamp(4.0, ROOM_FOR_LINES_THAT_CLIMB);
    let room = [width - EDGE - reading.width.max(WIDTH_OF_THE_READING), top_of_the_hours - climb / 2.0];
    let words = face.words();
    let has_remark = room[1] >= 150.0;
    let below = if has_remark { 48.0 } else { 0.0 };
    let line = face.line(&words, "", [room[0], room[1] - below - climb], climb);
    let headline = el()
        .absolute(0.0, 0.0)
        .size(room[0], room[1])
        .child(line)
        .children(has_remark.then(|| face.remark(&words, room[0], room[1], below)));
    let paper = light_paper_under_the_hours(face, tall + foot + 5.0);
    let ink = if paper.is_some() { face.ink_on_a_chart() } else { face.ink_on_the_sky() };
    face.sheet_that_opens_the_app(|| face.look.draw(false))
        .children(paper)
        .child(reading.view)
        .child(tappable(headline, &words))
        .child(hours_side_by_side(face, hours, facts, tall + foot, ink).absolute(EDGE, top_of_the_hours))
}

fn tappable(part: El, words: &Words) -> El {
    on_tap(part, words.tap, read_aloud(&words.rows, words.remark))
}

const SIZE_OF_A_FACT: f32 = 11.5;
const WEIGHT_OF_A_FACT: f32 = 600.0;

pub fn width_of_a_fact(fact: &str) -> f32 {
    print_width(fact, SIZE_OF_A_FACT, WEIGHT_OF_A_FACT)
}

pub fn facts_under(parts: &[Part], width_of_each: f32) -> Option<Vec<String>> {
    facts_as_wide_as(width_of_each, parts, width_of_a_fact)
}

pub fn print_a_fact(fact: &str, ink: Color) -> El {
    print(fact, SIZE_OF_A_FACT, WEIGHT_OF_A_FACT, ink)
}

fn light_paper_under_the_hours(face: &Face, tall: f32) -> Option<El> {
    const ROUND_TOP: f32 = 20.0;
    let colours = face.colours();
    let is_wanted = colours.paper == Paper::Light && !face.widget.choice.see_through;
    let [width, height] = face.size;
    let paper = || {
        el().absolute(0.0, height - tall)
            .size(width, tall)
            .corners([ROUND_TOP, ROUND_TOP, 0.0, 0.0])
            .fill(colours.ground.into())
    };
    is_wanted.then(paper)
}

fn hours_side_by_side(face: &Face, hours: Vec<Part>, facts: Option<Vec<String>>, tall: f32, ink: Rgb) -> El {
    let room = face.size[0] - 2.0 * EDGE;
    let wide = room / hours.len() as f32;
    let columns = hours.into_iter().enumerate().map(|(i, hour)| {
        let fact = facts.as_ref().map(|facts| print_a_fact(&facts[i], ink.alpha(0.85)));
        let column = col()
            .items_center()
            .absolute(wide * i as f32, 0.0)
            .size(wide, tall)
            .child(print(&hour.name, 12.0, 400.0, ink.alpha(0.85)))
            .child(print(face.report.units.temp(hour.high), 17.0, 700.0, ink))
            .children(fact);
        on_tap(column, hour.tap, hour.label)
    });
    el().size(room, tall).children(columns)
}

fn barry(face: &Face) -> El {
    let [width, height] = face.size;
    let words = face.words();
    let slip = if words.tap == Tap::Alerts { "" } else { face.look.wrong_guess_that_barry_crosses_out() };
    let is_name_beside_the_line = face.is_low() && face.is_wide();
    let most = if is_name_beside_the_line { width * 0.35 } else { width - 2.0 * EDGE };
    let name = name_in_the_bottom_corner(face.widget, face.size, most, face.ink_on_the_sky());
    let (right, under) = match &name {
        Some(name) if is_name_beside_the_line => (name.width, 0.0),
        Some(_) => (0.0, HEIGHT_OF_A_NAME),
        None => (0.0, 0.0),
    };
    let has_remark = height >= 215.0 && face.is_wide();
    let (bottom, below) = (height - under, if has_remark { 54.0 } else { 0.0 });
    let (climb, tails_of_letters) =
        if words.hand.is_steep() { (ROOM_FOR_LINES_THAT_CLIMB + 10.0, 6.0) } else { (ROOM_FOR_LINES_THAT_CLIMB, 16.0) };
    let room = [width - right, bottom - below - tails_of_letters];
    let line = face.line(&words, slip, [room[0], room[1] - climb], climb);
    face.sheet_that_opens_the_app(|| face.look.draw(false))
        .child(tappable(el().absolute(0.0, 0.0).size(room[0], height).child(line), &words))
        .children(has_remark.then(|| face.remark(&words, width, bottom, below)))
        .children(name.map(|name| name.view))
}

fn small(face: &Face) -> El {
    let [width, height] = face.size;
    let soon = face.report.soon.as_ref().filter(|_| !face.widget.choice.see_through);
    let rain_behind_the_number = soon.map(|soon| {
        let tall = height * 0.42;
        let water = sky::water(&soon.millimetres_per_hour_by_quarter, face.look.drops.pool, [width, tall], false);
        water.opacity(0.5).absolute(0.0, height - tall)
    });
    let page = face.sheet_that_opens_the_app(|| face.look.draw(false)).children(rain_behind_the_number);
    if face.is_wide() { small_side_by_side(face, page) } else { small_one_under_the_other(face, page) }
}

fn large_number_that_fits(face: &Face, room: f32, share_of_the_height: f32) -> f32 {
    let fits = 100.0 * room / large_print_width(&face.temperature_now(), 100.0).max(1.0);
    (face.size[1] * share_of_the_height).clamp(40.0, 84.0).min(fits)
}

fn high_and_low_or_the_chosen_fact(face: &Face) -> [El; 2] {
    let (report, ink) = (&face.report, face.ink_on_the_sky());
    if let Some(FactBesideTheTemperature { name, value }) = face.chosen_fact_beside_the_temperature() {
        return [print(name, 13.0, 400.0, face.faint_ink_on_the_sky(0.85)), print(value, 15.0, 700.0, ink)];
    }
    let high = print(report.units.temp(report.high), 15.0, 700.0, ink);
    let low = print(report.units.temp(report.low), 15.0, 400.0, face.faint_ink_on_the_sky(0.85));
    [high, low]
}

fn small_side_by_side(face: &Face, page: El) -> El {
    let [width, height] = face.size;
    let (ink, room) = (face.ink_on_the_sky(), width * 0.3);
    let name = name_of_a_chosen_place(face.widget, room, ink);
    let size = large_number_that_fits(face, room, 0.46);
    let above = if name.is_some() { HEIGHT_OF_A_NAME } else { 0.0 };
    let top = (height - size - 22.0 + above) / 2.0;
    let left = EDGE + room;
    let words = face.words();
    let line = face.line(&words, "", [width - left, height - 2.0 * 8.0], 8.0);
    let line = tappable(el().absolute(0.0, 0.0).size(width - left, height - 8.0).child(line), &words);
    page.children(name.map(|name| name.view.absolute(EDGE, top - above)))
        .child(large_print(&face.temperature_now(), size, ink).absolute(EDGE - 2.0, top))
        .child(row().absolute(EDGE, top + size + 2.0).gap(9.0).children(high_and_low_or_the_chosen_fact(face)))
        .child(el().absolute(left, 0.0).size(width - left, height).child(line))
}

fn small_one_under_the_other(face: &Face, page: El) -> El {
    const FOOT: f32 = 12.0;
    const LEAST_WIDTH_BESIDE_THE_NUMBER: f32 = 42.0;
    let chosen = face.chosen_fact_beside_the_temperature();
    let width_of_the_fact = chosen.map_or(0.0, |fact| print_width(&fact.value, 15.0, 700.0));
    let beside_the_number = width_of_the_fact.max(LEAST_WIDTH_BESIDE_THE_NUMBER);
    let [width, height] = face.size;
    let ink = face.ink_on_the_sky();
    let room = width - 2.0 * EDGE;
    let name = name_of_a_chosen_place(face.widget, room, ink);
    let warning_needs_the_room = face.is_low() && face.warning().is_some();
    let fits_a_name_and_numbers = width >= 130.0;
    let has_high_and_low = !warning_needs_the_room && (fits_a_name_and_numbers || name.is_none());
    let size = if warning_needs_the_room {
        28.0
    } else {
        large_number_that_fits(face, room - if has_high_and_low { beside_the_number } else { 0.0 }, 0.36)
    };
    let top = height - FOOT - size;
    let words = face.words();
    let bottom_of_the_words = top - if name.is_some() { HEIGHT_OF_A_NAME } else { 2.0 };
    let line = face.line(&words, "", [width, bottom_of_the_words - 6.0], 6.0);
    let high_and_low = || {
        col()
            .absolute(width - EDGE - beside_the_number, height - FOOT - 40.0)
            .w(beside_the_number)
            .items_end()
            .children(high_and_low_or_the_chosen_fact(face))
    };
    page.child(tappable(el().absolute(0.0, 0.0).size(width, bottom_of_the_words).child(line), &words))
        .children(name.map(|name| name.view.absolute(EDGE, top - HEIGHT_OF_A_NAME)))
        .child(large_print(&face.temperature_now(), size, ink).absolute(EDGE - 2.0, top))
        .children(has_high_and_low.then(high_and_low))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Drawn,
    LeftOutWhereNumbersStandInTheWater,
}

pub fn rain_rising_from_the_bottom(
    [width, height]: [f32; 2],
    water: Rgb,
    surface: Surface,
    level: impl Fn(f32) -> f32,
) -> Shape {
    let is_wet = |point: [f32; 2]| point[1] < height - 0.5;
    let top: Vec<[f32; 2]> = steps_across(width).map(|x| [x, height - level(x)]).collect();
    let bottom: Vec<[f32; 2]> = steps_across(width).map(|x| [x, height]).collect();
    let mesh = mesh_as_a_fill_leaves_notches_in_a_tall_curve(&top, &bottom, is_wet);
    if mesh.is_empty() {
        return Shape::new();
    }
    let shape = Shape::new().triangles(mesh, [water.alpha(if surface == Surface::Drawn { 0.17 } else { 0.2 })]);
    if surface != Surface::Drawn {
        return shape;
    }
    let wet_stretches = top.chunk_by(|&a, &b| is_wet(a) == is_wet(b)).filter(|part| part.len() > 1 && is_wet(part[0]));
    wet_stretches.fold(shape, |shape, part| shape.stroke(part.to_vec(), 1.3, water.alpha(0.3)))
}

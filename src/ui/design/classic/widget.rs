use super::chart::{Point, mesh_as_a_fill_leaves_notches_in_a_tall_curve, steps_across};
use super::{SIDE, widget_graph, widget_ribbon, with_a_hyphen_as_a_large_minus_leaves_a_hole};
use crate::barry::Scene;
use crate::report::{Headline, title_in_two_rows};
use crate::ui::face::{Face, Part, SPACE_AT_THE_SIDES as EDGE, on_tap, sheet};
use crate::ui::hand::{Hand, PRINT};
use crate::ui::palette::{Rgb, WATER, WHITE, heat, rgb};
use crate::ui::parts::{Icon, family, print, style};
use crate::ui::sky::{self, Look};
use crate::ui::widget::{Kind, Tap, Widget};
use crate::units::Celsius;
use rune::text::measure;
use rune::tok::TextStyle;
use rune::{El, Shape, col, el, row, text};
use std::borrow::Cow;

pub const LEAST_WIDTH_OF_A_NAME: f32 = 72.0;
pub const HEIGHT_OF_A_NAME: f32 = 19.0;
pub const WARNING_SIZE: f32 = 16.0;
pub const GAP_BESIDE_A_NAME: f32 = 14.0;
const WARNING_SIZE_AT_LEAST: f32 = 12.0;
const LEAST_WIDTH_OF_BARRYS_LINE: f32 = 130.0;
const WIDTH_OF_THE_READING: f32 = 104.0;
const ROOM_FOR_LINES_THAT_CLIMB: f32 = 14.0;
const REMARK_SCALE: f32 = 0.8;
const INK_ON_A_LIGHT_WALLPAPER: Rgb = rgb(0x18232E);

struct Words<'a> {
    hand: &'static Hand,
    rows: Cow<'a, [String]>,
    remark: &'a str,
    tap: Tap,
}

#[derive(Clone, Copy)]
struct RemarkRoom {
    bottom: f32,
    height: f32,
}

pub fn view(widget: &Widget, size: [f32; 2]) -> El {
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else { return without_a_forecast(widget, size) };
    let has_room_for_a_chart = face.warning().is_none_or(|title| fits_in_one_row_beside_a_name(title, size[0]));
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(&face),
        Kind::Week if has_room_for_a_chart => widget_ribbon::week(&face),
        Kind::Hours if has_room_for_a_chart => widget_ribbon::hours(&face),
        Kind::Graph if has_room_for_a_chart && (face.is_wide() || !face.is_low()) => widget_graph::view(&face),
        Kind::Barry => barry(&face),
        Kind::Forecast | Kind::Week | Kind::Hours | Kind::Graph | Kind::Small => small(&face),
    }
}

fn fits_in_one_row_beside_a_name(warning: &str, width: f32) -> bool {
    let room = width - 2.0 * EDGE - LEAST_WIDTH_OF_A_NAME - GAP_BESIDE_A_NAME;
    print_width(warning, WARNING_SIZE_AT_LEAST, 700.0) <= room
}

fn without_a_forecast(widget: &Widget, size: [f32; 2]) -> El {
    let look = Look::sample(Scene::Night);
    let ink = if widget.choice.see_through { ink_on_the_wallpaper(widget) } else { look.ink() };
    let page = on_tap(sheet(widget, size, || look.draw(false)), Tap::Open, "weather not".into());
    let name = name_in_the_bottom_corner(widget, size, size[0] - 2.0 * EDGE, ink);
    let under = if name.is_some() { HEIGHT_OF_A_NAME } else { 0.0 };
    let room = [size[0], size[1] - 2.0 * ROOM_FOR_LINES_THAT_CLIMB - under];
    let words = if widget.place.is_some() {
        widget.hand().headline(&widget.desk.script.head, "", room, ink.into(), widget.desk.writing)
    } else {
        PRINT.headline(&["Tap to pick".into(), "a place".into()], "", room, ink.into(), 0)
    };
    page.child(words.absolute(0.0, ROOM_FOR_LINES_THAT_CLIMB)).children(name.map(|name| name.view))
}

pub struct Name {
    pub view: El,
    pub width: f32,
}

fn name_of_a_chosen_place(widget: &Widget, room: f32, ink: Rgb) -> Option<Name> {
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

fn ink_on_the_wallpaper(widget: &Widget) -> Rgb {
    if widget.on_light { INK_ON_A_LIGHT_WALLPAPER } else { WHITE }
}

impl<'a> Face<'a> {
    fn ink_on_the_sky(&self) -> Rgb {
        if self.widget.choice.see_through { ink_on_the_wallpaper(self.widget) } else { self.look.ink() }
    }

    pub fn ink_on_a_chart(&self) -> Rgb {
        if self.widget.choice.see_through { ink_on_the_wallpaper(self.widget) } else { WHITE }
    }

    pub fn heat(&self, celsius: Celsius) -> Rgb {
        const DARKER_SO_THAT_A_LIGHT_WALLPAPER_DOES_NOT_SWALLOW_IT: f32 = 0.38;
        let color = heat(celsius);
        if self.widget.stands_on_a_light_wallpaper() {
            color.mix(INK_ON_A_LIGHT_WALLPAPER, DARKER_SO_THAT_A_LIGHT_WALLPAPER_DOES_NOT_SWALLOW_IT)
        } else {
            color
        }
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

    fn remark(&self, words: &Words, width: f32, RemarkRoom { bottom, height }: RemarkRoom) -> El {
        let room = [width - SIDE - EDGE, height - EDGE / 2.0];
        words
            .hand
            .remark(words.remark, room, REMARK_SCALE, self.ink_on_the_sky().into())
            .absolute(SIDE, bottom - height)
    }

    pub fn name_of_a_chosen_place(&self, room: f32, ink: Rgb) -> Option<Name> {
        name_of_a_chosen_place(self.widget, room, ink)
    }

    pub fn reading_in_the_top_corner(&self, size: f32, ink: Rgb, room_left_for_words: f32) -> Name {
        let number = Name {
            view: large_print(&self.temperature_now(), size, ink),
            width: large_print_width(&self.temperature_now(), size),
        };
        let most = self.size[0] - 2.0 * EDGE;
        let room = (most - room_left_for_words).max(LEAST_WIDTH_OF_A_NAME);
        let corner = |top: f32| col().absolute(EDGE, top).w(most).items_end().gap(3.0);
        if self.is_low() {
            let (top, Name { view, width }) = self.name_beside_or_instead_of(number, room, ink);
            return Name { view: corner(top).child(view), width };
        }
        const MOST_FOR_A_CHOSEN_PLACE: f32 = 150.0;
        match self.name_of_a_chosen_place(room.min(MOST_FOR_A_CHOSEN_PLACE), ink) {
            Some(name) => {
                let width = name.width.max(number.width);
                Name { view: corner(12.0).child(name.view).child(number.view), width }
            }
            None => {
                let place = &self.report.place.name;
                let width = print_width(place, 13.0, 400.0).min(WIDTH_OF_THE_READING).max(number.width);
                let name = print(place, 13.0, 400.0, ink.alpha(0.85)).max_w(WIDTH_OF_THE_READING).truncate();
                Name { view: corner(EDGE).child(number.view).child(name), width }
            }
        }
    }

    fn name_beside_or_instead_of(&self, number: Name, room: f32, ink: Rgb) -> (f32, Name) {
        const GAP: f32 = 9.0;
        let Some(name) = self.name_of_a_chosen_place(room, ink) else { return (EDGE, number) };
        let beside = room - GAP - number.width;
        if beside < name.width.min(LEAST_WIDTH_OF_A_NAME) {
            return (12.0, name);
        }
        let Name { view, width } = self.name_of_a_chosen_place(beside, ink).unwrap_or(name);
        let both = row().items_center().gap(GAP).child(view).child(number.view);
        (10.0, Name { view: both, width: width + GAP + number.width })
    }
}

pub fn warning_or_comment(
    face: &Face,
    comment: Option<&str>,
    scale_of_a_comment: f32,
    [left, top]: [f32; 2],
    room: [f32; 2],
) -> Option<El> {
    let ink = face.ink_on_a_chart();
    let (words, tap, label) = match (face.warning(), comment) {
        (Some(title), _) => (warning_that_shrinks_before_it_is_cut(title, room[0], ink), Tap::Alerts, title),
        (None, Some(comment)) => {
            (face.widget.hand().remark(comment, room, scale_of_a_comment, ink.into()), Tap::Open, comment)
        }
        (None, None) => return None,
    };
    Some(on_tap(col().absolute(left, top).size(room[0], room[1]).child(words), tap, label.to_owned()))
}

fn warning_that_shrinks_before_it_is_cut(title: &str, room: f32, ink: Rgb) -> El {
    let size =
        (WARNING_SIZE * room / print_width(title, WARNING_SIZE, 700.0)).clamp(WARNING_SIZE_AT_LEAST, WARNING_SIZE);
    print(title, size, 700.0, ink).max_w(room).truncate()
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
    let hours = face.every_third_hour_that_fits();
    let may_rain = !face.is_low() && hours.iter().any(|hour| hour.chance_worth_saying().is_some());
    let foot = if face.is_low() { 10.0 } else { EDGE };
    let tall = if may_rain { 56.0 } else { 41.0 };
    let top_of_the_hours = height - foot - tall;

    let size = if face.is_low() { 34.0 } else { 44.0 };
    let reading = face.reading_in_the_top_corner(size, face.ink_on_the_sky(), LEAST_WIDTH_OF_BARRYS_LINE);
    let climb = ((height - 98.0) / 3.0).clamp(4.0, ROOM_FOR_LINES_THAT_CLIMB);
    let room = [width - EDGE - reading.width.max(WIDTH_OF_THE_READING), top_of_the_hours - climb / 2.0];
    let words = face.words();
    let remark = RemarkRoom { bottom: room[1], height: if room[1] >= 150.0 { 48.0 } else { 0.0 } };
    let has_remark = remark.height > 0.0;
    let line = face.line(&words, "", [room[0], room[1] - remark.height - climb], climb);
    let headline = el()
        .absolute(0.0, 0.0)
        .size(room[0], room[1])
        .child(line)
        .children(has_remark.then(|| face.remark(&words, room[0], remark)));
    face.sheet_that_opens_the_app(|| face.look.draw(false))
        .child(reading.view)
        .child(tappable(headline, &words))
        .child(hours_side_by_side(face, hours, may_rain, tall + foot).absolute(EDGE, top_of_the_hours))
}

fn tappable(part: El, words: &Words) -> El {
    on_tap(part, words.tap, format!("{} {}", words.rows.join(" "), words.remark))
}

fn hours_side_by_side(face: &Face, hours: Vec<Part>, may_rain: bool, tall: f32) -> El {
    let ink = face.ink_on_the_sky();
    let room = face.size[0] - 2.0 * EDGE;
    let wide = room / hours.len() as f32;
    let columns = hours.into_iter().enumerate().map(|(i, hour)| {
        let chance = || print(hour.chance_worth_saying().unwrap_or_default(), 11.5, 600.0, ink.alpha(0.85));
        let column = col()
            .items_center()
            .absolute(wide * i as f32, 0.0)
            .size(wide, tall)
            .child(print(&hour.name, 12.0, 400.0, ink.alpha(0.85)))
            .child(print(face.report.units.temp(hour.high), 17.0, 700.0, ink))
            .children(may_rain.then(chance));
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
    let remark = RemarkRoom { bottom: height - under, height: if has_remark { 54.0 } else { 0.0 } };
    let (climb, tails_of_letters) =
        if words.hand.is_steep() { (ROOM_FOR_LINES_THAT_CLIMB + 10.0, 6.0) } else { (ROOM_FOR_LINES_THAT_CLIMB, 16.0) };
    let room = [width - right, remark.bottom - remark.height - tails_of_letters];
    let line = face.line(&words, slip, [room[0], room[1] - climb], climb);
    face.sheet_that_opens_the_app(|| face.look.draw(false))
        .child(tappable(el().absolute(0.0, 0.0).size(room[0], height).child(line), &words))
        .children(has_remark.then(|| face.remark(&words, width, remark)))
        .children(name.map(|name| name.view))
}

fn small(face: &Face) -> El {
    let page = face.sheet_that_opens_the_app(|| face.look.draw(false)).children(rain_behind_the_number(face));
    if face.is_wide() { small_side_by_side(face, page) } else { small_one_under_the_other(face, page) }
}

fn rain_behind_the_number(face: &Face) -> Option<El> {
    const FAINT_ENOUGH_FOR_THE_NUMBER: f32 = 0.5;
    let [width, height] = face.size;
    let soon = face.report.soon.as_ref().filter(|_| !face.widget.choice.see_through)?;
    let tall = height * 0.42;
    let water = sky::water(&soon.millimetres_per_hour_by_quarter, [width, tall], false);
    Some(water.opacity(FAINT_ENOUGH_FOR_THE_NUMBER).absolute(0.0, height - tall))
}

fn large_number_that_fits(face: &Face, room: f32, share_of_the_height: f32) -> f32 {
    let fits = 100.0 * room / large_print_width(&face.temperature_now(), 100.0).max(1.0);
    (face.size[1] * share_of_the_height).clamp(40.0, 84.0).min(fits)
}

fn high_and_low(face: &Face) -> [El; 2] {
    let (report, ink) = (&face.report, face.ink_on_the_sky());
    let high = print(report.units.temp(report.high), 15.0, 700.0, ink);
    let low = print(report.units.temp(report.low), 15.0, 400.0, ink.alpha(0.85));
    [high, low]
}

fn small_side_by_side(face: &Face, page: El) -> El {
    let [width, height] = face.size;
    let (ink, room) = (face.ink_on_the_sky(), width * 0.3);
    let name = face.name_of_a_chosen_place(room, ink);
    let size = large_number_that_fits(face, room, 0.46);
    let above = if name.is_some() { HEIGHT_OF_A_NAME } else { 0.0 };
    let top = (height - size - 22.0 + above) / 2.0;
    let left = EDGE + room;
    let words = face.words();
    let line = face.line(&words, "", [width - left, height - 2.0 * 8.0], 8.0);
    let line = tappable(el().absolute(0.0, 0.0).size(width - left, height - 8.0).child(line), &words);
    page.children(name.map(|name| name.view.absolute(EDGE, top - above)))
        .child(large_print(&face.temperature_now(), size, ink).absolute(EDGE - 2.0, top))
        .child(row().absolute(EDGE, top + size + 2.0).gap(9.0).children(high_and_low(face)))
        .child(el().absolute(left, 0.0).size(width - left, height).child(line))
}

fn small_one_under_the_other(face: &Face, page: El) -> El {
    const FOOT: f32 = 12.0;
    const WIDTH_OF_HIGH_AND_LOW: f32 = 42.0;
    let [width, height] = face.size;
    let ink = face.ink_on_the_sky();
    let room = width - 2.0 * EDGE;
    let name = face.name_of_a_chosen_place(room, ink);
    let a_warning_needs_the_room_more_than_numbers = face.is_low() && face.warning().is_some();
    let has_room_for_a_name_and_numbers = width >= 130.0;
    let has_high_and_low =
        !a_warning_needs_the_room_more_than_numbers && (has_room_for_a_name_and_numbers || name.is_none());
    let size = if a_warning_needs_the_room_more_than_numbers {
        28.0
    } else {
        large_number_that_fits(face, room - if has_high_and_low { WIDTH_OF_HIGH_AND_LOW } else { 0.0 }, 0.36)
    };
    let top = height - FOOT - size;
    let words = face.words();
    let bottom_of_the_words = top - if name.is_some() { HEIGHT_OF_A_NAME } else { 2.0 };
    let line = face.line(&words, "", [width, bottom_of_the_words - 6.0], 6.0);
    let high_and_low = || {
        col()
            .absolute(width - EDGE - WIDTH_OF_HIGH_AND_LOW, height - FOOT - 40.0)
            .w(WIDTH_OF_HIGH_AND_LOW)
            .items_end()
            .children(self::high_and_low(face))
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
    shape: Shape,
    [width, height]: [f32; 2],
    ink: Rgb,
    surface: Surface,
    level: impl Fn(f32) -> f32,
) -> Shape {
    let is_wet = |point: Point| point[1] < height - 0.5;
    let top: Vec<Point> = steps_across(width).map(|x| [x, height - level(x)]).collect();
    let bottom: Vec<Point> = steps_across(width).map(|x| [x, height]).collect();
    let mesh = mesh_as_a_fill_leaves_notches_in_a_tall_curve(&top, &bottom, is_wet);
    if mesh.is_empty() {
        return shape;
    }
    let color = if ink == WHITE { WATER } else { ink };
    let shape = shape.triangles(mesh, [color.alpha(if surface == Surface::Drawn { 0.17 } else { 0.2 })]);
    if surface != Surface::Drawn {
        return shape;
    }
    let wet_stretches = top.chunk_by(|&a, &b| is_wet(a) == is_wet(b)).filter(|part| part.len() > 1 && is_wet(part[0]));
    wet_stretches.fold(shape, |shape, part| shape.stroke(part.to_vec(), 1.3, color.alpha(0.3)))
}

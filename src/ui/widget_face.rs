//! What the widgets look like. Each kind has one idea from the app and leaves the rest out: his
//! words, the hours, the week, or one number.

use super::design::classic::SIDE;
use super::desk;
use super::hand::{Hand, PRINT};
use super::palette::{Rgb, WATER, WHITE, heat, rgb};
use super::parts::{Icon, family, print, style};
use super::sky::{self, Look};
use super::widget::{Kind, Spot, Tap, Widget};
use super::{widget_graph, widget_week};
use crate::barry::{Scene, lines};
use crate::place::Place;
use crate::report::{in_rows, soon};
use crate::units::Units;
use crate::weather::{Forecast, Hour};
use rune::text::measure;
use rune::tok::TextStyle;
use rune::{El, Shape, col, el, row, text};

/// Hours between two columns.
const STEP: usize = 3;
/// The least room a column takes, in points.
const COLUMN: f32 = 46.0;
/// Space around the edges.
pub const EDGE: f32 = 16.0;
/// Room for the temperature and the name of the place.
const NOW: f32 = 104.0;
/// How tall the sign with the name of a chosen place is.
pub const SIGN: f32 = 19.0;
const ROUND: f32 = 26.0;
const PIN: f32 = 14.0;
/// Between the name of a chosen place and the temperature.
const BESIDE: f32 = 9.0;
/// Room over Barry's line, as most of his hands climb to the right.
const CLIMB: f32 = 14.0;
/// What is lower than this has no room for the smaller things.
pub const LOW: f32 = 155.0;
/// What is narrower than this has no room for words beside a number.
pub const NARROW: f32 = 220.0;
/// The least of a long name that is worth showing.
pub const NAME: f32 = 72.0;
/// The size of a warning's title over a chart.
pub const WARNING: f32 = 16.0;
const WARNING_LEAST: f32 = 12.0;
/// Between a name and the words beside it.
pub const GAP: f32 = 14.0;
/// What his line gets, however long the name is.
const WORDS: f32 = 130.0;
/// Ink on a light wallpaper.
const DARK: Rgb = rgb(0x18232E);

/// Everything a drawing is made from.
pub struct Face<'a> {
    pub widget: &'a Widget,
    pub place: &'a Place,
    pub forecast: &'a Forecast,
    pub now: Hour,
    pub look: Look,
    pub size: [f32; 2],
}

/// What stands where Barry's line goes, and what a tap on it opens.
pub struct Words<'a> {
    pub hand: &'static Hand,
    pub head: Vec<String>,
    pub tail: &'a str,
    pub tap: Tap,
}

pub fn view(widget: &Widget, size: [f32; 2]) -> El {
    let Some(face) = Face::new(widget, size) else { return empty(widget, size) };
    let is_wide = size[0] >= NARROW;
    // A severe warning has to fit in one row over a chart, beside a name. If not, it gets more room.
    let row = size[0] - 2.0 * EDGE - NAME - GAP;
    let is_clear = face.warning().is_none_or(|title| print_width(title, WARNING_LEAST, 700.0) <= row);
    match widget.choice.kind() {
        Kind::Forecast if is_wide => hours(&face),
        Kind::Week if is_clear => widget_week::view(&face),
        Kind::Graph if is_clear && (is_wide || !face.is_low()) => widget_graph::view(&face),
        Kind::Barry => barry(&face),
        Kind::Forecast | Kind::Week | Kind::Graph | Kind::Small => small(&face),
    }
}

/// Marks a part as one that can be tapped.
pub fn on_tap(part: El, tap: Tap, label: String) -> El {
    part.key(tap.link()).label(label)
}

/// The whole widget, on `under`, or on the wallpaper if that is to show.
pub fn sheet(widget: &Widget, [width, height]: [f32; 2], under: impl FnOnce() -> El) -> El {
    let page = el().size(width, height).clip_rounded(ROUND);
    if widget.choice.see_through { page } else { page.child(under()) }
}

fn hand_of(widget: &Widget) -> &'static Hand {
    desk::hand(widget.desk.hand, widget.settings.always_print)
}

/// Before there is a forecast.
fn empty(widget: &Widget, size: [f32; 2]) -> El {
    let look = Look::sample(Scene::Night);
    let ink = if widget.choice.see_through { wallpaper_ink(widget) } else { look.ink() };
    let page = on_tap(sheet(widget, size, || look.draw(false)), Tap::Open, "weather not".into());
    let name = widget.place.as_ref().and_then(|place| foot_sign(widget, place, size, size[0] - 2.0 * EDGE, ink));
    let room = [size[0], size[1] - 2.0 * CLIMB - if name.is_some() { SIGN } else { 0.0 }];
    let words = if widget.place.is_some() {
        hand_of(widget).headline(&widget.desk.script.head, "", room, ink.into(), widget.desk.writing)
    } else {
        PRINT.headline(&["Tap to pick".into(), "a place".into()], "", room, ink.into(), 0)
    };
    page.child(words.absolute(0.0, CLIMB)).children(name.map(|(name, _)| name))
}

/// The name of a chosen place, as the list of cities has it: with a pin if it follows the phone. And
/// how wide that is, which is `room` at most. Nothing for a widget that goes with the app.
fn sign(widget: &Widget, place: &Place, room: f32, ink: Rgb) -> Option<(El, f32)> {
    if widget.choice.spot == Spot::App {
        return None;
    }
    let pin = place.here.then(|| Icon::Pin.draw(PIN, ink));
    let name = print_width(&place.name, 15.0, 800.0);
    let wide = (name + if pin.is_some() { PIN + 4.0 } else { 0.0 }).min(room);
    let name = print(&place.name, 15.0, 800.0, ink).shrink().truncate();
    Some((row().key("place").size(wide, SIGN).items_center().gap(4.0).child(name).children(pin), wide))
}

/// The same in the bottom right corner.
fn foot_sign(widget: &Widget, place: &Place, [width, height]: [f32; 2], room: f32, ink: Rgb) -> Option<(El, f32)> {
    let (name, wide) = sign(widget, place, room, ink)?;
    Some((name.absolute(width - EDGE - wide, height - SIGN - 9.0), wide))
}

fn wallpaper_ink(widget: &Widget) -> Rgb {
    if widget.on_light { DARK } else { WHITE }
}

impl<'a> Face<'a> {
    /// Nothing before there is a forecast.
    pub fn new(widget: &'a Widget, size: [f32; 2]) -> Option<Face<'a>> {
        let (place, forecast) = (widget.place.as_ref()?, widget.forecast.as_ref()?);
        let (now, look) = Look::over(place, forecast, widget.now);
        Some(Face { widget, place, forecast, now, look, size })
    }

    /// The next 24 hours.
    pub fn ahead(&self) -> &'a [Hour] {
        &self.forecast.hours[self.forecast.next_day(self.widget.now)]
    }

    pub fn units(&self) -> Units {
        self.widget.settings.units
    }

    pub fn hand(&self) -> &'static Hand {
        hand_of(self.widget)
    }

    pub fn is_low(&self) -> bool {
        self.size[1] < LOW
    }

    /// The ink on the sky.
    fn ink(&self) -> Rgb {
        if self.widget.choice.see_through { wallpaper_ink(self.widget) } else { self.look.ink() }
    }

    /// The ink on the dark ground of a chart.
    pub fn chart_ink(&self) -> Rgb {
        if self.widget.choice.see_through { wallpaper_ink(self.widget) } else { WHITE }
    }

    /// The colour of a temperature. The app's are pale, which a light wallpaper would swallow.
    pub fn heat(&self, celsius: f32) -> Rgb {
        let color = heat(celsius);
        if self.chart_ink() == DARK { color.mix(DARK, 0.38) } else { color }
    }

    /// The widget with nothing on it yet. It opens the app wherever nothing else is tapped.
    pub fn sheet(&self, under: impl FnOnce() -> El) -> El {
        let label = format!("weather not. {}, {}", self.place.name, self.units().temp(self.now.temp));
        on_tap(sheet(self.widget, self.size, under), Tap::Open, label)
    }

    /// The title of a severe warning, which goes before any joke.
    pub fn warning(&self) -> Option<&'a str> {
        self.forecast.alerts.iter().find(|alert| alert.severe).map(|alert| alert.title.as_str())
    }

    fn words(&self) -> Words<'a> {
        let script = &self.widget.desk.script;
        match self.warning() {
            // Print, not handwriting: this one matters.
            Some(title) => Words { hand: &PRINT, head: in_rows(title), tail: lines::SERIOUS, tap: Tap::Alerts },
            None => Words { hand: self.hand(), head: script.head.clone(), tail: &script.tail, tap: Tap::Open },
        }
    }

    /// His line in a box, with his remark under it if `below` leaves room for that.
    fn headline(&self, words: &Words, slip: &str, [width, height]: [f32; 2], climb: f32, below: f32) -> El {
        let (ink, writing) = (self.ink().into(), self.widget.desk.writing);
        let line = words.hand.headline(&words.head, slip, [width, height - below - climb], ink, writing);
        let part = el().absolute(0.0, 0.0).size(width, height).child(line.absolute(0.0, climb));
        let remark = || {
            let room = [width - SIDE - EDGE, below - EDGE / 2.0];
            words.hand.remark(words.tail, room, 0.8, ink).absolute(SIDE, height - below)
        };
        let label = format!("{} {}", words.head.join(" "), words.tail);
        on_tap(part.children((below > 0.0).then(remark)), words.tap, label)
    }

    /// The name of a chosen place, in `room` at most, and how wide it is.
    pub fn sign(&self, room: f32, ink: Rgb) -> Option<(El, f32)> {
        sign(self.widget, self.place, room, ink)
    }

    /// The temperature now and the name of the place, in the top right corner, and how wide they are.
    /// They leave room for `words`. The name of a chosen place goes first, or beside the number where
    /// it is low. There the number gives way if both do not fit.
    pub fn reading(&self, size: f32, ink: Rgb, words: f32) -> (El, f32) {
        let temp = hyphened(self.units().temp(self.now.temp));
        let number_width = measure(&temp, &[], large(size), None).0;
        let number = big(temp, size, ink);
        let most = self.size[0] - 2.0 * EDGE;
        let room = (most - words).max(NAME);
        let corner = |top: f32| col().absolute(EDGE, top).w(most).items_end().gap(3.0);
        if self.is_low() {
            let beside = room - BESIDE - number_width;
            return match self.sign(room, ink) {
                None => (corner(EDGE).child(number), number_width),
                Some((_, wide)) if beside >= wide.min(NAME) => {
                    let (name, wide) = self.sign(beside, ink).expect("it was there");
                    let both = row().items_center().gap(BESIDE).child(name).child(number);
                    (corner(10.0).child(both), wide + BESIDE + number_width)
                }
                Some((name, wide)) => (corner(12.0).child(name), wide),
            };
        }
        match self.sign(room.min(150.0), ink) {
            Some((name, wide)) => (corner(12.0).child(name).child(number), wide.max(number_width)),
            None => {
                let wide = print_width(&self.place.name, 13.0, 400.0).min(NOW);
                let name = print(&self.place.name, 13.0, 400.0, ink.alpha(0.85)).max_w(NOW).truncate();
                (corner(EDGE).child(number).child(name), wide.max(number_width))
            }
        }
    }
}

/// The title of a warning over a chart, in one row. It rather gets smaller than loses its end.
pub fn warning_row(title: &str, room: f32, ink: Rgb) -> El {
    let size = (WARNING * room / print_width(title, WARNING, 700.0)).clamp(WARNING_LEAST, WARNING);
    print(title, size, 700.0, ink).max_w(room).truncate()
}

/// How wide words are in print.
pub fn print_width(words: &str, size: f32, weight: f32) -> f32 {
    measure(words, &[], style(family::PRINT, size, weight), None).0.ceil() + 1.0
}

/// A temperature in large print.
fn big(temp: String, size: f32, ink: Rgb) -> El {
    text(hyphened(temp)).font(large(size)).color(ink.into())
}

fn large(size: f32) -> TextStyle {
    TextStyle { line_height: size, ..style(family::PRINT, size, 600.0) }
}

/// The minus sign leaves a hole at a large size.
fn hyphened(temp: String) -> String {
    temp.replace('−', "-")
}

pub fn chance(chance: Option<f32>) -> Option<String> {
    chance.filter(|&c| c >= 0.05).map(|c| format!("{:.0}%", c * 100.0))
}

/// Barry's line, the temperature and the hours ahead.
fn hours(face: &Face) -> El {
    let [width, height] = face.size;
    let (units, ink) = (face.units(), face.ink());
    let ahead = face.ahead();
    let count = (((width - 2.0 * EDGE) / COLUMN) as usize).clamp(1, ahead.len().div_ceil(STEP));
    let shown: Vec<_> = ahead.iter().step_by(STEP).take(count).collect();
    let is_low = face.is_low();
    let foot = if is_low { 10.0 } else { EDGE };
    // The lowest ones have small letters, which climb less.
    let climb = ((height - 98.0) / 3.0).clamp(4.0, CLIMB);
    // Only where it may rain at all does the chance get a line of its own.
    let is_wet = !is_low && shown.iter().any(|hour| chance(hour.chance).is_some());
    let tall = if is_wet { 56.0 } else { 41.0 };
    let zone = face.place.zone();
    let wide = (width - 2.0 * EDGE) / count as f32;
    let hours = shown.iter().enumerate().map(|(i, hour)| {
        let name = if i == 0 { "Now".to_owned() } else { units.clock(zone.hour(hour.time)) };
        let temp = units.temp(if i == 0 { face.now.temp } else { hour.temp });
        let rain = chance(hour.chance);
        let label = match &rain {
            Some(rain) => format!("{name}, {temp}, {rain} chance of rain"),
            None => format!("{name}, {temp}"),
        };
        let mut column = col()
            .items_center()
            .absolute(wide * i as f32, 0.0)
            .size(wide, tall + foot)
            .child(print(name, 12.0, 400.0, ink.alpha(0.85)))
            .child(print(temp, 17.0, 700.0, ink));
        if is_wet {
            column = column.child(print(rain.unwrap_or_default(), 11.5, 600.0, ink.alpha(0.85)));
        }
        on_tap(column, Tap::Hour(hour.time), label)
    });
    let hours = el().absolute(EDGE, height - foot - tall).size(width - 2.0 * EDGE, tall + foot).children(hours);

    // Barry gets the rest: his line, and his remark if there is room under it.
    let size = if is_low { 34.0 } else { 44.0 };
    let (reading, wide_reading) = face.reading(size, ink, WORDS);
    let room = [width - EDGE - wide_reading.max(NOW), height - foot - tall - climb / 2.0];
    let below = if room[1] >= 150.0 { 48.0 } else { 0.0 };
    face.sheet(|| face.look.draw(false))
        .child(reading)
        .child(face.headline(&face.words(), "", room, climb, below))
        .child(hours)
}

/// Nothing but his words, as big as they go.
fn barry(face: &Face) -> El {
    let [width, height] = face.size;
    let words = face.words();
    let slip = if words.tap == Tap::Alerts { "" } else { face.look.slip() };
    let ink = face.ink();
    // The name goes under everything else, or beside it where it is low.
    let is_beside = face.is_low() && width >= NARROW;
    let most = if is_beside { width * 0.35 } else { width - 2.0 * EDGE };
    let (name, wide) = foot_sign(face.widget, face.place, face.size, most, ink).unzip();
    let bottom = height - if name.is_some() && !is_beside { SIGN } else { 0.0 };
    let right = if is_beside { wide.unwrap_or(0.0) } else { 0.0 };
    let below = if height >= 215.0 && width >= NARROW { 54.0 } else { 0.0 };
    // Room for a line that climbs, or for the tails of the letters.
    let (climb, tails) = if words.hand.is_steep() { (CLIMB + 10.0, 6.0) } else { (CLIMB, 16.0) };
    let line = face.headline(&words, slip, [width - right, bottom - below - tails], climb, 0.0);
    let remark = (below > 0.0).then(|| {
        let room = [width - SIDE - EDGE, below - EDGE / 2.0];
        words.hand.remark(words.tail, room, 0.8, ink.into()).absolute(SIDE, bottom - below)
    });
    face.sheet(|| face.look.draw(false)).child(line.h(height)).children(remark).children(name)
}

/// His line and one large number, which stands in the rain of the next two hours.
fn small(face: &Face) -> El {
    const FOOT: f32 = 12.0;
    /// Room for the highest and the lowest.
    const RANGE: f32 = 42.0;
    let [width, height] = face.size;
    let (units, ink) = (face.units(), face.ink());
    let is_wide = width >= NARROW;
    let name = face.sign(if is_wide { width * 0.3 } else { width - 2.0 * EDGE }, ink).map(|(name, _)| name);
    // The title of a warning needs the room more than numbers do.
    let is_tight = !is_wide && face.is_low() && face.warning().is_some();
    // The narrowest have no room for both a name and the highest and lowest.
    let has_range = !is_tight && (width >= 130.0 || name.is_none());

    // As large as what is beside it allows.
    let temp = hyphened(units.temp(face.now.temp));
    let room = if is_wide { width * 0.3 } else { width - 2.0 * EDGE - if has_range { RANGE } else { 0.0 } };
    let share = if is_wide { 0.46 } else { 0.36 };
    let fits = 100.0 * room / measure(&temp, &[], large(100.0), None).0.max(1.0);
    let size = if is_tight { 28.0 } else { (height * share).clamp(40.0, 84.0).min(fits) };

    let ahead = face.ahead();
    let warmest = ahead.iter().map(|h| h.temp).fold(face.now.temp, f32::max);
    let coldest = ahead.iter().map(|h| h.temp).fold(face.now.temp, f32::min);
    let high = print(units.temp(warmest), 15.0, 700.0, ink);
    let low = print(units.temp(coldest), 15.0, 400.0, ink.alpha(0.85));

    let tide = soon(face.forecast, &face.now, face.widget.now).filter(|_| !face.widget.choice.see_through);
    let tide = tide.map(|soon| {
        let tall = height * 0.42;
        // The number has to stand out from it.
        sky::water(&soon.rates, [width, tall], false).opacity(0.5).absolute(0.0, height - tall)
    });
    let page = face.sheet(|| face.look.draw(false)).children(tide);
    let number = |top: f32| big(temp, size, ink).absolute(EDGE - 2.0, top);

    if is_wide {
        // The number and his line side by side.
        let sign = if name.is_some() { SIGN } else { 0.0 };
        let top = (height - size - 22.0 + sign) / 2.0;
        let left = EDGE + room;
        let words = el().absolute(left, 0.0).size(width - left, height).child(face.headline(
            &face.words(),
            "",
            [width - left, height - 8.0],
            8.0,
            0.0,
        ));
        return page
            .children(name.map(|name| name.absolute(EDGE, top - sign)))
            .child(number(top))
            .child(row().absolute(EDGE, top + size + 2.0).gap(9.0).child(high).child(low))
            .child(words);
    }
    let top = height - FOOT - size;
    let name = name.map(|name| name.absolute(EDGE, top - SIGN));
    let words_to = top - if name.is_some() { SIGN } else { 2.0 };
    let range = col().absolute(width - EDGE - RANGE, height - FOOT - 40.0).w(RANGE).items_end().child(high).child(low);
    page.child(face.headline(&face.words(), "", [width, words_to], 6.0, 0.0))
        .children(name)
        .child(number(top))
        .children(has_range.then_some(range))
}

/// Steps from the left edge to the right.
pub fn across(width: f32) -> impl Iterator<Item = f32> {
    let steps = (width / 3.0).ceil();
    (0..=steps as usize).map(move |k| width * k as f32 / steps)
}

/// A smooth line through `[x, value]` points, which goes no higher or lower than they do. Level
/// before the first and after the last.
pub fn bend(points: &[[f32; 2]], x: f32) -> f32 {
    let i = points.partition_point(|p| p[0] <= x);
    let (Some(from), Some(to)) = (i.checked_sub(1), points.get(i)) else {
        return if i == 0 { points[0][1] } else { points[points.len() - 1][1] };
    };
    let climb = |i: usize| (points[i + 1][1] - points[i][1]) / (points[i + 1][0] - points[i][0]);
    let slope = |i: usize| {
        if i == 0 || i + 1 == points.len() {
            return 0.0;
        }
        let (a, b) = (climb(i - 1), climb(i));
        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
    };
    let ([x0, a], [x1, b]) = (points[from], *to);
    let (wide, t) = (x1 - x0, (x - x0) / (x1 - x0));
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * a
        + (t3 - 2.0 * t2 + t) * wide * slope(from)
        + (3.0 * t2 - 2.0 * t3) * b
        + (t3 - t2) * wide * slope(i)
}

/// The highest and the lowest value of a line near `x`, for a label to keep clear of both.
pub fn around(line: &[[f32; 2]], x: f32) -> (f32, f32) {
    const REACH: f32 = 15.0;
    let near = line.iter().filter(|point| (point[0] - x).abs() <= REACH).map(|point| point[1]);
    near.fold((f32::MIN, f32::MAX), |(high, low), value| (high.max(value), low.min(value)))
}

/// Rain as water that rises from the bottom edge. `level` says how high it stands, in points. A `line`
/// along the top would run through numbers that stand in the water.
pub fn water(shape: Shape, [width, height]: [f32; 2], ink: Rgb, line: bool, level: impl Fn(f32) -> f32) -> Shape {
    let surface: Vec<[f32; 2]> = across(width).map(|x| [x, height - level(x)]).collect();
    let is_wet = |pair: &[[f32; 2]]| pair.iter().any(|p| p[1] < height - 0.5);
    let mut mesh = Vec::new();
    for pair in surface.windows(2).filter(|pair| is_wet(pair)) {
        let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
        mesh.extend([[x0, y0], [x0, height], [x1, height], [x0, y0], [x1, height], [x1, y1]]);
    }
    if mesh.is_empty() {
        return shape;
    }
    let color = if ink == WHITE { WATER } else { ink };
    let shape = shape.triangles(mesh, [color.alpha(if line { 0.17 } else { 0.2 })]);
    if !line {
        return shape;
    }
    // Where it is dry, the line would run along the bottom.
    surface
        .chunk_by(|a, b| is_wet(&[*a]) == is_wet(&[*b]))
        .filter(|part| part.len() > 1 && is_wet(part))
        .fold(shape, |shape, part| shape.stroke(part.to_vec(), 1.3, color.alpha(0.3)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ribbon_meets_every_day_and_stays_between_them() {
        let points = [[10.0, 3.0], [20.0, 9.0], [30.0, 9.0], [40.0, -2.0], [50.0, 4.0]];
        for [x, value] in points {
            assert!((bend(&points, x) - value).abs() < 0.001);
        }
        for pair in points.windows(2) {
            let (low, high) = (pair[0][1].min(pair[1][1]), pair[0][1].max(pair[1][1]));
            for k in 0..=10 {
                let value = bend(&points, pair[0][0] + k as f32);
                assert!((low - 0.001..=high + 0.001).contains(&value), "{value}");
            }
        }
        assert_eq!((bend(&points, 0.0), bend(&points, 99.0)), (3.0, 4.0));
    }
}

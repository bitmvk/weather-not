//! The widgets as pages of Teletext: a blue row with the place and the temperature, and under it what
//! the kind is about.

use super::picture::{SIZE, heat, range, weather};
use super::{BLACK, BLUE, CYAN, GREEN, Grid, RED, WHITE, YELLOW};
use crate::barry::lines;
use crate::ui::face::{Face, NARROW, Part, chance, on_tap, sheet};
use crate::ui::palette::Rgb;
use crate::ui::widget::{Kind, Spot, Tap, Widget};
use crate::weather::{HOUR, Hour, Sky, sun};
use rune::{El, Shape, canvas, col, el, row};

/// Space at the sides, clear of the round corners.
const SIDE: f32 = 16.0;
/// The height of the blue row.
const HEAD: f32 = 28.0;
/// The size of plain writing.
const PLAIN: Grid = Grid { letter: 8.4 };
/// The narrowest letter anyone can read.
const LEAST: f32 = 4.6;
/// The least height of a day or an hour in a table.
const LINE: f32 = 20.0;
/// The least width of a day or an hour in a row of them.
const COLUMN: f32 = 46.0;
/// The height of a warning over a table.
const ALARM: f32 = 34.0;

pub fn view(widget: &Widget, size: [f32; 2]) -> El {
    let Some(face) = Face::new(widget, size) else { return empty(widget, size) };
    let is_wide = size[0] >= NARROW;
    // On a low one, a severe warning leaves no room for a chart.
    let is_clear = face.warning().is_none() || !face.is_low();
    match widget.choice.kind() {
        Kind::Forecast if is_wide => forecast(&face),
        Kind::Week if is_clear => table(&face, face.week()),
        Kind::Hours if is_clear => table(&face, face.hours()),
        Kind::Graph if is_clear => graph(&face),
        Kind::Barry => barry(&face),
        Kind::Forecast | Kind::Week | Kind::Hours | Kind::Graph | Kind::Small => small(&face),
    }
}

/// Before there is a forecast.
fn empty(widget: &Widget, [width, height]: [f32; 2]) -> El {
    let page = on_tap(sheet(widget, [width, height], ground), Tap::Open, "weather not".into());
    let pick = ["Tap to pick".to_owned(), "a place".to_owned()];
    let head = if widget.place.is_some() { &widget.desk.script.head[..] } else { &pick[..] };
    let name = widget.place.as_ref().filter(|_| widget.choice.spot != Spot::App);
    let top = if name.is_some() { HEAD } else { 0.0 };
    let words = headline(widget, head, [width - 2.0 * SIDE, height - top - 16.0]).absolute(SIDE, top + 8.0);
    page.children(name.map(|place| banner(widget, &place.name, "", width))).child(words)
}

fn ground() -> El {
    el().absolute(0.0, 0.0).w_full().h_full().fill(BLACK.into())
}

/// One of the colours, darker where it stands on a light wallpaper.
fn ink(widget: &Widget, color: Rgb) -> Rgb {
    match color {
        _ if !(widget.choice.see_through && widget.on_light) => color,
        WHITE => BLACK,
        color => color.mix(BLACK, 0.55),
    }
}

/// The blue row at the top. A long name gets narrower letters, and goes before the temperature.
fn banner(widget: &Widget, name: &str, temp: &str, width: f32) -> El {
    let count = |words: &str| words.chars().count() as f32;
    let room = (width - 2.0 * SIDE) / PLAIN.letter;
    let temp = if width < NARROW && count(name) + 1.0 + count(temp) > room { "" } else { temp };
    let beside = if temp.is_empty() { 0.0 } else { count(temp) + 1.0 };
    let g = Grid { letter: ((room - beside) / count(name).max(1.0) * PLAIN.letter).clamp(5.6, PLAIN.letter) };
    let mut name = g.tall(name, YELLOW).grow(1.0).min_w(0.0).truncate();
    if widget.choice.spot != Spot::App {
        name = name.key("place");
    }
    row()
        .absolute(0.0, 0.0)
        .size(width, HEAD)
        .px(SIDE)
        .gap(PLAIN.letter)
        .items_center()
        .fill(BLUE.into())
        .child(name)
        .children((!temp.is_empty()).then(|| PLAIN.tall(temp, WHITE)))
}

/// Words cut into rows, and how wide a letter is so that they fill the room they have.
struct Setting {
    rows: Vec<String>,
    letter: f32,
    is_tall: bool,
}

impl Setting {
    /// The largest that fits. Barry's own rows stay as they are unless that costs too much.
    fn new(head: &[String], room: [f32; 2]) -> Setting {
        let own = Setting::largest(room, |_| head.to_vec());
        let other = Setting::filling(&head.join(" "), room);
        own.filter(|own| own.letter >= other.letter * 0.65).unwrap_or(other)
    }

    /// The largest that fits, in whatever rows that takes. The least one if none does.
    fn filling(words: &str, room: [f32; 2]) -> Setting {
        let least = || Setting { rows: wrap(words, (room[0] / LEAST) as usize), letter: LEAST, is_tall: false };
        Setting::largest(room, |columns| wrap(words, columns)).unwrap_or_else(least)
    }

    /// The largest that fits, with the rows that `cut` makes for a number of columns.
    fn largest([width, height]: [f32; 2], cut: impl Fn(usize) -> Vec<String>) -> Option<Setting> {
        (0..).map(|step| 34.0 - step as f32 * 0.4).take_while(|&letter| letter >= LEAST).find_map(|letter| {
            let columns = (width / letter) as usize;
            let rows = cut(columns);
            let is_tall = [true, false].into_iter().find(|&is_tall| {
                let each = if is_tall { letter / 0.3 } else { letter / 0.6 * 1.05 };
                rows.len() as f32 * each <= height
            })?;
            rows.iter().all(|row| row.chars().count() <= columns).then_some(Setting { rows, letter, is_tall })
        })
    }

    fn draw(&self, ink: impl Fn(usize) -> Rgb) -> El {
        let g = Grid { letter: self.letter };
        let rows = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| if self.is_tall { g.tall(row, ink(i)) } else { g.big(row, 1.0, ink(i)) });
        col().children(rows)
    }
}

/// Breaks words into rows of so many letters. A longer word gets a row to itself.
fn wrap(words: &str, columns: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        match rows.last_mut() {
            Some(row) if row.chars().count() + 1 + word.chars().count() <= columns => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.push(word.to_owned()),
        }
    }
    rows
}

/// Barry's rows in changing colours, as large as they fit.
fn headline(widget: &Widget, head: &[String], [width, height]: [f32; 2]) -> El {
    let color = |i: usize| ink(widget, if i.is_multiple_of(2) { WHITE } else { YELLOW });
    col().size(width, height).justify_center().child(Setting::new(head, [width, height]).draw(color))
}

/// A severe warning, on red.
fn alarm(title: &str, [width, height]: [f32; 2]) -> El {
    let words = Setting::filling(title, [width - 2.0 * SIDE, height - 6.0]).draw(|_| WHITE);
    on_tap(col().size(width, height).px(SIDE).justify_center().fill(RED.into()).child(words), Tap::Alerts, title.into())
}

/// What Barry says in a box, with his remark where there is room for it, or a severe warning.
fn words(face: &Face, [left, top]: [f32; 2], [width, height]: [f32; 2]) -> El {
    let (title, script) = (face.warning(), &face.widget.desk.script);
    let tail = if title.is_some() { lines::SERIOUS } else { &script.tail };
    let inner = width - 2.0 * SIDE;
    let rows = wrap(tail, (inner / PLAIN.letter) as usize);
    let tall = rows.len() as f32 * 15.0;
    let has_remark = tall < height * 0.4 && height - tall > 64.0;
    let below = if has_remark { tall + 14.0 } else { 0.0 };
    let remark = has_remark.then(|| {
        let rows = rows.into_iter().map(|row| PLAIN.say(row, ink(face.widget, CYAN)).h(15.0));
        col().absolute(SIDE, height - below).children(rows)
    });
    let part = el().absolute(left, top).size(width, height);
    match title {
        Some(title) => part.child(alarm(title, [width, height - below])).children(remark),
        None => {
            let line = headline(face.widget, &script.head, [inner, height - below - 8.0]).absolute(SIDE, 4.0);
            on_tap(part, Tap::Open, format!("{} {tail}", script.head.join(" "))).child(line).children(remark)
        }
    }
}

/// Blocks bring their own ground to a light wallpaper, as they keep their colours.
fn boxed(face: &Face, blocks: El) -> El {
    if ink(face.widget, WHITE) == WHITE { blocks } else { el().px(3.0).py(2.0).fill(BLACK.into()).child(blocks) }
}

/// The weather in blocks.
fn picture(face: &Face, sky: Sky, dark: bool, block: f32) -> El {
    boxed(face, weather(sky, dark, block))
}

fn header(face: &Face) -> El {
    banner(face.widget, &face.place.name, &face.units().temp(face.now.temp), face.size[0])
}

/// The blue row, for a kind that has it only to name a place that was chosen.
fn chosen(face: &Face) -> Option<El> {
    (face.widget.choice.spot != Spot::App).then(|| banner(face.widget, &face.place.name, "", face.size[0]))
}

/// His line and the hours ahead.
fn forecast(face: &Face) -> El {
    const STEP: usize = 3;
    let [width, height] = face.size;
    let units = face.units();
    let color = |color| ink(face.widget, color);
    let ahead = face.ahead();
    let count = (((width - 2.0 * SIDE) / COLUMN) as usize).clamp(1, ahead.len().div_ceil(STEP));
    let shown: Vec<&Hour> = ahead.iter().step_by(STEP).take(count).collect();
    let is_wet = !face.is_low() && shown.iter().any(|hour| chance(hour.chance).is_some());
    let tall = if is_wet { 66.0 } else { 50.0 };
    let wide = (width - 2.0 * SIDE) / count as f32;
    let zone = face.place.zone();
    let hours = shown.iter().enumerate().map(|(i, hour)| {
        let name = if i == 0 { "Now".to_owned() } else { units.clock(zone.hour(hour.time)) };
        let temp = units.temp(if i == 0 { face.now.temp } else { hour.temp });
        let rain = chance(hour.chance);
        let label = match &rain {
            Some(rain) => format!("{name}, {temp}, {rain} chance of rain"),
            None => format!("{name}, {temp}"),
        };
        let column = col()
            .absolute(SIDE + wide * i as f32, height - tall)
            .size(wide, tall)
            .child(PLAIN.say(name, color(GREEN)).h(16.0))
            .child(PLAIN.tall(temp, color(WHITE)))
            .children(is_wet.then(|| PLAIN.say(rain.unwrap_or_default(), color(CYAN)).h(16.0)));
        on_tap(column, Tap::Hour(hour.time), label)
    });
    face.sheet(ground)
        .child(header(face))
        .child(words(face, [0.0, HEAD], [width, height - HEAD - tall]))
        .children(hours)
}

/// Nothing but his words.
fn barry(face: &Face) -> El {
    let [width, height] = face.size;
    let name = chosen(face);
    let top = if name.is_some() { HEAD } else { 0.0 };
    face.sheet(ground).children(name).child(words(face, [0.0, top], [width, height - top]))
}

/// His line, the temperature and a picture of the weather.
fn small(face: &Face) -> El {
    let [width, height] = face.size;
    let name = chosen(face);
    let top = if name.is_some() { HEAD } else { 0.0 };
    let room = height - top;
    let temp = face.units().temp(face.now.temp);
    let letters = temp.chars().count() as f32;
    let number = |times: f32| PLAIN.big(&temp, times, ink(face.widget, WHITE));
    let is_dark = sun::height(face.place.lat, face.place.lon, face.widget.now).0 < 0.0;
    let page = face.sheet(ground).children(name);
    if width >= NARROW {
        // Side by side.
        let left = width * 0.36;
        let times = ((left - SIDE) / (letters + 0.5) / PLAIN.letter).min(3.0);
        let block = ((room - times * 15.0 - 26.0) / SIZE[1] as f32).clamp(1.5, 5.0);
        let part = col()
            .absolute(SIDE, top)
            .size(left - SIDE, room)
            .items_start()
            .justify_center()
            .gap(6.0)
            .child(picture(face, face.now.sky, is_dark, block))
            .child(number(times));
        return page.child(part).child(words(face, [left, top], [width - left, room]));
    }
    // A warning needs the room more than the number does.
    let is_tight = room < 100.0 || (face.is_low() && face.warning().is_some());
    let has_picture = !is_tight && width >= 130.0;
    let most = (width - 2.0 * SIDE - if has_picture { 52.0 } else { 0.0 }) / letters / PLAIN.letter;
    let times = if is_tight { 1.5 } else { most.min(3.0) };
    let foot = times * 15.0 + 16.0;
    let number = number(times).absolute(SIDE, height - foot + 2.0);
    let picture = has_picture.then(|| {
        let picture = picture(face, face.now.sky, is_dark, 2.6);
        picture.absolute(width - SIDE - 2.6 * SIZE[0] as f32, height - foot + (foot - 14.0 - 31.0) / 2.0)
    });
    page.child(words(face, [0.0, top], [width, room - foot])).child(number).children(picture)
}

/// Days or hours: one under the other where it is tall, side by side where it is wide.
fn table(face: &Face, mut parts: Vec<Part>) -> El {
    let [width, height] = face.size;
    let warning = face.warning();
    let top = HEAD + if warning.is_some() { ALARM } else { 0.0 };
    let lines = (((height - top - 6.0) / LINE) as usize).min(parts.len());
    let columns = (((width - 2.0 * SIDE) / COLUMN) as usize).min(parts.len());
    let is_table = lines >= columns;
    parts.truncate(lines.max(columns).max(1));
    let warmest = parts.iter().map(|part| part.high).fold(f32::MIN, f32::max);
    let coldest = parts.iter().map(|part| part.low.unwrap_or(part.high)).fold(f32::MAX, f32::min);
    // The bar of the coldest hour has a block too.
    let coldest = if parts[0].low.is_some() { coldest } else { coldest - ((warmest - coldest) * 0.2).max(1.0) };
    let page = face
        .sheet(ground)
        .child(header(face))
        .children(warning.map(|title| alarm(title, [width, ALARM]).absolute(0.0, HEAD)));
    let count = parts.len() as f32;
    let tall = if is_table { (height - top - 6.0) / count } else { height - top - 6.0 };
    let wide = if is_table { width - 2.0 * SIDE } else { (width - 2.0 * SIDE) / count };
    page.children(parts.into_iter().enumerate().map(|(i, part)| {
        let (view, x, y) = if is_table {
            (line(face, &part, [coldest, warmest], [wide, tall]), 0.0, tall * i as f32)
        } else {
            (column(face, &part, tall), wide * i as f32, 0.0)
        };
        on_tap(view.absolute(SIDE + x, top + 2.0 + y).size(wide, tall), part.tap, part.label)
    }))
}

/// A row of the table: the name, the sky, the chance of rain, and the temperatures as a bar.
fn line(face: &Face, part: &Part, ends: [f32; 2], [width, tall]: [f32; 2]) -> El {
    /// The widths of the columns, in letters.
    const NAME: f32 = 6.0;
    const RAIN: f32 = 4.0;
    const TEMP: f32 = 4.0;
    let units = face.units();
    let color = |color| ink(face.widget, color);
    let is_wide = width + 2.0 * SIDE >= NARROW;
    let block = (tall - 4.0).min(24.0) / SIZE[1] as f32;
    let sky = if width >= 130.0 { SIZE[0] as f32 * block + 6.0 } else { 0.0 };
    // Where there is little room, the letters fill it.
    let low = if part.low.is_some() { TEMP } else { 0.0 };
    let g = Grid { letter: PLAIN.letter.min((tall - 1.0) * 0.3).min((width - sky) / (NAME + low + TEMP)) };
    let cell =
        |columns: f32, words: String, ink: Rgb| row().w(g.x(columns)).justify_end().child(g.tall(words, color(ink)));
    let bar = is_wide.then(|| {
        let room = width - sky - g.x(NAME + RAIN + low + 3.0 + TEMP) - 6.0;
        let bar = range(part.low.unwrap_or(ends[0]), part.high, ends, [room, (tall * 0.45).min(14.0)]);
        boxed(face, bar).ml(g.letter)
    });
    row()
        .items_center()
        .child(el().w(g.x(NAME)).child(g.tall(&part.name, color(YELLOW))))
        .children((sky > 0.0).then(|| el().w(sky).child(picture(face, part.sky, part.is_dark, block))))
        .children(is_wide.then(|| cell(RAIN, chance(part.chance).unwrap_or_default(), CYAN)))
        .children(part.low.map(|low| cell(TEMP + if is_wide { 1.0 } else { 0.0 }, units.temp(low), CYAN)))
        .children(bar)
        .child(el().grow(1.0))
        .child(cell(TEMP, units.temp(part.high), WHITE))
}

/// One beside others: the same from the top down.
fn column(face: &Face, part: &Part, tall: f32) -> El {
    let units = face.units();
    let color = |color| ink(face.widget, color);
    let low = if part.low.is_some() { 20.0 } else { 0.0 };
    let rain = (tall >= 98.0 + low).then(|| PLAIN.say(chance(part.chance).unwrap_or_default(), color(CYAN)).h(16.0));
    let sky = (tall >= 68.0 + low).then(|| picture(face, part.sky, part.is_dark, 2.0));
    let numbers = if tall >= 80.0 + low { PLAIN } else { Grid { letter: 6.5 } };
    col()
        .items_center()
        .justify_center()
        .gap(3.0)
        .child(PLAIN.say(&part.name, color(YELLOW)).h(16.0))
        .children(sky)
        .child(numbers.tall(units.temp(part.high), color(WHITE)))
        .children(part.low.map(|low| numbers.tall(units.temp(low), color(CYAN))))
        .children(rain)
}

/// The next 24 hours as piles of blocks, coloured by how warm they are, that stand in the rain.
fn graph(face: &Face) -> El {
    /// The height of a row of plain writing.
    const ROW: f32 = 17.0;
    const BLOCK: f32 = 5.0;
    let [width, height] = face.size;
    let units = face.units();
    let color = |color| ink(face.widget, color);
    let is_wide = width >= NARROW;
    let hours = face.ahead();
    let hours = if is_wide { hours } else { &hours[..hours.len().min(13)] };
    let coldest = hours.iter().map(|hour| hour.temp).fold(face.now.temp, f32::min);
    let warmest = hours.iter().map(|hour| hour.temp).fold(face.now.temp, f32::max);
    let wettest = hours.iter().filter_map(|hour| hour.chance).fold(0.0, f32::max);

    let is_snow = hours.iter().any(|hour| hour.snow >= 0.1);

    let mut top = HEAD;
    let mut page = face.sheet(ground).child(header(face));
    if let Some(title) = face.warning() {
        page = page.child(alarm(title, [width, ALARM]).absolute(0.0, top));
        top += ALARM;
    } else if is_wide && height >= 215.0 {
        let comment = &face.widget.desk.script.hours;
        let rows = wrap(comment, ((width - 2.0 * SIDE) / PLAIN.letter) as usize);
        let tall = rows.len() as f32 * 15.0 + 6.0;
        let rows = rows.into_iter().map(|row| PLAIN.say(row, color(CYAN)).h(15.0));
        let part = col().absolute(SIDE, top + 6.0).size(width - 2.0 * SIDE, tall).children(rows);
        page = page.child(on_tap(part, Tap::Open, comment.clone()));
        top += tall;
    }

    let fact = |name: &str, value: String, ink: Rgb| {
        let name = (width >= 300.0).then(|| PLAIN.say(name, color(GREEN)));
        row().gap(PLAIN.letter).children(name).child(PLAIN.say(value, color(ink)))
    };
    let facts = row()
        .absolute(SIDE, top + 5.0)
        .size(width - 2.0 * SIDE, ROW)
        .gap(2.0 * PLAIN.letter)
        .child(fact("High", units.temp(warmest), YELLOW))
        .child(fact("Low", units.temp(coldest), WHITE))
        .children(
            chance(Some(wettest))
                .filter(|_| width >= 130.0)
                .map(|rain| fact(if is_snow { "Snow" } else { "Rain" }, rain, CYAN)),
        );
    top += ROW + 9.0;

    let deep = height - top - ROW - 6.0;
    let blocks = (deep / BLOCK).max(2.0);
    let step = (width - 2.0 * SIDE) / hours.len() as f32;
    let zone = face.place.zone();
    // The lowest pile is not empty, and a day that hardly changes looks like one.
    let degrees = (warmest - coldest).max(4.0) / (blocks * 0.7);
    let mut shape = Shape::new();
    for (i, hour) in hours.iter().enumerate() {
        let temp = if i == 0 { face.now.temp } else { hour.temp };
        let pile = (blocks * 0.3 + (temp - coldest) / degrees).round() as usize;
        let wet = (hour.wetness() * blocks * 0.28).ceil() as usize;
        // Daylight is a line under them.
        if sun::height(face.place.lat, face.place.lon, hour.time + HOUR / 2).0 > 0.0 {
            shape = shape.rounded_rect([i as f32 * step, deep + 1.0, step, 2.5], 0.0, color(YELLOW).into());
        }
        for k in 0..pile {
            let ground = if k < wet { BLUE } else { color(heat(coldest + (k as f32 + 0.5 - blocks * 0.3) * degrees)) };
            let spot = [i as f32 * step, deep - (k + 1) as f32 * BLOCK, step - 2.0, BLOCK - 1.2];
            shape = shape.rounded_rect(spot, 0.0, ground.into());
        }
    }
    let names = hours.iter().enumerate().step_by(6).filter_map(|(i, hour)| {
        let name = if i == 0 { "Now".to_owned() } else { units.clock(zone.hour(hour.time)) };
        let left = SIDE + i as f32 * step;
        let fits = left + PLAIN.x(name.chars().count() as f32) <= width - 6.0;
        fits.then(|| PLAIN.say(name, color(YELLOW)).absolute(left, height - ROW - 3.0))
    });
    let taps = hours.chunks(3).enumerate().map(|(i, part)| {
        let name = if i == 0 { "Now".to_owned() } else { units.clock(zone.hour(part[0].time)) };
        let zone = el().absolute(SIDE + (i * 3) as f32 * step, top).size(part.len() as f32 * step, height - top);
        on_tap(zone, Tap::Hour(part[0].time), format!("{name}, {}", units.temp(part[0].temp)))
    });
    page.child(facts)
        .child(canvas(shape).absolute(SIDE, top).size(width - 2.0 * SIDE, deep + 4.0))
        .children(names)
        .children(taps)
}

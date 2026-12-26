use super::block::{Block, columns_of_large_degrees, count};
use super::headline::Lines;
use super::paper::{Column, Inks, Paper, Row};
use super::scene::Scene as Picture;
use super::signs::Sheet;
use super::skies;
use super::stage::still;
use super::tables::{BARRY, bar_from_to};
use super::widget_graph::graph;
use crate::barry::{Scene, read_aloud};
use crate::report::Headline;
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::album::Album;
use crate::ui::design::sight::{Sight, Weather};
use crate::ui::design::wrapping::wrap;
use crate::ui::face::{Face, LEAST_WIDTH_OF_AN_HOUR, Part, SPACE_AT_THE_SIDES, on_tap, sheet, temperatures_of};
use crate::ui::widget::{Kind, Tap, Widget};
use crate::units::Extent;
use rune::{El, el};

const ROWS_FOR_A_PICTURE: usize = 7;

pub fn view(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else {
        return without_a_forecast(widget, size, pixels_per_point);
    };
    let slip = Slip::new(widget, size, &Sight::of_report(&face.report), pixels_per_point);
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(&face, slip),
        Kind::Week => table(&face, slip, face.week()),
        Kind::Hours => table(&face, slip, face.hours()),
        Kind::Graph => graph(&face, slip),
        Kind::Barry => barry(&face, slip),
        Kind::Forecast | Kind::Small => small(&face, slip),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub columns: [Column; 2],
    pub rows: [Row; 2],
}

impl Area {
    pub fn wide(&self) -> usize {
        self.columns[1].saturating_sub(self.columns[0])
    }

    pub fn tall(&self) -> usize {
        self.rows[1].saturating_sub(self.rows[0])
    }

    fn above(self, row: Row) -> Area {
        Area { rows: [self.rows[0], row], ..self }
    }

    fn below(self, row: Row) -> Area {
        Area { rows: [row, self.rows[1]], ..self }
    }

    fn after(self, column: Column) -> Area {
        Area { columns: [column.min(self.columns[1]), self.columns[1]], ..self }
    }
}

pub struct Slip {
    size: [f32; 2],
    is_on_the_wallpaper: bool,
    pub block: Block,
    pub top: f32,
    behind: Vec<El>,
    zones: Vec<El>,
    album: Album,
    pub free: Area,
}

impl Slip {
    fn new(widget: &Widget, [width, height]: [f32; 2], sight: &Sight, pixels_per_point: PixelsPerPoint) -> Slip {
        const LEAST_ABOVE_AND_BELOW: f32 = 5.0;
        let paper = Paper::of_a_widget(Inks::of_a_widget(widget, sight), width, pixels_per_point);
        let rows = (((height - 2.0 * LEAST_ABOVE_AND_BELOW) / paper.tall(1)) as usize).max(1);
        let top = ((height - paper.tall(rows)) / 2.0).max(0.0);
        let mut slip = Slip {
            size: [width, height],
            is_on_the_wallpaper: widget.choice.see_through,
            block: Block::new(paper, rows),
            top: (top * pixels_per_point).floor() / pixels_per_point,
            behind: Vec::new(),
            zones: Vec::new(),
            album: Album::default(),
            free: Area { columns: [paper.first, paper.end], rows: [0, rows] },
        };
        if let Some(place) = widget.place_to_name() {
            let name = paper
                .say(&place.name, paper.inks.black)
                .key("place")
                .absolute(SPACE_AT_THE_SIDES, slip.top)
                .size((width - 2.0 * SPACE_AT_THE_SIDES).max(0.0), paper.tall(1))
                .truncate();
            slip.behind.push(name);
            slip.free = slip.free.below(1);
        }
        slip
    }

    fn y(&self, row: Row) -> f32 {
        self.top + self.block.paper.tall(row)
    }

    pub fn tap(&mut self, area: Area, tap: Tap, label: String) {
        let paper = &self.block.paper;
        let [left, right] = area.columns.map(|column| paper.x(column));
        let top = if area.rows[0] == 0 { 0.0 } else { self.y(area.rows[0]) };
        let bottom = if area.rows[1] >= self.block.rows() { self.size[1] } else { self.y(area.rows[1]) };
        let zone = el().absolute(left, top).size((right - left).max(0.0), (bottom - top).max(0.0));
        self.zones.push(on_tap(zone, tap, label));
    }

    pub fn zone(&self, [left, right]: [f32; 2], top: Row) -> El {
        let y = self.y(top);
        el().absolute(left, y).size(right - left, self.size[1] - y)
    }

    pub fn add_zones(&mut self, zones: impl IntoIterator<Item = El>) {
        self.zones.extend(zones);
    }

    pub fn print_behind(&mut self, field: Sheet, name: &str, at: [usize; 2]) {
        let paper = self.block.paper;
        let view = field.print(&self.album, name, paper.letter.smaller(paper.finer()));
        self.put_behind(view, at);
    }

    fn put_behind(&mut self, view: El, [column, row]: [usize; 2]) {
        self.behind.push(el().absolute(self.block.paper.x(column), self.y(row)).child(view));
    }

    fn number(&mut self, temperature: String, area: Area) {
        let paper = self.block.paper;
        let finer = paper.finer();
        let picture = Picture {
            weather: Weather::Clear,
            is_night: false,
            inks: paper.inks,
            temperature,
            size: [area.wide() * finer, area.tall() * finer],
        };
        self.print_behind(picture.draw_only_the_number(), "number", [area.columns[0], area.rows[0]]);
    }

    fn picture(&mut self, sight: &Sight, temperature: String, rows: [Row; 2]) {
        let paper = self.block.paper;
        let finer = paper.finer();
        let picture = Picture {
            weather: sight.weather,
            is_night: sight.is_dark,
            inks: paper.inks,
            temperature,
            size: [paper.columns * finer, (rows[1] - rows[0]) * finer],
        };
        let view = still(picture, &paper, &self.album);
        self.put_behind(view, [0, rows[0]]);
    }

    fn ground(&self) -> El {
        const FIRST_STRIPE: Row = 2;
        let paper = self.block.paper;
        let rows = paper.rows_to_cover(self.size[1]) + 1;
        el().absolute(0.0, 0.0)
            .size(self.size[0], self.size[1])
            .fill(paper.inks.paper.into())
            .child(paper.stripes_and_holes(rows, FIRST_STRIPE).absolute(0.0, self.top))
    }

    fn finish(self, page: impl FnOnce(&dyn Fn() -> El) -> El) -> El {
        let page = page(&|| self.ground());
        let words = self.block.print(&self.album, "words").absolute(0.0, self.top);
        page.children(self.behind).child(words).children(self.zones)
    }

    pub fn on_a_page_that_opens_the_app(self, face: &Face) -> El {
        self.finish(|ground| face.sheet_that_opens_the_app(ground))
    }

    pub fn alarm(&mut self, area: Area, title: &str, remark: Option<&str>) {
        let paper = self.block.paper;
        let ink = paper.inks.on_black;
        let [from, to] = [area.columns[0], area.columns[1]];
        let room = [area.wide().saturating_sub(2), area.tall()];
        let is_boxed = area.tall() >= 5 && area.wide() >= 14;
        let room = if is_boxed { [room[0].saturating_sub(2), room[1] - 2] } else { room };
        let remark = remark.map(|remark| wrap(remark, room[0].max(1))).unwrap_or_default();
        let title_of = |rows: usize| Lines::as_large_as_fit(&[title.to_owned()], [room[0], rows], 3);
        let beside_a_remark = title_of(room[1].saturating_sub(remark.len())).filter(|_| !remark.is_empty());
        let (lines, remark) = match beside_a_remark {
            Some(lines) => (lines, remark),
            None => {
                (title_of(room[1]).unwrap_or_else(|| Lines::on_a_page(&[title.to_owned()], room[0].max(1))), vec![])
            }
        };
        let ground = el().size(paper.wide(area.wide()), paper.tall(area.tall())).fill(paper.inks.red.into());
        self.put_behind(ground, [from, area.rows[0]]);
        let ink_of_the_paper =
            std::mem::replace(&mut self.block.paper, paper.with_inks(Inks { black: ink, ..paper.inks }));
        if is_boxed {
            self.block.boxed([from, to], [area.rows[0], area.rows[1] - 1], ink);
        }
        let left = from + if is_boxed { 2 } else { 1 };
        let spare = area.tall().saturating_sub(lines.rows() + remark.len());
        let first = area.rows[0] + spare / 2;
        lines.say(&mut self.block, [left, first]);
        for (i, row) in remark.iter().enumerate() {
            self.block.say([left, first + lines.rows() + i], row, ink);
        }
        self.block.paper = ink_of_the_paper;
        self.tap(area, Tap::Alerts, title.to_owned());
    }

    pub fn alarm_above_the_chart(&mut self, face: &Face) {
        let Some(title) = face.warning() else { return };
        const BESIDE_THE_TITLE: usize = 2;
        let rows = wrap(title, self.free.wide().saturating_sub(BESIDE_THE_TITLE).max(1)).len();
        let end = (self.free.rows[0] + rows).min(self.free.rows[1]);
        self.alarm(self.free.above(end), title, None);
        self.free = self.free.below(end);
    }

    fn words(&mut self, area: Area, head: &[String], remark: Option<&str>, most_times: usize) {
        let paper = self.block.paper;
        let (Inks { black, red, .. }, [left, top]) = (paper.inks, [area.columns[0], area.rows[0]]);
        let (wide, tall) = (area.wide().max(1), area.tall());
        let remark = remark.map(|remark| wrap(remark, wide.saturating_sub(1).max(1))).unwrap_or_default();
        let has_room_for_the_name = wide > count(BARRY);
        let under_the_name = |rows_of_the_remark: usize| {
            let rows = tall.checked_sub(1 + rows_of_the_remark)?;
            Lines::as_large_as_fit(head, [wide, rows], most_times).filter(|lines| lines.times > 1)
        };
        let with_the_remark = under_the_name(remark.len());
        let without_it = || under_the_name(0);
        let say_the_remark = |block: &mut Block, first: Row| {
            for (i, row) in remark.iter().enumerate() {
                block.say([left, first + i], row, black);
            }
            if let Some(last) = remark.last() {
                block.draw([left + count(last) + 1, first + remark.len() - 1], "_", red);
            }
        };
        let after_the_name = wrap(&format!("{BARRY} {}", head.join(" ")), wide);
        let fits_beside_the_name = |rows: usize| has_room_for_the_name && after_the_name.len() + rows <= tall;
        let say_beside_the_name = |block: &mut Block| {
            block.draw([left, top], BARRY, red);
            for (i, row) in after_the_name.iter().enumerate() {
                match row.strip_prefix(BARRY) {
                    Some(rest) if i == 0 => block.say([left + count(BARRY) + 1, top], rest.trim_start(), black),
                    _ => block.say([left, top + i], row, black),
                }
            }
        };
        let large = with_the_remark.map(|lines| (lines, true)).or_else(|| {
            let is_all_said_in_plain_letters = fits_beside_the_name(remark.len());
            without_it().filter(|_| !is_all_said_in_plain_letters).map(|lines| (lines, false))
        });
        if let Some((lines, has_remark)) = large.filter(|_| has_room_for_the_name) {
            self.block.draw([left, top], BARRY, red);
            lines.say(&mut self.block, [left, top + 1]);
            if has_remark {
                say_the_remark(&mut self.block, top + 1 + lines.rows());
            }
        } else if fits_beside_the_name(remark.len()) {
            say_beside_the_name(&mut self.block);
            say_the_remark(&mut self.block, top + after_the_name.len());
        } else if fits_beside_the_name(0) {
            say_beside_the_name(&mut self.block);
        } else if let Some(lines) = Lines::as_large_as_fit(head, [wide, tall], most_times) {
            lines.say(&mut self.block, [left, top]);
        } else {
            for (i, words) in wrap(&head.join(" "), wide).iter().take(tall).enumerate() {
                self.block.say([left, top + i], words, black);
            }
        }
    }

    fn headline(&mut self, face: &Face, zone: Area, area: Area, most_times: usize) {
        match face.report.headline() {
            Headline::Warning { title, remark } => self.alarm(area, title, Some(remark)),
            Headline::Barry { rows, remark } => {
                self.words(area, rows, Some(remark), most_times);
                self.tap(zone, Tap::Open, read_aloud(rows, remark));
            }
        }
    }

    fn number_and_words(&mut self, face: &Face, area: Area) {
        const MOST_TIMES: usize = 3;
        const TALLEST_NUMBER: usize = 6;
        const LEAST_WORDS: usize = 6;
        const LEAST_NUMBER: usize = 3;
        let temperature = face.temperature_now();
        let sight = Sight::of_report(&face.report);
        let zone = area;
        if area.tall() >= ROWS_FOR_A_PICTURE + LEAST_WORDS && !self.is_on_the_wallpaper {
            let end = area.rows[0] + (area.tall() * 5 / 9).max(ROWS_FOR_A_PICTURE);
            self.picture(&sight, temperature, [area.rows[0], end]);
            return self.headline(face, zone, area.below(end), MOST_TIMES);
        }
        if face.is_wide() {
            let tall = area.tall().min(TALLEST_NUMBER);
            if tall < LEAST_NUMBER {
                return self.headline(face, zone, area, MOST_TIMES);
            }
            let wide = tall * 2 * count(&temperature) * 9 / 20 + 1;
            let ends = area.columns[0] + wide.min(area.wide() * 2 / 5);
            let rows = [area.rows[0], area.rows[0] + tall];
            self.number(temperature, Area { columns: [area.columns[0], ends], rows });
            return self.headline(face, zone, area.after(ends + 1), MOST_TIMES);
        }
        let tall = (area.tall() / 2).min(TALLEST_NUMBER);
        if tall < 2 {
            return self.headline(face, zone, area, MOST_TIMES);
        }
        let end = area.rows[0] + tall;
        self.number(temperature, area.above(end));
        self.headline(face, zone, area.below(end), MOST_TIMES);
    }
}

fn without_a_forecast(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    let mut slip = Slip::new(widget, size, &Sight::sample(Scene::Night), pixels_per_point);
    let pick = ["Tap to pick".to_owned(), "a place".to_owned()];
    let head = if widget.place.is_some() { &widget.desk.script.head[..] } else { &pick[..] };
    slip.words(slip.free, head, None, 3);
    slip.finish(|ground| on_tap(sheet(widget, size, ground), Tap::Open, "weather not".into()))
}

fn forecast(face: &Face, mut slip: Slip) -> El {
    const NAME: usize = 5;
    const THE_SKY: usize = 2;
    const LEAST_ROWS_OF_WORDS: usize = 4;
    let room = face.size[0] - 2.0 * SPACE_AT_THE_SIDES;
    let hours = face.every_third_hour_that_fits(room, LEAST_WIDTH_OF_AN_HOUR);
    let free = slip.free;
    let units = face.report.units;
    let apart_before_a_last = |wide: usize| free.wide().saturating_sub(wide) as f32 / (hours.len() - 1).max(1) as f32;
    let widest = hours.iter().map(|hour| columns_of_large_degrees(&units.temp(hour.high))).max().unwrap_or(0).max(NAME);
    let are_large = widest as f32 <= apart_before_a_last(widest);
    let apart = apart_before_a_last(if are_large { widest } else { NAME });
    let name_and_temperature = if are_large { 3 } else { 2 };
    let has_the_sky = free.tall() >= name_and_temperature + THE_SKY + LEAST_ROWS_OF_WORDS;
    let tall = name_and_temperature + if has_the_sky { THE_SKY } else { 0 };
    let top = free.rows[1].saturating_sub(tall);
    slip.number_and_words(face, free.above(top));
    let step = room / hours.len() as f32;
    let paper = slip.block.paper;
    for (i, hour) in hours.into_iter().enumerate() {
        let sides = [i, i + 1].map(|i| SPACE_AT_THE_SIDES + step * i as f32);
        let column = free.columns[0] + (apart * i as f32) as usize;
        let temperature = units.temp(hour.high);
        let block = &mut slip.block;
        block.say([column, top], &hour.name, paper.inks.black);
        if are_large {
            block.say_large_degrees_from([column, top + 1], &temperature, paper.inks.black);
        } else {
            block.say([column, top + 1], temperature, paper.inks.black);
        }
        if has_the_sky {
            block.draw_sky([column, top + name_and_temperature], hour.sky, hour.is_dark);
        }
        slip.add_zones([on_tap(slip.zone(sides, top), hour.tap, hour.label)]);
    }
    slip.on_a_page_that_opens_the_app(face)
}

fn barry(face: &Face, mut slip: Slip) -> El {
    const LARGEST: usize = 5;
    const LEAST_WORDS: usize = 7;
    let free = slip.free;
    let has_a_picture = free.tall() >= ROWS_FOR_A_PICTURE + LEAST_WORDS && !slip.is_on_the_wallpaper;
    let area = if has_a_picture {
        let end = free.rows[0] + (free.tall() / 2).max(ROWS_FOR_A_PICTURE);
        slip.picture(&Sight::of_report(&face.report), String::new(), [free.rows[0], end]);
        free.below(end)
    } else {
        free
    };
    slip.headline(face, free, area, LARGEST);
    slip.on_a_page_that_opens_the_app(face)
}

fn small(face: &Face, mut slip: Slip) -> El {
    const ROWS_THAT_LEAVE_ROOM_FOR_HIGH_AND_LOW: usize = 9;
    let free = slip.free;
    let report = &face.report;
    let has_high_and_low = face.warning().is_none() && free.tall() >= ROWS_THAT_LEAVE_ROOM_FOR_HIGH_AND_LOW;
    let end = free.rows[1] - usize::from(has_high_and_low);
    slip.number_and_words(face, free.above(end));
    if has_high_and_low {
        let [high, low] = [report.high, report.low].map(|celsius| report.units.temp(celsius));
        let whole = format!("High {high}  Low {low}");
        let words = if count(&whole) <= free.wide() { whole } else { format!("{high} {low}") };
        slip.block.say([free.columns[0], end], words, slip.block.paper.inks.quiet);
    }
    slip.on_a_page_that_opens_the_app(face)
}

struct ColumnsOfATable {
    sky: Option<Column>,
    rain_ends: Option<Column>,
    low_ends: Option<Column>,
    bar: Option<[Column; 2]>,
}

impl ColumnsOfATable {
    fn new(area: Area, low: Option<usize>, high: usize) -> ColumnsOfATable {
        const NAME: usize = 5;
        const RAIN: usize = 4;
        const NARROWEST_BAR: usize = 4;
        let names_end = area.columns[0] + NAME;
        let bar_ends = area.columns[1].saturating_sub(high + 1);
        let mut room = bar_ends.saturating_sub(names_end);
        let mut take = |wide: usize| {
            let taken = if wide < room { wide + 1 } else { 0 };
            room -= taken;
            taken
        };
        let low = low.map_or(0, &mut take);
        let sky = take(skies::WIDE);
        let rain = take(RAIN);
        let low_ends = names_end + sky + rain + low;
        let bar = [low_ends + 1, bar_ends];
        ColumnsOfATable {
            sky: (sky > 0).then_some(names_end + 1),
            rain_ends: (rain > 0).then_some(names_end + sky + rain),
            low_ends: (low > 0).then_some(low_ends),
            bar: (bar[1] >= bar[0] + NARROWEST_BAR).then_some(bar),
        }
    }
}

fn table(face: &Face, mut slip: Slip, mut parts: Vec<Part>) -> El {
    const LEAST_WIDTH_OF_A_COLUMN: usize = 6;
    const FEWEST_IN_TWO_ROWS_EACH: usize = 9;
    slip.alarm_above_the_chart(face);
    let area = slip.free;
    let columns = (area.wide() / LEAST_WIDTH_OF_A_COLUMN).clamp(1, parts.len());
    if area.tall() < columns.min(parts.len()) {
        parts.truncate(columns);
        side_by_side(face, &mut slip, area, parts);
        return slip.on_a_page_that_opens_the_app(face);
    }
    let units = face.report.units;
    let are_large = area.tall() >= 2 * parts.len().min(FEWEST_IN_TWO_ROWS_EACH) && area.wide() >= 14;
    let rows = if are_large { 2 } else { 1 };
    parts.truncate((area.tall() / rows).max(1));
    let spread = (area.tall() / parts.len()).min(rows + 1).max(1);
    let temps = temperatures_of(&parts);
    let widest = |temp: &dyn Fn(&Part) -> Option<String>, columns: fn(&str) -> usize| {
        parts.iter().filter_map(temp).map(|words| columns(&words)).max()
    };
    let columns_of_the_high = if are_large { columns_of_large_degrees } else { count };
    let high = widest(&|part| Some(units.temp(part.high)), columns_of_the_high).unwrap_or(0);
    let low = widest(&|part| part.low.map(|low| units.temp(low)), count);
    let columns = ColumnsOfATable::new(area, low, high);
    let first = area.rows[0] + (area.tall() - spread * parts.len()) / 2;
    let last = parts.len() - 1;
    let Inks { black, blue, quiet, red, .. } = slip.block.paper.inks;
    for (i, part) in parts.into_iter().enumerate() {
        let (row, block) = (first + spread * i, &mut slip.block);
        block.say([area.columns[0], row], &part.name, black);
        if let Some(column) = columns.sky {
            if are_large {
                block.draw_sky([column, row], part.sky, part.is_dark);
            } else {
                skies::draw_in_one_row(&mut block.signs, [column, row], part.sky, part.is_dark, block.paper.inks);
            }
        }
        if let (Some(end), Some(rain)) = (columns.rain_ends, part.chance_worth_saying()) {
            block.say_up_to([end, row], rain, blue);
        }
        if let (Some(end), Some(low)) = (columns.low_ends, part.low) {
            block.say_up_to([end, row], units.temp(low), quiet);
        }
        if let Some(bar) = columns.bar {
            match part.low {
                Some(low) => bar_from_to(block, row, bar, [low, part.high], temps),
                None => spot(block, row, bar, part.high, temps, red),
            }
        }
        if are_large {
            block.say_large_degrees_up_to([area.columns[1], row], &units.temp(part.high), black);
        } else {
            block.say_up_to([area.columns[1], row], units.temp(part.high), black);
        }
        let from = if i == 0 { area.rows[0] } else { row };
        let to = if i == last { area.rows[1] } else { row + spread };
        slip.tap(Area { rows: [from, to], ..area }, part.tap, part.label);
    }
    slip.on_a_page_that_opens_the_app(face)
}

fn spot(block: &mut Block, row: Row, [from, to]: [Column; 2], temp: f32, all: Extent, ink: crate::ui::palette::Rgb) {
    let part = (temp - all.least) / all.length().max(1.0);
    let column = from + (part * (to - from - 1) as f32).round() as usize;
    block.dots(row, [from, to], block.paper.inks.quiet);
    block.draw([column.min(to - 1), row], "*", ink);
}

fn side_by_side(face: &Face, slip: &mut Slip, area: Area, parts: Vec<Part>) {
    let wide = area.wide() / parts.len();
    let units = face.report.units;
    let Inks { black, quiet, .. } = slip.block.paper.inks;
    let (tall, last) = (area.tall(), parts.len() - 1);
    for (i, part) in parts.into_iter().enumerate() {
        let left = area.columns[0] + i * wide;
        let high = units.temp(part.high);
        let is_large = tall >= 3 && columns_of_large_degrees(&high) < wide;
        let block = &mut slip.block;
        block.say([left, area.rows[0]], &part.name, black);
        let mut row = area.rows[0] + 1;
        if is_large {
            block.say_large_degrees_from([left, row], &high, black);
            row += 2;
        } else {
            block.say([left, row], high, black);
            row += 1;
        }
        if let Some(low) = part.low.filter(|_| row < area.rows[1]) {
            block.say([left, row], units.temp(low), quiet);
            row += 1;
        }
        if row + 2 <= area.rows[1] {
            block.draw_sky([left, row], part.sky, part.is_dark);
        }
        let end = if i == last { area.columns[1] } else { left + wide };
        slip.tap(Area { columns: [left, end], ..area }, part.tap, part.label);
    }
}

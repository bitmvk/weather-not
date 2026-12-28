use super::block::{Block, SPACE_AND_MARK_AFTER_THE_WORDS, count};
use super::paper::{Column, Inks, Paper, Row};
use super::scene::Scene as Picture;
use super::severe_title::SevereTitle;
use super::signs::Sheet;
use super::stage::still;
use super::tables::{BARRY, PartOfARow, bar_from_to, dot_at};
use super::vignettes::{COLUMNS_OF_A_SKY, ROWS_OF_A_SKY, Vignette};
use super::widget_graph::graph;
use crate::barry::{Scene, read_aloud};
use crate::report::{FactBesideTheTemperature, Headline};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::album::Album;
use crate::ui::design::cells::{self, Cell};
use crate::ui::design::sight::{Sight, Weather};
use crate::ui::design::wrapping::wrap;
use crate::ui::face::{
    Face, LEAST_WIDTH_OF_AN_HOUR, Part, SPACE_AT_THE_SIDES, facts_as_wide_as, on_tap, sheet, temperatures_of,
};
use crate::ui::widget::{Kind, Tap, Widget};
use rune::{El, el};

const LEAST_ROWS_OF_A_PICTURE: usize = 5;
const LEAST_COLUMNS_OF_A_PART: usize = 6;
const LEAST_ROWS_WHERE_ITS_NUMBER_CAN_BE_READ: usize = 12;

pub fn view(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else {
        return without_a_forecast(widget, size, pixels_per_point);
    };
    let slip = Slip::new(widget, size, &Sight::of_report(&face.report), pixels_per_point);
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(&face, slip),
        Kind::Week => {
            let least_width_of_a_day = slip.block.paper.wide(LEAST_COLUMNS_OF_A_PART);
            table(&face, slip, face.week(), least_width_of_a_day)
        }
        Kind::Hours => {
            let paper = slip.block.paper;
            let least_width = paper.wide(LEAST_COLUMNS_OF_A_PART);
            let least_width = face.width_of_an_hour_with_the_chosen_fact(least_width, |fact| paper.wide(count(fact)));
            table(&face, slip, face.hours(), least_width)
        }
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

    fn in_the_middle(self, rows: usize) -> Area {
        let first = self.rows[0] + self.tall().saturating_sub(rows) / 2;
        Area { rows: [first, (first + rows).min(self.rows[1])], ..self }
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
        let view = field.print(&self.album, name, paper.letter_of_a_sign());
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

    fn room_in_a_box(area: Area) -> [usize; 2] {
        [area.wide().saturating_sub(4), area.tall().saturating_sub(2)]
    }

    pub fn alarm(&mut self, area: Area, title: &str, remark: Option<&str>) {
        let paper = self.block.paper;
        let ink = paper.inks.on_black;
        let [from, to] = [area.columns[0], area.columns[1]];
        let is_boxed = area.tall() >= 5 && area.wide() >= 14;
        let room = if is_boxed { Slip::room_in_a_box(area) } else { [area.wide().saturating_sub(2), area.tall()] };
        let remark = remark.map(|remark| wrap(remark, room[0].max(1))).unwrap_or_default();
        let title_of = |rows: usize| SevereTitle::as_large_as_fits(title, [room[0], rows]);
        let beside_a_remark = title_of(room[1].saturating_sub(remark.len())).filter(|_| !remark.is_empty());
        let (title_in_rows, remark) = match beside_a_remark {
            Some(title) => (title, remark),
            None => (title_of(room[1]).unwrap_or_else(|| SevereTitle::on_a_page(title, room[0].max(1))), vec![]),
        };
        let below_the_row = if is_boxed { 0.0 } else { paper.words_hang_below_their_row_by() };
        let ground = el()
            .absolute(0.0, below_the_row)
            .size(paper.wide(area.wide()), paper.tall(area.tall()))
            .fill(paper.inks.red.into());
        self.put_behind(el().child(ground), [from, area.rows[0]]);
        let ink_of_the_paper =
            std::mem::replace(&mut self.block.paper, paper.with_inks(Inks { black: ink, ..paper.inks }));
        if is_boxed {
            self.block.boxed([from, to], area.rows, ink);
        }
        let left = from + if is_boxed { 2 } else { 1 };
        let rows_of_the_title = title_in_rows.rows();
        let spare = area.tall().saturating_sub(rows_of_the_title + remark.len());
        let first = area.rows[0] + spare / 2;
        title_in_rows.say(&mut self.block, [left, first]);
        for (i, row) in remark.iter().enumerate() {
            self.block.say([left, first + rows_of_the_title + i], row, ink);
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

    fn words(&mut self, area: Area, head: &[String], remark: Option<&str>) {
        let Inks { black, quiet, red, .. } = self.block.paper.inks;
        let ([left, top], tall) = ([area.columns[0], area.rows[0]], area.tall());
        let said = Said::on_rows_of(area.wide(), head, remark).that_fits_on(tall);
        for (i, row) in said.head.iter().take(tall).enumerate() {
            match row.strip_prefix(BARRY) {
                Some(rest) if i == 0 => {
                    self.block.say([left, top], BARRY, red);
                    self.block.say([left + count(BARRY) + 1, top], rest.trim_start(), black);
                }
                _ => self.block.say([left, top + i], row, black),
            }
        }
        for (i, row) in said.remark.iter().enumerate() {
            self.block.say([left, top + said.head.len() + i], row, quiet);
        }
        let has_room_for_the_mark = |last: &&String| count(last) + SPACE_AND_MARK_AFTER_THE_WORDS <= area.wide();
        if let Some(last) = said.remark.last().filter(has_room_for_the_mark) {
            let after_the_words = self.block.sign_at([left + count(last) + 1, top + said.rows() - 1]);
            self.block.draw_mark_after_the_words(after_the_words);
        }
    }

    fn headline(&mut self, face: &Face, zone: Area, area: Area) {
        match face.report.headline() {
            Headline::Warning { title, remark } => self.alarm(area, title, Some(remark)),
            Headline::Barry { rows, remark } => {
                self.words(area, rows, Some(remark));
                self.tap(zone, Tap::Open, read_aloud(rows, remark));
            }
        }
    }

    fn rows_of_the_headline(face: &Face, area: Area) -> usize {
        match face.report.headline() {
            Headline::Warning { title, remark } => {
                let [columns, rows] = Slip::room_in_a_box(area);
                let title = SevereTitle::as_large_as_fits(title, [columns, rows]).map(|title| title.rows());
                title.map_or(area.tall(), |title| area.tall() - rows + title + wrap(remark, columns).len())
            }
            Headline::Barry { rows, remark } => Said::on_rows_of(area.wide(), rows, Some(remark)).rows(),
        }
    }

    fn picture_above(&mut self, rows_of_the_words: usize, area: Area, sight: &Sight, number: String) -> Option<Area> {
        let end = area.rows[1].saturating_sub(rows_of_the_words);
        let least = if number.is_empty() { LEAST_ROWS_OF_A_PICTURE } else { LEAST_ROWS_WHERE_ITS_NUMBER_CAN_BE_READ };
        let has_room = end >= area.rows[0] + least && !self.is_on_the_wallpaper;
        has_room.then(|| {
            self.picture(sight, number, [area.rows[0], end]);
            area.below(end)
        })
    }

    fn picture_above_the_headline(&mut self, face: &Face, area: Area, number: String) -> Option<Area> {
        let rows = Slip::rows_of_the_headline(face, area);
        self.picture_above(rows, area, &Sight::of_report(&face.report), number)
    }

    fn number_and_words(&mut self, face: &Face, area: Area) {
        const TALLEST_NUMBER: usize = 6;
        const LEAST_NUMBER: usize = 3;
        let temperature = face.temperature_now();
        if face.is_wide() {
            if let Some(below) = self.picture_above_the_headline(face, area, temperature.clone()) {
                return self.headline(face, area, below);
            }
            let tall = area.tall().min(TALLEST_NUMBER);
            if tall < LEAST_NUMBER {
                return self.headline(face, area, area);
            }
            let wide = tall * 2 * count(&temperature) * 9 / 20 + 1;
            let ends = area.columns[0] + wide.min(area.wide() * 2 / 5);
            let rows = Slip::rows_of_the_headline(face, area.after(ends + 1)).max(tall);
            let no_number = String::new();
            let sight = Sight::of_report(&face.report);
            let below = self.picture_above(rows, area, &sight, no_number).unwrap_or(area);
            let of_the_number = Area { columns: [below.columns[0], ends], ..below.above(below.rows[0] + tall) };
            self.number(temperature, of_the_number);
            return self.headline(face, area, below.after(ends + 1));
        }
        let left_by_the_words = area.tall().saturating_sub(Slip::rows_of_the_headline(face, area));
        let tall = left_by_the_words.max(area.tall() / 2).min(TALLEST_NUMBER);
        if tall < LEAST_NUMBER - 1 {
            return self.headline(face, area, area);
        }
        let end = area.rows[0] + tall;
        self.number(temperature, area.above(end));
        self.headline(face, area, area.below(end));
    }
}

struct Said {
    head: Vec<String>,
    remark: Vec<String>,
}

impl Said {
    fn on_rows_of(columns: usize, head: &[String], remark: Option<&str>) -> Said {
        let head = head.join(" ");
        let has_room_for_the_name = columns > count(BARRY);
        let head = if has_room_for_the_name { format!("{BARRY} {head}") } else { head };
        let columns = columns.max(1);
        Said { head: wrap(&head, columns), remark: remark.map(|remark| wrap(remark, columns)).unwrap_or_default() }
    }

    fn rows(&self) -> usize {
        self.head.len() + self.remark.len()
    }

    fn that_fits_on(self, rows: usize) -> Said {
        if self.rows() <= rows { self } else { Said { remark: Vec::new(), ..self } }
    }
}

fn without_a_forecast(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    let night = Sight::sample(Scene::Night);
    let mut slip = Slip::new(widget, size, &night, pixels_per_point);
    let pick = ["Tap to pick".to_owned(), "a place".to_owned()];
    let head = if widget.place.is_some() { &widget.desk.script.head[..] } else { &pick[..] };
    let area = slip.free;
    let rows = Said::on_rows_of(area.wide(), head, None).rows();
    let no_number = String::new();
    let below = slip.picture_above(rows, area, &night, no_number).unwrap_or(area.in_the_middle(rows));
    slip.words(below, head, None);
    slip.finish(|ground| on_tap(sheet(widget, size, ground), Tap::Open, "weather not".into()))
}

fn forecast(face: &Face, mut slip: Slip) -> El {
    const LEAST_COLUMNS_OF_AN_HOUR: usize = 5;
    const NAME_AND_TEMPERATURE: usize = 2;
    const LEAST_ROWS_OF_WORDS: usize = 4;
    let paper = slip.block.paper;
    let room = face.size[0] - 2.0 * SPACE_AT_THE_SIDES;
    let with_a_space = |fact: &str| paper.wide(count(fact) + 1);
    let least_width = face.width_of_an_hour_with_the_chosen_fact(LEAST_WIDTH_OF_AN_HOUR, with_a_space);
    let hours = face.every_third_hour_that_fits(room, least_width);
    let step = room / hours.len() as f32;
    let free = slip.free;
    let units = face.report.units;
    let facts = facts_as_wide_as(step, &hours, with_a_space)
        .filter(|_| face.widget.choice.fact().is_some())
        .filter(|_| free.tall() > NAME_AND_TEMPERATURE + LEAST_ROWS_OF_WORDS);
    let widest = facts.iter().flatten().map(|fact| count(fact)).fold(LEAST_COLUMNS_OF_AN_HOUR, usize::max);
    let apart = free.wide().saturating_sub(widest) as f32 / (hours.len() - 1).max(1) as f32;
    let rows_of_words = NAME_AND_TEMPERATURE + usize::from(facts.is_some());
    let has_the_sky = free.tall() >= rows_of_words + ROWS_OF_A_SKY + LEAST_ROWS_OF_WORDS;
    let tall = rows_of_words + if has_the_sky { ROWS_OF_A_SKY } else { 0 };
    let top = free.rows[1].saturating_sub(tall);
    slip.number_and_words(face, free.above(top));
    let inks = paper.inks;
    for (i, hour) in hours.into_iter().enumerate() {
        let sides = [i, i + 1].map(|i| SPACE_AT_THE_SIDES + step * i as f32);
        let column = free.columns[0] + (apart * i as f32) as usize;
        let block = &mut slip.block;
        block.say([column, top], &hour.name, inks.black);
        block.say([column, top + 1], units.temp(hour.high), inks.black);
        if let Some(facts) = &facts {
            block.say([column, top + NAME_AND_TEMPERATURE], &facts[i], inks.blue);
        }
        if has_the_sky {
            let sky = Vignette::sky(hour.sky, hour.is_dark, inks);
            block.draw_vignette(block.sign_at([column, top + rows_of_words]), &sky);
        }
        slip.add_zones([on_tap(slip.zone(sides, top), hour.tap, hour.label)]);
    }
    slip.on_a_page_that_opens_the_app(face)
}

fn barry(face: &Face, mut slip: Slip) -> El {
    let free = slip.free;
    let no_number = String::new();
    let below = slip.picture_above_the_headline(face, free, no_number);
    let area = below.unwrap_or_else(|| free.in_the_middle(Slip::rows_of_the_headline(face, free)));
    slip.headline(face, free, area);
    slip.on_a_page_that_opens_the_app(face)
}

fn small(face: &Face, mut slip: Slip) -> El {
    const ROWS_THAT_LEAVE_ROOM_FOR_A_LINE_BELOW: usize = 9;
    const ROWS_THAT_LEAVE_ROOM_FOR_TWO: usize = 12;
    let free = slip.free;
    let report = &face.report;
    let inks = slip.block.paper.inks;
    let lines_below = match free.tall() {
        _ if face.warning().is_some() => 0,
        ROWS_THAT_LEAVE_ROOM_FOR_TWO.. => 2,
        ROWS_THAT_LEAVE_ROOM_FOR_A_LINE_BELOW.. => 1,
        _ => 0,
    };
    let fits = |words: &String| count(words) <= free.wide();
    let chosen = face.chosen_fact_beside_the_temperature().map(|FactBesideTheTemperature { name, value }| {
        let whole = format!("{name} {value}");
        (if fits(&whole) { whole } else { value }, inks.blue)
    });
    let [high, low] = [report.high, report.low].map(|celsius| report.units.temp(celsius));
    let whole = format!("High {high}  Low {low}");
    let high_and_low = (if fits(&whole) { whole } else { format!("{high} {low}") }, inks.quiet);
    let below: Vec<_> = chosen.into_iter().chain([high_and_low]).take(lines_below).collect();
    let end = free.rows[1] - below.len();
    slip.number_and_words(face, free.above(end));
    for (i, (words, ink)) in below.into_iter().enumerate() {
        slip.block.say([free.columns[0], end + i], words, ink);
    }
    slip.on_a_page_that_opens_the_app(face)
}

struct ColumnsOfATable(Vec<(PartOfARow, [Column; 2])>);

impl ColumnsOfATable {
    fn new(area: Area, low: Option<usize>, high: usize, widest_fact: Option<usize>) -> ColumnsOfATable {
        const NAME: usize = 5;
        const LEAST_COLUMNS_OF_A_FACT: usize = 4;
        const NARROWEST_BAR: usize = 4;
        const SPACE: usize = 1;
        let mut row = vec![(PartOfARow::Name, Cell::of(NAME)), (PartOfARow::High, Cell::of(high).after_a_gap(SPACE))];
        let wanted_in_this_order = [
            low.map(|low| (PartOfARow::Low, Cell::of(low))),
            Some((PartOfARow::Sky, Cell::of(COLUMNS_OF_A_SKY))),
            widest_fact.map(|widest| (PartOfARow::Fact, Cell::of(widest.max(LEAST_COLUMNS_OF_A_FACT)))),
            Some((PartOfARow::Bar, Cell::of(NARROWEST_BAR).taking_the_room_left())),
        ];
        for (part, cell) in wanted_in_this_order.into_iter().flatten() {
            let mut with_it = [&row[..], &[(part, cell.after_a_gap(SPACE))]].concat();
            with_it.sort_by_key(|&(part, _)| part);
            if cells::fit(&with_it, area.wide()) {
                row = with_it;
            }
        }
        ColumnsOfATable(cells::side_by_side(&row, area.columns))
    }

    fn across(&self, part: PartOfARow) -> Option<[Column; 2]> {
        cells::across(&self.0, part)
    }
}

fn table(face: &Face, mut slip: Slip, mut parts: Vec<Part>, least_width_of_a_part: f32) -> El {
    const MOST_THAT_MUST_ALL_FIT: usize = 9;
    slip.alarm_above_the_chart(face);
    let area = slip.free;
    let paper = slip.block.paper;
    let columns = ((paper.wide(area.wide()) / least_width_of_a_part) as usize).clamp(1, parts.len());
    if area.tall() < columns.min(parts.len()) {
        parts.truncate(columns);
        side_by_side(face, &mut slip, area, parts);
        return slip.on_a_page_that_opens_the_app(face);
    }
    let units = face.report.units;
    let has_two_rows_each = area.tall() >= ROWS_OF_A_SKY * parts.len().min(MOST_THAT_MUST_ALL_FIT);
    let rows = if has_two_rows_each { ROWS_OF_A_SKY } else { 1 };
    parts.truncate((area.tall() / rows).max(1));
    let spread = (area.tall() / parts.len()).min(rows + 1).max(1);
    let temps = temperatures_of(&parts);
    let widest = |temp: &dyn Fn(&Part) -> Option<f32>| {
        parts.iter().filter_map(temp).map(|celsius| count(&units.temp(celsius))).max()
    };
    let high = widest(&|part| Some(part.high)).unwrap_or(0);
    let low = widest(&|part| part.low);
    let [in_full, in_short] = [f32::MAX, 0.0].map(|width_of_each| {
        let facts = facts_as_wide_as(width_of_each, &parts, |fact| paper.wide(count(fact)));
        let widest = facts.iter().flatten().map(|fact| count(fact)).max();
        (ColumnsOfATable::new(area, low, high, widest), facts)
    });
    let (columns, facts) = if in_full.0.across(PartOfARow::Fact).is_some() { in_full } else { in_short };
    let first = area.rows[0] + (area.tall() - spread * parts.len()) / 2;
    let last = parts.len() - 1;
    let inks @ Inks { black, blue, quiet, .. } = slip.block.paper.inks;
    for (i, part) in parts.into_iter().enumerate() {
        let (row, block) = (first + spread * i, &mut slip.block);
        block.say([area.columns[0], row], &part.name, black);
        if let Some([column, _]) = columns.across(PartOfARow::Sky) {
            let draw = if has_two_rows_each { Vignette::sky } else { Vignette::sky_on_one_row };
            block.draw_vignette(block.sign_at([column, row]), &draw(part.sky, part.is_dark, inks));
        }
        if let (Some([_, end]), Some(facts)) = (columns.across(PartOfARow::Fact), &facts) {
            block.say_up_to([end, row], &facts[i], blue);
        }
        if let (Some([_, end]), Some(low)) = (columns.across(PartOfARow::Low), part.low) {
            block.say_up_to([end, row], units.temp(low), quiet);
        }
        if let Some(bar) = columns.across(PartOfARow::Bar) {
            match part.low {
                Some(low) => bar_from_to(block, row, bar, [low, part.high], temps),
                None => dot_at(block, row, bar, part.high, temps),
            }
        }
        block.say_up_to([area.columns[1], row], units.temp(part.high), black);
        let from = if i == 0 { area.rows[0] } else { row };
        let to = if i == last { area.rows[1] } else { row + spread };
        slip.tap(Area { rows: [from, to], ..area }, part.tap, part.label);
    }
    slip.on_a_page_that_opens_the_app(face)
}

fn side_by_side(face: &Face, slip: &mut Slip, area: Area, parts: Vec<Part>) {
    let wide = area.wide() / parts.len();
    let paper = slip.block.paper;
    let facts = facts_as_wide_as(paper.wide(wide), &parts, |fact| paper.wide(count(fact)))
        .filter(|_| face.widget.choice.fact().is_some());
    let units = face.report.units;
    let inks @ Inks { black, blue, quiet, .. } = paper.inks;
    let last = parts.len() - 1;
    for (i, part) in parts.into_iter().enumerate() {
        let left = area.columns[0] + i * wide;
        let block = &mut slip.block;
        block.say([left, area.rows[0]], &part.name, black);
        block.say([left, area.rows[0] + 1], units.temp(part.high), black);
        let mut row = area.rows[0] + 2;
        if let Some(low) = part.low.filter(|_| row < area.rows[1]) {
            block.say([left, row], units.temp(low), quiet);
            row += 1;
        }
        if let Some(facts) = facts.as_ref().filter(|_| row < area.rows[1]) {
            block.say([left, row], &facts[i], blue);
            row += 1;
        }
        if row + ROWS_OF_A_SKY <= area.rows[1] {
            block.draw_vignette(block.sign_at([left, row]), &Vignette::sky(part.sky, part.is_dark, inks));
        }
        let end = if i == last { area.columns[1] } else { left + wide };
        slip.tap(Area { columns: [left, end], ..area }, part.tap, part.label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fact_that_nothing_in_the_table_has_leaves_its_room_to_the_dots() {
        let across = |low, widest_fact| {
            let area = Area { columns: [2, 42], rows: [0, 12] };
            let columns = ColumnsOfATable::new(area, low, 3, widest_fact);
            let fact_ends = columns.across(PartOfARow::Fact).map(|[_, end]| end);
            (fact_ends, columns.across(PartOfARow::Bar).expect("room for the dots"))
        };
        for low in [None, Some(3)] {
            let (fact_ends, [with_a_fact, end]) = across(low, Some(5));
            assert!(fact_ends.is_some());
            assert_eq!(across(low, None), (None, [with_a_fact - 5 - 1, end]));
        }
    }

    #[test]
    fn the_columns_of_a_table_stay_where_they_are_at_every_width() {
        let placed = |end, low, widest_fact| {
            let columns = ColumnsOfATable::new(Area { columns: [2, end], rows: [0, 9] }, low, 3, widest_fact);
            let [sky, fact, low] =
                [PartOfARow::Sky, PartOfARow::Fact, PartOfARow::Low].map(|part| columns.across(part));
            (
                sky.map(|[from, _]| from),
                fact.map(|[_, end]| end),
                low.map(|[_, end]| end),
                columns.across(PartOfARow::Bar),
            )
        };
        assert_eq!(placed(44, Some(4), Some(8)), (Some(8), Some(22), Some(27), Some([28, 40])));
        assert_eq!(placed(44, None, None), (Some(8), None, None, Some([14, 40])));
        assert_eq!(placed(30, Some(4), Some(8)), (Some(8), None, Some(18), Some([19, 26])));
        assert_eq!(placed(30, Some(4), Some(4)), (Some(8), Some(18), Some(23), None));
        assert_eq!(placed(18, Some(4), None), (None, None, Some(12), None));
        assert_eq!(placed(16, None, Some(4)), (None, Some(12), None, None));
    }
}

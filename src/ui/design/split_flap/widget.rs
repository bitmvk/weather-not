use super::board::Board;
use super::colours::{Bar, Colours, Look};
use super::face::{
    Drawing, Face as FaceOfAFlap, Figure, Line, Side, bare, blank, count_of_flaps, fit_on_a_line, large_number,
    line_saying, line_with_a_value, lines_saying, sentence, side_by_side,
};
use super::grid::Grid;
use super::hours;
use super::picture::{Picture, lines_of_a_whole_picture};
use super::signs::Signs;
use super::table::{Column, Table, WhatDoesNotFit};
use super::tables::table_of_the_week;
use super::wall::{Motion, Wall};
use crate::barry::read_aloud;
use crate::report::{Headline, greatest_chance_in, name_of_what_falls};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::chart::{LEAST_DEGREES_IN_A_GRAPH, curve_without_overshoot};
use crate::ui::design::sight::Sight;
use crate::ui::face::{Face, LEAST_WIDTH_OF_AN_HOUR, Part, facts_as_wide_as, on_tap, sheet};
use crate::ui::widget::{Kind, Tap, Widget};
use crate::weather::Hour;
use rune::{El, el};
use std::cell::RefCell;
use std::ops::Range;

const TALLEST_NUMBER: usize = 4;
const TALLEST_NUMBER_WITHOUT_WORDS: usize = 2;
const FEWEST_LINES_WITH_A_PICTURE: usize = 10;
const LINES_BELOW_A_PICTURE: usize = 5;

pub fn view(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    let mut case = Case::new(widget, size, pixels_per_point);
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else {
        let head = widget.words_until_there_is_a_forecast().join(" ");
        let words = Words { head: &head, remark: "", look: case.colours.usual };
        case.add(words.as_large_as_fits(case.columns(), case.lines_left()));
        return case.finish(|ground| on_tap(sheet(widget, size, ground), Tap::Open, "weather not".into()));
    };
    fill(&face, &mut case);
    case.finish(|ground| face.sheet_that_opens_the_app(ground))
}

fn fill(face: &Face, case: &mut Case) {
    match face.widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(face, case),
        Kind::Week => {
            let days = face.week();
            let fact = column_of_the_chosen_fact(face, &days);
            let table = table_of_the_week(&face.report, fact, case.columns(), WhatDoesNotFit::IsLeftOut);
            rows_of_a_table(face, case, &table, days);
        }
        Kind::Hours => {
            let (hours, report) = (face.hours(), &face.report);
            let fact = column_of_the_chosen_fact(face, &hours);
            let table = hours::table(report, &report.ahead, fact, case.columns(), WhatDoesNotFit::IsLeftOut);
            rows_of_a_table(face, case, &table, hours);
        }
        Kind::Graph => graph(face, case),
        Kind::Barry => barry(face, case),
        Kind::Forecast | Kind::Small => small(face, case),
    }
}

fn column_of_the_chosen_fact(face: &Face, parts: &[Part]) -> Option<Column<'static>> {
    face.widget.choice.fact()?;
    Some(Column::of_the_chosen_fact(parts.iter().map(|part| part.fact.clone())))
}

struct Case {
    size: [f32; 2],
    grid: Grid,
    colours: &'static Colours,
    top: f32,
    count_of_lines: usize,
    lines: Vec<Line>,
    signs: RefCell<Signs>,
    over: Vec<El>,
    zones: Vec<El>,
}

impl Case {
    fn new(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> Case {
        const LEAST_MARGIN: f32 = 6.0;
        let grid = Grid::of_a_widget(size[0], pixels_per_point);
        let count_of_lines = grid.lines_that_fit(size[1] - 2.0 * LEAST_MARGIN).max(1);
        let free = (size[1] - grid.tall(count_of_lines)).max(0.0);
        let mut case = Case {
            size,
            grid,
            colours: Colours::of_a_widget(widget),
            top: (free / 2.0 * pixels_per_point).floor() / pixels_per_point,
            count_of_lines,
            lines: Vec::new(),
            signs: RefCell::default(),
            over: Vec::new(),
            zones: Vec::new(),
        };
        if let Some(place) = widget.place_to_name() {
            let name = line_saying(&place.name, case.columns(), Side::Left, case.colours.usual.quietly());
            let line = case.add(vec![name]);
            let spoken = case.grid.place(el().key("place").label(place.name.clone()), 0..case.columns(), line);
            case.over.push(spoken);
        }
        case
    }

    fn columns(&self) -> usize {
        self.grid.columns
    }

    fn lines_left(&self) -> usize {
        self.count_of_lines.saturating_sub(self.lines.len())
    }

    fn add(&mut self, lines: Vec<Line>) -> Range<usize> {
        let from = self.lines.len();
        let left = self.lines_left();
        self.lines.extend(lines.into_iter().take(left));
        from..self.lines.len()
    }

    fn tap(&mut self, columns: Range<usize>, lines: Range<usize>, tap: Tap, label: String) {
        self.zones.push(on_tap(self.grid.place(el(), columns, lines), tap, label));
    }

    fn tap_to_the_foot(&mut self, columns: Range<usize>, from: usize, tap: Tap, label: String) {
        self.zones.push(on_tap(self.down_to_the_foot(columns, from), tap, label));
    }

    fn down_to_the_foot(&self, columns: Range<usize>, from: usize) -> El {
        let place = self.grid.place(el(), columns, from..self.count_of_lines);
        place.h(self.size[1] - self.top - self.grid.tall(from))
    }

    fn picture(&mut self, face: &Face) {
        if self.lines_left() < FEWEST_LINES_WITH_A_PICTURE {
            return;
        }
        let whole = lines_of_a_whole_picture(self.columns()).round() as usize;
        let lines = (self.lines_left() - LINES_BELOW_A_PICTURE).min(whole.max(1));
        let picture = Picture::of(&Sight::of_report(&face.report), self.colours.flaps);
        let size = [self.columns(), lines];
        let view =
            Wall::default().show(&self.signs, picture, self.colours.flaps, size, self.grid.flap, Motion::default());
        let place = self.add(vec![bare(self.columns()); lines]);
        let view = self.grid.place(view, 0..self.columns(), place);
        self.over.push(view);
    }

    fn finish(mut self, page: impl FnOnce(&dyn Fn() -> El) -> El) -> El {
        let [wide, tall] = self.size;
        self.lines.resize(self.count_of_lines, blank(self.grid.columns, self.colours.usual.ground));
        let flaps = Board::default().show(&self.signs, &self.lines, self.grid.flap, self.colours, None);
        let height = self.grid.tall(self.count_of_lines);
        page(&|| el().absolute(0.0, 0.0).size(wide, tall).fill(self.colours.behind_the_flaps.into())).child(
            el().absolute(0.0, self.top)
                .size(wide, height)
                .child(flaps.absolute(self.grid.left, 0.0))
                .children(self.over)
                .children(self.zones),
        )
    }
}

#[derive(Clone, Copy)]
struct Words<'a> {
    head: &'a str,
    remark: &'a str,
    look: Look,
}

impl Words<'_> {
    fn head_fits(&self, columns: usize, lines: usize) -> bool {
        let is_whole = self.head.split_whitespace().all(|word| count_of_flaps(word) <= columns);
        is_whole && sentence(self.head, columns).len() <= lines
    }

    fn lines(&self, columns: usize, lines: usize) -> Vec<Line> {
        let mut said = if self.head_fits(columns, lines) {
            lines_saying(self.head, columns, self.look)
        } else {
            let mut rows = sentence(self.head, columns);
            let rest = rows.split_off(lines.saturating_sub(1).min(rows.len())).join(" ");
            let last = line_saying(&rest, columns, Side::Left, self.look);
            rows.iter().map(|row| line_saying(row, columns, Side::Left, self.look)).chain([last]).collect()
        };
        let remark = lines_saying(self.remark, columns, self.look.quietly());
        if said.len() + remark.len() <= lines {
            said.extend(remark);
        }
        said.resize(lines, blank(columns, self.look.ground));
        said
    }

    fn as_large_as_fits(&self, columns: usize, lines: usize) -> Vec<Line> {
        const FLAPS_OF_A_LARGE_LETTER: usize = 2;
        let letters = columns / FLAPS_OF_A_LARGE_LETTER;
        let rows = sentence(self.head, letters);
        let is_whole = self.head.split_whitespace().all(|word| count_of_flaps(word) <= letters);
        let small = lines_saying(self.remark, columns, self.look.quietly());
        let mut tall = rows.len() * FLAPS_OF_A_LARGE_LETTER;
        if !is_whole || tall + small.len() > lines {
            return self.lines(columns, lines);
        }
        let large = |letter: char| {
            let size = FLAPS_OF_A_LARGE_LETTER as u8;
            Drawing { figure: Figure::Letter(letter), flaps_across: size, flaps_down: size }.lines(self.look)
        };
        let nothing = |columns: usize| vec![blank(columns, self.look.ground); FLAPS_OF_A_LARGE_LETTER];
        let mut said = Vec::new();
        for row in rows {
            let free = columns - row.chars().count() * FLAPS_OF_A_LARGE_LETTER;
            let letters = row.chars().map(|letter| match letter {
                ' ' => nothing(FLAPS_OF_A_LARGE_LETTER),
                letter => large(letter),
            });
            said.extend(side_by_side(letters.chain([nothing(free)])));
        }
        if tall + small.len() < lines {
            said.push(blank(columns, self.look.ground));
            tall += 1;
        }
        said.extend(small);
        said.resize(lines.max(tall), blank(columns, self.look.ground));
        said
    }
}

struct Said {
    head: String,
    remark: String,
    look: Look,
    tap: Tap,
    label: String,
}

impl Said {
    fn of(face: &Face, colours: &Colours) -> Said {
        match face.report.headline() {
            Headline::Warning { title, remark } => Said {
                head: title.to_owned(),
                remark: remark.to_owned(),
                look: colours.alarm,
                tap: Tap::Alerts,
                label: title.to_owned(),
            },
            Headline::Barry { rows, remark } => Said {
                head: rows.join(" "),
                remark: remark.to_owned(),
                look: colours.usual,
                tap: Tap::Open,
                label: read_aloud(rows, remark),
            },
        }
    }

    fn words(&self) -> Words<'_> {
        Words { head: &self.head, remark: &self.remark, look: self.look }
    }
}

fn number_and_words(face: &Face, case: &mut Case, lines: usize) {
    let said = Said::of(face, case.colours);
    let temperature = face.temperature_now();
    let (columns, look) = (case.columns(), case.colours.usual);
    let from = case.lines.len();
    let number = |tall: usize| {
        let number = large_number(&temperature, columns, tall, look);
        let wide = number[0].len();
        (number, wide)
    };
    if face.is_wide() {
        let room_beside = |tall: &usize| columns.saturating_sub(number(*tall).1 + 1);
        let fits = |tall: &usize| said.words().head_fits(room_beside(tall).max(1), lines);
        let tall = (1..=TALLEST_NUMBER.min(lines)).rev().find(fits).unwrap_or(1);
        let (mut number, wide) = number(tall);
        number.resize(lines, blank(wide, look.ground));
        let between = vec![blank(1, look.ground); lines];
        let words = said.words().lines(room_beside(&tall), lines);
        let place = case.add(side_by_side([number, between, words]));
        return case.tap(wide + 1..columns, place, said.tap, said.label);
    }
    let is_whole = |tall: &usize| number(*tall).1 <= columns;
    let fits = |tall: &usize| is_whole(tall) && said.words().head_fits(columns, lines - tall);
    let above_the_words = (1..lines.min(TALLEST_NUMBER + 1)).rev().find(fits);
    let alone = || (1..=lines.min(TALLEST_NUMBER_WITHOUT_WORDS)).rev().find(is_whole).unwrap_or(0);
    let tall = above_the_words.unwrap_or_else(|| if face.warning().is_some() { 0 } else { alone() });
    if tall > 0 {
        let (number, wide) = number(tall);
        let free = vec![blank(columns.saturating_sub(wide), look.ground); tall];
        case.add(side_by_side([number, free]));
    }
    if above_the_words.is_some() || tall == 0 {
        case.add(said.words().lines(columns, lines - tall));
    }
    let words = if above_the_words.is_some() { from + tall } else { from };
    case.tap(0..columns, words..from + lines, said.tap, said.label);
}

fn high_and_low(face: &Face, columns: usize, look: Look) -> Line {
    let report = &face.report;
    let [high, low] = [report.high, report.low].map(|celsius| report.units.temp(celsius));
    let half = columns / 2;
    let named = [format!("High {high}"), format!("Low {low}")];
    let has_room = named.iter().all(|words| count_of_flaps(words) <= half);
    let [high, low] = if has_room { named } else { [high, low] };
    let low = line_saying(&low, columns - half, Side::Right, look.quietly());
    [line_saying(&high, half, Side::Left, look), low].concat()
}

fn small(face: &Face, case: &mut Case) {
    const FEWEST_LINES_WITH_HIGH_AND_LOW: usize = 5;
    case.picture(face);
    let (lines, columns, look) = (case.lines_left(), case.columns(), case.colours.usual);
    let fact = face.chosen_fact_beside_the_temperature();
    let fact = fact.map(|fact| {
        let name = if fit_on_a_line(fact.name, &fact.value, columns) { fact.name } else { "" };
        line_with_a_value(name, &fact.value, columns, look)
    });
    let high_and_low = face.warning().is_none().then(|| high_and_low(face, columns, look));
    let below: Vec<Line> = [fact, high_and_low].into_iter().flatten().collect();
    let kept_for_them = if lines >= FEWEST_LINES_WITH_HIGH_AND_LOW { below.len() } else { 0 };
    number_and_words(face, case, lines - kept_for_them);
    case.add(below);
}

fn barry(face: &Face, case: &mut Case) {
    case.picture(face);
    let said = Said::of(face, case.colours);
    let place = case.add(said.words().as_large_as_fits(case.columns(), case.lines_left()));
    case.tap(0..case.columns(), place, said.tap, said.label);
}

fn forecast(face: &Face, case: &mut Case) {
    const FEWEST_LINES_WITH_THE_USUAL_FACT: usize = 6;
    const FEWEST_LINES_WITH_A_CHOSEN_FACT: usize = 4;
    const LINES_OF_THE_NUMBER_BELOW_A_PICTURE: usize = 1;
    const BETWEEN_TWO_HOURS: usize = 1;
    case.picture(face);
    let (units, wide, usual) = (face.report.units, case.grid.flap.wide(), case.colours.usual);
    let width_of = |words: &str| count_of_flaps(words) as f32 * wide;
    let name_in_short = |hour: &Hour| hours::without_minutes_or_spaces(&face.report.name_of(hour));
    let words = |hour: &Hour| [units.temp(hour.temp), name_in_short(hour)].map(|words| count_of_flaps(&words));
    let widest = face.report.ahead.iter().flat_map(words).max().unwrap_or(0) + BETWEEN_TWO_HOURS;
    let least = LEAST_WIDTH_OF_AN_HOUR.max(widest as f32 * wide);
    let least = face.width_of_an_hour_with_the_chosen_fact(least, width_of);
    let in_whole_flaps = (least / wide).ceil() * wide;
    let hours = face.every_third_hour_that_fits(case.grid.wide(), in_whole_flaps);
    let narrowest = (case.columns() / hours.len()) as f32 * wide;
    let left = case.lines_left();
    let fewest = match face.widget.choice.fact() {
        Some(_) => FEWEST_LINES_WITH_A_CHOSEN_FACT,
        None => FEWEST_LINES_WITH_THE_USUAL_FACT,
    };
    let facts = facts_as_wide_as(narrowest, &hours, width_of).filter(|_| left >= fewest);
    let lines_of_the_hours = if facts.is_some() { 3 } else { 2 };
    let above = left.saturating_sub(lines_of_the_hours).max(LINES_OF_THE_NUMBER_BELOW_A_PICTURE);
    number_and_words(face, case, above);
    let edge = |i: usize| case.columns() * i / hours.len();
    let wide = |i: usize| edge(i + 1) - edge(i);
    let line = |say: &dyn Fn(usize) -> String, look: Look| -> Line {
        (0..hours.len()).flat_map(|i| line_saying(&say(i), wide(i), Side::Left, look)).collect()
    };
    let every_name_fits = hours.iter().enumerate().all(|(i, hour)| count_of_flaps(&hour.name) < wide(i));
    let name = |i: usize| {
        let name = &hours[i].name;
        if every_name_fits { name.clone() } else { hours::without_minutes_or_spaces(name) }
    };
    let mut lines = vec![line(&name, usual.quietly()), line(&|i| units.temp(hours[i].high), usual)];
    lines.extend(facts.map(|facts| line(&|i| facts[i].clone(), usual.quietly())));
    let edges: Vec<usize> = (0..=hours.len()).map(edge).collect();
    let from = case.add(lines).start;
    for (hour, edge) in hours.into_iter().zip(edges.windows(2)) {
        case.tap_to_the_foot(edge[0]..edge[1], from, hour.tap, hour.label);
    }
}

fn alarm_above_the_rest(face: &Face, case: &mut Case) {
    const MOST_OF_THE_WIDGET: f32 = 0.55;
    let Some(title) = face.warning() else { return };
    let most = ((case.lines_left() as f32 * MOST_OF_THE_WIDGET) as usize).max(1);
    let words = Words { head: title, remark: "", look: case.colours.alarm };
    let lines = sentence(title, case.columns()).len().min(most);
    let place = case.add(words.lines(case.columns(), lines));
    case.tap(0..case.columns(), place, Tap::Alerts, title.to_owned());
}

fn rows_of_a_table(face: &Face, case: &mut Case, table: &Table, mut parts: Vec<Part>) {
    alarm_above_the_rest(face, case);
    let left = case.lines_left().max(1);
    parts.truncate(left);
    let last = parts.len() - 1;
    let has_room_between = left > 2 * last;
    for (i, part) in parts.into_iter().enumerate() {
        let from = case.add(table.row(i, case.colours.usual)).start;
        if has_room_between && i < last {
            case.add(vec![blank(case.columns(), case.colours.usual.ground)]);
        }
        if i == last {
            case.tap_to_the_foot(0..case.columns(), from, part.tap, part.label);
        } else {
            case.tap(0..case.columns(), from..case.lines.len(), part.tap, part.label);
        }
    }
}

fn graph(face: &Face, case: &mut Case) {
    const HOURS_ON_A_NARROW_ONE: usize = 13;
    const LEAST_FOR_A_FINGER: f32 = 48.0;
    const FEWEST_LINES_WITH_FACTS: usize = 5;
    const FEWEST_COLUMNS_WITH_AN_AXIS: usize = 12;
    const UNDER_THE_LINE: f32 = 0.35;
    const BETWEEN_TWO_NAMES: usize = 1;
    alarm_above_the_rest(face, case);
    let ahead = &face.report.ahead;
    let hours = if face.is_wide() { &ahead[..] } else { &ahead[..ahead.len().min(HOURS_ON_A_NARROW_ONE)] };
    let (temps, units) = (face.temperatures_of_the_next(hours.len()), face.report.units);
    let (columns, look) = (case.columns(), case.colours.usual);

    if case.lines_left() >= FEWEST_LINES_WITH_FACTS {
        let falls = greatest_chance_in(hours).map(|rain| format!("{} {rain}", name_of_what_falls(hours)));
        let facts =
            [Some(format!("High {}", units.temp(temps.most))), Some(format!("Low {}", units.temp(temps.least)))];
        let facts = facts.into_iter().chain([falls]).flatten().reduce(|all, fact| {
            let longer = format!("{all}  {fact}");
            if count_of_flaps(&longer) <= columns { longer } else { all }
        });
        case.add(vec![line_saying(&facts.unwrap_or_default(), columns, Side::Left, look)]);
    }
    let [highest, lowest] = [temps.most, temps.least].map(|celsius| units.temp(celsius));
    let widest = count_of_flaps(&highest).max(count_of_flaps(&lowest)) + 1;
    let axis = if columns >= FEWEST_COLUMNS_WITH_AN_AXIS { widest } else { 0 };
    let across = columns - axis;
    let lines = case.lines_left().saturating_sub(1).max(1);
    let leaves = 2 * lines;

    let hour_at = |flap: usize| flap * hours.len() / across;
    let points: Vec<_> = hours.iter().enumerate().map(|(i, hour)| [i as f32 + 0.5, hour.temp]).collect();
    let degrees = temps.length().max(LEAST_DEGREES_IN_A_GRAPH);
    let leaf_of = |celsius: f32| {
        let share = UNDER_THE_LINE + (1.0 - UNDER_THE_LINE) * (celsius - temps.least) / degrees;
        (share * (leaves - 1) as f32).round() as usize
    };
    let line_at: Vec<usize> = (0..across)
        .map(|flap| leaf_of(curve_without_overshoot(&points, (flap as f32 + 0.5) * hours.len() as f32 / across as f32)))
        .collect();
    let leaf = |flap: usize, up: usize| {
        let hour = &hours[hour_at(flap)];
        let wet = (hour.wetness() * UNDER_THE_LINE * leaves as f32).ceil() as usize;
        let bar = match up {
            up if up == line_at[flap] => Bar::Signal,
            up if up < wet => Bar::Lit,
            up if up < line_at[flap] && !face.report.is_dark(hour) => Bar::Likely,
            _ => Bar::Unlit,
        };
        bar.paint(look)
    };
    let line_with = |celsius: f32| lines - 1 - leaf_of(celsius).min(leaves - 1) / 2;
    let plot = (0..lines).map(|line| {
        let foot = 2 * (lines - 1 - line);
        let flap = |flap| Some(FaceOfAFlap::in_two_colours([leaf(flap, foot + 1), leaf(flap, foot)]));
        let name = match line {
            line if line == line_with(temps.most) => highest.as_str(),
            line if line == line_with(temps.least) => lowest.as_str(),
            _ => "",
        };
        let name = line_saying(name, axis, Side::Left, look.quietly());
        name.into_iter().chain((0..across).map(flap)).collect()
    });
    let plot = plot.collect();
    let place = case.add(plot);

    let names: Vec<String> = hours.iter().map(|hour| face.report.name_of(hour)).collect();
    let widest = names.iter().map(|name| count_of_flaps(name)).max().unwrap_or(0) + BETWEEN_TWO_NAMES;
    let step = widest.max(1);
    let below = (0..across).step_by(step).flat_map(|flap| {
        let wide = step.min(across - flap);
        let name = names[hour_at(flap)].as_str();
        let name = if count_of_flaps(name) <= wide { name } else { "" };
        line_saying(name, wide, Side::Left, look.quietly())
    });
    let below = blank(axis, look.ground).into_iter().chain(below).collect();
    case.add(vec![below]);

    let wide = case.grid.flap.wide();
    let most = ((across as f32 * wide / LEAST_FOR_A_FINGER) as usize).max(1);
    let area_of = |range: Range<usize>| {
        let [from, to] = [range.start, range.end].map(|hour| across as f32 * wide * hour as f32 / hours.len() as f32);
        let area = case.down_to_the_foot(axis..columns, place.start);
        area.absolute(case.grid.left + axis as f32 * wide + from, case.grid.tall(place.start)).w(to - from)
    };
    let taps = face.taps_on_equal_parts(hours, most, area_of);
    case.zones.extend(taps);
}

#[cfg(test)]
mod tests {
    use super::super::face::words_on;
    use super::*;
    use crate::shown::Fact;
    use crate::ui::widget::{Choice, sample};

    fn said_on(kind: Kind, scene: &str, fact: Fact, size: [f32; 2], check: impl FnOnce(&Face, &[String])) {
        let choice = Choice { kind: Some(kind), fact: Some(fact), ..Choice::default() };
        let widget = sample(scene, "split-flap", choice).expect("a scene that exists");
        let face = Face::once_there_is_a_forecast(&widget, size).expect("a forecast");
        let mut case = Case::new(&widget, size, 1.0);
        fill(&face, &mut case);
        let said: Vec<String> = case.lines.iter().map(|line| words_on(line)).collect();
        check(&face, &said);
    }

    #[test]
    fn every_widget_with_a_chosen_fact_has_it_on_the_board() {
        const SCENES_WITH_WIDE_VALUES: [&str; 6] =
            ["rain", "american", "material-windy", "snow", COLDEST_WITH_HUNDREDTHS_OF_AN_INCH, "split-flap-own-units"];
        const COLDEST_WITH_HUNDREDTHS_OF_AN_INCH: &str = "split-flap-widest";
        const LEAST_WIDTH_FOR_THE_COLDEST: f32 = 250.0;
        const SIZES: [[f32; 2]; 4] = [[170.0, 180.0], [250.0, 180.0], [360.0, 180.0], [411.0, 300.0]];
        let has_room = |scene, [wide, _]: [f32; 2]| {
            scene != COLDEST_WITH_HUNDREDTHS_OF_AN_INCH || wide >= LEAST_WIDTH_FOR_THE_COLDEST
        };
        for (kind, scene) in Kind::ALL.iter().flat_map(|kind| SCENES_WITH_WIDE_VALUES.map(|scene| (*kind, scene))) {
            let sizes = SIZES.into_iter().filter(|&size| has_room(scene, size));
            for (size, &fact) in sizes.flat_map(|size| kind.facts_to_choose_from().iter().map(move |fact| (size, fact)))
            {
                said_on(kind, scene, fact, size, |face, said| {
                    let what = format!("{scene} {kind:?} {size:?} {fact:?}: {said:#?}");
                    let without_spaces = |words: &str| words.to_uppercase().replace(' ', "");
                    let is_there =
                        |words: &str| said.iter().any(|line| without_spaces(line).contains(&without_spaces(words)));
                    match kind {
                        Kind::Hours | Kind::Week => {
                            let parts = if kind == Kind::Hours { face.hours() } else { face.week() };
                            for fact in parts.into_iter().take(said.len() - 1).filter_map(|part| part.fact) {
                                let number = fact.in_short.trim_end_matches(|letter: char| !letter.is_ascii_digit());
                                assert!(is_there(&fact.in_full) || is_there(number), "{fact:?} in {what}");
                            }
                        }
                        _ => {
                            let forms: Vec<String> = if kind == Kind::Forecast && face.is_wide() {
                                face.hours()
                                    .into_iter()
                                    .filter_map(|hour| hour.fact)
                                    .flat_map(|fact| [fact.in_full, fact.in_short])
                                    .collect()
                            } else {
                                face.chosen_fact_beside_the_temperature().map(|fact| fact.value).into_iter().collect()
                            };
                            let forms: Vec<String> = forms.into_iter().filter(|form| !form.is_empty()).collect();
                            assert!(forms.is_empty() || forms.iter().any(|form| is_there(form)), "{what}");
                        }
                    }
                });
            }
        }
    }

    #[test]
    fn a_chosen_fact_the_source_lacks_leaves_no_other_in_its_place() {
        const TIME_TEMPERATURE_AND_FEELS_LIKE: usize = 3;
        const DAY_LOW_AND_HIGH: usize = 3;
        for (kind, words) in [(Kind::Hours, TIME_TEMPERATURE_AND_FEELS_LIKE), (Kind::Week, DAY_LOW_AND_HIGH)] {
            said_on(kind, "split-flap-bare", Fact::Uv, [360.0, 180.0], |_, said| {
                for line in said.iter().filter(|line| !line.is_empty()) {
                    assert_eq!(line.split_whitespace().count(), words, "{kind:?}: {line}");
                }
            });
        }
    }
}

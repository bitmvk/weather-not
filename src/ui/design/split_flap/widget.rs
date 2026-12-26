use super::BEHIND_THE_FLAPS;
use super::board::Board;
use super::hours::letters_that_fit;
use super::picture::Picture;
use super::plate::{BETWEEN_PLATES, Ink, Letters, Plate, Row, Side, Tone, Words};
use super::stack::rows_that_fit;
use super::tables::on_signal;
use super::wall::{Motion, Wall};
use crate::barry::read_aloud;
use crate::report::{Headline, greatest_chance_in, name_of_what_falls};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::chart::curve_without_overshoot;
use crate::ui::design::sight::Sight;
use crate::ui::face::{Face, LEAST_WIDTH_OF_AN_HOUR, Part, on_tap, sheet, temperatures_of};
use crate::ui::widget::{Kind, Tap, Widget};
use rune::{El, el};

const MARGIN: f32 = 12.0;
const LARGEST_WORDS: f32 = 26.0;
const LARGEST_WORDS_OF_BARRY_ALONE: f32 = 40.0;
const LEAST_FOR_A_PICTURE: f32 = 190.0;
const BESIDE_THE_WORDS: f32 = 7.0;

pub fn view(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> El {
    let mut case = Case::new(widget, size, pixels_per_point);
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else {
        let pick = ["Tap to pick a place".to_owned()];
        let head = if widget.place.is_some() { &widget.desk.script.head[..] } else { &pick[..] };
        case.words("headline", case.free, &head.join(" "), None, LARGEST_WORDS, |plate| plate);
        return case.finish(|ground| on_tap(sheet(widget, size, ground), Tap::Open, "weather not".into()));
    };
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(&face, &mut case),
        Kind::Week => table(&face, &mut case, face.week()),
        Kind::Hours => table(&face, &mut case, face.hours()),
        Kind::Graph => graph(&face, &mut case),
        Kind::Barry => barry(&face, &mut case),
        Kind::Forecast | Kind::Small => small(&face, &mut case),
    }
    case.finish(|ground| face.sheet_that_opens_the_app(ground))
}

#[derive(Clone, Copy, Debug)]
struct Area {
    x: f32,
    y: f32,
    wide: f32,
    tall: f32,
}

impl Area {
    fn cut_after(self, tall: f32) -> [Area; 2] {
        let tall = tall.min(self.tall);
        let from = tall + BETWEEN_PLATES;
        [Area { tall, ..self }, Area { y: self.y + from, tall: (self.tall - from).max(0.0), ..self }]
    }

    fn cut_beside(self, wide: f32) -> [Area; 2] {
        let wide = wide.min(self.wide);
        let from = wide + BETWEEN_PLATES;
        [Area { wide, ..self }, Area { x: self.x + from, wide: (self.wide - from).max(1.0), ..self }]
    }
}

struct Case {
    size: [f32; 2],
    pixels_per_point: PixelsPerPoint,
    free: Area,
    rows: Vec<Row>,
    over: Vec<El>,
    zones: Vec<El>,
}

struct Lines {
    rows: Vec<(String, Letters, f32)>,
    tall: f32,
}

impl Case {
    fn new(widget: &Widget, size: [f32; 2], pixels_per_point: PixelsPerPoint) -> Case {
        const TALL_NAME: f32 = 22.0;
        let [wide, tall] = size.map(|points| (points - 2.0 * MARGIN).max(1.0));
        let free = Area { x: MARGIN, y: MARGIN, wide, tall };
        let mut case = Case { size, pixels_per_point, free, rows: vec![], over: vec![], zones: vec![] };
        if let Some(place) = widget.place_to_name() {
            let [name, rest] = free.cut_after(TALL_NAME);
            case.row("place", name, vec![Plate::new(name.x, name.wide, Tone::Dark)]);
            let words = Words::new(&place.name, Letters::new(13.0, 600.0), Side::Left(0.0));
            let view = words
                .view_as_wide_as((name.wide - 2.0 * BESIDE_THE_WORDS).max(0.0), name.tall, Ink::White.color())
                .key("place");
            case.over.push(view.absolute(name.x + BESIDE_THE_WORDS, name.y));
            case.free = rest;
        }
        case
    }

    fn row(&mut self, key: impl Into<String>, area: Area, plates: Vec<Plate>) {
        self.rows.push(Row { key: key.into(), y: area.y, tall: area.tall, plates });
    }

    fn tap(&mut self, area: Area, tap: Tap, label: String) {
        self.zones.push(on_tap(el().absolute(area.x, area.y).size(area.wide, area.tall), tap, label));
    }

    fn finish(self, page: impl FnOnce(&dyn Fn() -> El) -> El) -> El {
        let [wide, tall] = self.size;
        let flaps = Board::default().show(self.rows, self.size, self.pixels_per_point, None);
        page(&|| el().absolute(0.0, 0.0).size(wide, tall).fill(BEHIND_THE_FLAPS.into()))
            .child(flaps)
            .children(self.over)
            .children(self.zones)
    }

    fn picture(&mut self, face: &Face, area: Area) {
        let sight = Sight::of_report(&face.report);
        let picture = Picture { weather: sight.weather, is_dark: sight.is_dark };
        let view = Wall::default().show(picture, [area.wide, area.tall], Motion::Still);
        self.over.push(view.absolute(area.x, area.y));
    }

    fn number(&mut self, temperature: &str, area: Area) -> f32 {
        const WIDE_FOR_ITS_HEIGHT: f32 = 0.64;
        const DEGREE: f32 = 0.45;
        let digits: Vec<char> = temperature.trim_end_matches('°').chars().collect();
        let parts = digits.len() as f32 + DEGREE;
        let gaps = digits.len() as f32 * BETWEEN_PLATES;
        let wide = (area.tall * WIDE_FOR_ITS_HEIGHT).min((area.wide - gaps) / parts).max(1.0);
        let letters = Letters::new((wide * 1.42).min(area.tall * 0.92), 500.0);
        let digit = |(i, digit): (usize, char)| {
            Plate::new(area.x + i as f32 * (wide + BETWEEN_PLATES), wide, Tone::Dark).saying(Words::new(
                digit,
                letters,
                Side::Middle,
            ))
        };
        let mut plates: Vec<Plate> = digits.into_iter().enumerate().map(digit).collect();
        let degree = Words::new("°", letters.times(0.62), Side::Middle).lower_by(-letters.size * 0.04);
        let x = area.x + plates.len() as f32 * (wide + BETWEEN_PLATES);
        plates.push(Plate::new(x, wide * DEGREE, Tone::Dark).saying(degree));
        self.row("number", area, plates);
        x + wide * DEGREE - area.x
    }

    fn words(
        &mut self,
        key: &str,
        area: Area,
        head: &str,
        remark: Option<&str>,
        largest: f32,
        look: impl Fn(Plate) -> Plate,
    ) {
        const LEAST_WITH_A_REMARK: u32 = 14;
        const LEAST: u32 = 9;
        const MOST_STRETCHED: f32 = 1.5;
        const LEAST_FOR_AN_EMPTY_PLATE: f32 = 10.0;
        let room = (area.wide - 2.0 * BESIDE_THE_WORDS).max(1.0);
        let lines = |size: u32, remark: Option<&str>| {
            let large = Letters::new(size as f32, 600.0);
            let small = Letters::new((size as f32 * 0.64).clamp(11.5, 16.0), 500.0);
            let said = |words: &str, letters: Letters, tall: f32| {
                rows_that_fit(words, letters, room).into_iter().map(move |row| (row, letters, letters.size * tall))
            };
            let mut rows: Vec<_> = said(head, large, 1.55).collect();
            rows.extend(remark.into_iter().flat_map(|remark| said(remark, small, 1.6)));
            let tall = rows.iter().map(|(_, _, tall)| tall + BETWEEN_PLATES).sum::<f32>() - BETWEEN_PLATES;
            let fits = tall <= area.tall && rows.iter().all(|(row, letters, _)| letters.width_of(row) <= room);
            fits.then_some(Lines { rows, tall })
        };
        let largest = largest as u32;
        let with_the_remark = || {
            remark.and_then(|remark| (LEAST_WITH_A_REMARK..=largest).rev().find_map(|size| lines(size, Some(remark))))
        };
        let without_it = || (LEAST..=largest).rev().find_map(|size| lines(size, None));
        let Lines { mut rows, mut tall } = with_the_remark().or_else(without_it).unwrap_or_else(|| {
            let letters = letters_that_fit(Letters::new(LEAST as f32, 600.0), head, room);
            Lines { rows: vec![(head.to_owned(), letters, area.tall)], tall: area.tall }
        });
        let gaps = (rows.len() - 1) as f32 * BETWEEN_PLATES;
        let stretch = ((area.tall - gaps) / (tall - gaps).max(1.0)).clamp(1.0, MOST_STRETCHED);
        tall = (tall - gaps) * stretch + gaps;
        let is_nearly_full = area.tall - tall < LEAST_FOR_AN_EMPTY_PLATE;
        let more = if is_nearly_full { (area.tall - tall) / rows.len() as f32 } else { 0.0 };
        rows.iter_mut().for_each(|(_, _, tall)| *tall = *tall * stretch + more);
        let mut left = area;
        for (i, (row, letters, tall)) in rows.into_iter().enumerate() {
            let [here, below] = left.cut_after(tall);
            let plate = Plate::new(area.x, area.wide, Tone::Dark).in_strips();
            let words = Words::new(row, letters, Side::Left(BESIDE_THE_WORDS));
            self.row(format!("{key} {i}"), here, vec![look(plate.saying(words))]);
            left = below;
        }
        if left.tall >= LEAST_FOR_AN_EMPTY_PLATE {
            self.row(format!("{key} below"), left, vec![look(Plate::new(area.x, area.wide, Tone::Dark))]);
        }
    }

    fn headline(&mut self, face: &Face, area: Area, largest: f32) {
        match face.report.headline() {
            Headline::Warning { title, remark } => {
                self.words("headline", area, title, Some(remark), largest, on_signal);
                self.tap(area, Tap::Alerts, title.to_owned());
            }
            Headline::Barry { rows, remark } => {
                self.words("headline", area, &rows.join(" "), Some(remark), largest, |plate| plate);
                self.tap(area, Tap::Open, read_aloud(rows, remark));
            }
        }
    }

    fn alarm_above_the_rest(&mut self, face: &Face) {
        const LETTERS: Letters = Letters::new(14.0, 600.0);
        const TALL: f32 = 22.0;
        const MOST_OF_THE_WIDGET: f32 = 0.55;
        let Some(title) = face.warning() else { return };
        let rows = rows_that_fit(title, LETTERS, (self.free.wide - 2.0 * BESIDE_THE_WORDS).max(1.0)).len() as f32;
        let tall = (rows * (TALL + BETWEEN_PLATES) - BETWEEN_PLATES).min(self.free.tall * MOST_OF_THE_WIDGET);
        let [alarm, rest] = self.free.cut_after(tall);
        self.words("alarm", alarm, title, None, LETTERS.size, on_signal);
        self.tap(alarm, Tap::Alerts, title.to_owned());
        self.free = rest;
    }

    fn number_and_words(&mut self, face: &Face, mut area: Area) {
        const LEAST_NUMBER: f32 = 30.0;
        const TALLEST_NUMBER: f32 = 104.0;
        const TALLEST_HIGH_AND_LOW: f32 = 40.0;
        const MOST_BESIDE_THE_WORDS: f32 = 0.45;
        const SHARE_OF_A_PICTURE: f32 = 0.52;
        if area.tall >= LEAST_FOR_A_PICTURE {
            let [picture, rest] = area.cut_after(area.tall * SHARE_OF_A_PICTURE);
            self.picture(face, picture);
            area = rest;
        }
        let temperature = face.temperature_now();
        let is_beside = face.is_wide();
        let tall = if is_beside {
            area.tall.min(TALLEST_NUMBER.max(area.tall - TALLEST_HIGH_AND_LOW))
        } else {
            (area.tall * 0.42).min(TALLEST_NUMBER)
        };
        if tall < LEAST_NUMBER {
            return self.headline(face, area, LARGEST_WORDS);
        }
        let [place, below] = area.cut_after(tall);
        if !is_beside {
            self.number(&temperature, place);
            return self.headline(face, below, LARGEST_WORDS);
        }
        let [left, _] = place.cut_beside(area.wide * MOST_BESIDE_THE_WORDS);
        let wide = self.number(&temperature, left);
        let [under, words] = area.cut_beside(wide);
        let under = Area { y: below.y, tall: below.tall, ..under };
        if under.tall >= 16.0 {
            self.high_and_low(face, under);
        }
        self.headline(face, words, LARGEST_WORDS);
    }

    fn high_and_low(&mut self, face: &Face, area: Area) {
        let report = &face.report;
        let words = [("High", report.high), ("Low", report.low)]
            .map(|(name, celsius)| [format!("{name} {}", report.units.temp(celsius)), report.units.temp(celsius)]);
        let wide = (area.wide - BETWEEN_PLATES) / 2.0;
        let letters = Letters::new((area.tall * 0.62).min(15.0), 500.0);
        let plates = words.into_iter().enumerate().map(|(i, [whole, short])| {
            let words = if letters.width_of(&whole) <= wide - 6.0 { whole } else { short };
            let letters = letters_that_fit(letters, &words, wide - 6.0);
            Plate::new(area.x + i as f32 * (wide + BETWEEN_PLATES), wide, Tone::Dark).saying(Words::new(
                words,
                letters,
                Side::Middle,
            ))
        });
        let plates = plates.collect();
        self.row("high and low", area, plates);
    }
}

fn forecast(face: &Face, case: &mut Case) {
    const NAME: f32 = 18.0;
    const TEMPERATURE: f32 = 25.0;
    const CHANCE: f32 = 19.0;
    const LEAST_ABOVE_THE_CHANCE: f32 = 76.0;
    let units = face.report.units;
    let area = case.free;
    let hours = face.every_third_hour_that_fits(area.wide, LEAST_WIDTH_OF_AN_HOUR);
    let without_the_chance = NAME + BETWEEN_PLATES + TEMPERATURE;
    let whole = without_the_chance + BETWEEN_PLATES + CHANCE;
    let has_the_chance = area.tall - whole >= LEAST_ABOVE_THE_CHANCE;
    let tall = if has_the_chance { whole } else { without_the_chance };
    let [above, table] = area.cut_after(area.tall - tall - BETWEEN_PLATES);
    case.number_and_words(face, above);
    let step = (area.wide + BETWEEN_PLATES) / hours.len() as f32;
    let row = |words: &dyn Fn(&Part) -> String, letters: Letters| {
        let plate = |(i, hour): (usize, &Part)| {
            let (words, wide) = (words(hour), step - BETWEEN_PLATES);
            let letters = letters_that_fit(letters, &words, wide - 4.0);
            Plate::new(area.x + step * i as f32, wide, Tone::Dark).saying(Words::new(words, letters, Side::Middle))
        };
        hours.iter().enumerate().map(plate).collect::<Vec<_>>()
    };
    let [names, rest] = table.cut_after(NAME);
    let [temperatures, chances] = rest.cut_after(TEMPERATURE);
    case.row("names", names, row(&|hour| hour.name.clone(), Letters::new(12.5, 500.0)));
    case.row("temperatures", temperatures, row(&|hour| units.temp(hour.high), Letters::new(18.0, 600.0)));
    if has_the_chance {
        let chance = |hour: &Part| hour.chance_worth_saying().unwrap_or_default();
        case.row("chances", chances, row(&chance, Letters::new(13.0, 500.0)));
    }
    for (i, hour) in hours.into_iter().enumerate() {
        let zone = Area { x: area.x + step * i as f32, wide: step, tall: case.size[1] - table.y, ..table };
        case.tap(zone, hour.tap, hour.label);
    }
}

fn barry(face: &Face, case: &mut Case) {
    let mut area = case.free;
    if area.tall >= LEAST_FOR_A_PICTURE {
        let [picture, rest] = area.cut_after(area.tall / 2.0);
        case.picture(face, picture);
        area = rest;
    }
    case.headline(face, area, LARGEST_WORDS_OF_BARRY_ALONE);
}

fn small(face: &Face, case: &mut Case) {
    const LEAST_FOR_HIGH_AND_LOW: f32 = 130.0;
    const TALL: f32 = 22.0;
    let area = case.free;
    if area.tall < LEAST_FOR_HIGH_AND_LOW || face.warning().is_some() || face.is_wide() {
        return case.number_and_words(face, area);
    }
    let [above, below] = area.cut_after(area.tall - TALL - BETWEEN_PLATES);
    case.number_and_words(face, above);
    case.high_and_low(face, below);
}

fn table(face: &Face, case: &mut Case, mut parts: Vec<Part>) {
    const LEAST: f32 = 19.0;
    const TALLEST: f32 = 58.0;
    const LEAST_FOR_A_STRIP: f32 = 48.0;
    const WIDTH_OF_A_FLAP: f32 = 6.0;
    const BETWEEN: f32 = 1.0;
    case.alarm_above_the_rest(face);
    let (area, units) = (case.free, face.report.units);
    let fit = |tall: f32| ((area.tall + BETWEEN_PLATES) / (tall + BETWEEN_PLATES)) as usize;
    parts.truncate(fit(LEAST).clamp(1, parts.len()));
    let tall = ((area.tall + BETWEEN_PLATES) / parts.len() as f32 - BETWEEN_PLATES).clamp(1.0, TALLEST);
    let name = Letters::new((tall * 0.62).clamp(8.0, 19.0), 600.0);
    let value = Letters { weight: 500.0, ..name };
    let temps = temperatures_of(&parts);
    let widest = |letters: Letters, words: &dyn Fn(&Part) -> String| {
        parts.iter().map(|part| letters.width_of(&words(part))).fold(0.0, f32::max) + 2.0 * BESIDE_THE_WORDS
    };
    let low_of = |part: &Part| part.low.map_or(String::new(), |low| units.temp(low));
    let chance_of = |part: &Part| part.chance_worth_saying().unwrap_or_default();
    let has_a_low = parts.iter().any(|part| part.low.is_some());
    let has_a_chance = parts.iter().any(|part| part.chance_worth_saying().is_some());
    let wide_name = widest(name, &|part| part.name.clone());
    let wide_high = widest(name, &|part| units.temp(part.high));
    let mut room = area.wide - wide_name - wide_high - BETWEEN_PLATES;
    let mut take = |is_wanted: bool, wide: f32| {
        let is_taken = is_wanted && room >= wide + BETWEEN_PLATES;
        room -= if is_taken { wide + BETWEEN_PLATES } else { 0.0 };
        is_taken.then_some(wide)
    };
    let wide_low = take(has_a_low, widest(value, &low_of));
    let wide_chance = take(has_a_chance, widest(value, &chance_of));
    let strip = Some(room - 2.0 * BETWEEN_PLATES).filter(|room| *room >= LEAST_FOR_A_STRIP);
    let end = area.x + area.wide;
    let wide_high = wide_high.min(area.wide / 2.0);
    let wide_name =
        if strip.is_some() { wide_name } else { wide_name + room.max(0.0) }.min(area.wide - wide_high - BETWEEN_PLATES);
    let x_of_the_chance = area.x + wide_name + BETWEEN_PLATES;
    let x_of_the_low = x_of_the_chance + wide_chance.map_or(0.0, |wide| wide + BETWEEN_PLATES);
    let last = parts.len() - 1;
    let mut left = area;
    for (i, part) in parts.into_iter().enumerate() {
        let [here, below] = left.cut_after(tall);
        let plate = |x: f32, wide: f32, words: String, letters: Letters| {
            let letters = letters_that_fit(letters, &words, wide - 4.0);
            Plate::new(x, wide, Tone::Dark).saying(Words::new(words, letters, Side::Middle))
        };
        let named = letters_that_fit(name, &part.name, wide_name - 2.0 * BESIDE_THE_WORDS);
        let mut plates = vec![
            Plate::new(area.x, wide_name.max(1.0), Tone::Dark).saying(Words::new(
                &part.name,
                named,
                Side::Left(BESIDE_THE_WORDS),
            )),
            plate(end - wide_high, wide_high, units.temp(part.high), name),
        ];
        plates.extend(wide_chance.map(|wide| plate(x_of_the_chance, wide, chance_of(&part), value)));
        plates.extend(wide_low.map(|wide| plate(x_of_the_low, wide, low_of(&part), value)));
        if let Some(wide) = strip {
            let from = end - wide_high - BETWEEN_PLATES - wide;
            let count = (wide / WIDTH_OF_A_FLAP).round().max(3.0) as usize;
            let step = (wide + BETWEEN) / count as f32;
            let flap_of = |celsius: f32| {
                let share = (celsius - temps.least) / temps.length().max(1.0);
                (share * (count - 1) as f32).round() as usize
            };
            let lit = flap_of(part.low.unwrap_or(part.high))..=flap_of(part.high);
            let lit_tone = if part.low.is_none() || i == 0 { Tone::Signal } else { Tone::Lit };
            plates.extend((0..count).map(|k| {
                let tone = if lit.contains(&k) { lit_tone } else { Tone::Blank };
                Plate::new(from + k as f32 * step, step - BETWEEN, tone)
            }));
        }
        case.row(format!("part {i}"), here, plates);
        let until = if i == last { case.size[1] } else { below.y };
        case.tap(Area { tall: until - here.y, ..here }, part.tap, part.label);
        left = below;
    }
}

fn graph(face: &Face, case: &mut Case) {
    const HOURS_ON_A_NARROW_ONE: usize = 13;
    const MOST_TAPS: usize = 8;
    const LEAST_FOR_A_FINGER: f32 = 42.0;
    const FACTS: f32 = 22.0;
    const NAMES: f32 = 17.0;
    const TALL_OF_A_FLAP: f32 = 9.0;
    const WIDTH_OF_A_FLAP: f32 = 8.0;
    const BETWEEN: f32 = 1.0;
    const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: f32 = 4.0;
    const UNDER_THE_LINE: f32 = 0.35;
    case.alarm_above_the_rest(face);
    let ahead = &face.report.ahead;
    let hours = if face.is_wide() { &ahead[..] } else { &ahead[..ahead.len().min(HOURS_ON_A_NARROW_ONE)] };
    let (temps, units) = (face.temperatures_of_the_next(hours.len()), face.report.units);
    let whole = case.free;

    let falls = greatest_chance_in(hours).map(|rain| format!("{} {rain}", name_of_what_falls(hours)));
    let facts =
        [Some(format!("High {}", units.temp(temps.most))), Some(format!("Low {}", units.temp(temps.least))), falls];
    let has_facts = whole.tall >= FACTS + NAMES + 3.0 * TALL_OF_A_FLAP;
    let [top, rest] = whole.cut_after(if has_facts { FACTS } else { 0.0 });
    if has_facts {
        let letters = Letters::new(13.0, 500.0);
        let facts: Vec<String> = facts.into_iter().flatten().collect();
        let wide_enough = |count: &usize| {
            let wide = (whole.wide + BETWEEN_PLATES) / *count as f32 - BETWEEN_PLATES;
            facts[..*count].iter().all(|words| letters.width_of(words) + 6.0 <= wide)
        };
        let count = (1..=facts.len()).rev().find(wide_enough).unwrap_or(1);
        let step = (whole.wide + BETWEEN_PLATES) / count as f32;
        let plates = facts.into_iter().take(count).enumerate().map(|(i, words)| {
            let letters = letters_that_fit(letters, &words, step - 6.0);
            Plate::new(whole.x + i as f32 * step, step - BETWEEN_PLATES, Tone::Dark).saying(Words::new(
                words,
                letters,
                Side::Middle,
            ))
        });
        let plates = plates.collect();
        case.row("facts", top, plates);
    }
    let rest = if has_facts { rest } else { whole };
    let [plot, names] = rest.cut_after((rest.tall - NAMES - BETWEEN_PLATES).max(1.0));

    let flaps_of_an_hour = ((plot.wide / hours.len() as f32) / WIDTH_OF_A_FLAP).round().max(1.0) as usize;
    let across = hours.len() * flaps_of_an_hour;
    let down = ((plot.tall / TALL_OF_A_FLAP).round() as usize).clamp(3, 16);
    let points: Vec<_> = hours.iter().enumerate().map(|(i, hour)| [i as f32 + 0.5, hour.temp]).collect();
    let degrees = temps.length().max(LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
    let [step, step_down] = [(plot.wide + BETWEEN) / across as f32, (plot.tall + BETWEEN) / down as f32];
    let share_of = |i: usize| {
        let along = (i as f32 + 0.5) / flaps_of_an_hour as f32;
        UNDER_THE_LINE + (1.0 - UNDER_THE_LINE) * (curve_without_overshoot(&points, along) - temps.least) / degrees
    };
    let lines: Vec<usize> = (0..across).map(|i| (share_of(i) * (down - 1) as f32).round() as usize).collect();
    for row in 0..down {
        let up = down - 1 - row;
        let flap = |i: usize| {
            let hour = &hours[i / flaps_of_an_hour];
            let wet = (hour.wetness() * UNDER_THE_LINE * down as f32).ceil() as usize;
            let tone = match up {
                up if up == lines[i] => Tone::Signal,
                up if up < wet => Tone::Lit,
                up if up < lines[i] && !face.report.is_dark(hour) => Tone::Likely,
                _ => Tone::Blank,
            };
            Plate::new(plot.x + i as f32 * step, step - BETWEEN, tone)
        };
        let here = Area { y: plot.y + row as f32 * step_down, tall: step_down - BETWEEN, ..plot };
        case.row(format!("plot {row}"), here, (0..across).map(flap).collect());
    }

    let hour_wide = (plot.wide + BETWEEN_PLATES) / hours.len() as f32;
    let letters = Letters::new(11.5, 500.0);
    let apart = (((letters.width_of("00:00") + 8.0) / hour_wide / 3.0).ceil() as usize * 3).max(3);
    let named = hours.iter().enumerate().step_by(apart).map(|(i, hour)| {
        let wide = hour_wide * apart.min(hours.len() - i) as f32 - BETWEEN_PLATES;
        let words = face.report.name_of(hour);
        let plate = Plate::new(plot.x + i as f32 * hour_wide, wide.max(1.0), Tone::Dark);
        let fits = letters.width_of(&words) + 6.0 <= wide;
        if fits { plate.saying(Words::new(words, letters, Side::Left(3.0))) } else { plate }
    });
    let named = named.collect();
    case.row("names", names, named);

    let most = ((plot.wide / LEAST_FOR_A_FINGER) as usize).clamp(1, MOST_TAPS);
    let until = case.size[1];
    let area_of = |range: std::ops::Range<usize>| {
        let [left, right] = [range.start, range.end].map(|i| plot.x + plot.wide * i as f32 / hours.len() as f32);
        el().absolute(left, plot.y).size(right - left, until - plot.y)
    };
    case.zones.extend(face.taps_on_equal_parts(hours, most, area_of));
}

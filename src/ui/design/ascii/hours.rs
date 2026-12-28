use super::block::{Block, COLUMNS_OF_THE_STROKES, SignAt, count};
use super::card::{self, Card};
use super::columns::{
    Below, Columns, FactOfTheHours, Placed, Shows, Stands, UnderTheHour, facts_from_under_the_time_on,
};
use super::paper::{Column, Paper, Row};
use super::range::{Mark, Range};
use super::vignettes::{ROWS_OF_A_SKY, Vignette};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::slide::{self, Grip, PlaceOfAnHour, RoomForABubble, Screen, height_that_cuts_no_number};
use crate::ui::palette::Rgb;
use crate::ui::tide::Side;
use crate::units::{UnixSeconds, ZeroToOne};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el};
use std::rc::Rc;

pub struct Hours {
    paper: Paper,
    columns: Columns,
    facts: Vec<FactOfTheHours>,
    heads: Vec<([usize; 2], &'static str)>,
    rows_of_the_heads: usize,
    rows: Vec<RowOfAnHour>,
    range: Range,
    rows_on_the_page: usize,
    rows_of_the_tallest_card: usize,
}

struct RowOfAnHour {
    time: UnixSeconds,
    top: Row,
    hour: Hour,
    is_dark: bool,
    label: String,
    name: String,
    temperature: String,
    suns: Vec<String>,
}

impl Hours {
    fn new(paper: Paper, report: &Report, hours: &[Hour]) -> Hours {
        let row = |hour: &Hour| RowOfAnHour {
            time: hour.time,
            top: 0,
            is_dark: report.is_dark(hour),
            label: report.label_of(hour),
            name: report.name_of(hour),
            temperature: report.units.temp(hour.temp),
            suns: report.suns(hour.time, hour.time + HOUR).iter().map(|sun| report.words_of(sun)).collect(),
            hour: hour.clone(),
        };
        let mut rows: Vec<_> = hours.iter().map(row).collect();
        let widest = |words: fn(&RowOfAnHour) -> &str| rows.iter().map(|row| count(words(row))).max().unwrap_or(0);
        let facts = facts_from_under_the_time_on(report, hours);
        let columns = Columns::new(&paper, widest(|row| &row.name), widest(|row| &row.temperature), &facts);
        let heads = columns.heads(&facts);
        let rows_of_the_heads = heads.iter().map(|([_, row], _)| row + 1).max().unwrap_or(0);
        let mut rows_on_the_page = rows_of_the_heads;
        for row in &mut rows {
            row.top = rows_on_the_page;
            rows_on_the_page += columns.rows_of_an_hour() + row.suns.len();
        }
        let tops: Vec<_> = rows.iter().map(|row| (row.top, &row.hour)).collect();
        let range = Range::new(&tops, columns.rows_of_an_hour(), columns.across(Shows::Range), paper.finer());
        let mut hours = Hours {
            paper,
            columns,
            facts,
            heads,
            rows_of_the_heads,
            rows,
            range,
            rows_on_the_page,
            rows_of_the_tallest_card: 0,
        };
        let across = hours.across_a_card(0);
        let rows_of_a_card = hours.rows.iter().map(|row| card::rows(report, &row.hour, across));
        hours.rows_of_the_tallest_card = rows_of_a_card.max().unwrap_or(0);
        hours
    }

    fn first_column_that_a_card_covers(&self) -> Column {
        const BESIDE_THE_RANGE: usize = 1;
        match self.columns.have_heads {
            true => self.columns.across(Shows::Range)[0] - BESIDE_THE_RANGE,
            false => self.paper.first,
        }
    }

    fn across_a_card(&self, column_of_the_line: Column) -> [Column; 2] {
        const WIDEST: usize = 30;
        let (from, end) = (self.first_column_that_a_card_covers(), self.paper.end - card::SHADOW);
        if !self.columns.have_heads {
            return [from, end];
        }
        let wide = (end - from).min(WIDEST);
        let left = column_of_the_line.saturating_sub(wide / 2).clamp(from, end - wide);
        [left, left + wide]
    }

    fn rows_of_the_card_beside(&self, row: &RowOfAnHour, side: Side, least: usize) -> usize {
        if self.columns.have_heads {
            return least;
        }
        let from = if side == Side::Above { row.top } else { row.top + self.columns.rows_of_an_hour() };
        let skies = self.rows.iter().map(|row| [row.top, row.top + ROWS_OF_A_SKY].map(|row| row as f32));
        let least = (least + card::SHADOW) as f32;
        height_that_cuts_no_number(least, from as f32, side, skies) as usize - card::SHADOW
    }

    fn card_of(&self, report: &Report, row: &RowOfAnHour, side: Side) -> Card {
        let tall = self.columns.rows_of_an_hour();
        let row_of_the_line = if side == Side::Above { row.top } else { row.top + tall - 1 };
        let sign_of_the_line = self.range.first_sign_of_the_line(row_of_the_line as f32);
        let across = self.across_a_card(sign_of_the_line / self.paper.finer());
        let rows = self.rows_of_the_card_beside(row, side, card::rows(report, &row.hour, across));
        let top = match side {
            Side::Above => row.top.saturating_sub(rows + card::SHADOW),
            Side::Below => row.top + tall,
        };
        Card { across, top, rows, sign_of_the_line, side }
    }

    fn block_of_an_hour(&self, i: usize, paper: Paper, mark: Mark) -> Block {
        let row = &self.rows[i];
        let mut block = Block::new(paper, self.columns.rows_of_an_hour());
        let another_hour_comes_right_after = i + 1 < self.rows.len() && row.suns.is_empty();
        if another_hour_comes_right_after && !self.columns.under_the_hour.is_empty() {
            let under_the_facts = block.sign_at([paper.first, block.rows()]);
            let under_the_facts = SignAt { row: under_the_facts.row - 1, ..under_the_facts };
            block.draw(under_the_facts, &"_".repeat(paper.inside() * paper.finer()), paper.inks.quiet);
        }
        for Placed { shows, across: [from, to] } in self.columns.placed.iter().copied() {
            match shows {
                Shows::Time => block.say([from, 0], &row.name, paper.inks.black),
                Shows::Sky => {
                    let sky = Vignette::sky(row.hour.sky, row.is_dark, paper.inks);
                    block.draw_vignette(block.sign_at([from, 0]), &sky);
                }
                Shows::Temperature => block.say_up_to([to, 0], &row.temperature, paper.inks.black),
                Shows::Range => self.range.draw(&mut block, row.top, self.columns.rows_of_the_range(), mark),
                Shows::Fact(fact) => self.say_beside_the_range(&mut block, &self.facts[fact], i, to),
            }
        }
        for under in &self.columns.under_the_hour {
            self.say_under_the_hour(&mut block, under, i);
        }
        if self.columns.have_heads {
            let under_the_time = self.facts.iter().filter(|fact| fact.stands == Stands::UnderTheTime);
            for (k, fact) in under_the_time.enumerate() {
                block.say([paper.first, 1 + k], &fact.of_every_hour[i].value, paper.inks.rgb(fact.ink));
            }
        }
        block
    }

    fn say_beside_the_range(&self, block: &mut Block, fact: &FactOfTheHours, i: usize, end: Column) {
        let (hour, inks) = (&fact.of_every_hour[i], block.paper.inks);
        block.say_up_to([end, 0], &hour.value, inks.rgb(fact.ink));
        match &hour.below {
            Below::Nothing => {}
            Below::Words(words) => block.say_up_to([end, 1], words, inks.quiet),
            Below::StrokesOfRain(wetness) => strokes_under_a_value(block, end, *wetness),
        }
    }

    fn say_under_the_hour(&self, block: &mut Block, under: &UnderTheHour, i: usize) {
        let Paper { inks, first, end, .. } = block.paper;
        let fact = &self.facts[under.fact];
        let (hour, ink) = (&fact.of_every_hour[i], inks.rgb(fact.ink));
        if under.is_at_the_end {
            block.say_up_to([end, under.row], &hour.without_a_head, ink);
        } else {
            block.say([first, under.row], &hour.without_a_head, ink);
        }
        if let (false, Below::StrokesOfRain(wetness)) = (self.columns.have_heads, &hour.below) {
            strokes_under_a_value(block, end, *wetness);
        }
    }

    fn column_that_keeps_the_words_of_a_sun_clear_of_a_card(&self, words: &str) -> Column {
        const BEFORE_THE_WORDS: usize = 3;
        let first = self.paper.first;
        let usual = first + BEFORE_THE_WORDS;
        if !self.columns.have_heads {
            return usual;
        }
        let latest = self.first_column_that_a_card_covers().saturating_sub(count(words));
        usual.min(latest).max(first)
    }

    fn sun(&self, block: &mut Block, row: Row, words: &str) {
        const COLUMNS_OF_THE_SUN: usize = 5;
        const AFTER_THE_SUN: usize = 3;
        let Paper { inks, first, end, .. } = self.paper;
        let finer = self.paper.finer();
        let wave = |block: &mut Block, from: Column, to: Column| {
            let on_the_horizon = block.sign_at([from, row]).down(finer - 1);
            block.draw(on_the_horizon, &"~".repeat(to.saturating_sub(from) * finer), inks.red);
        };
        let words_from = self.column_that_keeps_the_words_of_a_sun_clear_of_a_card(words);
        let after_the_words = words_from + count(words) + 1;
        wave(block, first, words_from - 1);
        block.say([words_from, row], words, inks.red);
        let sun = end - AFTER_THE_SUN - COLUMNS_OF_THE_SUN;
        if after_the_words < sun {
            wave(block, after_the_words, sun);
            block.draw_vignette(block.sign_at([sun, row]), &Vignette::sun_on_the_horizon());
            wave(block, sun + COLUMNS_OF_THE_SUN, end);
        } else {
            wave(block, after_the_words, end);
        }
    }

    fn picked(&self, s: &State) -> El {
        let (Some(report), Some(i)) = (s.report(), self.rows.iter().position(|row| Some(row.time) == s.hour)) else {
            return el();
        };
        let (row, album) = (&self.rows[i], &s.designs.ascii.album);
        let inverted = self.paper.with_inks(self.paper.inks.inverted());
        let tall = self.columns.rows_of_an_hour();
        let hour = self.block_of_an_hour(i, inverted, Mark::HeldHour).print(album, "picked hour");
        let card = self.card_of(&report, row, s.bubble.side_of_the_row);
        let ground: Rgb = inverted.inks.paper;
        let [x, wide] = [self.paper.x(self.paper.first), self.paper.wide(self.paper.inside())];
        let to_the_feet_of_its_words = self.paper.tall(tall) + self.paper.words_hang_below_their_row_by();
        let highlight = el().absolute(x, 0.0).size(wide, to_the_feet_of_its_words).fill(ground.into());
        el().child(
            el().absolute(0.0, self.paper.tall(row.top))
                .size(self.paper.width, self.paper.tall(tall))
                .inert()
                .child(highlight)
                .child(hour.absolute(0.0, 0.0)),
        )
        .child(card.view(&self.paper, album, &report, &row.hour))
    }
}

impl slide::Marks for Rc<Hours> {
    fn x_of_the_line(&self, y: f32) -> f32 {
        const MIDDLE_OF_THE_LINE: f32 = 1.0;
        let sign = self.range.first_sign_of_the_line(y / self.paper.tall(1)) as f32 + MIDDLE_OF_THE_LINE;
        self.paper.x(0) + sign * self.paper.letter_of_a_sign().points()[0]
    }

    fn settle(&self, _: &State, _: f32) {}

    fn grab(&self, _: &mut State, _: f32, _: bool) {}

    fn follow(&self, _: &State, _: f32) {}
}

fn strokes_under_a_value(block: &mut Block, end: Column, wetness: ZeroToOne) {
    block.draw_strokes_of_rain([end - COLUMNS_OF_THE_STROKES, 1], wetness);
}

pub struct List {
    pub view: El,
    pub rows: usize,
    pub picked_hour_that_reaches_past_the_hours: El,
}

pub fn list(s: &State, paper: Paper, report: &Report, hours: &[Hour], screen: Screen) -> List {
    let hours = Rc::new(Hours::new(paper, report, hours));
    let tall = hours.columns.rows_of_an_hour();
    let place = |row: &RowOfAnHour| {
        let y = paper.tall(row.top);
        let [above, below] = [Side::Above, Side::Below].map(|side| {
            let rows = hours.rows_of_the_card_beside(row, side, hours.rows_of_the_tallest_card);
            paper.tall(rows + card::SHADOW)
        });
        let from_the_first_row = y - paper.tall(hours.rows_of_the_heads);
        PlaceOfAnHour { time: row.time, y, room: RoomForABubble::below_the_title(from_the_first_row, above, below) }
    };
    let grip =
        Grip { hours: hours.rows.iter().map(place).collect(), row: paper.tall(tall), marks: hours.clone(), screen };
    let open = grip.open_row(s);
    let mut all = Block::new(paper, hours.rows_on_the_page);
    for &(at, head) in &hours.heads {
        all.say(at, head, paper.inks.quiet);
    }
    let mut rows = Vec::with_capacity(hours.rows.len());
    for (i, row) in hours.rows.iter().enumerate() {
        let words = all.take_the_signs_of(row.top, hours.block_of_an_hour(i, paper, Mark::Hour));
        for (k, words) in row.suns.iter().enumerate() {
            hours.sun(&mut all, row.top + tall + k, words);
        }
        let [from, to] = hours.columns.across(Shows::Range).map(|column| paper.x(column));
        rows.push(
            grip.row_that_opens_its_hour(i, row.label.clone(), open == Some(i))
                .absolute(0.0, paper.tall(row.top))
                .size(paper.width, paper.tall(tall))
                .children(words)
                .child(grip.handle(i, "handle", [from, to]))
                .child(grip.thread(i, open.is_some())),
        );
    }
    let count_of_rows = all.rows();
    let view = all.print(&s.designs.ascii.album, screen.scroll.key()).key("strip").children(rows);
    let picked = open.is_some().then(|| {
        s.bubble
            .details
            .view("details", move |s: &State, _: &mut Cx<State>| hours.picked(s))
            .absolute(0.0, 0.0)
            .size(paper.width, paper.tall(count_of_rows))
    });
    List {
        view: grip.watch_where_the_hours_are(view),
        rows: count_of_rows,
        picked_hour_that_reaches_past_the_hours: el().key("marks").absolute(0.0, 0.0).children(picked),
    }
}

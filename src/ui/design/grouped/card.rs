use super::{Look, WeatherBehindAPage};
use crate::interpolation::{lerp, neighbours_and_part_between};
use crate::report::{FactOfAnHour, Fall, MOST_FACTS_OF_AN_HOUR, Report};
use crate::ui::app::State;
use crate::ui::design::{button_that_closes_the_details, slide};
use crate::ui::parts::sky_icon_in;
use crate::ui::tide::Side;
use crate::weather::Hour;
use rune::{Cx, El, Live, Transition, col, el, row};
use std::rc::Rc;

const FROM_THE_ROW: f32 = 8.0;
const PADDING: f32 = 16.0;
const ICON: f32 = 32.0;
const GAP: f32 = 12.0;
const GAP_BETWEEN_FACTS: f32 = 8.0;
const NARROWEST_FACT: f32 = 52.0;
const WIDEST: f32 = 340.0;
pub const DOT: f32 = 16.0;

pub struct Marks {
    pub weather_of_home: WeatherBehindAPage,
    pub weather_of_the_day: WeatherBehindAPage,
    pub picked_row: Live<[f32; 2]>,
    pub dot: Live<[f32; 2]>,
    card_with_its_top_at_the_row: Live<[f32; 2]>,
    from_there_to_its_side_of_the_row: Live<[f32; 2]>,
}

impl Default for Marks {
    fn default() -> Marks {
        let live = || Live::new([0.0; 2]);
        Marks {
            weather_of_home: WeatherBehindAPage::default(),
            weather_of_the_day: WeatherBehindAPage::default(),
            picked_row: live(),
            dot: live(),
            card_with_its_top_at_the_row: live(),
            from_there_to_its_side_of_the_row: live(),
        }
    }
}

#[derive(Clone)]
pub struct Line {
    pub y_and_x: Rc<[[f32; 2]]>,
    pub row: f32,
    pub card: Size,
}

#[derive(Clone, Copy)]
pub struct Size {
    pub wide: f32,
    pub tall: f32,
    facts_in_a_row: usize,
}

impl Size {
    pub fn of_a_card(look: &Look) -> Size {
        let height = |size| look.letters.height(size);
        let wide = (look.width_of_a_group() - 2.0 * look.margin).clamp(1.0, WIDEST.max(1.0));
        let facts_in_a_row = ((wide - 2.0 * PADDING) / (NARROWEST_FACT * look.letters.times)) as usize;
        let facts_in_a_row = facts_in_a_row.clamp(1, MOST_FACTS_OF_AN_HOUR);
        let rows = MOST_FACTS_OF_AN_HOUR.div_ceil(facts_in_a_row) as f32;
        let (value, name) = (height(look.sizes.title), height(look.sizes.small));
        let name_above = if look.has_letters_that_need_the_whole_width() { value } else { 0.0 };
        let sky_and_fall = name_above + (value + name).max(ICON);
        let facts = rows * (value + name) + (rows - 1.0) * GAP_BETWEEN_FACTS;
        Size { wide, tall: 2.0 * PADDING + sky_and_fall + GAP + facts, facts_in_a_row }
    }

    pub fn room_it_takes(&self) -> f32 {
        self.tall + FROM_THE_ROW
    }
}

impl Line {
    fn put(&self, marks: &Marks, y: f32, side: Side, move_to: fn(&Live<[f32; 2]>, [f32; 2]) -> bool) {
        let top = y - self.row / 2.0;
        move_to(&marks.picked_row, [0.0, top]);
        move_to(&marks.dot, [slide::Marks::x_of_the_line(self, y) - DOT / 2.0, y - DOT / 2.0]);
        move_to(&marks.card_with_its_top_at_the_row, [0.0, top]);
        let from_the_row = match side {
            Side::Above => -self.card.room_it_takes(),
            Side::Below => self.row + FROM_THE_ROW,
        };
        marks.from_there_to_its_side_of_the_row.set([0.0, from_the_row]);
    }
}

impl slide::Marks for Line {
    fn x_of_the_line(&self, y: f32) -> f32 {
        let (from, to, part) = neighbours_and_part_between(&self.y_and_x, |point| point[0], y);
        lerp(from[1], to[1], part)
    }

    fn settle(&self, s: &State, y: f32) {
        self.put(&s.grouped, y, s.bubble.side_of_the_row, Live::set);
    }

    fn grab(&self, s: &mut State, y: f32, _: bool) {
        self.follow(s, y);
    }

    fn follow(&self, s: &State, y: f32) {
        self.put(&s.grouped, y, s.bubble.side_of_the_row, Live::snap);
    }
}

pub fn view(s: &State, look: Look, size: Size) -> El {
    let marks = &s.grouped;
    let details = s.bubble.details.view("details", move |s: &State, _: &mut Cx<State>| {
        let Some(report) = s.report() else { return el() };
        let hour = s.hour.and_then(|time| report.forecast.hours.iter().find(|hour| hour.time == time));
        hour.map_or_else(el, |hour| words(&look, &report, hour, size))
    });
    let shadow = look.card.shadow;
    let card = button_that_closes_the_details()
        .key("bubble")
        .size(size.wide, size.tall)
        .radius(look.card.corner)
        .fill(look.card.inks.ground.into())
        .shadow(shadow.down, shadow.blur, shadow.color)
        .live_offset(marks.from_there_to_its_side_of_the_row.smooth_with(look.glide))
        .child(details.absolute(0.0, 0.0).size(size.wide, size.tall));
    el().key("place")
        .absolute((look.width - size.wide) / 2.0, 0.0)
        .size(size.wide, size.tall)
        .live_offset(marks.card_with_its_top_at_the_row.smooth_with(look.glide))
        .transition(Transition::scale(0.9).combined(Transition::opacity()))
        .child(card)
}

fn words(look: &Look, report: &Report, hour: &Hour, size: Size) -> El {
    col()
        .size(size.wide, size.tall)
        .px(PADDING)
        .py(PADDING)
        .gap(GAP)
        .child(sky_and_fall(look, report, hour))
        .child(facts(look, report, hour, size))
}

fn sky_and_fall(look: &Look, report: &Report, hour: &Hour) -> El {
    let (letters, inks) = (look.letters, look.card.inks);
    let big = |words: String| letters.say(words, look.sizes.title, inks.ink).truncate();
    let small = |words: String| letters.say(words, look.sizes.small, inks.quiet).truncate();
    let fall = report.fall_in(hour);
    let what = fall.name();
    let Fall { amount_with_unit, chance, .. } = fall;
    let (first, second) = match chance {
        Some(chance) => (chance, format!("{amount_with_unit} {what}")),
        None => (amount_with_unit, what.to_owned()),
    };
    let sky = sky_icon_in(super::SkyInks { cloud: inks.ink, ..look.sky }, hour.sky, report.is_dark(hour), ICON);
    let name = big(hour.sky.name().to_owned());
    let (name_above, name_beside) =
        if look.has_letters_that_need_the_whole_width() { (Some(name), None) } else { (None, Some(name)) };
    let sky_beside_the_fall = row()
        .w_full()
        .gap(GAP)
        .items_center()
        .child(sky)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .children(name_beside)
                .children(hour.margin.map(|margin| small(report.units.margin(margin)))),
        )
        .child(col().items_end().child(big(first)).child(small(second)));
    col().w_full().children(name_above).child(sky_beside_the_fall)
}

fn facts(look: &Look, report: &Report, hour: &Hour, size: Size) -> El {
    let (letters, inks) = (look.letters, look.card.inks);
    let fact = |fact: &FactOfAnHour| {
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .items_center()
            .child(letters.say(&fact.value, look.sizes.title, inks.ink))
            .child(letters.say(fact.name_in_short, look.sizes.small, inks.quiet))
    };
    let facts = report.facts_of(hour);
    let rows = facts.chunks(size.facts_in_a_row).map(|facts| row().w_full().children(facts.iter().map(fact)));
    col().w_full().gap(GAP_BETWEEN_FACTS).children(rows)
}

use super::Look;
use crate::report::{FactOfAnHour, Fall, Report};
use crate::ui::app::State;
use crate::ui::design::floating_card::{self, Card};
use crate::ui::parts::sky_icon_in;
use crate::weather::Hour;
use rune::{El, col, el, row};

const PADDING: f32 = 16.0;
const ICON: f32 = 32.0;
const GAP: f32 = 12.0;
const GAP_BETWEEN_FACTS: f32 = 8.0;
const NARROWEST_FACT: f32 = 52.0;
const WIDEST: f32 = 340.0;

#[derive(Clone, Copy)]
pub struct Size {
    pub wide: f32,
    pub tall: f32,
    facts_in_a_row: usize,
}

impl Size {
    pub fn of_a_card(look: &Look, report: &Report, hours: &[Hour]) -> Size {
        let height = |size| look.letters.height(size);
        let wide = (look.width_of_a_group() - 2.0 * look.margin).clamp(1.0, WIDEST.max(1.0));
        let facts_that_fit = ((wide - 2.0 * PADDING) / (NARROWEST_FACT * look.letters.times)) as usize;
        let most_facts = report.most_facts_in_any_of(hours).max(1);
        let rows = most_facts.div_ceil(facts_that_fit.max(1));
        let facts_in_a_row = most_facts.div_ceil(rows);
        let rows = rows as f32;
        let (value, name) = (height(look.sizes.title), height(look.sizes.small));
        let name_above = if look.has_letters_that_need_the_whole_width() { value } else { 0.0 };
        let sky_and_fall = name_above + (value + name).max(ICON);
        let facts = rows * (value + name) + (rows - 1.0) * GAP_BETWEEN_FACTS;
        Size { wide, tall: 2.0 * PADDING + sky_and_fall + GAP + facts, facts_in_a_row }
    }
}

pub fn view(s: &State, look: Look, size: Size) -> El {
    let shadow = look.card.shadow;
    let ground =
        el().radius(look.card.corner).fill(look.card.inks.ground.into()).shadow(shadow.down, shadow.blur, shadow.color);
    let left = (look.width - size.wide) / 2.0;
    let card =
        Card { look: ground, left, size: [size.wide, size.tall], more_away_from_the_row: [0.0; 2], glide: look.glide };
    floating_card::card(s, card, move |report, hour| words(&look, report, hour, size))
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
                .children(report.likely_range_of(hour).map(|fact| small(fact.in_words()))),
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

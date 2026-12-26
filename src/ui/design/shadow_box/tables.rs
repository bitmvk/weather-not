use super::look::{BODY, Look, MARGIN, NAME, TITLE, VALUE};
use crate::report::{Detail, NextTwoHours, Report};
use crate::ui::design::grouped::{LEAST_FOR_A_FINGER, Size};
use crate::ui::design::hours_on_a_page::Print;
use crate::ui::design::row_that_opens_a_day;
use crate::ui::design::two_hours::{bars_by_quarter, names_of_the_half_hours};
use crate::units::ZeroToOne;
use crate::weather::forecast::temperatures_of_days;
use rune::{El, col, el, row};
use std::f32::consts::PI;

const DAY: Size = Size::new(18.0, 24.0, 400.0);
const RAIN: Size = Size::new(15.0, 20.0, 400.0);
const LOW: Size = Size::new(17.0, 23.0, 400.0);
const HIGH: Size = Size::new(21.0, 26.0, 400.0);
const SLIT: f32 = 9.0;

fn slit(look: &Look, size: [f32; 2]) -> El {
    let [wide, tall] = size;
    let corner = wide.min(tall) / 2.0;
    const EDGE_IN_THE_SHADE: f32 = 2.4;
    let shade = [(0.0, look.colours.shadow(0.6)), (EDGE_IN_THE_SHADE / tall, look.colours.shadow(0.0))];
    el().size(wide, tall)
        .radius(corner)
        .fill(look.colours.light.into())
        .shadow(-1.0, 1.5, look.colours.shadow(0.45))
        .child(el().size(wide, tall).radius(corner).linear_gradient(PI, shade))
}

pub fn rain_soon(look: &Look, soon: &NextTwoHours) -> El {
    const TALLEST: f32 = 52.0;
    let quiet = look.colours.on_the_front.quiet;
    let hole = |_, share: ZeroToOne| {
        if share > 0.0 {
            slit(look, [SLIT, (share * TALLEST).max(SLIT)])
        } else {
            el().size(SLIT, SLIT).radius(SLIT / 2.0).border(1.2, quiet.into())
        }
    };
    col()
        .w_full()
        .px(MARGIN)
        .gap(10.0)
        .child(look.tell(&soon.sentence, TITLE))
        .child(bars_by_quarter(soon, TALLEST, hole))
        .child(names_of_the_half_hours(soon, look.inner(), Print::new(look.label, NAME), quiet))
}

pub fn week(look: &Look, report: &Report) -> El {
    const GAP: f32 = 10.0;
    const NARROWEST_SLIT_ROOM: f32 = 56.0;
    let (news, units, inks) = (look.news, report.units, look.colours.on_the_front);
    let days = &report.days;
    let name = news.widest((0..days.len()).map(|i| report.short_name(i).to_owned()), DAY);
    let rain = news.widest(days.iter().map(|day| report.rain_on(day)), RAIN);
    let low = news.widest(days.iter().map(|day| units.temp(day.low)), LOW);
    let high = news.widest(days.iter().map(|day| units.temp(day.high)), HIGH);
    let room = look.inner() - name - rain - low - high - 5.0 * GAP;
    let has_slits = room >= NARROWEST_SLIT_ROOM;
    let is_rain_under_the_name = room < -2.0 * GAP;
    let lines = if is_rain_under_the_name { news.height(DAY) + news.height(RAIN) } else { news.height(HIGH) };
    let temps = temperatures_of_days(days);
    let share = |temp: f32| (temp - temps.least) / temps.length().max(1.0);
    let days = (0..days.len()).map(|i| {
        let day = &days[i];
        let ending = |wide: f32, words: El| row().w(wide).justify_end().child(words);
        let slits = has_slits.then(|| {
            let (from, to) = (share(day.low) * (room - SLIT), share(day.high) * (room - SLIT) + SLIT);
            el().size(room, SLIT).child(slit(look, [to - from, SLIT]).absolute(from, 0.0))
        });
        let space = (!has_slits).then(|| el().grow(1.0));
        let chance = news.say(report.rain_on(day), RAIN, inks.quiet);
        let (under_the_name, beside_the_name) =
            if is_rain_under_the_name { (Some(chance), None) } else { (None, Some(ending(rain, chance))) };
        row_that_opens_a_day(report, i)
            .w_full()
            .h((lines + 16.0).max(LEAST_FOR_A_FINGER))
            .px(MARGIN)
            .gap(GAP)
            .items_center()
            .child(
                col()
                    .w(if is_rain_under_the_name { name.max(rain) } else { name })
                    .child(news.say(report.short_name(i), DAY, inks.ink))
                    .children(under_the_name),
            )
            .children(space)
            .children(beside_the_name)
            .child(ending(low, news.say(units.temp(day.low), LOW, inks.ink)))
            .children(slits.map(|slits| slits.mx(GAP / 2.0)))
            .child(ending(high, news.say(units.temp(day.high), HIGH, inks.ink)))
    });
    col().w_full().children(days)
}

pub fn details(look: &Look, title: El, details: &[Detail]) -> El {
    if details.is_empty() {
        return el();
    }
    let inks = look.colours.on_the_front;
    let rows = details.iter().map(|Detail { subject, value, note, .. }| {
        let value = look.news.say(value, VALUE, inks.ink).wrap();
        let name = look.label.say(subject.name(), NAME, inks.quiet).wrap();
        let note = (!note.is_empty()).then(|| look.news.say(note, BODY, inks.quiet).wrap());
        let words = if look.has_large_letters() {
            col().w_full().child(name).child(value).children(note)
        } else {
            let told = col().shrink().items_end().child(value).children(note);
            row().w_full().gap(16.0).items_center().justify_between().child(name).child(told)
        };
        col()
            .w_full()
            .py(9.0)
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), None).h(1.0).fill(inks.ink.alpha(0.2)))
            .child(words)
    });
    col().w_full().child(title).child(col().w_full().px(MARGIN).children(rows))
}

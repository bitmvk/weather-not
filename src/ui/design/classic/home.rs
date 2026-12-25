//! The page under everything: the headline, the next hours, the week and the details.

use super::sheet::{self, LIP, Sheet};
use super::{SIDE, ad, strip};
use crate::barry::{Scene, Spoken};
use crate::net::Error;
use crate::report::{Detail, Headline, Report, problem, title_in_two_rows};
use crate::ui::app::{Page, State};
use crate::ui::bar;
use crate::ui::design::{Home, button_that_may_help};
use crate::ui::hand::{Hand, PRINT};
use crate::ui::palette::{Rgb, WHITE, heat, rgb};
use crate::ui::parts::{self, FeltPress, Icon, family, print, sky_icon, wind_arrow};
use crate::ui::sky::{self, Look};
use crate::weather::Source;
use rune::{Cx, El, Transition, col, el, row};
use std::f32::consts::PI;

/// Room the bottom bar needs at the end of the page.
const BAR_ROOM: f32 = 96.0;

pub fn view(s: &State, cx: &Cx<State>, home: &Home, covered: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let (width, height) = cx.window_size();
    let moving = !cx.is_reduced_motion();
    let mut sheet =
        Sheet { key: "forecast", width, start: 900.0, room: [top + 6.0, height - bar::reach(bottom) - 6.0], covered };
    let night = || Look::sample(Scene::Night);
    let report = match home {
        Home::Weather(report) => report,
        Home::WaitingForAForecast(error) => {
            return sheet::view(s, sheet, &night(), moving, None, waiting(s, *error, &night(), width, top));
        }
        Home::AdBreak(ad) => {
            // Its own key, so that it starts at the top, and so does the forecast after it.
            (sheet.key, sheet.start) = ("break", height);
            let content = ad::view(s, ad, &night(), [width, height], [top, bottom]);
            return sheet::view(s, sheet, &night(), moving, None, content);
        }
    };
    let look = Look::of(&report.now, report.scene, report.sun);
    let hero;
    (hero, sheet.start) = self::hero(s, report, &look, [width, top], moving && !covered && !s.classic.sky_hidden);
    let hours = strip::view(s, report, None, look.mood, sheet);
    let foot = look.mood.foot();
    let rest = col()
        .w_full()
        .fill(foot.into())
        .pb(bottom + BAR_ROOM)
        .child(week(s, report, width))
        .child(grid(&report.details()))
        .child(footer(s, report));
    let content = col().w_full().child(hero).child(hours.view).child(rest).child(hours.bubble);
    // Keeps the words that scroll by out of the phone's own clock and icons.
    let shade = (s.classic.sky_hidden && top > 0.0).then(|| {
        el().key("shade")
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(top + 10.0)
            .linear_gradient(PI, [(0.0, foot.alpha(0.96)), (0.6, foot.alpha(0.9)), (1.0, foot.alpha(0.0))])
            .transition(Transition::opacity())
    });
    sheet::view(s, sheet, &look, moving, hours.picked, content).children(shade)
}

/// One of Barry's lines on its sky, with the name of the hand it is in.
pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let look = Look::sample(scene);
    let hand = if s.settings.always_print {
        String::new()
    } else {
        format!("{}. Tap the words for another hand.", s.hand().name)
    };
    let words = headline(s, &spoken.head, &spoken.tail, &look, [cx.window_size().0, top + 60.0]);
    el().w_full()
        .h_full()
        .fill(look.sky.into())
        .child(look.draw(!cx.is_reduced_motion()))
        .child(words.absolute(0.0, 0.0).tap(|s, _| s.desk.change_hand()))
        .child(row().pin(Some(24.0), None, Some(24.0), Some(bottom + 26.0)).justify_center().child(print(
            hand,
            14.5,
            400.0,
            look.ink(),
        )))
}

/// Barry's words on a moving sky.
fn headline(s: &State, head: &[String], tail: &str, look: &Look, size: [f32; 2]) -> El {
    written_by(s.hand(), s.desk.writing, head, tail, look, size)
}

/// A headline in a given hand. It is written afresh whenever `writing` changes.
pub fn written_by(hand: &Hand, writing: u64, head: &[String], tail: &str, look: &Look, [width, top]: [f32; 2]) -> El {
    let ink = look.ink().into();
    let words = hand.headline(head, look.slip(), [width, 372.0], ink, writing);
    let tail = hand.remark(tail, [width - SIDE - 22.0, 104.0], 1.0, ink);
    el().size(width, 500.0 + top)
        .child(words.absolute(0.0, top + 8.0))
        .child(tail.key(format!("tail{writing}")).enter_delay(0.9).absolute(SIDE, top + 388.0))
}

/// Shown until the first forecast arrives, or when it cannot.
fn waiting(s: &State, error: Option<&Error>, look: &Look, width: f32, top: f32) -> El {
    let page = el()
        .size(width, 900.0)
        .child(headline(s, &s.desk.script.head, &s.desk.script.tail, look, [width, top]).absolute(0.0, 0.0))
        .label(format!("{} {}", s.desk.script.head.join(" "), s.desk.script.tail));
    let help = error.map(|error| {
        col()
            .w(width - 2.0 * SIDE)
            .gap(12.0)
            .child(trouble(error, s.settings.source))
            .child(button_that_may_help(s, error))
            .absolute(SIDE, top + 510.0)
    });
    page.children(help)
}

/// What went wrong, in plain words.
fn trouble(error: &Error, source: Source) -> El {
    print(problem(error, source), 15.0, 400.0, WHITE).wrap().w_full()
}

/// What stands on the sky, and its height, which ends where the hours begin.
fn hero(s: &State, report: &Report, look: &Look, [width, top]: [f32; 2], moving: bool) -> (El, f32) {
    let (units, now) = (report.units, &report.now);
    let ink: Rgb = look.ink();
    let words = match report.headline() {
        // Print, not handwriting: this one matters.
        Headline::Warning { title, remark: advice } => {
            let head = PRINT.headline(&title_in_two_rows(title), "", [width, 372.0], ink.into(), 0);
            let tail = PRINT.remark(advice, [width - SIDE - 22.0, 104.0], 1.0, ink.into());
            el().size(width, 500.0 + top)
                .child(head.absolute(0.0, top + 8.0))
                .child(tail.absolute(SIDE, top + 388.0))
                .label(format!("{title}. {advice}"))
                .tap(|s, _| s.open(Page::Alerts))
        }
        Headline::Barry { rows: head, remark: tail } => {
            headline(s, head, tail, look, [width, top]).label(format!("{} {tail}", head.join(" ")))
        }
    };

    let fact = |words: String| print(words, 15.0, 400.0, ink);
    let facts = col()
        .child(fact(format!("Feels like {}", units.temp(now.feels))))
        .child(fact(format!("High {}, low {}", units.temp(report.high), units.temp(report.low))))
        .child(fact(report.wind(now.wind, now.wind_from)));
    let mut temp = parts::style(family::PRINT, 72.0, 600.0);
    (temp.tracking, temp.line_height) = (-3.6, 72.0);
    let reading = row()
        .items_center()
        .gap(16.0)
        // A hyphen here: the minus sign leaves a hole at this size.
        .child(rune::text(units.temp(now.temp).replace('−', "-")).font(temp).color(ink.into()))
        .child(facts);

    let mut height = 612.0 + top;
    let mut page = el().w(width);
    let mut extras = Vec::new();
    if let Some(soon) = &report.soon {
        extras.push(print(&soon.sentence, 15.0, 600.0, ink).absolute(SIDE, top + 600.0));
        extras.push(
            sky::water(&soon.millimetres_per_hour_by_quarter, [width, 62.0 + LIP], moving).absolute(0.0, top + 626.0),
        );
        height += 76.0;
    }
    if let Some(alert) = report.advisory() {
        let pill = row()
            .h(44.0)
            .px(14.0)
            .gap(6.0)
            .items_center()
            .radius(22.0)
            .fill(ink.alpha(0.14))
            .role("button")
            .tap(|s, _| s.open(Page::Alerts))
            .child(print(&alert.title, 15.0, 700.0, ink))
            .child(Icon::Right.draw(15.0, ink));
        extras.push(pill.absolute(SIDE - 4.0, height - 14.0));
        height += 46.0;
    }
    height += LIP;
    page = page.h(height).child(words.absolute(0.0, 0.0));
    (page.child(reading.absolute(SIDE - 3.0, top + 508.0)).children(extras), height)
}

fn week(s: &State, report: &Report, width: f32) -> El {
    let (units, days) = (report.units, &report.days);
    let lowest = days.iter().map(|d| d.low).fold(f32::MAX, f32::min);
    let highest = days.iter().map(|d| d.high).fold(f32::MIN, f32::max);
    let span = (highest - lowest).max(1.0);
    let room = width - 2.0 * SIDE;
    let title = match report.about_week() {
        Some(words) => s.hand().remark(words, [room, 90.0], 1.0, WHITE.into()),
        None => print("The week", 19.0, 600.0, WHITE),
    };
    // What is left for the bar once every other column has its place.
    let bar = (room - 46.0 - 22.0 - 42.0 - 38.0 - 38.0 - 50.0).max(24.0);
    let rows = days.iter().enumerate().map(|(i, day)| {
        let start = day.start;
        let at = |t: f32| (t - lowest) / span * bar;
        // Coloured like the line of the hours, end to end.
        let heats = [0.0, 0.25, 0.5, 0.75, 1.0].map(|k| (k, heat(day.low + (day.high - day.low) * k).into()));
        let range = el().size(bar, 8.0).radius(4.0).fill(WHITE.alpha(0.14)).child(
            el().absolute(at(day.low), 0.0)
                .size((at(day.high) - at(day.low)).max(8.0), 8.0)
                .radius(4.0)
                .linear_gradient(PI / 2.0, heats),
        );
        let cell = |w: f32, child: El| row().w(w).items_center().child(child);
        let right = |w: f32, child: El| row().w(w).items_center().justify_end().child(child);
        row()
            .w(width - 28.0)
            .h(36.0)
            .px(10.0)
            .items_center()
            .radius(12.0)
            .press_scale(0.98)
            .role("button")
            .label(format!("{}, {} to {}", report.day_name(i), units.temp(day.low), units.temp(day.high)))
            .tap(move |s, _| s.open_day(start))
            .child(cell(46.0, print(report.short_name(i), 14.0, 700.0, WHITE)))
            .child(cell(22.0, sky_icon(day.sky, false, 20.0, WHITE)))
            .child(right(42.0, print(report.rain_on(day), 13.0, 400.0, rgb(0xBFE2FF)).pr(4.0)))
            .child(right(38.0, print(units.temp(day.low), 14.0, 400.0, WHITE.alpha(0.8)).pr(8.0)))
            .child(range)
            .child(right(38.0, print(units.temp(day.high), 14.0, 700.0, WHITE)))
            .child(right(
                50.0,
                row().gap(4.0).items_center().child(wind_arrow(day.wind_from, WHITE)).child(print(
                    units.wind(day.wind),
                    14.0,
                    400.0,
                    WHITE,
                )),
            ))
    });
    col().w_full().pt(6.0).child(el().px(SIDE).pb(10.0).child(title)).child(col().px(14.0).children(rows))
}

/// Details in two columns.
pub fn grid(details: &[Detail]) -> El {
    let card = |Detail { value, name, note }: &Detail| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .px(16.0)
            .py(14.0)
            .radius(20.0)
            .fill(WHITE.alpha(0.09))
            .child(print(value, 26.0, 600.0, WHITE))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .justify_between()
                    .child(print(*name, 14.0, 400.0, WHITE))
                    .child(print(note, 14.0, 400.0, WHITE.alpha(0.75)).shrink().truncate()),
            )
    };
    let rows = details.chunks(2).map(|pair| row().w_full().gap(8.0).children(pair.iter().map(card)));
    col().w_full().px(16.0).pt(20.0).gap(8.0).children(rows)
}

fn footer(s: &State, report: &Report) -> El {
    let line = if s.is_fetching() { "Updating".to_owned() } else { report.credit() };
    let foot = col().w_full().px(SIDE).pt(14.0).gap(4.0);
    foot.children(s.error.as_ref().map(|error| trouble(error, report.forecast.source))).child(
        el().w_full()
            .min_h(44.0)
            .items_center()
            .role("button")
            .label(format!("{line}. Tap to update."))
            .tap(|s, _| s.refresh(true))
            .child(print(line, 14.0, 400.0, WHITE.alpha(0.8)).wrap().w_full()),
    )
}

use super::sheet::{self, LIP, Sheet};
use super::{SIDE, ad, large_temperature, strip};
use crate::barry::{Scene, Spoken};
use crate::net::Error;
use crate::report::{Detail, Headline, Report, problem, title_in_two_rows};
use crate::ui::app::{Page, State};
use crate::ui::bar;
use crate::ui::design::{Home, button_that_may_help};
use crate::ui::hand::{Hand, PRINT as SERIOUS_PRINT};
use crate::ui::palette::{Rgb, WHITE, heat, rgb};
use crate::ui::parts::{FeltPress, Icon, family, print, sky_icon, style, wind_arrow};
use crate::ui::sky::{self, Look};
use crate::units::Celsius;
use crate::weather::{Alert, Day, Source};
use rune::{Cx, El, Transition, col, el, row, text};
use std::f32::consts::PI;

const ROOM_FOR_THE_BOTTOM_BAR: f32 = 96.0;
const HEIGHT_WITHOUT_A_FORECAST: f32 = 900.0;
const HEADLINE: f32 = 372.0;
const TOP_OF_THE_REMARK: f32 = 388.0;
const HEADLINE_AND_REMARK: f32 = 500.0;

pub fn view(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let front = Front {
        s,
        safe_area: cx.safe_area(),
        size: cx.window_size().into(),
        is_moving: !cx.is_reduced_motion(),
        is_covered,
    };
    match home {
        Home::Weather(report) => front.weather(report),
        Home::WaitingForAForecast(error) => front.waiting(*error),
        Home::AdBreak(ad) => {
            let [top, _, bottom, _] = front.safe_area;
            let look = Look::sample(Scene::Night);
            let own_key_that_starts_at_the_top = "break";
            let sheet = front.sheet(own_key_that_starts_at_the_top, front.size[1]);
            sheet::view(s, sheet, &look, front.is_moving, None, ad::view(s, ad, &look, front.size, [top, bottom]))
        }
    }
}

struct Front<'a> {
    s: &'a State,
    safe_area: [f32; 4],
    size: [f32; 2],
    is_moving: bool,
    is_covered: bool,
}

impl Front<'_> {
    fn sheet(&self, key: &'static str, start: f32) -> Sheet {
        let [top, _, bottom, _] = self.safe_area;
        let [width, height] = self.size;
        Sheet { key, width, start, room: [top + 6.0, height - bar::reach(bottom) - 6.0], covered: self.is_covered }
    }

    fn weather(&self, report: &Report) -> El {
        let Front { s, size: [width, _], safe_area: [top, _, bottom, _], .. } = *self;
        let look = Look::of_report(report);
        let is_hero_moving = self.is_moving && !self.is_covered && !s.classic.sky_hidden;
        let hero = Hero::new(s, report, &look, [width, top], is_hero_moving);
        let sheet = self.sheet("forecast", hero.height);
        let hours = strip::next_24_hours(s, report, look.mood, sheet);
        let foot = look.mood.foot();
        let rest = col()
            .w_full()
            .fill(foot.into())
            .pb(bottom + ROOM_FOR_THE_BOTTOM_BAR)
            .child(week(s, report, width))
            .child(grid(&report.details()))
            .child(footer(s, report));
        let content = col()
            .w_full()
            .child(hero.view)
            .child(hours.view)
            .child(rest)
            .child(hours.bubble_that_reaches_past_the_hours);
        let has_words_under_the_clock = s.classic.sky_hidden && top > 0.0;
        sheet::view(s, sheet, &look, self.is_moving, hours.open_row_down_the_page, content)
            .children(has_words_under_the_clock.then(|| shade_behind_the_clock(top, foot)))
    }

    fn waiting(&self, error: Option<&Error>) -> El {
        let Front { s, size: [width, _], safe_area: [top, ..], .. } = *self;
        let look = Look::sample(Scene::Night);
        let script = &s.desk.script;
        let words = written(s, &script.head, &script.tail, &look, [width, top]).absolute(0.0, 0.0);
        let help = error.map(|error| {
            col()
                .w(width - 2.0 * SIDE)
                .gap(12.0)
                .child(trouble(error, s.settings.source))
                .child(button_that_may_help(s, error))
                .absolute(SIDE, top + HEADLINE_AND_REMARK + 10.0)
        });
        let content = el()
            .size(width, HEIGHT_WITHOUT_A_FORECAST)
            .child(words)
            .label(format!("{} {}", script.head.join(" "), script.tail))
            .children(help);
        let sheet = self.sheet("forecast", HEIGHT_WITHOUT_A_FORECAST);
        sheet::view(s, sheet, &look, self.is_moving, None, content)
    }
}

fn shade_behind_the_clock(top: f32, foot: Rgb) -> El {
    el().key("shade")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(top + 10.0)
        .linear_gradient(PI, [(0.0, foot.alpha(0.96)), (0.6, foot.alpha(0.9)), (1.0, foot.alpha(0.0))])
        .transition(Transition::opacity())
}

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let look = Look::sample(scene);
    let hand = if s.settings.always_print {
        String::new()
    } else {
        format!("{}. Tap the words for another hand.", s.hand().name)
    };
    let words = written(s, &spoken.head, &spoken.tail, &look, [cx.window_size().0, top + 60.0]);
    let name_of_the_hand = row().pin(Some(24.0), None, Some(24.0), Some(bottom + 26.0)).justify_center().child(print(
        hand,
        14.5,
        400.0,
        look.ink(),
    ));
    el().w_full()
        .h_full()
        .fill(look.sky.into())
        .child(look.draw(!cx.is_reduced_motion()))
        .child(words.absolute(0.0, 0.0).tap(|s, _| s.desk.change_hand()))
        .child(name_of_the_hand)
}

fn written(s: &State, head: &[String], tail: &str, look: &Look, size: [f32; 2]) -> El {
    written_by(s.hand(), s.desk.writing, head, tail, look, size)
}

pub fn written_by(hand: &Hand, writing: u64, head: &[String], tail: &str, look: &Look, [width, top]: [f32; 2]) -> El {
    let ink = look.ink().into();
    let guess = look.wrong_guess_that_barry_crosses_out();
    let head = hand.headline(head, guess, [width, HEADLINE], ink, writing);
    let tail = hand.remark(tail, room_for_the_remark(width), 1.0, ink);
    el().size(width, HEADLINE_AND_REMARK + top)
        .child(head.absolute(0.0, top + 8.0))
        .child(tail.key(format!("tail{writing}")).enter_delay(0.9).absolute(SIDE, top + TOP_OF_THE_REMARK))
}

fn room_for_the_remark(width: f32) -> [f32; 2] {
    [width - SIDE - 22.0, 104.0]
}

fn warning(title: &str, advice: &str, ink: Rgb, [width, top]: [f32; 2]) -> El {
    let head = SERIOUS_PRINT.headline(&title_in_two_rows(title), "", [width, HEADLINE], ink.into(), 0);
    let tail = SERIOUS_PRINT.remark(advice, room_for_the_remark(width), 1.0, ink.into());
    el().size(width, HEADLINE_AND_REMARK + top)
        .child(head.absolute(0.0, top + 8.0))
        .child(tail.absolute(SIDE, top + TOP_OF_THE_REMARK))
        .label(format!("{title}. {advice}"))
        .tap(|s, _| s.open(Page::Alerts))
}

fn trouble(error: &Error, source: Source) -> El {
    print(problem(error, source), 15.0, 400.0, WHITE).wrap().w_full()
}

pub fn fact(words: String, ink: Rgb) -> El {
    print(words, 15.0, 400.0, ink)
}

struct Hero {
    view: El,
    height: f32,
}

impl Hero {
    fn new(s: &State, report: &Report, look: &Look, [width, top]: [f32; 2], is_moving: bool) -> Hero {
        const RAIN_SOON: f32 = 76.0;
        const ADVISORY: f32 = 46.0;
        let ink = look.ink();
        let words = match report.headline() {
            Headline::Warning { title, remark: advice } => warning(title, advice, ink, [width, top]),
            Headline::Barry { rows, remark } => {
                written(s, rows, remark, look, [width, top]).label(format!("{} {remark}", rows.join(" ")))
            }
        };
        let mut height = 612.0 + top;
        let mut extras = Vec::new();
        if let Some(soon) = &report.soon {
            let water = sky::water(&soon.millimetres_per_hour_by_quarter, [width, 62.0 + LIP], is_moving);
            extras.push(print(&soon.sentence, 15.0, 600.0, ink).absolute(SIDE, top + 600.0));
            extras.push(water.absolute(0.0, top + 626.0));
            height += RAIN_SOON;
        }
        if let Some(alert) = report.advisory() {
            extras.push(pill(alert, ink).absolute(SIDE - 4.0, height - 14.0));
            height += ADVISORY;
        }
        height += LIP;
        let view = el()
            .w(width)
            .h(height)
            .child(words.absolute(0.0, 0.0))
            .child(reading(report, ink).absolute(SIDE - 3.0, top + 508.0))
            .children(extras);
        Hero { view, height }
    }
}

fn reading(report: &Report, ink: Rgb) -> El {
    let (units, now) = (report.units, &report.now);
    let facts = col()
        .child(fact(format!("Feels like {}", units.temp(now.feels)), ink))
        .child(fact(format!("High {}, low {}", units.temp(report.high), units.temp(report.low)), ink))
        .child(fact(report.wind(now.wind, now.wind_from), ink));
    let mut large = style(family::PRINT, 72.0, 600.0);
    (large.tracking, large.line_height) = (-3.6, 72.0);
    let temperature = text(large_temperature(&units.temp(now.temp))).font(large).color(ink.into());
    row().items_center().gap(16.0).child(temperature).child(facts)
}

fn pill(advisory: &Alert, ink: Rgb) -> El {
    row()
        .h(44.0)
        .px(14.0)
        .gap(6.0)
        .items_center()
        .radius(22.0)
        .fill(ink.alpha(0.14))
        .role("button")
        .tap(|s, _| s.open(Page::Alerts))
        .child(print(&advisory.title, 15.0, 700.0, ink))
        .child(Icon::Right.draw(15.0, ink))
}

fn week(s: &State, report: &Report, width: f32) -> El {
    let title = match report.about_week() {
        Some(words) => s.hand().remark(words, [width - 2.0 * SIDE, 90.0], 1.0, WHITE.into()),
        None => print("The week", 19.0, 600.0, WHITE),
    };
    let ranges = Ranges::new(&report.days, width);
    let rows = (0..report.days.len()).map(|i| ranges.row_of(report, i));
    col().w_full().pt(6.0).child(el().px(SIDE).pb(10.0).child(title)).child(col().px(Ranges::MARGIN).children(rows))
}

struct Ranges {
    width: f32,
    bar: f32,
    lowest: Celsius,
    degrees: Celsius,
}

impl Ranges {
    const MARGIN: f32 = 14.0;
    const PADDING: f32 = SIDE - Self::MARGIN;
    const NAME: f32 = 46.0;
    const SKY: f32 = 22.0;
    const RAIN: f32 = 42.0;
    const LOW: f32 = 38.0;
    const HIGH: f32 = 38.0;
    const WIND: f32 = 50.0;
    const LEAST_BAR: f32 = 24.0;
    const THICK: f32 = 8.0;

    fn new(days: &[Day], width: f32) -> Ranges {
        let lowest = days.iter().map(|day| day.low).fold(f32::MAX, f32::min);
        let highest = days.iter().map(|day| day.high).fold(f32::MIN, f32::max);
        let columns = [Self::NAME, Self::SKY, Self::RAIN, Self::LOW, Self::HIGH, Self::WIND];
        let left_over = width - 2.0 * SIDE - columns.iter().sum::<f32>();
        Ranges { width, bar: left_over.max(Self::LEAST_BAR), lowest, degrees: (highest - lowest).max(1.0) }
    }

    fn row_of(&self, report: &Report, index: usize) -> El {
        let (units, day) = (report.units, &report.days[index]);
        let (start, low, high) = (day.start, units.temp(day.low), units.temp(day.high));
        let cell = |width: f32, child: El| row().w(width).items_center().child(child);
        let ending = |width: f32, child: El| row().w(width).items_center().justify_end().child(child);
        let wind = row().gap(4.0).items_center().child(wind_arrow(day.wind_from, WHITE)).child(print(
            units.wind(day.wind),
            14.0,
            400.0,
            WHITE,
        ));
        row()
            .w(self.width - 2.0 * Self::MARGIN)
            .h(36.0)
            .px(Self::PADDING)
            .items_center()
            .radius(12.0)
            .press_scale(0.98)
            .role("button")
            .label(format!("{}, {low} to {high}", report.day_name(index)))
            .tap(move |s, _| s.open_day(start))
            .child(cell(Self::NAME, print(report.short_name(index), 14.0, 700.0, WHITE)))
            .child(cell(Self::SKY, sky_icon(day.sky, false, 20.0, WHITE)))
            .child(ending(Self::RAIN, print(report.rain_on(day), 13.0, 400.0, rgb(0xBFE2FF)).pr(4.0)))
            .child(ending(Self::LOW, print(low, 14.0, 400.0, WHITE.alpha(0.8)).pr(8.0)))
            .child(self.bar_of(day))
            .child(ending(Self::HIGH, print(high, 14.0, 700.0, WHITE)))
            .child(ending(Self::WIND, wind))
    }

    fn bar_of(&self, day: &Day) -> El {
        let at = |temp: Celsius| (temp - self.lowest) / self.degrees * self.bar;
        let colours = [0.0, 0.25, 0.5, 0.75, 1.0].map(|k| (k, heat(day.low + (day.high - day.low) * k).into()));
        let from_low_to_high = el()
            .absolute(at(day.low), 0.0)
            .size((at(day.high) - at(day.low)).max(Self::THICK), Self::THICK)
            .radius(Self::THICK / 2.0)
            .linear_gradient(PI / 2.0, colours);
        el().size(self.bar, Self::THICK).radius(Self::THICK / 2.0).fill(WHITE.alpha(0.14)).child(from_low_to_high)
    }
}

pub fn grid(details: &[Detail]) -> El {
    let rows = details.chunks(2).map(|pair| row().w_full().gap(8.0).children(pair.iter().map(card)));
    col().w_full().px(16.0).pt(20.0).gap(8.0).children(rows)
}

fn card(Detail { value, name, note }: &Detail) -> El {
    let name_and_note = row()
        .w_full()
        .gap(8.0)
        .justify_between()
        .child(print(*name, 14.0, 400.0, WHITE))
        .child(print(note, 14.0, 400.0, WHITE.alpha(0.75)).shrink().truncate());
    col()
        .grow(1.0)
        .min_w(0.0)
        .px(16.0)
        .py(14.0)
        .radius(20.0)
        .fill(WHITE.alpha(0.09))
        .child(print(value, 26.0, 600.0, WHITE))
        .child(name_and_note)
}

fn footer(s: &State, report: &Report) -> El {
    let line = if s.is_fetching() { "Updating".to_owned() } else { report.credit() };
    let button = el()
        .w_full()
        .min_h(44.0)
        .items_center()
        .role("button")
        .label(format!("{line}. Tap to update."))
        .tap(|s, _| s.refresh(true))
        .child(print(line, 14.0, 400.0, WHITE.alpha(0.8)).wrap().w_full());
    let trouble = s.error().map(|error| trouble(error, report.forecast.source));
    col().w_full().px(SIDE).pt(14.0).gap(4.0).children(trouble).child(button)
}

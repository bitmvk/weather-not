use super::HowFarTheTopHasGone;
use super::look::{
    BODY, CORNER, Look, MARGIN, PADDING, SMALL, SUB_HEADER, TEMPERATURE, TEXT_FROM_THE_EDGE, TITLE, TITLE_IN_THE_BAR,
    TITLE_OF_THE_PAGE,
};
use crate::barry::{Scene, Spoken, read_aloud};
use crate::report::{Headline, Report, problem};
use crate::ui::app::State;
use crate::ui::design::grouped::{
    LEAST_FOR_A_FINGER, Letters, Size, hours, hours_and_what_their_card_may_reach_over, week,
};
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_may_help, button_that_updates_and_its_words, name_of_the_city,
    severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::palette::Rgb;
use crate::ui::parts::{FeltPress, Icon, always_in_its_place, sky_icon_in};
use rune::{Align, Cx, El, ScrollPos, ScrollSpec, col, el, row};

const APP_BAR: f32 = 56.0;
const VIEWING_AREA_PER_HEIGHT: f32 = 0.42;
const GAP: f32 = 12.0;

impl Look {
    fn say(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.say(words, size, ink)
    }

    fn tell(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.tell(words, size, ink)
    }

    fn tell_in_the_middle(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        let width = self.grouped.width - 2.0 * (TEXT_FROM_THE_EDGE + PADDING);
        self.grouped.letters.tell_within(width, words, size, ink).align(Align::Center)
    }

    fn sub_header(&self, words: &str) -> El {
        el().w_full().px(TEXT_FROM_THE_EDGE).pt(24.0).pb(8.0).child(self.tell(words, SUB_HEADER, self.colours.quiet))
    }

    fn block(&self) -> El {
        col().w_full().px(PADDING).py(16.0).radius(CORNER).fill(self.colours.block.into())
    }

    fn button_bar_height(&self) -> f32 {
        const ICON_AND_SPACE: f32 = 40.0;
        ICON_AND_SPACE + self.letters_of_the_buttons().height(SMALL)
    }

    fn letters_of_the_buttons(&self) -> Letters {
        const LARGEST_SO_A_THIRD_OF_A_NARROW_PHONE_HOLDS_SETTINGS: f32 = 1.6;
        let letters = self.grouped.letters;
        Letters { times: letters.times.min(LARGEST_SO_A_THIRD_OF_A_NARROW_PHONE_HOLDS_SETTINGS), ..letters }
    }
}

fn beside_the_edges(block: El) -> El {
    el().w_full().px(MARGIN).pt(GAP).child(block)
}

fn viewing_area(look: Look, cx: &Cx<State>, words: Vec<El>) -> El {
    let top = cx.safe_area()[0];
    col()
        .w_full()
        .min_h(cx.window_size().1 * VIEWING_AREA_PER_HEIGHT)
        .px(TEXT_FROM_THE_EDGE + PADDING)
        .pt(top + 24.0)
        .pb(24.0)
        .gap(8.0)
        .justify_center()
        .items_center()
        .fill(look.colours.page.into())
        .children(words)
}

fn page_whose_top_shrinks(
    look: Look,
    cx: &Cx<State>,
    key: &'static str,
    top: &HowFarTheTopHasGone,
    title: String,
    viewing_area: El,
    rest: El,
) -> El {
    const GONE_AT: f32 = 0.625;
    let (viewing, bar) = (top.viewing_area.clone(), top.title_in_the_bar.clone());
    let (height, covered) = (top.height_of_the_viewing_area.clone(), APP_BAR + cx.safe_area()[0]);
    let measured = height.clone();
    let old_words_are_gone_before_new_ones_come = move |at: ScrollPos| {
        let part = (at.offset[1] / (height.get() - covered).max(1.0)).clamp(0.0, 1.0);
        viewing.set((1.0 - part / GONE_AT).clamp(0.0, 1.0));
        bar.set(((part - GONE_AT) / (1.0 - GONE_AT)).clamp(0.0, 1.0));
    };
    let title = look.say(title, TITLE_IN_THE_BAR, look.colours.ink).shrink().truncate();
    let app_bar = row()
        .key("title in the bar")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .min_h(cx.safe_area()[0] + APP_BAR)
        .pt(cx.safe_area()[0])
        .px(TEXT_FROM_THE_EDGE + LEAST_FOR_A_FINGER)
        .items_center()
        .justify_center()
        .fill(look.colours.page.into())
        .live_opacity(&top.title_in_the_bar)
        .child(title);
    let content = col()
        .w_full()
        .child(viewing_area.live_opacity(&top.viewing_area).on_layout_any(move |[_, _, _, tall], tx| {
            measured.set(tall);
            tx.live_only();
        }))
        .child(rest);
    el().w_full()
        .h_full()
        .fill(look.colours.page.into())
        .child(
            col()
                .key(key)
                .w_full()
                .h_full()
                .scroll(ScrollSpec::default())
                .on_scroll_offset(old_words_are_gone_before_new_ones_come)
                .child(content),
        )
        .child(app_bar)
}

fn barrys_line(look: Look, head: &[String], tail: &str) -> El {
    col()
        .w_full()
        .gap(8.0)
        .label(read_aloud(head, tail))
        .child(look.tell_in_the_middle(head.join(" "), TITLE_OF_THE_PAGE, look.colours.ink))
        .child(look.tell_in_the_middle(tail, BODY, look.colours.quiet))
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let look = Look::new(s, cx);
    let below = col().w_full().pb(cx.safe_area()[2] + look.button_bar_height() + 24.0);
    let name = name_of_the_city(s);
    let page = |key, title: String, words: Vec<El>, rest: El| {
        page_whose_top_shrinks(look, cx, key, &s.one_ui.home, title, viewing_area(look, cx, words), rest)
    };
    match home {
        Home::Weather(report) => {
            let title = format!("{name} {}", report.units.temp(report.now.temp));
            page("forecast", title, now(look, report), forecast(s, cx, look, report, is_covered, below))
        }
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            let help = error.map(|error| {
                let trouble = look.tell(problem(error, s.settings.source), BODY, look.colours.ink);
                beside_the_edges(look.block().gap(16.0).child(trouble).child(button_that_may_help(s, error)))
            });
            page("forecast", name.to_owned(), vec![barrys_line(look, &script.head, &script.tail)], below.children(help))
        }
        Home::AdBreak(ad) => {
            let words = look.tell_in_the_middle("Your ad here", TITLE_OF_THE_PAGE, look.colours.accent);
            let sign = beside_the_edges(look.block().py(48.0).child(words));
            page("break", name.to_owned(), vec![barrys_line(look, &ad.said.head, &ad.said.tail)], below.child(sign))
        }
    }
}

fn now(look: Look, report: &Report) -> Vec<El> {
    let (units, now) = (report.units, &report.now);
    let temperature = look.say(units.temp(now.temp), TEMPERATURE, look.colours.ink);
    let facts = format!(
        "Feels like {}. High {}, low {}.",
        units.temp(now.feels),
        units.temp(report.high),
        units.temp(report.low)
    );
    let words = match report.headline() {
        Headline::Warning { .. } => None,
        Headline::Barry { rows, remark } => Some(barrys_line(look, rows, remark)),
    };
    let facts = look.tell_in_the_middle(facts, BODY, look.colours.ink);
    [temperature].into_iter().chain(words).chain([facts]).collect()
}

fn forecast(s: &State, cx: &Cx<State>, look: Look, report: &Report, is_covered: bool, below: El) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let colours = look.colours;
    let warning = match report.headline() {
        Headline::Warning { title, remark: advice } => Some((title, advice)),
        Headline::Barry { .. } => None,
    };
    let warning = warning.map(|(title, advice)| {
        beside_the_edges(
            severe_sign_that_opens_the_warnings(look.block(), title, advice)
                .gap(4.0)
                .child(look.tell(title, TITLE_OF_THE_PAGE, colours.warning))
                .child(look.tell(advice, BODY, colours.ink)),
        )
    });
    let advisory = report.advisory().map(|alert| {
        let words = look.say(&alert.title, TITLE, colours.advisory).wrap().grow(1.0).shrink();
        let sign = sign_that_opens_the_warnings(row(), alert.title.clone())
            .w_full()
            .min_h(56.0)
            .px(PADDING)
            .py(12.0)
            .gap(12.0)
            .items_center()
            .radius(CORNER)
            .fill(colours.block.into());
        beside_the_edges(
            sign.child(Icon::Warning.draw(24.0, colours.advisory))
                .child(words)
                .child(Icon::Right.draw(18.0, colours.quiet)),
        )
    });
    let rain = report.soon.as_ref().map(|soon| beside_the_edges(look.block().child(look.grouped.rain_soon(soon))));
    let screen = Screen {
        key: "forecast",
        visible_from_top_to_bottom: [top + APP_BAR + 4.0, cx.window_size().1 - bottom - look.button_bar_height() - 4.0],
        is_covered,
    };
    let now = &report.now;
    let wind = beside_the_edges(
        look.block().child(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child(sky_icon_in(look.grouped.sky, now.sky, report.sun.is_down(), 32.0))
                .child(
                    col().grow(1.0).min_w(0.0).child(look.tell(now.sky.name(), TITLE, colours.ink)).child(look.tell(
                        report.wind(now.wind, now.wind_from),
                        BODY,
                        colours.quiet,
                    )),
                ),
        ),
    );
    let trouble = s.error().map(|error| {
        let words = look.tell(problem(error, report.forecast.source), BODY, colours.ink);
        el().w_full().px(TEXT_FROM_THE_EDGE).pt(16.0).child(words)
    });
    let (button, words) = button_that_updates_and_its_words(s, report);
    let words = look.tell(words, SMALL, colours.quiet);
    let button = button.min_h(LEAST_FOR_A_FINGER).mt(8.0).px(TEXT_FROM_THE_EDGE).items_center().child(words);
    let after_the_hours = col()
        .w_full()
        .child(look.sub_header(report.about_week().unwrap_or("The week")))
        .child(week(&look.grouped, report))
        .child(look.sub_header("Right now"))
        .child(look.grouped.details(&report.details()))
        .children(trouble)
        .child(button);
    let hours = hours(s, look.grouped, report, &report.ahead, screen);
    below
        .child(always_in_its_place(warning))
        .child(always_in_its_place(advisory))
        .child(wind)
        .child(always_in_its_place(rain))
        .child(look.sub_header(report.about_hours().unwrap_or("Next 24 hours")))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours))
}

pub fn line(s: &State, cx: &Cx<State>, _: Scene, spoken: &Spoken) -> El {
    let look = Look::new(s, cx);
    let words = barrys_line(look, &spoken.head, &spoken.tail);
    el().w_full().h_full().fill(look.colours.page.into()).child(viewing_area(look, cx, vec![words]))
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let look = Look::new(s, cx);
    let [top, _, bottom, _] = cx.safe_area();
    let (day, units, colours) = (&report.days[index], report.units, look.colours);
    let days = days_to_step_between(look, report, index, bottom);
    let tall_days = height_of_the_days(look) + bottom;
    let words = vec![
        look.tell_in_the_middle(report.day_name(index), TITLE_OF_THE_PAGE, colours.ink),
        look.tell_in_the_middle(format!("{}, {}", report.date_of(index), report.away(index)), BODY, colours.quiet),
        look.say(units.temp(day.high), TEMPERATURE, colours.ink),
        look.tell_in_the_middle(format!("{}, low {}", day.sky.name(), units.temp(day.low)), TITLE, colours.ink),
    ];
    let facts = [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)];
    let facts = look.block().gap(4.0).children(facts.map(|fact| look.tell(fact, BODY, colours.ink)));
    let screen = Screen {
        key: "day",
        visible_from_top_to_bottom: [top + APP_BAR + 4.0, cx.window_size().1 - tall_days - 4.0],
        is_covered: false,
    };
    let hours = hours(s, look.grouped, report, report.forecast.hours_of(day), screen);
    let after_the_hours =
        col().w_full().child(look.sub_header("The day")).child(look.grouped.details(&report.details_of(day)));
    let rest = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(tall_days + 24.0)
        .child(beside_the_edges(facts))
        .child(look.sub_header("Hour by hour"))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours));
    let back = el()
        .absolute(6.0, top + (APP_BAR - LEAST_FOR_A_FINGER) / 2.0)
        .size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER)
        .center()
        .role("button")
        .label("Back to now")
        .press_scale(0.94)
        .tap(|s, _| {
            s.leave_the_day();
        })
        .child(Icon::Back.draw(24.0, colours.ink));
    let title = report.day_name(index).to_owned();
    let page = page_whose_top_shrinks(look, cx, "day", &s.one_ui.day, title, viewing_area(look, cx, words), rest);
    el().key("day page").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(page).child(days).child(back)
}

fn height_of_the_days(look: Look) -> f32 {
    const SPACE: f32 = 24.0;
    SPACE + look.grouped.letters.height(SMALL) + look.grouped.letters.height(TITLE)
}

fn days_to_step_between(look: Look, report: &Report, shown: usize, bottom: f32) -> El {
    let colours = look.colours;
    let tabs = (0..report.days.len()).map(|i| {
        let is_shown = i == shown;
        let (ground, ink) = if is_shown {
            (colours.button.ground.alpha(1.0), colours.button.ink)
        } else {
            (rune::Color::TRANSPARENT, colours.ink)
        };
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        tab_of_a_day(report, i, is_shown)
            .min_w(LEAST_FOR_A_FINGER * look.grouped.letters.times.max(1.0))
            .min_h(LEAST_FOR_A_FINGER)
            .radius(18.0)
            .fill(ground)
            .child(look.say(&report.day_name(i)[..3], SMALL, ink))
            .child(look.say(date, TITLE, ink))
    });
    let days = row().min_w(look.grouped.width).px(MARGIN).children(tabs);
    row()
        .key("tabs")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(height_of_the_days(look) + bottom)
        .pb(bottom)
        .items_center()
        .fill(colours.page.into())
        .scroll_x()
        .child(days)
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let look = Look::new(s, cx);
    let bottom = cx.safe_area()[2];
    let (name, ink) = (name_of_the_city(s), look.colours.ink);
    let button = |icon: Icon, words: &str| {
        let words = look.letters_of_the_buttons().say(words, SMALL.weighing(600.0), ink).shrink().truncate();
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .px(2.0)
            .gap(4.0)
            .press_scale(0.94)
            .child(icon.draw(24.0, ink))
            .child(words)
    };
    let buttons = [button(Icon::Sliders, "Settings"), button(Icon::Pin, name), button(Icon::Globe, "Map")];
    bar_across_the_bottom(buttons, name).h(bottom + look.button_bar_height()).pb(bottom).fill(look.colours.page.into())
}

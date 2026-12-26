use super::look::{BODY, BODY_LARGE, DISPLAY, HEADLINE, LABEL, LABEL_LARGE, Look, MARGIN, SECTION, TITLE, TITLE_LARGE};
use super::shapes::cookie;
use super::sky::{HEIGHT_OF_THE_SHAPES, ground, shapes};
use crate::barry::{Scene, Spoken, read_aloud};
use crate::report::{Headline, Report, problem};
use crate::ui::app::State;
use crate::ui::design::grouped::{
    LEAST_FOR_A_FINGER, Letters, OnIts, Size, hours, hours_and_what_their_card_may_reach_over, sky_over,
    weather_that_leaves_as_the_page_scrolls, week,
};
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_may_help, button_that_updates_and_its_words, name_of_the_city,
    severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{FeltPress, Icon, SkyInks, always_in_its_place, sky_icon_in};
use crate::ui::sky;
use crate::weather::Sky;
use rune::{Cx, El, ScrollPos, ScrollSpec, Transition, col, el, row};

const TOOLBAR: f32 = 64.0;
const FROM_THE_EDGES: f32 = 16.0;
const TAB: f32 = 48.0;
const AROUND_THE_TABS: f32 = 16.0;
const EXTRA_LARGE_CORNER: f32 = 28.0;

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let sky = match home {
        Home::Weather(report) => sky::Look::of_report(report),
        Home::WaitingForAForecast(_) | Home::AdBreak(_) => sky::Look::sample(Scene::Night),
    };
    let look = Look::new(s, cx, &sky);
    let [top, _, bottom, _] = cx.safe_area();
    let (key, content) = match home {
        Home::Weather(report) => ("forecast", forecast(s, cx, look, report, is_covered)),
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            let help = error.map(|error| {
                let trouble = look.tell(problem(error, s.settings.source), BODY_LARGE, look.roles.on_surface);
                col().w_full().px(MARGIN).gap(16.0).child(trouble).child(button_that_may_help(s, error))
            });
            ("forecast", barrys_line(look, &script.head, &script.tail).children(help))
        }
        Home::AdBreak(ad) => {
            let sign = look.card(look.roles.tertiary_container).items_center().py(40.0).child(look.say(
                "Your ad here",
                HEADLINE,
                look.roles.tertiary_container.ink,
            ));
            let page = barrys_line(look, &ad.said.head, &ad.said.tail);
            ("break", page.child(el().w_full().px(MARGIN).child(sign)))
        }
    };
    let content = col().w_full().child(weather(look, &sky)).child(content);
    let content = content.pt(top + 8.0).pb(bottom + FROM_THE_EDGES + TOOLBAR + 24.0);
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default()).child(content);
    el().w_full()
        .h_full()
        .fill(look.roles.page.into())
        .child(ground(&look.sky))
        .child(weather_that_leaves_as_the_page_scrolls(scroll, |s| &mut s.grouped.weather_of_home, share_in_sight))
        .children(s.grouped.weather_of_home.is_gone.then(|| shade_behind_the_clock(look, top)))
}

fn share_in_sight(at: ScrollPos) -> f32 {
    1.0 - at.offset[1] / HEIGHT_OF_THE_SHAPES
}

fn weather(look: Look, sky: &sky::Look) -> El {
    let size = [look.grouped.width, HEIGHT_OF_THE_SHAPES];
    shapes(sky, &look.sky, size).size(size[0], size[1]).mb(12.0)
}

fn shade_behind_the_clock(look: Look, top: f32) -> El {
    el().key("shade")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(top)
        .fill(look.sky.top.alpha(0.94))
        .transition(Transition::opacity())
}

impl Look {
    fn say(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.say(words, size, ink)
    }

    fn tell(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.tell(words, size, ink)
    }

    fn tell_large(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        const PADDING_OF_A_CARD: f32 = 20.0;
        let width = self.grouped.width_of_a_group() - 2.0 * PADDING_OF_A_CARD;
        self.grouped.letters.tell_within(width, words, size, ink)
    }

    fn height_of_the_tabs(&self) -> f32 {
        const SPACE: f32 = 8.0;
        (self.grouped.letters.height(LABEL) + self.grouped.letters.height(TITLE) + SPACE).max(TAB)
    }

    fn heading(&self, words: &str) -> El {
        el().w_full().px(MARGIN).pt(32.0).pb(12.0).child(self.tell_large(words, SECTION, self.roles.on_surface))
    }

    fn card(&self, colors: OnIts) -> El {
        col().w_full().px(20.0).py(20.0).radius(EXTRA_LARGE_CORNER).fill(colors.ground.into())
    }
}

fn barrys_line(look: Look, head: &[String], tail: &str) -> El {
    let words = col()
        .w_full()
        .px(MARGIN)
        .gap(12.0)
        .label(read_aloud(head, tail))
        .child(look.tell_large(head.join(" "), HEADLINE, look.roles.on_surface))
        .child(look.tell(tail, BODY_LARGE, look.roles.on_surface_variant));
    col().w_full().gap(24.0).child(words)
}

fn forecast(s: &State, cx: &Cx<State>, look: Look, report: &Report, is_covered: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let roles = look.roles;
    let words = match report.headline() {
        Headline::Warning { title, remark: advice } => {
            let ink = roles.error_container.ink;
            let sign = severe_sign_that_opens_the_warnings(look.card(roles.error_container), title, advice)
                .gap(8.0)
                .child(look.tell_large(title, HEADLINE, ink))
                .child(look.tell(advice, BODY_LARGE, ink));
            col().w_full().px(MARGIN).child(sign)
        }
        Headline::Barry { rows, remark } => barrys_line(look, rows, remark),
    };
    let advisory = report.advisory().map(|alert| {
        let ink = roles.on_surface;
        let sign = sign_that_opens_the_warnings(row(), alert.title.clone())
            .w_full()
            .min_h(56.0)
            .px(20.0)
            .py(12.0)
            .gap(12.0)
            .items_center()
            .radius(EXTRA_LARGE_CORNER)
            .fill(roles.item.into())
            .child(Icon::Warning.draw(24.0, roles.gold))
            .child(look.say(&alert.title, TITLE, ink).wrap().grow(1.0).shrink())
            .child(Icon::Right.draw(18.0, ink));
        el().w_full().px(MARGIN).pt(16.0).child(sign)
    });
    let rain = report.soon.as_ref().map(|soon| {
        let on_a_card = look.card(OnIts { ground: roles.item, ink: roles.on_surface });
        el().w_full().px(MARGIN).pt(16.0).child(on_a_card.child(look.grouped.rain_soon(soon)))
    });
    let screen = Screen {
        key: "forecast",
        visible_from_top_to_bottom: [top + 8.0, cx.window_size().1 - bottom.max(FROM_THE_EDGES) - TOOLBAR - 8.0],
        is_covered,
    };
    let trouble = s.error().map(|error| {
        let words = look.tell(problem(error, report.forecast.source), BODY, roles.on_surface);
        el().w_full().px(MARGIN).pt(16.0).child(words)
    });
    let (button, credit) = button_that_updates_and_its_words(s, report);
    let credit = look.tell(credit, LABEL_LARGE, roles.on_surface_variant);
    let button = button.min_h(LEAST_FOR_A_FINGER).mt(12.0).px(MARGIN).items_center().child(credit);
    let after_the_hours = col()
        .w_full()
        .child(look.heading(report.about_week().unwrap_or("The week")))
        .child(week(&look.grouped, report))
        .child(look.heading("Right now"))
        .child(look.grouped.details(&report.details()))
        .children(trouble)
        .child(button);
    let hours = hours(s, look.grouped, report, &report.ahead, screen);
    col()
        .w_full()
        .child(words)
        .child(reading_now(look, report))
        .child(always_in_its_place(advisory))
        .child(always_in_its_place(rain))
        .child(look.heading(report.about_hours().unwrap_or("Next 24 hours")))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours))
}

fn reading_now(look: Look, report: &Report) -> El {
    let (units, now) = (report.units, &report.now);
    let facts = [
        format!("Feels like {}", units.temp(now.feels)),
        format!("High {}, low {}", units.temp(report.high), units.temp(report.low)),
        report.wind(now.wind, now.wind_from),
    ];
    hero(look, units.temp(now.temp), (now.sky, report.sun.is_down()), now.sky.name(), &facts)
}

fn hero(look: Look, temperature: String, (sky, is_dark): (Sky, bool), title: &str, facts: &[String]) -> El {
    const COOKIE: f32 = 156.0;
    const PETAL: f32 = 56.0;
    const PART_FOR_THE_NUMBER: f32 = 0.8;
    const LEAST_FOR_THE_FACTS: f32 = 130.0;
    let (roles, times) = (look.roles, look.grouped.letters.times.max(1.0));
    let size = COOKIE * times.min(1.5);
    let number = look.grouped.letters.so_that_words_fit(&temperature, DISPLAY, size * PART_FOR_THE_NUMBER);
    let (petal, on_the_petal) = (look.grouped.icon(PETAL), roles.tertiary_container);
    let ink = on_the_petal.ink;
    let inks = SkyInks { cloud: ink, rain: ink, gold: ink };
    let temperature = el()
        .size(size, size)
        .child(cookie(size, roles.primary.ground).absolute(0.0, 0.0))
        .child(col().absolute(0.0, 0.0).size(size, size).center().child(look.say(
            temperature,
            number,
            roles.primary.ink,
        )))
        .child(
            col()
                .absolute(size - petal, size - petal)
                .size(petal, petal)
                .radius(petal / 2.0)
                .center()
                .fill(on_the_petal.ground.into())
                .child(sky_icon_in(inks, sky, is_dark, look.grouped.icon(32.0))),
        );
    let facts = facts.iter().map(|fact| look.tell(fact, BODY, roles.on_surface_variant));
    let words = col()
        .grow(1.0)
        .flex_basis(LEAST_FOR_THE_FACTS * times)
        .min_w(0.0)
        .gap(4.0)
        .child(look.tell_large(title, TITLE_LARGE, roles.on_surface))
        .children(facts);
    row().w_full().px(MARGIN).pt(24.0).gaps(20.0, 16.0).items_center().flex_wrap().child(temperature).child(words)
}

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let sky = sky::Look::sample(scene);
    let look = Look::new(s, cx, &sky);
    let words = barrys_line(look, &spoken.head, &spoken.tail);
    let page = col().w_full().pt(cx.safe_area()[0] + 56.0).child(weather(look, &sky)).child(words);
    el().w_full().h_full().child(ground(&look.sky)).child(page)
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let sky = sky::Look::of_day(report.place, report.forecast, &report.days[index]);
    let look = Look::new(s, cx, &sky);
    let [top, _, bottom, _] = cx.safe_area();
    let (day, units, roles) = (&report.days[index], report.units, look.roles);
    let facts = [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)];
    let title =
        col().w_full().px(MARGIN).child(look.tell_large(report.day_name(index), HEADLINE, roles.on_surface)).child(
            look.tell(
                format!("{}, {}", report.date_of(index), report.away(index)),
                BODY_LARGE,
                roles.on_surface_variant,
            ),
        );
    let low = format!("{}, low {}", day.sky.name(), units.temp(day.low));
    let screen = Screen {
        key: "day",
        visible_from_top_to_bottom: [
            top + look.height_of_the_tabs() + AROUND_THE_TABS + 8.0,
            cx.window_size().1 - bottom - 8.0,
        ],
        is_covered: false,
    };
    let hours = hours(s, look.grouped, report, report.forecast.hours_of(day), screen);
    let after_the_hours =
        col().w_full().child(look.heading("The day")).child(look.grouped.details(&report.details_of(day)));
    let content = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(bottom + 32.0)
        .child(weather(look, &sky))
        .child(title)
        .child(hero(look, units.temp(day.high), (day.sky, false), &low, &facts))
        .child(look.heading("Hour by hour"))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours));
    let scroll = col().key("day").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content);
    let page = col().w_full().h_full().pt(top).child(back_and_days_to_step_between(look, report, index)).child(scroll);
    el().key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(roles.page.into())
        .child(ground(&look.sky))
        .child(page)
}

fn back_and_days_to_step_between(look: Look, report: &Report, shown: usize) -> El {
    let tall = look.height_of_the_tabs();
    const INNER_CORNER: f32 = 8.0;
    let (roles, count) = (look.roles, report.days.len());
    let tabs = (0..count).map(|i| {
        let is_shown = i == shown;
        let OnIts { ground, ink } = if is_shown { roles.primary } else { roles.secondary_container };
        let corner = |is_at_an_end: bool| if is_shown || is_at_an_end { tall / 2.0 } else { INNER_CORNER };
        let (left, right) = (corner(i == 0), corner(i + 1 == count));
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        tab_of_a_day(report, i, is_shown)
            .min_w(TAB * look.grouped.letters.times.max(1.0))
            .min_h(tall)
            .corners([left, right, right, left])
            .fill(ground.into())
            .child(look.say(&report.day_name(i)[..3], LABEL, ink))
            .child(look.say(date, TITLE, ink))
    });
    let back = el()
        .size(TAB, TAB)
        .center()
        .radius(TAB / 2.0)
        .role("button")
        .label("Back to now")
        .press_scale(0.94)
        .tap(|s, _| {
            s.leave_the_day();
        })
        .child(Icon::Back.draw(24.0, roles.on_surface));
    let days = row().min_w(look.grouped.width - TAB - 24.0).gap(2.0).pr(MARGIN).children(tabs);
    let tabs = row().key("tabs").grow(1.0).min_w(0.0).scroll_x().child(days);
    row().w_full().min_h(tall + AROUND_THE_TABS).pl(4.0).gap(4.0).items_center().child(back).child(tabs)
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    const LARGEST_SO_MOST_NAMES_FIT: f32 = 1.6;
    let look = Look::new(s, cx, &sky_over(s));
    let toolbar = look.roles.primary_container;
    let name = name_of_the_city(s);
    let letters = look.grouped.letters;
    let letters = Letters { times: letters.times.min(LARGEST_SO_MOST_NAMES_FIT), ..letters };
    let picture = |icon: Icon| el().w(LEAST_FOR_A_FINGER).press_scale(0.9).child(icon.draw(24.0, toolbar.ink));
    let city = row()
        .gap(6.0)
        .press_scale(0.96)
        .child(letters.say(name, TITLE, toolbar.ink).shrink().truncate())
        .child(Icon::Down.draw(18.0, toolbar.ink));
    bar_across_the_bottom([picture(Icon::Sliders), city, picture(Icon::Globe)], name)
        .pin(Some(FROM_THE_EDGES), None, Some(FROM_THE_EDGES), Some(cx.safe_area()[2].max(FROM_THE_EDGES)))
        .h(TOOLBAR)
        .px(8.0)
        .gap(4.0)
        .radius(TOOLBAR / 2.0)
        .fill(toolbar.ground.into())
        .shadow(3.0, 8.0, rgb(0).alpha(0.3))
}

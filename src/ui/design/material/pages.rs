use super::look::{
    BODY, BODY_LARGE, DISPLAY, HEADLINE, LABEL, LABEL_LARGE, Look, MARGIN, PADDING, SECTION, TITLE, TITLE_LARGE,
};
use super::shapes::{Outline, filled};
use super::sky::{RoomAroundTheReading, ground, shapes};
use crate::barry::{Scene, Spoken, read_aloud};
use crate::report::{Detail, Headline, Report, Subject, problem};
use crate::ui::app::{Page, State};
use crate::ui::design::grouped::{
    HoursInABlock, LEAST_FOR_A_FINGER, Letters, OnIts, Size, WeatherBehindAPage, hours_in_a_block, icon_of, sky_over,
    weather_that_leaves_as_the_page_scrolls,
};
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, button_that_leaves_the_day, button_that_may_help, button_that_opens_the_cities, button_that_opens_the_map,
    button_that_opens_the_settings, button_that_updates_and_its_words, name_of_the_city, row_that_opens_a_day,
    severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::palette::Rgb;
use crate::ui::parts::{FeltPress, Icon, SkyInks, always_in_its_place, sky_icon_in};
use crate::ui::sky;
use crate::units::ZeroToOne;
use crate::weather::{Hour, Sky};
use rune::{Color, Cx, El, ScrollSpec, Tx, col, el, row};

const APP_BAR: f32 = 64.0;
pub const NAVIGATION_BAR: f32 = 68.0;
const GAP: f32 = 12.0;
const EXTRA_LARGE_CORNER: f32 = 28.0;
const LARGEST_LETTERS_IN_A_BAR: f32 = 1.3;

impl Look {
    fn say(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.say(words, size, ink)
    }

    fn tell(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.tell(words, size, ink)
    }

    fn tell_large(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        let width = self.grouped.width_of_a_group() - 2.0 * PADDING_OF_A_HEADLINE;
        self.grouped.letters.tell_within(width, words, size, ink)
    }

    fn card(&self, colors: OnIts) -> El {
        col().w_full().px(PADDING).py(PADDING).radius(EXTRA_LARGE_CORNER).fill(colors.ground.into())
    }

    fn title_of_a_card(&self, icon: Icon, words: &str) -> El {
        let ink = self.roles.on_surface;
        row()
            .w_full()
            .px(PADDING)
            .pt(PADDING)
            .pb(10.0)
            .gap(10.0)
            .child(icon.draw(self.grouped.icon(22.0), ink))
            .child(self.say(words, TITLE, ink).wrap().grow(1.0).shrink().min_w(0.0))
    }

    fn letters_in_a_bar(&self) -> Letters {
        let letters = self.grouped.letters;
        Letters { times: letters.times.min(LARGEST_LETTERS_IN_A_BAR), ..letters }
    }
}

const PADDING_OF_A_HEADLINE: f32 = 20.0;

fn beside_the_edges(card: El) -> El {
    el().w_full().px(MARGIN).pb(GAP).child(card)
}

struct AppBar<'a> {
    before_the_title: Option<El>,
    title: &'a str,
    subtitle: Option<String>,
    after_the_title: Option<El>,
}

fn app_bar(look: Look, top: f32, weather: &WeatherBehindAPage, bar: AppBar) -> El {
    const FROM_THE_SIDE: f32 = 8.0;
    const PICTURE_OF_THE_SKY_BESIDE_THE_TITLE: f32 = 88.0;
    let AppBar { before_the_title, title, subtitle, after_the_title } = bar;
    let (letters, roles) = (look.letters_in_a_bar(), look.roles);
    let subtitle = subtitle.map(|words| letters.say(words, BODY, roles.on_surface_variant).truncate());
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .pl(if before_the_title.is_some() { 4.0 } else { MARGIN - FROM_THE_SIDE })
        .pr(PICTURE_OF_THE_SKY_BESIDE_THE_TITLE)
        .child(letters.say(title, TITLE_LARGE, roles.on_surface).truncate())
        .children(subtitle);
    let once_the_page_scrolls = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(roles.sheet.into())
        .live_opacity(&weather.share_of_the_bar_over_the_page);
    let content = row()
        .absolute(0.0, top)
        .w(look.grouped.width)
        .h(APP_BAR)
        .px(FROM_THE_SIDE)
        .items_center()
        .children(before_the_title)
        .child(words)
        .children(after_the_title);
    el().key("title")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(top + APP_BAR)
        .child(once_the_page_scrolls)
        .child(content)
}

struct Reading<'a> {
    temperature: String,
    sky: Sky,
    is_dark: bool,
    condition: &'a str,
    facts: Vec<String>,
}

const HERO: Size = Size::new(112.0, 116.0, 600.0);
const LEAST_BESIDE_A_READING: f32 = 24.0;

fn reading_in_the_middle(look: Look, reading: Reading) -> (El, RoomAroundTheReading) {
    const MOST_FOR_THE_NUMBER: ZeroToOne = 0.62;
    const ICON: f32 = 28.0;
    const GAP_AFTER_THE_ICON: f32 = 10.0;
    let Reading { temperature, sky, is_dark, condition, facts } = reading;
    let (letters, ink, width) = (look.grouped.letters, look.roles.on_surface, look.grouped.width);
    let size = letters.so_that_words_fit(&temperature, HERO, width * MOST_FOR_THE_NUMBER);
    let room = width - 2.0 * LEAST_BESIDE_A_READING;
    let icon = look.grouped.icon(ICON);
    let beside_the_words = icon + GAP_AFTER_THE_ICON;
    let size_of_the_condition = letters.so_that_words_fit(condition, TITLE_LARGE, room - beside_the_words);
    let wide_condition = beside_the_words + letters.width(condition, size_of_the_condition);
    let widest = facts
        .iter()
        .map(|fact| letters.width(fact, BODY_LARGE))
        .chain([wide_condition, letters.width(&temperature, size)])
        .fold(0.0, f32::max)
        .min(room);
    let condition = row()
        .max_w(room)
        .gap(GAP_AFTER_THE_ICON)
        .items_center()
        .child(sky_icon_in(look.roles.icons, sky, is_dark, icon))
        .child(look.say(condition, size_of_the_condition, ink).wrap().shrink().min_w(0.0));
    let number = look.say(temperature, size, ink);
    let facts = facts.into_iter().map(|fact| look.say(fact, BODY_LARGE, ink).wrap().align(rune::Align::Center));
    let words = col()
        .w_full()
        .px(LEAST_BESIDE_A_READING)
        .pt(ABOVE_A_READING)
        .pb(24.0)
        .items_center()
        .child(condition)
        .child(number)
        .children(facts);
    (words, RoomAroundTheReading { width, at_each_side: (width - widest) / 2.0 })
}

const ABOVE_A_READING: f32 = 20.0;

struct Shown<'a> {
    key: &'static str,
    weather: &'a WeatherBehindAPage,
    find_the_weather: crate::ui::design::grouped::FindTheWeather,
    bar: AppBar<'a>,
}

fn page_over_the_sky(
    look: Look,
    cx: &Cx<State>,
    sky: &sky::Look,
    shown: Shown,
    reading: (El, RoomAroundTheReading),
    cards: El,
) -> El {
    let Shown { key, weather, find_the_weather, bar } = shown;
    let top = cx.safe_area()[0];
    let (words, room) = reading;
    let content = col()
        .w_full()
        .child(shapes(sky, &look.sky, room, top + APP_BAR + ABOVE_A_READING))
        .child(words.pt(top + APP_BAR + ABOVE_A_READING + room.strip_above()))
        .child(cards);
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default()).child(content);
    el().w_full()
        .h_full()
        .fill(look.roles.page.into())
        .child(ground(&look.sky))
        .child(weather_that_leaves_as_the_page_scrolls(scroll, find_the_weather))
        .child(app_bar(look, top, weather, bar))
}

fn empty_sky(look: Look, cx: &Cx<State>) -> (El, RoomAroundTheReading) {
    const SHARE_OF_THE_PAGE: ZeroToOne = 0.24;
    let width = look.grouped.width;
    let sky = el().w_full().child(el().h(cx.window_size().1 * SHARE_OF_THE_PAGE));
    (sky, RoomAroundTheReading { width, at_each_side: width / 2.0 })
}

fn barrys_line(look: Look, head: &[String], tail: &str) -> El {
    let on_it = look.roles.barry;
    let card = look
        .card(on_it)
        .px(PADDING_OF_A_HEADLINE)
        .py(PADDING_OF_A_HEADLINE)
        .gap(6.0)
        .label(read_aloud(head, tail))
        .child(look.tell_large(head.join(" "), HEADLINE, on_it.ink))
        .child(look.tell(tail, BODY_LARGE, on_it.ink));
    beside_the_edges(card)
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let sky = match home {
        Home::Weather(report) => sky::Look::of_report(report),
        Home::WaitingForAForecast(_) | Home::AdBreak(_) => sky::Look::sample(Scene::Night),
    };
    let look = Look::new(s, cx, &sky);
    let mut subtitle = None;
    let (key, reading, cards) = match home {
        Home::Weather(report) => {
            subtitle = Some(report.updated());
            let (words, room) = reading_now(look, report);
            let reading = words.claims_drag_axis(true).on_drag(State::swipe_to_another_city);
            ("forecast", (reading, room), forecast(s, cx, look, report, is_covered))
        }
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            let help = error.map(|error| {
                let trouble = look.tell(problem(error, s.settings.source), BODY_LARGE, look.roles.on_surface);
                beside_the_edges(
                    look.card(look.roles.card())
                        .gap(16.0)
                        .child(trouble)
                        .child(button_that_may_help(&s.theme(cx), error)),
                )
            });
            let cards = col().w_full().child(barrys_line(look, &script.head, &script.tail)).children(help);
            ("forecast", empty_sky(look, cx), cards)
        }
        Home::AdBreak(ad) => {
            let on_it = look.roles.tertiary_container;
            let sign = look.card(on_it).items_center().py(40.0).child(look.say("Your ad here", HEADLINE, on_it.ink));
            let cards = col().w_full().child(barrys_line(look, &ad.said.head, &ad.said.tail));
            ("break", empty_sky(look, cx), cards.child(beside_the_edges(sign)))
        }
    };
    let on_the_button = look.roles.secondary_container;
    let settings =
        button_that_opens_the_settings(el().size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER)).press_scale(0.94).child(
            el().size(40.0, 40.0)
                .center()
                .radius(20.0)
                .fill(on_the_button.ground.into())
                .child(Icon::Sliders.draw(24.0, on_the_button.ink)),
        );
    let bar = AppBar { before_the_title: None, title: name_of_the_city(s), subtitle, after_the_title: Some(settings) };
    let shown =
        Shown { key, weather: &s.grouped.weather_of_home, find_the_weather: |s| &mut s.grouped.weather_of_home, bar };
    let below_the_cards = cx.safe_area()[2] + NAVIGATION_BAR + 24.0;
    page_over_the_sky(look, cx, &sky, shown, reading, cards.pb(below_the_cards))
}

fn high_and_low(report: &Report, high: f32, low: f32) -> String {
    format!("High {} · Low {}", report.units.temp(high), report.units.temp(low))
}

fn reading_now(look: Look, report: &Report) -> (El, RoomAroundTheReading) {
    let (units, now) = (report.units, &report.now);
    let reading = Reading {
        temperature: units.temp(now.temp),
        sky: now.sky,
        is_dark: report.sun.is_down(),
        condition: now.sky.name(),
        facts: vec![
            format!("Feels like {}", units.temp(now.feels)),
            high_and_low(report, report.high, report.low),
            report.wind(now.wind, now.wind_from),
        ],
    };
    reading_in_the_middle(look, reading)
}

fn forecast(s: &State, cx: &Cx<State>, look: Look, report: &Report, is_covered: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let roles = look.roles;
    let words = match report.headline() {
        Headline::Warning { title, remark: advice } => {
            let ink = roles.warning.ink;
            beside_the_edges(
                severe_sign_that_opens_the_warnings(look.card(roles.warning), title, advice)
                    .px(PADDING_OF_A_HEADLINE)
                    .py(PADDING_OF_A_HEADLINE)
                    .gap(8.0)
                    .child(Icon::Warning.draw(28.0, ink))
                    .child(look.tell_large(title, HEADLINE, ink))
                    .child(look.tell(advice, BODY_LARGE, ink)),
            )
        }
        Headline::Barry { rows, remark } => barrys_line(look, rows, remark),
    };
    let advisory = report.advisory().map(|alert| {
        let ink = roles.on_surface;
        let sign = sign_that_opens_the_warnings(row(), alert.title.clone())
            .w_full()
            .min_h(56.0)
            .px(PADDING_OF_A_HEADLINE)
            .py(12.0)
            .gap(12.0)
            .items_center()
            .radius(EXTRA_LARGE_CORNER)
            .fill(roles.card.into())
            .child(Icon::Warning.draw(24.0, roles.gold))
            .child(look.say(&alert.title, TITLE, ink).wrap().grow(1.0).shrink())
            .child(Icon::Right.draw(18.0, ink));
        beside_the_edges(sign)
    });
    let rain = report
        .soon
        .as_ref()
        .map(|soon| beside_the_edges(look.card(look.roles.card()).child(look.grouped.rain_soon(soon))));
    let trouble = s.error().map(|error| {
        let words = look.tell(problem(error, report.forecast.source), BODY, roles.on_surface);
        el().w_full().px(MARGIN).pt(16.0).child(words)
    });
    let (button, credit) = button_that_updates_and_its_words(s, report);
    let credit = look.tell(credit, BODY, roles.on_surface);
    let after_the_block = col()
        .w_full()
        .pt(GAP)
        .child(days(look, report, Some(report.about_week().unwrap_or("The week")), None))
        .child(tiles(look, &report.details()))
        .children(trouble)
        .child(button.min_h(LEAST_FOR_A_FINGER).mt(8.0).px(MARGIN).items_center().child(credit));
    let hours = HoursInABlock {
        title: look.title_of_a_card(Icon::Clock, report.about_hours().unwrap_or("Next 24 hours")),
        hours: &report.ahead,
        after_the_block,
        screen: Screen {
            key: "forecast",
            visible_from_top_to_bottom: [top + APP_BAR + 8.0, cx.window_size().1 - bottom - NAVIGATION_BAR - 8.0],
            is_covered,
        },
    };
    col()
        .w_full()
        .child(words)
        .child(always_in_its_place(advisory))
        .child(always_in_its_place(rain))
        .child(hours_in_a_block(s, look.grouped, report, hours))
}

fn days(look: Look, report: &Report, title: Option<&str>, shown: Option<usize>) -> El {
    const NARROWEST: f32 = 56.0;
    const CORNER_WHEN_CHOSEN: f32 = 20.0;
    const BETWEEN: f32 = 6.0;
    let (roles, letters) = (look.roles, look.grouped.letters);
    let day_and_words = report.days.iter().enumerate().map(|(i, day)| {
        let [low, high] = [day.low, day.high].map(|temp| report.units.temp(temp));
        let name = if shown.is_some() { report.day_name(i)[..3].to_owned() } else { report.short_name(i).to_owned() };
        (i, [high, low, report.rain_on(day), name, report.zone.day_of_the_month(day.noon()).to_string()])
    });
    let day_and_words: Vec<_> = day_and_words.collect();
    let widest = letters.widest(day_and_words.iter().flat_map(|(_, words)| words.clone()), TITLE);
    let wide = (widest + 20.0).max(NARROWEST);
    let capsules = day_and_words.into_iter().map(|(i, [high, low, rain, name, date])| {
        let is_shown = shown == Some(i);
        let (ink, quiet, drop, icons) = if is_shown {
            let ink = roles.primary.ink;
            (ink, ink, ink, SkyInks { cloud: ink, rain: ink, gold: ink })
        } else {
            (roles.on_surface, roles.on_surface_variant, roles.icons.rain, roles.icons)
        };
        let button = match shown {
            Some(_) => tab_of_a_day(report, i, is_shown).grow(0.0).flex_basis(wide),
            None => col().child(row_that_opens_a_day(report, i).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))),
        };
        let capsule = button
            .w(wide)
            .py(14.0)
            .items_center()
            .radius(if is_shown { CORNER_WHEN_CHOSEN } else { wide / 2.0 })
            .child(look.say(high, TITLE, ink))
            .child(look.say(low, BODY, quiet))
            .child(sky_icon_in(icons, report.days[i].sky, false, look.grouped.icon(28.0)).my(6.0))
            .child(el().h(letters.height(LABEL)).child(look.say(rain, LABEL.weighing(700.0), drop)))
            .child(look.say(name, LABEL_LARGE, ink))
            .child(look.say(date, LABEL, quiet));
        if is_shown { capsule.fill(roles.primary.ground.into()) } else { capsule.border(1.0, roles.outline.into()) }
    });
    let room = look.grouped.width_of_a_group() - 2.0 * PADDING;
    let capsules = row().min_w(room).px(PADDING).gap(BETWEEN).justify_between().children(capsules);
    let above = if title.is_some() { 0.0 } else { PADDING };
    let card = col()
        .w_full()
        .pt(above)
        .pb(PADDING)
        .radius(EXTRA_LARGE_CORNER)
        .fill(roles.card.into())
        .children(title.map(|title| look.title_of_a_card(Icon::Calendar, title)))
        .child(row().key("tabs").w_full().clip_rounded(EXTRA_LARGE_CORNER).scroll_x().child(capsules));
    beside_the_edges(card)
}

fn tiles(look: Look, details: &[Detail]) -> El {
    const GAP_AFTER_THE_ICON: f32 = 5.0;
    let roles = look.roles;
    let are_all_plain = look.grouped.has_letters_that_need_the_whole_width();
    let size = ((look.grouped.width_of_a_group() - GAP) / 2.0).max(1.0);
    let tile = |(i, detail): (usize, &Detail)| {
        let is_alone_in_its_row = i % 2 == 0 && i + 1 == details.len();
        let (outline, on_it) = match i % 6 {
            _ if are_all_plain || is_alone_in_its_row => (None, roles.card()),
            1 => (Some(Outline::COOKIE_OF_TWELVE), roles.sun_container),
            2 => (Some(Outline::CLOVER), roles.tertiary_container),
            5 => (Some(Outline::COOKIE_OF_NINE), roles.primary),
            _ => (None, roles.card()),
        };
        let room = size * if outline.is_some() { 0.72 } else { 0.84 };
        let words_in = |room: f32, words: &str, size: Size| {
            let letters = look.grouped.letters;
            letters
                .say(words, letters.so_that_words_fit(words, size, room), on_it.ink)
                .wrap()
                .align(rune::Align::Center)
        };
        let words = |words: &str, size: Size| words_in(room, words, size);
        let icon = look.grouped.icon(18.0);
        let room_for_the_name = size * 0.84;
        let name = row()
            .max_w(room_for_the_name)
            .gap(GAP_AFTER_THE_ICON)
            .items_center()
            .child(icon_of(detail.subject).draw(icon, on_it.ink))
            .child(
                words_in(room_for_the_name - icon - GAP_AFTER_THE_ICON, detail.subject.name(), LABEL_LARGE)
                    .shrink()
                    .min_w(0.0),
            );
        let content = col()
            .w_full()
            .min_h(size)
            .center()
            .gap(4.0)
            .child(name)
            .child(words(&detail.value, if detail.value.chars().count() > 6 { SECTION } else { VALUE }))
            .children((!detail.note.is_empty()).then(|| words(&detail.note, BODY)));
        let ground = match outline {
            Some(outline) => filled(outline, size, on_it.ground).absolute(0.0, 0.0),
            None => el()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(EXTRA_LARGE_CORNER)
                .fill(on_it.ground.into()),
        };
        el().grow(1.0).flex_basis(0.0).min_w(0.0).child(ground).child(content)
    };
    look.grouped.two_by_two(GAP, details.iter().enumerate().map(tile).collect())
}

const VALUE: Size = DISPLAY;

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let sky = sky::Look::sample(scene);
    let look = Look::new(s, cx, &sky);
    let top = cx.safe_area()[0] + APP_BAR + ABOVE_A_READING;
    let (empty, room) = empty_sky(look, cx);
    let words = barrys_line(look, &spoken.head, &spoken.tail);
    let page = col().w_full().child(shapes(&sky, &look.sky, room, top)).child(empty.pt(top)).child(words);
    el().w_full().h_full().child(ground(&look.sky)).child(page)
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let sky = sky::Look::of_day(report.place, report.forecast, &report.days[index]);
    let look = Look::new(s, cx, &sky);
    let [top, _, bottom, _] = cx.safe_area();
    let (day, units) = (&report.days[index], report.units);
    let reading = Reading {
        temperature: units.temp(day.high),
        sky: day.sky,
        is_dark: false,
        condition: day.sky.name(),
        facts: vec![high_and_low(report, day.high, day.low), report.fall_on(day), report.wind(day.wind, day.wind_from)],
    };
    let mut details = report.details_of(day);
    for detail in details.iter_mut().filter(|detail| detail.subject == Subject::Daylight && detail.note.is_empty()) {
        detail.note = report.sunrise_to_sunset(day);
    }
    let hours = HoursInABlock {
        title: look.title_of_a_card(Icon::Clock, "Hour by hour"),
        hours: report.forecast.hours_of(day),
        after_the_block: col().w_full().pt(GAP).child(tiles(look, &details)),
        screen: Screen {
            key: "day",
            visible_from_top_to_bottom: [top + APP_BAR + 8.0, cx.window_size().1 - bottom - 8.0],
            is_covered: false,
        },
    };
    let cards =
        col().w_full().pb(bottom + 32.0).child(days(look, report, None, Some(index))).child(
            col().key(format!("day{}", day.start)).w_full().child(hours_in_a_block(s, look.grouped, report, hours)),
        );
    let back = button_that_leaves_the_day(el().size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER))
        .press_scale(0.94)
        .child(Icon::Arrow.draw(24.0, look.roles.on_surface));
    let shown = Shown {
        key: "day",
        weather: &s.grouped.weather_of_the_day,
        find_the_weather: |s| &mut s.grouped.weather_of_the_day,
        bar: AppBar {
            before_the_title: Some(back),
            title: report.day_name(index),
            subtitle: Some(format!("{}, {}", report.date_of(index), report.away(index))),
            after_the_title: None,
        },
    };
    let page = page_over_the_sky(look, cx, &sky, shown, reading_in_the_middle(look, reading), cards);
    el().key("day page").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(page)
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let look = Look::new(s, cx, &sky_over(s));
    let (roles, letters, bottom) = (look.roles, look.letters_in_a_bar(), cx.safe_area()[2]);
    let is_on_the_map = s.pages.last() == Some(&Page::Map);
    let destination = |icon: Icon, words: &str, is_here: bool| {
        let OnIts { ground, ink } = roles.secondary_container;
        let ground = if is_here { ground.into() } else { Color::TRANSPARENT };
        let (ink, weight) = if is_here { (ink, 700.0) } else { (roles.on_surface_variant, 500.0) };
        let pill = el().size(56.0, 32.0).center().radius(16.0).fill(ground).child(icon.draw(24.0, ink));
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .h(NAVIGATION_BAR)
            .gap(4.0)
            .child(pill)
            .child(letters.say(words, LABEL.weighing(weight), ink))
            .checked(is_here)
    };
    let weather = destination(Icon::Sunny, "Weather", !s.cities_open && !is_on_the_map)
        .center()
        .role("tab")
        .label("Weather")
        .tap(|s: &mut State, tx: &mut Tx| {
            let is_already_here = s.pages.is_empty() && !s.cities_open;
            if is_already_here {
                tx.scroll_to("forecast", 0.0, 0.0);
            }
            s.go_home();
        });
    let cities = button_that_opens_the_cities(destination(Icon::Pin, "Cities", s.cities_open), name_of_the_city(s));
    let map = button_that_opens_the_map(destination(Icon::Globe, "Map", is_on_the_map && !s.cities_open));
    row()
        .key("bar")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(bottom + NAVIGATION_BAR)
        .pb(bottom)
        .px(8.0)
        .fill(roles.sheet.into())
        .child(weather)
        .child(cities)
        .child(map)
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let look = Look::new(s, cx, &sky::Look::of_report(report));
    let title = look.title_of_a_card(Icon::Clock, "For example");
    let hours = HoursInABlock { title, hours, after_the_block: el(), screen: Screen::OF_AN_EXAMPLE };
    hours_in_a_block(s, look.grouped, report, hours)
}

use super::look::{
    BODY, CORNER, Look, MARGIN, PADDING, SMALL, TEMPERATURE, TEXT_FROM_THE_EDGE, TITLE, TITLE_IN_THE_BAR,
    TITLE_OF_THE_PAGE, VALUE,
};
use crate::barry::{Scene, Spoken, read_aloud};
use crate::report::{Detail, Headline, Report, Subject, problem};
use crate::ui::app::{Page, State};
use crate::ui::design::grouped::{
    FindTheWeather, HoursInABlock, LEAST_FOR_A_FINGER, Letters, Size, WeatherBehindAPage, hours_in_a_block, icon_of,
    sky_over, weather_that_leaves_as_the_page_scrolls,
};
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, button_that_leaves_the_day, button_that_may_help, button_that_opens_the_cities, button_that_opens_the_map,
    button_that_updates_and_its_words, name_of_the_city, row_that_opens_a_day, severe_sign_that_opens_the_warnings,
    sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{FeltPress, Icon, always_in_its_place, sky_icon_in};
use crate::ui::sky::{self, SoftSky};
use crate::units::ZeroToOne;
use crate::weather::Hour;
use rune::{Color, Cx, El, ScrollSpec, Transition, Tx, col, el, row};
use std::f32::consts::{FRAC_PI_2, PI};

const APP_BAR: f32 = 56.0;
const BOTTOM_BAR: f32 = 56.0;
const GAP: f32 = 12.0;
const GAP_IN_A_ROW: f32 = 10.0;
const ICON_IN_A_ROW: f32 = 26.0;
const DROP: f32 = 18.0;
const LARGEST_LETTERS_IN_A_BAR: f32 = 1.5;
const HEIGHT_OF_A_FADE: f32 = 40.0;

impl Look {
    fn say(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.say(words, size, ink)
    }

    fn tell(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.tell(words, size, ink)
    }

    fn tell_large(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.grouped.letters.tell_within(self.grouped.width_of_a_group() - 2.0 * PADDING, words, size, ink)
    }

    fn block(&self) -> El {
        self.block_as_wide_as_its_row_makes_it().w_full()
    }

    fn block_as_wide_as_its_row_makes_it(&self) -> El {
        col().px(PADDING).py(16.0).radius(CORNER).fill(self.grouped.ground_of_a_block())
    }

    fn title_of_a_block(&self, words: &str) -> El {
        col()
            .w_full()
            .px(PADDING)
            .pt(16.0)
            .pb(8.0)
            .gap(12.0)
            .child(self.tell(words, TITLE, self.colours.ink))
            .child(el().w_full().h(1.0).fill(self.colours.ink.alpha(0.14)))
    }

    fn letters_in_a_bar(&self) -> Letters {
        let letters = self.grouped.letters;
        Letters { times: letters.times.min(LARGEST_LETTERS_IN_A_BAR), ..letters }
    }

    fn in_a_pill(&self, content: El, weather: &WeatherBehindAPage) -> El {
        const CORNER_OF_A_PILL: f32 = LEAST_FOR_A_FINGER / 2.0;
        let pill = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(CORNER_OF_A_PILL)
            .fill(self.colours.pill.into())
            .shadow(2.0, 10.0, rgb(0).alpha(0.2))
            .live_opacity(&weather.share_of_the_bar_over_the_page);
        el().h(LEAST_FOR_A_FINGER).child(pill).child(content.h(LEAST_FOR_A_FINGER))
    }

    fn fade_at_the_bottom(&self, height: f32) -> El {
        let foot = self.colours.sky[2];
        let solid_from = (HEIGHT_OF_A_FADE / height).min(1.0);
        el().pin(Some(0.0), None, Some(0.0), Some(0.0))
            .h(height)
            .linear_gradient(PI, [(0.0, foot.alpha(0.0)), (solid_from, foot.into()), (1.0, foot.into())])
    }
}

fn beside_the_edges(block: El) -> El {
    el().w_full().px(MARGIN).pb(GAP).child(block)
}

struct Shown<'a> {
    key: &'static str,
    weather: &'a WeatherBehindAPage,
    find_the_weather: FindTheWeather,
    sky: &'a sky::Look,
    is_covered: bool,
    before_the_title: Option<El>,
    title: &'a str,
    after_the_title: Option<El>,
}

fn page_over_the_sky(look: Look, cx: &Cx<State>, shown: Shown, reading: El, blocks: El) -> El {
    let Shown { key, weather, find_the_weather, sky, is_covered, before_the_title, title, after_the_title } = shown;
    let top = cx.safe_area()[0];
    let content = col().w_full().pt(top + APP_BAR).child(reading.live_opacity(&weather.share_in_sight)).child(blocks);
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default()).child(content);
    let upper = look.colours.sky[0];
    let fade = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(top + APP_BAR + 8.0)
        .linear_gradient(PI, [(0.0, upper.into()), (0.45, upper.into()), (1.0, upper.alpha(0.0))])
        .live_opacity(&weather.share_of_the_bar_over_the_page);
    let title = look.letters_in_a_bar().say(title, TITLE_IN_THE_BAR, look.colours.ink).truncate();
    let title = row().px(PADDING).items_center().child(title.shrink());
    let bar = row()
        .key("title")
        .pin(Some(MARGIN), Some(top + (APP_BAR - LEAST_FOR_A_FINGER) / 2.0), Some(MARGIN), None)
        .h(LEAST_FOR_A_FINGER)
        .gap(8.0)
        .items_center()
        .children(before_the_title.map(|button| look.in_a_pill(button, weather)))
        .child(row().grow(1.0).min_w(0.0).child(look.in_a_pill(title, weather).shrink().min_w(0.0)))
        .children(after_the_title.map(|button| look.in_a_pill(button, weather)));
    el().w_full()
        .h_full()
        .child(sky_behind(look, cx, sky, weather, is_covered))
        .child(weather_that_leaves_as_the_page_scrolls(scroll, find_the_weather))
        .child(fade)
        .child(bar)
}

fn sky_behind(look: Look, cx: &Cx<State>, sky: &sky::Look, weather: &WeatherBehindAPage, is_covered: bool) -> El {
    let behind = SoftSky {
        from_the_top: look.colours.sky,
        share_in_sight: &weather.share_in_sight,
        below_the_clock: cx.safe_area()[0],
    };
    sky.draw_in_soft_colours(behind, weather.moves(cx, is_covered))
}

fn reading_at_the_left(look: Look, temperature: &str, condition: &str, facts: &[String]) -> El {
    const SHARE_LEFT_OF_THE_PICTURE: ZeroToOne = 0.62;
    let wide = look.grouped.width * SHARE_LEFT_OF_THE_PICTURE - TEXT_FROM_THE_EDGE;
    let letters = look.grouped.letters;
    let size = letters.so_that_words_fit(temperature, TEMPERATURE, wide);
    let facts = facts.iter().map(|fact| look.tell(fact, BODY, look.colours.ink));
    el().w_full().px(TEXT_FROM_THE_EDGE).pt(4.0).pb(20.0).child(
        col()
            .w(wide)
            .child(look.say(temperature, size, look.colours.ink))
            .child(letters.tell_within(wide, condition, TITLE_IN_THE_BAR, look.colours.ink).mb(4.0))
            .children(facts),
    )
}

fn barrys_line(look: Look, head: &[String], tail: &str) -> El {
    let block = look
        .block()
        .gap(4.0)
        .label(read_aloud(head, tail))
        .child(look.tell_large(head.join(" "), TITLE_OF_THE_PAGE, look.colours.ink))
        .child(look.tell(tail, BODY, look.colours.quiet));
    beside_the_edges(block)
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let sky = match home {
        Home::Weather(report) => sky::Look::of_report(report),
        Home::WaitingForAForecast(_) | Home::AdBreak(_) => sky::Look::sample(Scene::Night),
    };
    let look = Look::new(s, cx, &sky);
    let bottom = cx.safe_area()[2] + BOTTOM_BAR;
    let (key, reading, blocks) = match home {
        Home::Weather(report) => {
            let blocks = forecast(s, cx, look, report, is_covered);
            let reading = el().w_full().claims_drag_axis(true).on_drag(State::swipe_to_another_city);
            ("forecast", reading.child(now(look, report)), blocks)
        }
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            let help = error.map(|error| {
                let trouble = look.tell(problem(error, s.settings.source), BODY, look.colours.ink);
                beside_the_edges(look.block().gap(16.0).child(trouble).child(button_that_may_help(&s.theme(cx), error)))
            });
            ("forecast", empty_sky(cx), barrys_line(look, &script.head, &script.tail).children(help))
        }
        Home::AdBreak(ad) => {
            let words = look.say("Your ad here", TITLE_OF_THE_PAGE, look.colours.accent);
            let sign = beside_the_edges(look.block().py(48.0).items_center().child(words));
            ("break", empty_sky(cx), col().w_full().child(barrys_line(look, &ad.said.head, &ad.said.tail)).child(sign))
        }
    };
    let more = el()
        .size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER)
        .center()
        .role("button")
        .label("More options")
        .expanded(s.one_ui.is_menu_open)
        .press_scale(0.9)
        .tap(|s, _| s.one_ui.is_menu_open = !s.one_ui.is_menu_open)
        .child(Icon::More.draw(24.0, look.colours.ink));
    let shown = Shown {
        key,
        weather: &s.grouped.weather_of_home,
        find_the_weather: |s| &mut s.grouped.weather_of_home,
        sky: &sky,
        is_covered,
        before_the_title: None,
        title: name_of_the_city(s),
        after_the_title: Some(more),
    };
    page_over_the_sky(look, cx, shown, reading, blocks.pb(bottom + 24.0)).children(menu(s, cx, look))
}

fn empty_sky(cx: &Cx<State>) -> El {
    const SHARE_OF_THE_PAGE: ZeroToOne = 0.26;
    el().w_full().h(cx.window_size().1 * SHARE_OF_THE_PAGE)
}

fn menu(s: &State, cx: &Cx<State>, look: Look) -> Vec<El> {
    if !s.one_ui.is_menu_open {
        return Vec::new();
    }
    let item = |words: &str, press: fn(&mut State, &mut Tx)| {
        row()
            .w_full()
            .min_h(LEAST_FOR_A_FINGER)
            .px(TEXT_FROM_THE_EDGE)
            .items_center()
            .role("menuitem")
            .label(words.to_owned())
            .tap(move |s, tx| {
                s.one_ui.is_menu_open = false;
                press(s, tx);
            })
            .child(look.say(words, BODY, look.colours.ink))
    };
    let veil = el()
        .key("veil of the menu")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .label("Close the menu")
        .tap(|s, _| s.one_ui.is_menu_open = false);
    let menu = col()
        .key("menu")
        .pin(None, Some(cx.safe_area()[0] + 4.0), Some(MARGIN), None)
        .min_w(200.0)
        .py(8.0)
        .radius(CORNER)
        .fill(look.colours.card.into())
        .shadow(6.0, 24.0, rgb(0).alpha(0.22))
        .transition(Transition::scale(0.9).combined(Transition::opacity()))
        .child(item("Update now", |s, _| s.refresh(true)))
        .child(item("Settings", |s, _| s.open(Page::Settings)));
    vec![veil, menu]
}

fn now(look: Look, report: &Report) -> El {
    let (units, now) = (report.units, &report.now);
    let facts = [
        high_and_low(report, report.high, report.low),
        format!("Feels like {}", units.temp(now.feels)),
        report.wind(now.wind, now.wind_from),
    ];
    reading_at_the_left(look, &units.temp(now.temp), now.sky.name(), &facts)
}

fn high_and_low(report: &Report, high: f32, low: f32) -> String {
    format!("↑{} / ↓{}", report.units.temp(high), report.units.temp(low))
}

fn forecast(s: &State, cx: &Cx<State>, look: Look, report: &Report, is_covered: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let colours = look.colours;
    let words = match report.headline() {
        Headline::Warning { title, remark: advice } => beside_the_edges(
            severe_sign_that_opens_the_warnings(look.block(), title, advice)
                .fill(colours.ground_of_a_warning.into())
                .gap(4.0)
                .child(Icon::Warning.draw(24.0, colours.warning))
                .child(look.tell_large(title, TITLE_OF_THE_PAGE, colours.warning))
                .child(look.tell(advice, BODY, colours.ink)),
        ),
        Headline::Barry { rows, remark } => barrys_line(look, rows, remark),
    };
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
            .fill(look.grouped.ground_of_a_block());
        beside_the_edges(
            sign.child(Icon::Warning.draw(24.0, colours.advisory))
                .child(words)
                .child(Icon::Right.draw(18.0, colours.quiet)),
        )
    });
    let rain = report.soon.as_ref().map(|soon| beside_the_edges(look.block().child(look.grouped.rain_soon(soon))));
    let trouble = s.error().map(|error| {
        let words = look.tell(problem(error, report.forecast.source), BODY, colours.ink);
        el().w_full().px(TEXT_FROM_THE_EDGE).pt(16.0).child(words)
    });
    let (button, words_of_the_button) = button_that_updates_and_its_words(s, report);
    let words_of_the_button = look.tell(words_of_the_button, SMALL, colours.quiet);
    let button = button.min_h(LEAST_FOR_A_FINGER).mt(8.0).px(TEXT_FROM_THE_EDGE).items_center();
    let after_the_block = col()
        .w_full()
        .pt(GAP)
        .child(beside_the_edges(week(look, report)))
        .child(tiles(look, &report.details()))
        .children(trouble)
        .child(button.child(words_of_the_button));
    let hours = HoursInABlock {
        title: look.title_of_a_block(report.about_hours().unwrap_or("Next 24 hours")),
        hours: &report.ahead,
        after_the_block,
        screen: Screen {
            key: "forecast",
            visible_from_top_to_bottom: [top + APP_BAR + 4.0, cx.window_size().1 - bottom - BOTTOM_BAR - 4.0],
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

struct ColumnsOfTheWeek {
    rain: f32,
    temperature: f32,
    are_in_one_row: bool,
}

impl ColumnsOfTheWeek {
    fn of(look: Look, report: &Report) -> ColumnsOfTheWeek {
        const LEAST_SPACE_AFTER_A_NAME: f32 = 8.0;
        let (letters, days) = (look.grouped.letters, &report.days);
        let names = letters.widest((0..days.len()).map(|i| report.short_name(i).to_owned()), TITLE);
        let rain = letters.widest(days.iter().map(|day| report.rain_on(day)), SMALL.weighing(700.0));
        let temperatures = days.iter().flat_map(|day| [day.low, day.high]).map(|temp| report.units.temp(temp));
        let temperature = letters.widest(temperatures, TITLE);
        let rain = if rain > 0.0 { rain + DROP * letters.times } else { 0.0 };
        let words = names + rain + look.grouped.icon(ICON_IN_A_ROW) + 2.0 * temperature + 4.0 * GAP_IN_A_ROW;
        let room = look.grouped.width_of_a_group() - 2.0 * PADDING - LEAST_SPACE_AFTER_A_NAME;
        ColumnsOfTheWeek { rain, temperature, are_in_one_row: words <= room }
    }
}

fn week(look: Look, report: &Report) -> El {
    let columns = ColumnsOfTheWeek::of(look, report);
    let days = (0..report.days.len()).map(|i| {
        let day = &report.days[i];
        let ending = |wide: f32, child: Option<El>| row().w(wide).justify_end().children(child);
        let [low, high] = [day.low, day.high].map(|temp| report.units.temp(temp));
        let name = look.say(report.short_name(i), TITLE, look.colours.ink).grow(1.0);
        let rain = ending(columns.rain, look.grouped.rain(report.rain_on(day), look.colours.ink));
        let icon = sky_icon_in(look.grouped.sky, day.sky, false, look.grouped.icon(ICON_IN_A_ROW));
        let high = ending(columns.temperature, Some(look.say(high, TITLE, look.colours.ink)));
        let low = ending(columns.temperature, Some(look.say(low, TITLE.weighing(400.0), look.colours.quiet)));
        let in_a_row = || row().w_full().gap(GAP_IN_A_ROW).items_center();
        let words = if columns.are_in_one_row {
            in_a_row().child(name).child(rain).child(icon).child(high).child(low)
        } else {
            let first = in_a_row().child(name).child(icon);
            col().w_full().py(6.0).child(first).child(in_a_row().justify_end().child(rain).child(high).child(low))
        };
        row_that_opens_a_day(report, i).w_full().min_h(LEAST_FOR_A_FINGER).items_center().press_scale(0.98).child(words)
    });
    let block = col().w_full().radius(CORNER).fill(look.grouped.ground_of_a_block());
    block
        .child(look.title_of_a_block(report.about_week().unwrap_or("The week")))
        .child(col().w_full().px(PADDING).pb(8.0).children(days))
}

fn tiles(look: Look, details: &[Detail]) -> El {
    const LEAST_HEIGHT: f32 = 132.0;
    let colours = look.colours;
    let tile = |Detail { subject, value, note, share_of_its_scale }: &Detail| {
        let name = row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(icon_of(*subject).draw(look.grouped.icon(18.0), colours.quiet))
            .child(look.say(subject.name(), SMALL, colours.quiet).wrap().shrink());
        look.block_as_wide_as_its_row_makes_it()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .min_h(LEAST_HEIGHT)
            .child(name)
            .child(look.tell(value, VALUE, colours.ink).mt(8.0))
            .children((!note.is_empty()).then(|| look.tell(note, BODY, colours.quiet)))
            .child(el().grow(1.0).min_h(8.0))
            .children(share_of_its_scale.map(|share| gauge(look, *subject, share)))
    };
    look.grouped.two_by_two(GAP, details.iter().map(tile).collect())
}

fn gauge(look: Look, subject: Subject, share: ZeroToOne) -> El {
    const TALL: f32 = 8.0;
    const FROM_GOOD_TO_BAD: [u32; 5] = [0x3FB76A, 0xE8C52C, 0xF08A24, 0xD9402F, 0x9A3BB5];
    let track = el().w_full().h(TALL).radius(TALL / 2.0);
    if matches!(subject, Subject::PeakUv | Subject::AirQuality) {
        const KNOB: f32 = 14.0;
        let last = FROM_GOOD_TO_BAD.len() - 1;
        let stops = FROM_GOOD_TO_BAD.iter().enumerate().map(|(i, &hex)| (i as f32 / last as f32, rgb(hex).into()));
        let knob = el().size(KNOB, KNOB).radius(KNOB / 2.0).fill(Color::WHITE).border(3.0, rgb(0x17171A).into());
        let piece = |share: f32| el().flex_basis(0.0).grow(share.max(0.001));
        let place = row().absolute(0.0, (TALL - KNOB) / 2.0).w_full().h(KNOB);
        return track
            .linear_gradient(FRAC_PI_2, stops.collect::<Vec<_>>())
            .child(place.child(piece(share)).child(knob).child(piece(1.0 - share)));
    }
    let piece = |share: f32| el().flex_basis(0.0).grow(share.max(0.001)).h(TALL);
    let reached = piece(share).min_w(TALL).radius(TALL / 2.0).fill(look.colours.accent.into());
    track.fill(look.colours.ink.alpha(0.16)).child(row().w_full().child(reached).child(piece(1.0 - share)))
}

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let sky = sky::Look::sample(scene);
    let look = Look::new(s, cx, &sky);
    let weather = WeatherBehindAPage::default();
    let words = barrys_line(look, &spoken.head, &spoken.tail);
    el().w_full()
        .h_full()
        .child(sky_behind(look, cx, &sky, &weather, false))
        .child(col().w_full().pt(cx.safe_area()[0] + APP_BAR).child(empty_sky(cx)).child(words))
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let sky = sky::Look::of_day(report.place, report.forecast, &report.days[index]);
    let look = Look::new(s, cx, &sky);
    let [top, _, bottom, _] = cx.safe_area();
    let (day, units, colours) = (&report.days[index], report.units, look.colours);
    let height_of_the_days = bottom + BELOW_THE_DAYS + height_of_the_days(look);
    let facts = [format!("{}, {}", report.date_of(index), report.away(index)), high_and_low(report, day.high, day.low)];
    let reading = reading_at_the_left(look, &units.temp(day.high), day.sky.name(), &facts);
    let facts = [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)];
    let facts = look.block().gap(4.0).children(facts.map(|fact| look.tell(fact, BODY, colours.ink)));
    let hours = HoursInABlock {
        title: look.title_of_a_block("Hour by hour"),
        hours: report.forecast.hours_of(day),
        after_the_block: col().w_full().pt(GAP).child(tiles(look, &report.details_of(day))),
        screen: Screen {
            key: "day",
            visible_from_top_to_bottom: [top + APP_BAR + 4.0, cx.window_size().1 - height_of_the_days - 4.0],
            is_covered: false,
        },
    };
    let blocks = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(height_of_the_days + 24.0)
        .child(beside_the_edges(facts))
        .child(hours_in_a_block(s, look.grouped, report, hours));
    let back = button_that_leaves_the_day(el().size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER))
        .press_scale(0.94)
        .child(Icon::Back.draw(24.0, colours.ink));
    let shown = Shown {
        key: "day",
        weather: &s.grouped.weather_of_the_day,
        find_the_weather: |s| &mut s.grouped.weather_of_the_day,
        sky: &sky,
        is_covered: false,
        before_the_title: Some(back),
        title: report.day_name(index),
        after_the_title: None,
    };
    el().key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(page_over_the_sky(look, cx, shown, reading, blocks))
        .child(look.fade_at_the_bottom(height_of_the_days + 16.0))
        .child(days_to_step_between(look, report, index, bottom))
}

const AROUND_THE_CHOSEN_DAY: f32 = 4.0;
const BELOW_THE_DAYS: f32 = 12.0;

fn height_of_the_days(look: Look) -> f32 {
    const SPACE: f32 = 12.0;
    let letters = look.letters_in_a_bar();
    SPACE + letters.height(SMALL) + letters.height(TITLE) + 2.0 * AROUND_THE_CHOSEN_DAY
}

fn days_to_step_between(look: Look, report: &Report, shown: usize, bottom: f32) -> El {
    const FROM_THE_SIDES: f32 = 16.0;
    const NARROWEST_SO_A_WEEK_FITS: f32 = 45.0;
    let (colours, letters, tall) = (look.colours, look.letters_in_a_bar(), height_of_the_days(look));
    let tall_day = tall - 2.0 * AROUND_THE_CHOSEN_DAY;
    let tabs = (0..report.days.len()).map(|i| {
        let is_shown = i == shown;
        let ground = if is_shown { colours.ink.alpha(0.14) } else { Color::TRANSPARENT };
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        tab_of_a_day(report, i, is_shown)
            .min_w(NARROWEST_SO_A_WEEK_FITS * letters.times.max(1.0))
            .h(tall_day)
            .radius(tall_day / 2.0)
            .fill(ground)
            .child(letters.say(&report.day_name(i)[..3], SMALL, colours.ink))
            .child(letters.say(date, TITLE, colours.ink))
    });
    let room = look.grouped.width - 2.0 * FROM_THE_SIDES;
    let days = row().min_w(room).px(AROUND_THE_CHOSEN_DAY).children(tabs);
    row()
        .key("tabs")
        .pin(Some(FROM_THE_SIDES), None, Some(FROM_THE_SIDES), Some(bottom + BELOW_THE_DAYS))
        .h(tall)
        .radius(tall / 2.0)
        .items_center()
        .fill(colours.pill.into())
        .shadow(3.0, 14.0, rgb(0).alpha(0.22))
        .child(row().w_full().h_full().items_center().clip_rounded(tall / 2.0).scroll_x().child(days))
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let look = Look::new(s, cx, &sky_over(s));
    let (bottom, ink) = (cx.safe_area()[2], look.colours.ink);
    let picture =
        |icon: Icon| el().size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER).press_scale(0.9).child(icon.draw(26.0, ink));
    let buttons = row()
        .pin(Some(MARGIN), None, Some(MARGIN), Some(bottom))
        .h(BOTTOM_BAR)
        .items_center()
        .child(button_that_opens_the_cities(picture(Icon::ListOfCities), name_of_the_city(s)))
        .child(dot_for_each_city(s, look))
        .child(button_that_opens_the_map(picture(Icon::Globe)));
    let tall = bottom + BOTTOM_BAR + HEIGHT_OF_A_FADE;
    let bar = el().key("bar").pin(Some(0.0), None, Some(0.0), Some(0.0)).h(tall);
    let bar = bar.child(look.fade_at_the_bottom(tall)).child(buttons);
    if s.one_ui.is_menu_open { bar.inert() } else { bar }
}

fn dot_for_each_city(s: &State, look: Look) -> El {
    const DOT: f32 = 7.0;
    const PIN: f32 = 14.0;
    const FROM_DOT_TO_DOT: f32 = 16.0;
    let (cities, ink) = (&s.settings.places, look.colours.ink);
    let room = look.grouped.width - 2.0 * (MARGIN + LEAST_FOR_A_FINGER);
    let wide = FROM_DOT_TO_DOT.min(room / cities.len().max(1) as f32);
    let dots = cities.iter().enumerate().map(|(i, city)| {
        let color = ink.alpha(if i == s.settings.current { 1.0 } else { 0.45 });
        let mark = if city.follows_the_phone {
            Icon::Pin.draw(PIN, color)
        } else {
            el().size(DOT, DOT).radius(DOT / 2.0).fill(color)
        };
        el().w(wide).center().child(mark)
    });
    let is_worth_showing = cities.len() > 1;
    row().grow(1.0).justify_center().items_center().children(dots.filter(|_| is_worth_showing))
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let look = Look::new(s, cx, &sky::Look::of_report(report));
    let title = look.title_of_a_block("For example");
    let hours = HoursInABlock { title, hours, after_the_block: el(), screen: Screen::OF_AN_EXAMPLE };
    hours_in_a_block(s, look.grouped, report, hours)
}

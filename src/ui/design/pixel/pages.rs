use super::hours::{self, List};
use super::lettering::{Letters, Setting, print};
use super::look::{Look, SIDE};
use super::rain_soon::rain_soon;
use super::sprite::Sprite;
use super::stage::{Frame, View};
use super::tables::{details, week};
use crate::barry::read_aloud;
use crate::report::{Headline, Report, problem};
use crate::ui::app::State;
use crate::ui::design::scroll::Scroll;
use crate::ui::design::sight::{Sight, WeatherInSight};
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_leaves_the_day, button_that_may_help, button_that_updates_and_its_words,
    name_of_the_city, page_of_a_day, severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::parts::always_in_its_place;
use crate::units::ZeroToOne;
use crate::weather::Hour;
use rune::{Cx, El, col, el, row};

const BUTTONS: f32 = 54.0;
const HEIGHT_OF_THE_DAYS: f32 = 52.0;
const FROM_THE_EDGE: f32 = 4.0;
const LARGEST_LINE: f32 = 75.0;
const LANDSCAPE_OVER_WORDS_ALONE: ZeroToOne = 0.52;
const GAP_OVER_WORDS_ALONE: f32 = 8.0;

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let is_moving = s.designs.top_of_home.moves(cx, is_covered);
    let bottom = cx.safe_area()[2] + BUTTONS;
    let quiet_night = Look::new(s, cx, &WeatherInSight::NONE.sight());
    let (scroll, ground, page) = match home {
        Home::Weather(report) => {
            let sight = Sight::of_report(report);
            let look = Look::new(s, cx, &sight);
            (Scroll::Forecast, look.colors.ground(), forecast(s, cx, look, report, sight, is_moving, is_covered))
        }
        Home::WaitingForAForecast(error) => {
            let help = error.map(|error| {
                let trouble =
                    print(problem(error, s.settings.source), 15.0, 400.0, quiet_night.colors.ink()).wrap().w_full();
                col().w_full().pt(18.0).gap(16.0).child(trouble).child(button_that_may_help(&s.theme(cx), error))
            });
            let script = &s.desk.script;
            let page = barry_in_a_quiet_night(s, cx, quiet_night, &script.head, &script.tail, is_moving);
            (Scroll::Forecast, quiet_night.colors.ground(), Page { view: page.view.children(help), ..page })
        }
        Home::AdBreak(ad) => {
            let page = barry_in_a_quiet_night(s, cx, quiet_night, &ad.said.head, &ad.said.tail, is_moving);
            (Scroll::AdBreak, quiet_night.colors.ground(), page)
        }
    };
    let scroll = scroll.past_the_scene_at_the_top(page.foot_of_the_landscape);
    el().w_full().h_full().fill(ground.into()).child(scroll.child(page.view.w_full().pb(bottom + 24.0)))
}

struct Page {
    view: El,
    foot_of_the_landscape: f32,
}

struct Sized {
    view: El,
    height: f32,
}

fn forecast(
    s: &State,
    cx: &Cx<State>,
    look: Look,
    report: &Report,
    sight: Sight,
    is_moving: bool,
    is_covered: bool,
) -> Page {
    let [top, _, bottom, _] = cx.safe_area();
    let first_screen = cx.window_size().1 - bottom - BUTTONS;
    let ink = look.colors.ink();
    let trouble = s.error().map(|error| {
        let words = print(problem(error, report.forecast.source), 14.5, 500.0, ink).wrap().w_full();
        el().w_full().px(SIDE).pt(20.0).child(words)
    });
    let (button, words) = button_that_updates_and_its_words(s, report);
    let button = button.min_h(48.0).mt(18.0).px(SIDE).items_center();
    let rain = report
        .soon
        .as_ref()
        .map(|soon| col().w_full().child(look.heading(&soon.sentence)).child(rain_soon(s, look, soon)));
    let screen = Screen {
        scroll: Scroll::Forecast,
        visible_from_top_to_bottom: [top + FROM_THE_EDGE, first_screen - FROM_THE_EDGE],
        is_covered,
    };
    let hours = hours::list(s, cx, look, report, &report.ahead, screen);
    let after_the_hours = col()
        .w_full()
        .child(look.heading("The week"))
        .child(week(s, look, report))
        .child(details(look, "Right now", &report.details()))
        .children(trouble)
        .child(button.child(print(words, 14.0, 400.0, look.colors.quiet())));
    let first = landscape_and_what_goes_with_it(s, look, report, sight, [top, first_screen], is_moving);
    let view = col()
        .w_full()
        .child(first.view)
        .child(always_in_its_place(rain))
        .child(look.heading("Next 24 hours"))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours));
    Page { view, ..first }
}

fn hours_and_what_their_card_may_reach_over(hours: List, after_the_hours: El) -> El {
    col().w_full().child(hours.view).child(after_the_hours).child(hours.card_that_reaches_past_the_hours)
}

fn landscape_and_what_goes_with_it(
    s: &State,
    look: Look,
    report: &Report,
    sight: Sight,
    [top, first_screen]: [f32; 2],
    is_moving: bool,
) -> Page {
    const FEELS_AND_WIND: f32 = 26.0;
    const LEAST_LANDSCAPE: f32 = 230.0;
    const TALLEST_PER_WIDTH_LIKE_A_POSTER: f32 = 1.5;
    let (raster, units, now) = (look.raster, report.units, &report.now);
    let temperature = units.temp(now.temp);
    let talk = match report.headline() {
        Headline::Warning { title, remark } => warning(look, title, remark),
        Headline::Barry { rows, remark } => talk(s, look, rows, remark, is_moving && s.plays_the_opening),
    };
    let advisory = report.advisory().map(|alert| advisory(look, &alert.title));
    let height_of_the_advisory = advisory.as_ref().map_or(0.0, |sign| sign.height);
    let below = talk.height + height_of_the_advisory + FEELS_AND_WIND;
    let tall = (first_screen - below).min(look.width * TALLEST_PER_WIDTH_LIKE_A_POSTER).max(LEAST_LANDSCAPE);

    let number = look.number(top, tall);
    let frame = Frame {
        mode: look.mode,
        wide: raster.dots_to_cover(look.width),
        tall_landscape: raster.dots_to_cover(tall),
        tall_with_the_bare_ground: raster.dots_to_cover(tall + below),
        number: Some(number),
    };
    let reading =
        el().absolute(0.0, top).size(look.width * 0.7, number.height() * raster.dot + 14.0).label(temperature.clone());
    let feels_and_wind = format!("Feels like {}, {}", units.temp(now.feels), report.wind(now.wind, now.wind_from));
    let feels_and_wind = print(feels_and_wind, 14.0, 400.0, look.colors.quiet()).truncate();
    let below_the_landscape = col()
        .w_full()
        .child(always_in_its_place(advisory.map(|sign| sign.view)))
        .child(talk.view)
        .child(el().w_full().h(FEELS_AND_WIND).px(SIDE).pt(6.0).child(feels_and_wind));
    let landscape = View { sight, temperature: Some(temperature) };
    let view = el()
        .w_full()
        .h(tall + below)
        .child(s.designs.pixel.home.borrow_mut().show(frame, landscape, is_moving, raster))
        .child(reading)
        .child(look.line_on_the_landscape(now.sky.name()).absolute(SIDE, number.y_below_it(raster)))
        .child(below_the_landscape.absolute(0.0, tall));
    Page { view, foot_of_the_landscape: tall }
}

fn advisory(look: Look, title: &str) -> Sized {
    const HEIGHT: f32 = 44.0;
    const GAP: f32 = 12.0;
    let words = print(title, 15.0, 700.0, look.colors.ground()).shrink().truncate();
    let view = sign_that_opens_the_warnings(row(), title.to_owned())
        .h(HEIGHT)
        .mx(SIDE)
        .mb(GAP)
        .px(12.0)
        .items_center()
        .fill(look.colors.ink().into())
        .child(words);
    Sized { view, height: HEIGHT + GAP }
}

fn talk(s: &State, look: Look, head: &[String], tail: &str, is_moving: bool) -> Sized {
    const GAP: f32 = 8.0;
    const MOST_FOR_THE_LINE: f32 = 104.0;
    const MOST_FOR_THE_REMARK: f32 = 100.0;
    let (ink, wide) = (look.colors.ink(), look.between_the_sides());
    let line = Setting::keeping_the_rows_if_large_enough(head, [wide, MOST_FOR_THE_LINE], LARGEST_LINE, look.letters());
    let remark = Setting::filling(tail, [wide, MOST_FOR_THE_REMARK], 15.5, Letters::Print { weight: 500.0 });
    let typed = s.designs.pixel.typist.borrow_mut().letters_typed_of(head.join(" "), is_moving);
    let view = col()
        .w_full()
        .px(SIDE)
        .gap(GAP)
        .label(read_aloud(head, tail))
        .child(line.draw_the_first(typed, ink))
        .child(remark.draw(ink));
    Sized { view, height: line.height() + GAP + remark.height() }
}

fn warning(look: Look, title: &str, advice: &str) -> Sized {
    const PADDING: f32 = 14.0;
    const GAP: f32 = 6.0;
    let ground = look.colors.ground();
    let serious_print = |words: &str, size, weight| {
        Setting::filling(words, [look.between_the_sides() - 2.0 * PADDING, 100.0], size, Letters::Print { weight })
    };
    let (large, small) = (serious_print(title, 27.0, 800.0), serious_print(advice, 15.0, 500.0));
    let sign = severe_sign_that_opens_the_warnings(col(), title, advice)
        .w_full()
        .px(PADDING)
        .py(PADDING)
        .gap(GAP)
        .fill(look.colors.ink().into())
        .child(large.draw(ground))
        .child(small.draw(ground));
    Sized { view: el().w_full().px(SIDE).child(sign), height: large.height() + small.height() + GAP + 2.0 * PADDING }
}

fn barry_in_a_quiet_night(s: &State, cx: &Cx<State>, look: Look, head: &[String], tail: &str, is_moving: bool) -> Page {
    let height = cx.window_size().1;
    let tall = (height * LANDSCAPE_OVER_WORDS_ALONE).min(460.0);
    let frame = Frame {
        mode: look.mode,
        wide: look.raster.dots_to_cover(look.width),
        tall_landscape: look.raster.dots_to_cover(tall),
        tall_with_the_bare_ground: look.raster.dots_to_cover(height - cx.safe_area()[2] - BUTTONS),
        number: None,
    };
    let view = View { sight: WeatherInSight::NONE.sight(), temperature: None };
    let landscape = s.designs.pixel.home.borrow_mut().show(frame, view, is_moving, look.raster);
    let words = line_and_remark(look, head, tail);
    let view = col().w_full().px(SIDE).pt(tall + GAP_OVER_WORDS_ALONE).child(landscape).child(words);
    Page { view, foot_of_the_landscape: tall }
}

fn line_and_remark(look: Look, head: &[String], tail: &str) -> El {
    let ink = look.colors.ink();
    let room = [look.between_the_sides(), 150.0];
    let line = Setting::keeping_the_rows_if_large_enough(head, room, LARGEST_LINE, look.letters());
    col()
        .w_full()
        .gap(12.0)
        .label(read_aloud(head, tail))
        .child(line.draw(ink))
        .child(print(tail, 15.5, 500.0, ink).wrap().w_full())
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let day = &report.days[index];
    let sight = Sight::of_day(report.forecast, day);
    let look = Look::new(s, cx, &sight);
    let (quiet, ink) = (look.colors.quiet(), look.colors.ink());
    let fact = |words: String| print(words, 15.0, 400.0, ink).wrap().w_full();
    let title = row()
        .w_full()
        .items_end()
        .justify_between()
        .child(look.big(report.day_name(index), 56.0, ink))
        .child(print(report.away(index), 14.0, 400.0, quiet));
    let about = col()
        .w_full()
        .px(SIDE)
        .gap(4.0)
        .child(title)
        .child(fact(report.fall_on(day)))
        .child(fact(report.wind(day.wind, day.wind_from)))
        .child(fact(report.sun_on(day)));
    let screen = Screen {
        scroll: Scroll::Day,
        visible_from_top_to_bottom: [
            top + HEIGHT_OF_THE_DAYS + FROM_THE_EDGE,
            cx.window_size().1 - bottom - FROM_THE_EDGE,
        ],
        is_covered: false,
    };
    let hours = hours::list(s, cx, look, report, report.forecast.hours_of(day), screen);
    let after_the_hours = details(look, "The day", &report.details_of(day));
    let content = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(bottom + 32.0)
        .child(landscape_of_a_day(s, look, report, index, sight))
        .child(about)
        .child(el().h(20.0))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours));
    page_of_a_day(col())
        .fill(look.colors.ground().into())
        .pt(top)
        .child(back_and_days_to_step_between(look, report, index))
        .child(Scroll::Day.view().grow(1.0).min_h(0.0).child(content))
}

fn landscape_of_a_day(s: &State, look: Look, report: &Report, index: usize, sight: Sight) -> El {
    const TALL: f32 = 250.0;
    const TALL_THAT_THE_NUMBER_IS_MADE_FOR: f32 = 380.0;
    let day = &report.days[index];
    let [low, high] = [day.low, day.high].map(|celsius| report.units.temp(celsius));
    let number = look.number(0.0, TALL_THAT_THE_NUMBER_IS_MADE_FOR);
    let tall = look.raster.dots_to_cover(TALL);
    let frame = Frame {
        mode: look.mode,
        wide: look.raster.dots_to_cover(look.width),
        tall_landscape: tall,
        tall_with_the_bare_ground: tall,
        number: Some(number),
    };
    let line = look.line_on_the_landscape(format!("Down to {low}"));
    let view = View { sight, temperature: Some(high.clone()) };
    el().w_full()
        .h(TALL)
        .label(format!("{low} to {high}"))
        .child(s.designs.pixel.day.borrow_mut().show(frame, view, false, look.raster))
        .child(line.absolute(SIDE, number.y_below_it(look.raster)))
}

fn back_and_days_to_step_between(look: Look, report: &Report, shown: usize) -> El {
    let (ground, ink) = (look.colors.ground(), look.colors.ink());
    let tabs = (0..report.days.len()).map(|i| {
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        let (fill, letters) = if i == shown { (ink, ground) } else { (ground, ink) };
        tab_of_a_day(report, i, i == shown)
            .h(HEIGHT_OF_THE_DAYS)
            .fill(fill.into())
            .child(print(&report.day_name(i)[..3], 12.5, 400.0, letters))
            .child(print(date, 16.0, 700.0, letters))
    });
    let back =
        button_that_leaves_the_day(el().size(48.0, HEIGHT_OF_THE_DAYS)).child(Sprite::Back.draw(look.raster, ink));
    row().w_full().pr(8.0).child(back).children(tabs)
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let bottom = cx.safe_area()[2];
    let look = Look::new(s, cx, &s.weather_in_sight().sight());
    let ink = look.colors.ink();
    let (name, picture) = (name_of_the_city(s), |sprite: Sprite| el().w(66.0).child(sprite.draw(look.raster, ink)));
    let city = el().child(look.big(name, 28.0, ink).shrink().truncate());
    bar_across_the_bottom([picture(Sprite::Settings), city, picture(Sprite::Map)], name)
        .h(bottom + BUTTONS)
        .pb(bottom)
        .fill(look.colors.ground().into())
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let look = Look::new(s, cx, &Sight::of_report(report));
    let hours = hours::list(s, cx, look, report, hours, Screen::OF_AN_EXAMPLE);
    el().w_full().fill(look.colors.ground().into()).child(hours.view)
}

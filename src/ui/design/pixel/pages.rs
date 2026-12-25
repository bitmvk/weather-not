use super::HeldHour;
use super::bars::{HEIGHT_OF_THE_BARS_AND_THEIR_NAMES, bars_of_the_hours, rain_soon};
use super::hours::{self, List};
use super::lettering::{Letters, Setting, print};
use super::look::{Look, SIDE};
use super::sight::{NIGHT, Sight};
use super::sprite::Sprite;
use super::stage::{Frame, View};
use super::tables::{details, week};
use crate::barry::{Briefing, Conditions, Scene, SplitMix64, Spoken, read_aloud};
use crate::report::{Headline, Report, problem};
use crate::ui::app::State;
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_may_help, button_that_updates_and_its_words, name_of_the_city,
    severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::parts::{FeltPress, always_in_its_place};
use crate::units::ZeroToOne;
use crate::weather::Hour;
use rune::{Cx, El, ScrollPos, ScrollSpec, Tx, col, el, row};

const BUTTONS: f32 = 54.0;
const HEIGHT_OF_THE_DAYS: f32 = 52.0;
const FROM_THE_EDGE: f32 = 4.0;
const LARGEST_LINE: f32 = 75.0;
const LANDSCAPE_OVER_WORDS_ALONE: ZeroToOne = 0.52;
const GAP_OVER_WORDS_ALONE: f32 = 8.0;

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let is_moving = !is_covered && !s.pixel.is_landscape_out_of_sight && !cx.is_reduced_motion();
    let bottom = cx.safe_area()[2] + BUTTONS;
    let (key, ground, content) = match home {
        Home::Weather(report) => {
            let moment = Shown::by(s, report);
            let look = Look::new(cx, moment.view.sight.colors());
            ("forecast", look.colors.ground(), forecast(s, cx, look, report, moment, is_moving, is_covered))
        }
        Home::WaitingForAForecast(error) => {
            let help = error.map(|error| {
                let trouble = print(problem(error, s.settings.source), 15.0, 400.0, NIGHT.ink()).wrap().w_full();
                col().w_full().pt(18.0).gap(16.0).child(trouble).child(button_that_may_help(s, error))
            });
            let script = &s.desk.script;
            let page = barry_in_a_quiet_night(s, cx, &script.head, &script.tail, is_moving);
            ("forecast", NIGHT.ground(), page.children(help))
        }
        Home::AdBreak(ad) => {
            let page = barry_in_a_quiet_night(s, cx, &ad.said.head, &ad.said.tail, is_moving);
            ("break", NIGHT.ground(), page)
        }
    };
    let end_of_the_first_screen = cx.window_size().1 - bottom;
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default()).on_scroll_offset_state(
        move |s: &mut State, at: ScrollPos, tx: &mut Tx| {
            let is_out_of_sight = at.offset[1] > end_of_the_first_screen;
            if std::mem::replace(&mut s.pixel.is_landscape_out_of_sight, is_out_of_sight) == is_out_of_sight {
                tx.live_only();
            }
        },
    );
    el().w_full().h_full().fill(ground.into()).child(scroll.child(content.w_full().pb(bottom + 24.0)))
}

struct Shown {
    index: usize,
    view: View,
    sky: &'static str,
    feels_and_wind: String,
    said: Spoken,
}

impl Shown {
    fn by(s: &State, report: &Report) -> Shown {
        let held = s.pixel.held_among(&report.ahead);
        held.map_or_else(|| Shown::now(report), |(index, held)| Shown::at(s, report, index, held))
    }

    fn now(report: &Report) -> Shown {
        let script = report.script;
        let said = Spoken { head: script.head.clone(), tail: script.tail.clone() };
        Shown::new(report, 0, &report.now, Sight::of_report(report), said)
    }

    fn at(s: &State, report: &Report, index: usize, held: HeldHour) -> Shown {
        let hour = &report.ahead[index];
        let conditions = Conditions::expected_over(report.place, report.forecast, hour.time);
        let briefing = Briefing::under(&conditions, report.forecast, report.place, report.units);
        let same_while_the_finger_is_there =
            held.writing_as_the_finger_came.wrapping_mul(31).wrapping_add(briefing.scene as u64);
        let said = briefing.headline(s.level(), &[], &mut SplitMix64(same_while_the_finger_is_there));
        Shown::new(report, index, hour, Sight::under(&conditions, report.place), said)
    }

    fn new(report: &Report, index: usize, hour: &Hour, sight: Sight, said: Spoken) -> Shown {
        let [temp, feels] = [hour.temp, hour.feels].map(|celsius| report.units.temp(celsius));
        let wind = report.wind(hour.wind, hour.wind_from);
        Shown {
            index,
            view: View { sight, temperature: Some(temp) },
            sky: hour.sky.name(),
            feels_and_wind: format!("Feels like {feels}, {wind}"),
            said,
        }
    }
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
    shown: Shown,
    is_moving: bool,
    is_covered: bool,
) -> El {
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
        key: "forecast",
        visible_from_top_to_bottom: [top + FROM_THE_EDGE, first_screen - FROM_THE_EDGE],
        is_covered,
    };
    let hours = hours::list(s, cx, look, report, &report.ahead, screen);
    let after_the_hours = col()
        .w_full()
        .child(look.heading(report.about_week().unwrap_or("The week")))
        .child(week(s, look, report))
        .child(look.heading("Right now"))
        .child(details(look, &report.details()))
        .children(trouble)
        .child(button.child(print(words, 14.0, 400.0, look.colors.quiet())));
    col()
        .w_full()
        .child(landscape_and_what_goes_with_it(s, look, report, shown, [top, first_screen], is_moving))
        .child(always_in_its_place(rain))
        .child(look.heading(report.about_hours().unwrap_or("Next 24 hours")))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours))
}

fn hours_and_what_their_card_may_reach_over(hours: List, after_the_hours: El) -> El {
    col().w_full().child(hours.view).child(after_the_hours).child(hours.card_that_reaches_past_the_hours)
}

fn landscape_and_what_goes_with_it(
    s: &State,
    look: Look,
    report: &Report,
    shown: Shown,
    [top, first_screen]: [f32; 2],
    is_moving: bool,
) -> El {
    const FEELS_AND_WIND: f32 = 26.0;
    const LEAST_LANDSCAPE: f32 = 230.0;
    const TALLEST_PER_WIDTH_LIKE_A_POSTER: f32 = 1.5;
    let raster = look.raster;
    let talk = match report.headline() {
        Headline::Warning { title, remark } => warning(look, title, remark),
        Headline::Barry { rows, remark } => talk(s, look, (rows, remark), &shown.said, is_moving && !s.frozen),
    };
    let advisory = report.advisory().map(|alert| advisory(look, &alert.title));
    let height_of_the_advisory = advisory.as_ref().map_or(0.0, |sign| sign.height);
    let below = talk.height + height_of_the_advisory + FEELS_AND_WIND + HEIGHT_OF_THE_BARS_AND_THEIR_NAMES;
    let tall = (first_screen - below).min(look.width * TALLEST_PER_WIDTH_LIKE_A_POSTER).max(LEAST_LANDSCAPE);

    let number = look.number(top, tall);
    let frame = Frame {
        wide: raster.dots_to_cover(look.width),
        tall_landscape: raster.dots_to_cover(tall),
        tall_with_the_bare_ground: raster.dots_to_cover(tall + below),
        number: Some(number),
    };
    let reading = el()
        .absolute(0.0, top)
        .size(look.width * 0.7, number.height() * raster.dot + 14.0)
        .label(shown.view.temperature.clone().unwrap_or_default());
    let feels_and_wind = print(shown.feels_and_wind, 14.0, 400.0, look.colors.quiet()).truncate();
    let below_the_landscape = col()
        .w_full()
        .child(always_in_its_place(advisory.map(|sign| sign.view)))
        .child(talk.view)
        .child(el().w_full().h(FEELS_AND_WIND).px(SIDE).pt(6.0).child(feels_and_wind))
        .child(bars_of_the_hours(s, look, report, shown.index));
    el().w_full()
        .h(tall + below)
        .child(s.pixel.home.borrow_mut().show(frame, shown.view, is_moving, raster))
        .child(reading)
        .child(look.line_on_the_landscape(shown.sky).absolute(SIDE, number.y_below_it(raster)))
        .child(below_the_landscape.absolute(0.0, tall))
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

fn talk(s: &State, look: Look, now: (&[String], &str), shown: &Spoken, is_moving: bool) -> Sized {
    const GAP: f32 = 8.0;
    const MOST_FOR_THE_LINE: f32 = 104.0;
    const ROW_OF_THE_REMARK: f32 = 20.0;
    let (ink, wide) = (look.colors.ink(), look.between_the_sides());
    let line = |head: &[String], high| {
        Setting::keeping_the_rows_if_large_enough(head, [wide, high], LARGEST_LINE, look.letters())
    };
    let remark = |tail: &str, high| Setting::filling(tail, [wide, high], 15.5, Letters::Print { weight: 500.0 });
    let (head_of_now, tail_of_now) = now;
    let room_of_the_line_of_now = line(head_of_now, MOST_FOR_THE_LINE).height();
    let room_of_the_remark_of_now = remark(tail_of_now, 5.0 * ROW_OF_THE_REMARK).height().max(2.0 * ROW_OF_THE_REMARK);
    let typed = s.pixel.typist.borrow_mut().letters_typed_of(shown.head.join(" "), is_moving);
    let typed_line = line(&shown.head, room_of_the_line_of_now).draw_the_first(typed, ink);
    let view = col()
        .w_full()
        .px(SIDE)
        .gap(GAP)
        .label(read_aloud(&shown.head, &shown.tail))
        .child(col().h(room_of_the_line_of_now).justify_center().child(typed_line))
        .child(el().h(room_of_the_remark_of_now).child(remark(&shown.tail, room_of_the_remark_of_now).draw(ink)));
    Sized { view, height: room_of_the_line_of_now + GAP + room_of_the_remark_of_now }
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

fn barry_in_a_quiet_night(s: &State, cx: &Cx<State>, head: &[String], tail: &str, is_moving: bool) -> El {
    let look = Look::new(cx, NIGHT);
    let height = cx.window_size().1;
    let tall = (height * LANDSCAPE_OVER_WORDS_ALONE).min(460.0);
    let frame = Frame {
        wide: look.raster.dots_to_cover(look.width),
        tall_landscape: look.raster.dots_to_cover(tall),
        tall_with_the_bare_ground: look.raster.dots_to_cover(height - cx.safe_area()[2] - BUTTONS),
        number: None,
    };
    let view = View { sight: Sight::sample(Scene::Night), temperature: None };
    let landscape = s.pixel.home.borrow_mut().show(frame, view, is_moving, look.raster);
    col().w_full().px(SIDE).pt(tall + GAP_OVER_WORDS_ALONE).child(landscape).child(line_and_remark(look, head, tail))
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

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let sight = Sight::sample(scene);
    let look = Look::new(cx, sight.colors());
    let (width, height) = cx.window_size();
    let tall = height * LANDSCAPE_OVER_WORDS_ALONE;
    let frame = Frame {
        wide: look.raster.dots_to_cover(width),
        tall_landscape: look.raster.dots_to_cover(tall),
        tall_with_the_bare_ground: look.raster.dots_to_cover(height),
        number: None,
    };
    let landscape = s.pixel.day.borrow_mut().show(frame, View { sight, temperature: None }, false, look.raster);
    let words = line_and_remark(look, &spoken.head, &spoken.tail);
    let words = el().absolute(SIDE, tall + GAP_OVER_WORDS_ALONE).w(look.between_the_sides()).child(words);
    el().w_full().h_full().child(landscape).child(words)
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let day = &report.days[index];
    let sight = Sight::of_day(report, day);
    let look = Look::new(cx, sight.colors());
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
        key: "day",
        visible_from_top_to_bottom: [
            top + HEIGHT_OF_THE_DAYS + FROM_THE_EDGE,
            cx.window_size().1 - bottom - FROM_THE_EDGE,
        ],
        is_covered: false,
    };
    let hours = hours::list(s, cx, look, report, report.forecast.hours_of(day), screen);
    let after_the_hours = col().w_full().child(look.heading("The day")).child(details(look, &report.details_of(day)));
    let content = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(bottom + 32.0)
        .child(landscape_of_a_day(s, look, report, index, sight))
        .child(about)
        .child(el().h(20.0))
        .child(hours_and_what_their_card_may_reach_over(hours, after_the_hours));
    col()
        .key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(look.colors.ground().into())
        .pt(top)
        .child(back_and_days_to_step_between(look, report, index))
        .child(col().key("day").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content))
}

fn landscape_of_a_day(s: &State, look: Look, report: &Report, index: usize, sight: Sight) -> El {
    const TALL: f32 = 250.0;
    const TALL_THAT_THE_NUMBER_IS_MADE_FOR: f32 = 380.0;
    let day = &report.days[index];
    let [low, high] = [day.low, day.high].map(|celsius| report.units.temp(celsius));
    let number = look.number(0.0, TALL_THAT_THE_NUMBER_IS_MADE_FOR);
    let tall = look.raster.dots_to_cover(TALL);
    let frame = Frame {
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
        .child(s.pixel.day.borrow_mut().show(frame, view, false, look.raster))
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
    let back = el()
        .size(48.0, HEIGHT_OF_THE_DAYS)
        .center()
        .role("button")
        .label("Back to now")
        .tap(|s, _| {
            s.leave_the_day();
        })
        .child(Sprite::Back.draw(look.raster, ink));
    row().w_full().pr(8.0).child(back).children(tabs)
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let bottom = cx.safe_area()[2];
    let look = Look::new(cx, super::colors_on_screen(s));
    let ink = look.colors.ink();
    let (name, picture) = (name_of_the_city(s), |sprite: Sprite| el().w(66.0).child(sprite.draw(look.raster, ink)));
    let city = el().child(look.big(name, 28.0, ink).shrink().truncate());
    bar_across_the_bottom([picture(Sprite::Settings), city, picture(Sprite::Map)], name)
        .h(bottom + BUTTONS)
        .pb(bottom)
        .fill(look.colors.ground().into())
}

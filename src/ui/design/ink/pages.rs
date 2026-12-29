use super::chart::Chart;
use super::hours;
use super::look::{
    BODY, BRUSH, CALM_BRUSH, CAPTION, Colours, HEADLINE, Look, MARGIN, NUMBER, PADDING, REMARK, TITLE, WARNING,
};
use super::street::{self, Drawing, Window, ink_on_the_sky};
use super::tables::{details, facts, rain_soon, week};
use crate::barry::read_aloud;
use crate::net::Error;
use crate::report::{Headline, Report, problem};
use crate::ui::app::State;
use crate::ui::brush::Brush;
use crate::ui::design::bars::{Days, SettingsCityAndMap};
use crate::ui::design::grouped::{LEAST_FOR_A_FINGER, Letters, Size};
use crate::ui::design::hours_on_a_page::Hours;
use crate::ui::design::kept::Kept;
use crate::ui::design::scroll::Scroll;
use crate::ui::design::sight::Sight;
use crate::ui::design::slide::Screen;
use crate::ui::design::small_pictures::drawn_in_the_background;
use crate::ui::design::{
    Home, button_that_leaves_the_day, button_that_may_help, button_that_updates_and_its_words, name_of_the_city,
    page_of_a_day, severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings,
};
use crate::ui::palette::Rgb;
use crate::ui::parts::{Icon, always_in_its_place};
use crate::ui::theme::Surface;
use crate::units::initials_of_the_compass;
use crate::weather::Hour;
use rune::{Cx, El, Pixels, col, el, row};
use std::rc::Rc;

pub const GAP: f32 = 8.0;
const BAR: f32 = 56.0;

#[derive(Default)]
pub struct Scenery {
    drawing: Kept<Drawing, Pixels>,
    roofs: Kept<(), Pixels>,
    chart: Kept<Chart, Pixels>,
}

impl Scenery {
    fn street(&self, sight: &Sight) -> Rc<Pixels> {
        self.drawing.get(&Drawing::under(sight), |&drawing| drawn_in_the_background(move || drawing.picture()))
    }

    pub fn roofs(&self) -> Rc<Pixels> {
        self.roofs.get(&(), |()| drawn_in_the_background(street::roofs))
    }
}

pub struct WindowOnTheStreet<'a> {
    pub size: [f32; 2],
    pub zoom: f32,
    pub drawing: &'a Pixels,
    pub is_moving: bool,
    pub brush: Brush,
    pub page: Rgb,
}

pub fn street_with_the_temperature(poster: Letters, sight: &Sight, on: WindowOnTheStreet, temperature: &str) -> El {
    const WIDEST_NUMBER: f32 = 156.0;
    const TOP_OF_THE_NUMBER: f32 = 18.0;
    const X_OF_THE_NUMBER: f32 = 184.0;
    const TOP_AND_FOOT_OF_THE_DIGITS: [f32; 2] = [26.0, 109.0];
    let WindowOnTheStreet { size: [wide, tall], zoom, drawing, is_moving, brush, page } = on;
    const ROOM_FOR_THE_NUMBER: f32 = 140.0;
    let left_out = (street::WIDE - wide / zoom) / 2.0;
    let times = zoom.min(tall / ROOM_FOR_THE_NUMBER);
    let letters = Letters { times, ..poster };
    let size = letters.so_that_words_fit(temperature, NUMBER, WIDEST_NUMBER * times);
    let without_its_sign = temperature.trim_end_matches('°');
    let left = (X_OF_THE_NUMBER - left_out) * zoom - letters.width(without_its_sign, size) / 2.0;
    let of_the_digits = (!temperature.is_empty()).then(|| {
        let [top, foot] = TOP_AND_FOOT_OF_THE_DIGITS.map(|y| y * times / zoom);
        let right = left + letters.width(temperature, size);
        [left / zoom + left_out, top, right / zoom + left_out, foot]
    });
    let corner = [left_out, 0.0];
    let window = Window {
        size: [wide, tall],
        zoom,
        seen_from: corner,
        drawn_from: corner,
        times_the_sun: 1.0,
        has_streaks: true,
        drawing,
        temperature: of_the_digits,
        is_moving,
    };
    let number = letters.say(temperature, size, ink_on_the_sky(sight)).absolute(left, TOP_OF_THE_NUMBER * times);
    el().size(wide, tall)
        .child(street::view(sight, window).absolute(0.0, 0.0))
        .child(brush.page_around_a_picture("street", page.into()))
        .child(number)
}

fn tag(look: &Look, words: &str, size: Size) -> El {
    let within = look.inner() - 2.0 * (GAP + 11.0);
    let surface = Surface::filled(look.colours.paper).with_an_edge(1.5, look.colours.ink);
    CALM_BRUSH.paint(el().px(11.0).pt(4.0).pb(5.0), words, surface).child(look.caption.tell_in_even_lines(
        within,
        words,
        size,
        look.colours.ink,
    ))
}

struct Panel<'a> {
    scenery: &'a Scenery,
    sight: Sight,
    height: f32,
    is_moving: bool,
}

fn panel(look: &Look, panel: Panel, temperature: &str, caption: &str) -> El {
    let Panel { scenery, sight, height, is_moving } = panel;
    let on = WindowOnTheStreet {
        size: [look.inner(), height],
        zoom: look.inner() / street::WIDE,
        drawing: &scenery.street(&sight),
        is_moving,
        brush: BRUSH,
        page: look.colours.page,
    };
    let caption = (!caption.is_empty()).then(|| tag(look, caption, CAPTION).pin(Some(6.0), None, None, Some(12.0)));
    street_with_the_temperature(look.poster, &sight, on, temperature).children(caption)
}

fn strip_of_the_street(look: &Look, scenery: &Scenery, sight: &Sight, words: &str) -> El {
    const TOP: f32 = 190.0;
    const TALL: f32 = 108.0;
    let tall = TALL * look.caption.times.max(1.0);
    let zoom = look.inner() / street::WIDE;
    let drawn_from = [0.0, TOP];
    let window = Window {
        size: [look.inner(), tall],
        zoom,
        seen_from: drawn_from,
        drawn_from,
        times_the_sun: 1.0,
        has_streaks: true,
        drawing: &scenery.street(sight),
        temperature: None,
        is_moving: false,
    };
    let picture = street::view(sight, window).absolute(0.0, 0.0);
    let words =
        col().w_full().min_h(tall).pt(26.0).px(GAP).pb(6.0).justify_end().child(row().child(tag(look, words, REMARK)));
    let around = BRUSH.page_around_a_picture("foot of the street", look.colours.page.into());
    el().w_full().fill(look.colours.page.into()).child(picture).child(around).child(words)
}

fn barry(look: &Look, head: &str, tail: &str) -> El {
    let within = look.within_a_card();
    let tail = (!tail.is_empty()).then(|| look.book.tell_in_even_lines(within, tail, BODY, look.colours.page));
    let card = col().w_full().px(PADDING).pt(16.0).pb(18.0).gap(9.0);
    BRUSH
        .paint(card, head, Surface::filled(look.colours.brushed))
        .child(look.poster.tell_within(within, head, HEADLINE, look.colours.page))
        .children(tail)
}

fn height_of_the_bar(cx: &Cx<State>) -> f32 {
    BAR + cx.safe_area()[2]
}

fn height_of_the_street(cx: &Cx<State>, look: &Look) -> f32 {
    const ROOM_FOR_BARRY_AND_THE_FACTS: f32 = 250.0;
    const SHORTEST: f32 = 250.0;
    let room = cx.window_size().1 - cx.safe_area()[0] - height_of_the_bar(cx) - ROOM_FOR_BARRY_AND_THE_FACTS;
    room.max(SHORTEST).min(street::TALL * look.inner() / street::WIDE)
}

struct Page {
    ground: Rgb,
    scroll: Scroll,
    foot_of_the_street: f32,
    top: f32,
    foot: f32,
}

fn page(page: Page, content: El) -> El {
    let Page { ground, scroll, foot_of_the_street, top, foot } = page;
    let scroll = scroll.past_the_scene_at_the_top(foot_of_the_street);
    el().w_full().h_full().fill(ground.into()).child(scroll.child(content.w_full().pt(top).pb(foot)))
}

fn in_the_margins(part: El) -> El {
    el().w_full().px(MARGIN).child(part)
}

fn top_of_the_page(cx: &Cx<State>) -> f32 {
    cx.safe_area()[0].max(GAP)
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let look = Look::new(s, cx);
    let scenery = &s.designs.ink.home;
    let sight = s.weather_in_sight().sight();
    let height = height_of_the_street(cx, &look);
    let is_moving = s.designs.top_of_home.moves(cx, is_covered);
    let street = |temperature: &str, caption: &str| {
        in_the_margins(panel(&look, Panel { scenery, sight, height, is_moving }, temperature, caption))
    };
    let (scroll, content) = match home {
        Home::Weather(report) => {
            let (units, now) = (report.units, &report.now);
            let caption = format!("{}, {}. {}.", report.place.name, report.clock(report.time), now.sky.name());
            let street = street(&units.temp(now.temp), &caption);
            let street = street.claims_drag_axis(true).on_drag(State::swipe_to_another_city);
            (Scroll::Forecast, col().gap(GAP).child(street).child(forecast(s, cx, &look, report, &sight, is_covered)))
        }
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            let words = quiet_night(s, cx, &look, [&script.head.join(" "), &script.tail], *error);
            (Scroll::Forecast, col().gap(GAP).child(street("", "")).child(words))
        }
        Home::AdBreak(ad) => {
            let words = quiet_night(s, cx, &look, [&ad.said.head.join(" "), &ad.said.tail], None);
            (Scroll::AdBreak, col().gap(GAP).child(street("", "")).child(words))
        }
    };
    let top = top_of_the_page(cx);
    let of_the_page = Page {
        ground: look.colours.page,
        scroll,
        foot_of_the_street: top + height,
        top,
        foot: height_of_the_bar(cx) + 24.0,
    };
    page(of_the_page, content)
}

fn quiet_night(s: &State, cx: &Cx<State>, look: &Look, [head, tail]: [&str; 2], error: Option<&Error>) -> El {
    let help = error.map(|error| {
        col()
            .w_full()
            .px(PADDING - MARGIN)
            .pt(10.0)
            .gap(18.0)
            .child(look.book.tell(problem(error, s.settings.source), BODY, look.colours.brushed))
            .child(button_that_may_help(&s.theme(cx), error))
    });
    let words = barry(look, head, tail).label(format!("{head} {tail}"));
    in_the_margins(col().w_full().child(words).children(help))
}

fn forecast(s: &State, cx: &Cx<State>, look: &Look, report: &Report, sight: &Sight, is_covered: bool) -> El {
    let (units, now, scenery) = (report.units, &report.now, &s.designs.ink.home);
    let headline = match report.headline() {
        Headline::Warning { title, remark } => {
            let within = look.within_a_card();
            severe_sign_that_opens_the_warnings(look.card(title, WARNING), title, remark)
                .child(look.poster.tell_within(within, title, HEADLINE, look.colours.paper))
                .child(look.book.tell_in_even_lines(within, remark, BODY, look.colours.paper))
        }
        Headline::Barry { rows, remark } => barry(look, &rows.join(" "), remark).label(read_aloud(rows, remark)),
    };
    let wind = format!("{} {}", units.wind_unit(), initials_of_the_compass(now.wind_from));
    let of_now = [
        ("Feels".to_owned(), units.temp(now.feels)),
        ("High".to_owned(), units.temp(report.high)),
        ("Low".to_owned(), units.temp(report.low)),
        (wind, units.wind(now.wind)),
    ];
    let advisory = report.advisory().map(|alert| {
        let sign = sign_that_opens_the_warnings(row(), alert.title.clone())
            .w_full()
            .min_h(LEAST_FOR_A_FINGER)
            .px(14.0)
            .py(10.0)
            .gap(10.0)
            .items_center();
        let sign = BRUSH
            .paint(sign, &alert.title, Surface::filled(look.colours.brushed))
            .child(Icon::Warning.draw(22.0, look.colours.page))
            .child(look.book.say(&alert.title, BODY.weighing(600.0), look.colours.page).wrap().grow(1.0).shrink())
            .child(Icon::Right.draw(16.0, look.colours.page));
        in_the_margins(sign)
    });
    let soon = report.soon.as_ref().map(|soon| in_the_margins(rain_soon(look, soon)));
    let trouble = s.error().map(|error| look.note(problem(error, report.forecast.source)));
    let (button, words_of_the_button) = button_that_updates_and_its_words(s, report);
    let button =
        row().w_full().child(button.min_h(LEAST_FOR_A_FINGER).justify_center().child(look.note(words_of_the_button)));
    let after_the_hours = in_the_margins(
        col()
            .w_full()
            .gap(10.0)
            .child(look.title_on_a_card("The week"))
            .child(week(look, report, scenery))
            .child(details(
                look,
                look.poster.tell("Right now", TITLE, look.colours.brushed).pt(18.0),
                &report.details(),
            ))
            .children(trouble)
            .child(button),
    );
    let hours = Hours {
        hours: &report.ahead,
        after_the_hours,
        screen: Screen {
            scroll: Scroll::Forecast,
            visible_from_top_to_bottom: [cx.safe_area()[0] + 4.0, cx.window_size().1 - height_of_the_bar(cx) - 4.0],
            is_covered,
        },
    };
    col()
        .w_full()
        .gap(GAP)
        .child(in_the_margins(headline))
        .child(in_the_margins(facts(look, &of_now)))
        .child(always_in_its_place(advisory))
        .child(always_in_its_place(soon))
        .child(in_the_margins(strip_of_the_street(look, scenery, sight, "Next 24 hours")))
        .child(hours::view(s, look, report, hours, &scenery.chart))
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    const HEADER: f32 = 52.0;
    const TALLEST_STREET: f32 = 300.0;
    let look = Look::new(s, cx);
    let in_a_bar = look.for_a_bar();
    let scenery = &s.designs.ink.day;
    let (day, units) = (&report.days[index], report.units);
    let sight = Sight::of_day(report.forecast, day);
    let [top, _, bottom, _] = cx.safe_area();
    let height_of_the_tabs = bottom + days(&in_a_bar).tall();
    let height = height_of_the_street(cx, &look).min(TALLEST_STREET);
    let is_moving = s.designs.top_of_the_day.moves(cx, false);
    let caption = format!("{}. Low {}.", day.sky.name(), units.temp(day.low));
    let street = panel(&look, Panel { scenery, sight, height, is_moving }, &units.temp(day.high), &caption);
    let date = format!("{}, {}", report.date_of(index), report.away(index));
    let facts = [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)];
    let within = look.within_a_card();
    let about_the_day = look
        .card(&date, look.colours.brushed)
        .child(look.poster.tell_within(within, date.as_str(), TITLE, look.colours.page))
        .child(
            col()
                .w_full()
                .gap(4.0)
                .children(facts.map(|fact| look.book.tell_in_even_lines(within, &fact, BODY, look.colours.page))),
        );
    let title_of_the_day = look.poster.tell("The day", TITLE, look.colours.brushed).pt(8.0);
    let after_the_hours = in_the_margins(details(&look, title_of_the_day, &report.details_of(day)));
    let hours = Hours {
        hours: report.forecast.hours_of(day),
        after_the_hours,
        screen: Screen {
            scroll: Scroll::Day,
            visible_from_top_to_bottom: [top + HEADER, cx.window_size().1 - height_of_the_tabs - 4.0],
            is_covered: false,
        },
    };
    let content = col()
        .key(format!("day{}", day.start))
        .gap(GAP)
        .child(in_the_margins(street))
        .child(in_the_margins(about_the_day))
        .child(hours::view(s, &look, report, hours, &scenery.chart));
    let of_the_page = Page {
        ground: look.colours.page,
        scroll: Scroll::Day,
        foot_of_the_street: top + HEADER + height,
        top: top + HEADER,
        foot: height_of_the_tabs + 24.0,
    };
    page_of_a_day(el())
        .child(page(of_the_page, content))
        .child(header_of_a_day(&in_a_bar, report.day_name(index), [top, HEADER]))
        .child(days_to_step_between(&in_a_bar, report, index, bottom))
}

const CITY: Size = Size::new(25.0, 30.0, 400.0);

fn header_of_a_day(look: &Look, name: &str, [top, tall]: [f32; 2]) -> El {
    let back = button_that_leaves_the_day(el().size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER))
        .press_scale(0.94)
        .child(Icon::Back.draw(24.0, look.colours.brushed));
    let words = look.poster.say(name, CITY, look.colours.brushed).truncate();
    el().pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(top + tall)
        .fill(look.colours.page.into())
        .child(row().key("title").absolute(4.0, top).h(tall).gap(2.0).items_center().child(back).child(words))
}

const DAY: Size = Size::new(22.0, 25.0, 400.0);

fn days(look: &Look) -> Days {
    let Colours { page, brushed, .. } = look.colours;
    Days {
        width: look.width,
        name: (look.caption, CAPTION),
        date: (look.poster, DAY),
        ink: brushed,
        ink_when_shown: page,
        dressed: Box::new(move |tab, is_shown| {
            if is_shown { CALM_BRUSH.paint(tab, "day that is shown", Surface::filled(brushed)) } else { tab }
        }),
    }
}

fn days_to_step_between(look: &Look, report: &Report, picked: usize, bottom: f32) -> El {
    let days = days(look);
    el().pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(days.tall() + bottom)
        .key("tabs")
        .fill(look.colours.page.into())
        .child(days.view(report, picked))
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let look = Look::new(s, cx).for_a_bar();
    let letters = (look.poster, CITY);
    let bar =
        SettingsCityAndMap { city: name_of_the_city(s), letters, ink: look.colours.brushed, wide_at_the_sides: 60.0 };
    let tall = height_of_the_bar(cx);
    el().pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(tall)
        .fill(look.colours.page.into())
        .child(bar.view().pb(cx.safe_area()[2]).h(tall))
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let hours = Hours { hours, after_the_hours: el(), screen: Screen::OF_AN_EXAMPLE };
    hours::view(s, &Look::new(s, cx), report, hours, &s.designs.ink.day.chart)
}

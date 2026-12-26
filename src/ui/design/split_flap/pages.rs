use super::BEHIND_THE_FLAPS;
use super::board::Board;
use super::hours;
use super::pace::{CHANGING, OPENING, Pace, SLIDING};
use super::picture::{FLAPS_ACROSS_THE_PICTURE, FLAPS_DOWN, Picture, TALL_PER_WIDE};
use super::plate::{BETWEEN_PLATES, Ink, Plate, Row, Side, Tone, Words};
use super::stack::{FROM_THE_EDGE, Sizes, Stack};
use super::tables::{details, on_signal, rain_soon, title, week};
use super::wall::{Motion, Wall};
use crate::barry::{Scene, Spoken, read_aloud};
use crate::net::Error;
use crate::report::{Headline, Report, name_of_what_falls_on, problem};
use crate::ui::app::State;
use crate::ui::design::rhythm::tell_when_the_top_is_out_of_sight;
use crate::ui::design::sight::Sight;
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_leaves_the_day, button_that_may_help, button_that_updates_and_its_words,
    name_of_the_city, severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::parts::Icon;
use crate::units::{Celsius, initials_of_the_compass};
use crate::weather::Hour;
use rune::{Cx, El, ScrollSpec, col, el, row};
use std::cell::RefCell;

const LARGEST_TIMES_THE_LETTERS: f32 = 2.0;
const LARGEST_TIMES_THE_LETTERS_IN_A_BAR: f32 = 1.3;
const HEIGHT_OF_THE_BAR: f32 = 60.0;
const ABOVE_AND_BELOW_A_BUTTON: f32 = 8.0;

fn height_of_the_bar(cx: &Cx<State>) -> f32 {
    HEIGHT_OF_THE_BAR + cx.safe_area()[2]
}

fn may_turn(s: &State, cx: &Cx<State>, board: &RefCell<Board>) -> bool {
    let is_the_first_picture_of_a_scene = !s.plays_the_opening && board.borrow().is_blank();
    !cx.is_reduced_motion() && !is_the_first_picture_of_a_scene
}

fn turning(s: &State, cx: &Cx<State>, board: &RefCell<Board>, first: &'static Pace) -> Option<&'static Pace> {
    let pace = if board.borrow().is_blank() { first } else { &CHANGING };
    may_turn(s, cx, board).then_some(pace)
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let own = &s.split_flap;
    let sizes = Sizes::new(cx, LARGEST_TIMES_THE_LETTERS);
    let turning = if is_covered { None } else { turning(s, cx, &own.home, &OPENING) };
    let mut stack = Stack::new(sizes, cx.safe_area()[0] + 6.0);
    let motion = match turning {
        _ if is_covered || own.is_wall_out_of_sight || cx.is_reduced_motion() => Motion::Still,
        None => Motion::Moves,
        Some(pace) => Motion::RipplesFirst(pace),
    };
    let (key, over) = match home {
        Home::Weather(report) => ("forecast", forecast(s, cx, &mut stack, report, motion, is_covered)),
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            ("forecast", quiet_night(s, cx, &mut stack, [&script.head.join(" "), &script.tail], *error, motion))
        }
        Home::AdBreak(ad) => {
            ("break", quiet_night(s, cx, &mut stack, [&ad.said.head.join(" "), &ad.said.tail], None, motion))
        }
    };
    stack.skip(height_of_the_bar(cx) + 16.0);
    let content = stack.print(&mut own.home.borrow_mut(), turning).children(over);
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default());
    let scroll =
        tell_when_the_top_is_out_of_sight(scroll, cx.window_size().1, |s| &mut s.split_flap.is_wall_out_of_sight);
    el().w_full().h_full().fill(BEHIND_THE_FLAPS.into()).child(scroll.child(content))
}

fn wall(stack: &mut Stack, cx: &Cx<State>, wall: &RefCell<Wall>, sight: &Sight, motion: Motion, share: f32) {
    const MOST_OF_THE_SCREEN: f32 = 0.42;
    const LEAST: f32 = 110.0;
    let inner = stack.sizes.inner();
    let usual = inner * FLAPS_DOWN as f32 * TALL_PER_WIDE / FLAPS_ACROSS_THE_PICTURE as f32;
    let tall = usual.min((cx.window_size().1 * MOST_OF_THE_SCREEN).max(LEAST)) * share;
    let picture = Picture { weather: sight.weather, is_dark: sight.is_dark };
    let view = wall.borrow_mut().show(picture, [inner, tall], motion);
    stack.over(view.absolute(stack.sizes.margin, stack.y));
    stack.skip(tall + 8.0);
}

fn name_and_sky(stack: &mut Stack, [name, sky]: [&str; 2]) {
    const TALL: f32 = 30.0;
    const BETWEEN: f32 = 12.0;
    let sizes = stack.sizes;
    stack.read_aloud(&format!("{name}. {sky}"), [stack.y, TALL * sizes.times]);
    let letters = sizes.letters(17.0, 600.0);
    let wide_sky = letters.width_of(sky).ceil();
    let room = (sizes.inner() - wide_sky - BETWEEN).max(1.0);
    const SMALLEST_BESIDE_THE_SKY: f32 = 0.8;
    let fits = |words: &str| hours::letters_that_fit(letters, words, room);
    if fits(name).size < letters.size * SMALLEST_BESIDE_THE_SKY {
        for (key, words) in [("name", name), ("sky", sky)] {
            let letters = hours::letters_that_fit(letters, words, sizes.inner());
            let plate = stack.across(Tone::Nothing).in_strips().saying(Words::new(words, letters, Side::Left(0.0)));
            stack.row(key, TALL * sizes.times, vec![plate]);
        }
        return stack.skip(4.0);
    }
    let plate = |x, wide, words: Words| Plate::new(x, wide, Tone::Nothing).in_strips().saying(words);
    let plates = vec![
        plate(sizes.margin, room, Words::new(name, fits(name), Side::Left(0.0))),
        plate(sizes.margin + room, sizes.inner() - room, Words::new(sky, letters, Side::Right(0.0))),
    ];
    stack.row("name and sky", TALL * sizes.times, plates);
    stack.skip(4.0);
}

fn number_and_facts(stack: &mut Stack, temperature: &str, facts: &[(String, String)]) {
    const TALL: f32 = 112.0;
    const DIGIT: f32 = 74.0;
    const DEGREE: f32 = 34.0;
    const BETWEEN_DIGITS: f32 = 3.0;
    const LETTERS: f32 = 104.0;
    const LEAST_FOR_THE_FACTS: f32 = 134.0;
    const LARGEST_BESIDE_THE_NUMBER: f32 = 1.2;
    let sizes = stack.sizes;
    let from = stack.y;
    let digits: Vec<char> = temperature.trim_end_matches('°').chars().collect();
    let count = digits.len().max(1) as f32;
    let are_beside = sizes.times <= LARGEST_BESIDE_THE_NUMBER && sizes.inner() >= 280.0;
    let room = if are_beside { sizes.inner() - LEAST_FOR_THE_FACTS * sizes.times - 8.0 } else { sizes.inner() };
    let wide = ((room - DEGREE - count * BETWEEN_DIGITS) / count).clamp(1.0, DIGIT);
    let size = LETTERS * (wide / DIGIT * 1.12).min(1.0);
    let letters = super::plate::Letters::new(size, 500.0);
    let mut x = sizes.margin;
    let mut plates: Vec<Plate> = Vec::new();
    for digit in digits {
        plates.push(Plate::new(x, wide, Tone::Dark).saying(Words::new(digit, letters, Side::Middle)));
        x += wide + BETWEEN_DIGITS;
    }
    let degree = Words::new("°", super::plate::Letters::new(64.0, 500.0), Side::Middle).lower_by(-4.0);
    plates.push(Plate::new(x, DEGREE, Tone::Dark).saying(degree));
    stack.row("number", TALL, plates);
    stack.press(el().label(temperature.to_owned()), [sizes.margin, x + DEGREE - sizes.margin], [from, TALL]);
    let end = stack.y;

    const TALL_FACT: f32 = 26.0;
    const WIDEST_FACTS: f32 = 260.0;
    let (name, value) = (sizes.letters(14.0, 500.0), sizes.letters(17.0, 500.0));
    let whole_right = sizes.margin + sizes.inner();
    let (left, right, tall) = if are_beside {
        let left = x + DEGREE + 14.0;
        stack.y = from;
        (left, whole_right.min(left + WIDEST_FACTS), (TALL + BETWEEN_PLATES) / facts.len() as f32 - BETWEEN_PLATES)
    } else {
        (sizes.margin, whole_right, TALL_FACT * sizes.times)
    };
    let widest = facts.iter().map(|(_, words)| value.width_of(words) + 10.0);
    let wide_value = widest.fold(58.0 * sizes.times.min(1.0), f32::max).min(right - left - 30.0);
    for (i, (about, words)) in facts.iter().enumerate() {
        let words = Words::new(words, hours::letters_that_fit(value, words, wide_value - 6.0), Side::Middle);
        let plate = Plate::new(right - wide_value, wide_value, Tone::Dark).saying(words);
        let place = stack.row(format!("fact {i}"), tall, vec![plate]);
        stack.label(about, hours::letters_that_fit(name, about, right - wide_value - left - 4.0), left, place);
    }
    stack.y = stack.y.max(end);
}

fn barry(stack: &mut Stack, head: &str, tail: &str) -> [f32; 2] {
    const LARGE: f32 = 25.0;
    const SMALLEST_IN_ONE_ROW: f32 = 21.0;
    let sizes = stack.sizes;
    stack.skip(8.0);
    let from = stack.y;
    let large = sizes.letters(LARGE, 600.0);
    let room = sizes.inner() - 2.0 * FROM_THE_EDGE;
    let shrunk = hours::letters_that_fit(large, head, room);
    let letters = if shrunk.size >= SMALLEST_IN_ONE_ROW * sizes.times { shrunk } else { large };
    let longest = head.split_whitespace().max_by_key(|word| word.len()).unwrap_or_default();
    let letters = hours::letters_that_fit(letters, longest, room);
    stack.sentence("headline", head, letters, 44.0 * sizes.times, |plate| plate);
    if !tail.is_empty() {
        stack.sentence("remark", tail, sizes.letters(16.0, 500.0), 29.0 * sizes.times, |plate| plate);
    }
    [from, stack.y - BETWEEN_PLATES - from]
}

fn paragraph(stack: &mut Stack, key: &str, words: &str) {
    let place = stack.sentence(key, words, stack.sizes.letters(15.0, 500.0), 28.0 * stack.sizes.times, |plate| plate);
    stack.read_aloud(words, place);
}

fn forecast(
    s: &State,
    cx: &Cx<State>,
    stack: &mut Stack,
    report: &Report,
    motion: Motion,
    is_covered: bool,
) -> Option<El> {
    let (sizes, units, now) = (stack.sizes, report.units, &report.now);
    let top = cx.safe_area()[0];
    let whole = [sizes.margin, sizes.inner()];
    name_and_sky(stack, [&report.place.name, now.sky.name()]);
    wall(stack, cx, &s.split_flap.wall, &Sight::of_report(report), motion, 1.0);
    let temp = |celsius: Celsius| units.temp(celsius);
    let wind = report.wind(now.wind, now.wind_from);
    let facts = [
        ("Feels", temp(now.feels)),
        ("High", temp(report.high)),
        ("Low", temp(report.low)),
        (units.wind_unit(), format!("{} {}", units.wind(now.wind), initials_of_the_compass(now.wind_from))),
    ]
    .map(|(name, value)| (name.to_owned(), value));
    let from = stack.y;
    number_and_facts(stack, &temp(now.temp), &facts);
    let said = format!("Feels like {}, high {}, low {}. Wind {wind}.", facts[0].1, facts[1].1, facts[2].1);
    stack.press(el().label(said), whole, [from, stack.y - from]);

    match report.headline() {
        Headline::Warning { title, remark } => {
            stack.skip(8.0);
            let from = stack.y;
            stack.sentence("headline", title, sizes.letters(25.0, 600.0), 44.0 * sizes.times, on_signal);
            stack.sentence("remark", remark, sizes.letters(16.0, 500.0), 29.0 * sizes.times, on_signal);
            let place = [from, stack.y - BETWEEN_PLATES - from];
            stack.press(severe_sign_that_opens_the_warnings(el(), title, remark), whole, place);
        }
        Headline::Barry { rows, remark } => {
            let place = barry(stack, &rows.join(" "), remark);
            stack.press(el().label(read_aloud(rows, remark)), whole, place);
        }
    }
    if let Some(alert) = report.advisory() {
        stack.skip(8.0);
        let tall = 38.0 * sizes.times;
        let place = stack
            .sentence("advisory", &alert.title, sizes.letters(17.0, 600.0), tall, |plate| plate.in_ink(Ink::Signal));
        stack.press(sign_that_opens_the_warnings(el(), alert.title.clone()), whole, place);
    }
    if let Some(soon) = &report.soon {
        title(stack, "soon", &soon.sentence);
        rain_soon(stack, soon);
    }
    match report.about_hours() {
        Some(about) => title(stack, "about the hours", about),
        None => stack.skip(8.0),
    }
    let screen = Screen {
        key: "forecast",
        visible_from_top_to_bottom: [top + 4.0, cx.window_size().1 - height_of_the_bar(cx) - 4.0],
        is_covered,
    };
    let picked = hours::list(s, stack, report, &report.ahead, screen, sliding(s, cx));

    title(stack, "about the week", report.about_week().unwrap_or("The week"));
    week(stack, report);
    title(stack, "right now", "Right now");
    details(stack, &report.details());
    if let Some(error) = s.error() {
        stack.skip(8.0);
        paragraph(stack, "problem", &problem(error, report.forecast.source));
    }
    stack.skip(8.0);
    let (button, words) = button_that_updates_and_its_words(s, report);
    let place =
        stack.sentence("credit", &words, sizes.letters(14.0, 500.0), 48.0 * sizes.times.min(1.4), |plate| plate);
    stack.press(button, whole, place);
    Some(picked)
}

fn sliding(s: &State, cx: &Cx<State>) -> Option<&'static Pace> {
    may_turn(s, cx, &s.split_flap.picked).then_some(&SLIDING)
}

fn quiet_night(
    s: &State,
    cx: &Cx<State>,
    stack: &mut Stack,
    [head, tail]: [&str; 2],
    error: Option<&Error>,
    motion: Motion,
) -> Option<El> {
    name_and_sky(stack, [s.place().map_or("", |place| place.name.as_str()), ""]);
    wall(stack, cx, &s.split_flap.wall, &Sight::sample(Scene::Night), motion, 1.0);
    let place = barry(stack, head, tail);
    let whole = [stack.sizes.margin, stack.sizes.inner()];
    stack.press(el().label(format!("{head} {tail}")), whole, place);
    let error = error?;
    stack.skip(8.0);
    paragraph(stack, "problem", &problem(error, s.settings.source));
    stack.skip(12.0);
    let height = s.theme(cx).height_of_a_button();
    let button =
        el().absolute(whole[0], stack.y).size(whole[1], height).child(button_that_may_help(&s.theme(cx), error));
    stack.over(button);
    stack.skip(height);
    None
}

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let own = &s.split_flap;
    let mut stack = Stack::new(Sizes::new(cx, LARGEST_TIMES_THE_LETTERS), cx.safe_area()[0] + 40.0);
    wall(&mut stack, cx, &own.wall_of_the_day, &Sight::sample(scene), Motion::Still, 1.0);
    let place = barry(&mut stack, &spoken.head.join(" "), &spoken.tail);
    let whole = [stack.sizes.margin, stack.sizes.inner()];
    stack.press(el().label(read_aloud(&spoken.head, &spoken.tail)), whole, place);
    let board = stack.print(&mut own.day.borrow_mut(), None);
    el().w_full().h_full().fill(BEHIND_THE_FLAPS.into()).child(board)
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    const HEADER: f32 = 48.0;
    const SHARE_OF_THE_WALL_OF_HOME: f32 = 0.62;
    let own = &s.split_flap;
    let ([top, _, bottom, _], height) = (cx.safe_area(), cx.window_size().1);
    let day = &report.days[index];
    let units = report.units;
    let turning = turning(s, cx, &own.day, &CHANGING);
    let mut stack = Stack::new(Sizes::new(cx, LARGEST_TIMES_THE_LETTERS), 2.0);
    let sizes = stack.sizes;
    let motion = turning.map_or(Motion::Still, Motion::RipplesOnly);
    name_and_sky(&mut stack, [&format!("{}, {}", report.date_of(index), report.away(index)), day.sky.name()]);
    let sight = Sight::of_day(report, day);
    wall(&mut stack, cx, &own.wall_of_the_day, &sight, motion, SHARE_OF_THE_WALL_OF_HOME);
    let facts = [
        ("Low", units.temp(day.low)),
        (name_of_what_falls_on(&report.days[index..=index]), report.rain_on(day)),
        (units.wind_unit(), format!("{} {}", units.wind(day.wind), initials_of_the_compass(day.wind_from))),
    ]
    .map(|(name, value)| (name.to_owned(), value));
    let from = stack.y;
    number_and_facts(&mut stack, &units.temp(day.high), &facts);
    let whole = [sizes.margin, sizes.inner()];
    let place = [from, stack.y - from];
    stack.press(el().label(format!("{} to {}", units.temp(day.low), units.temp(day.high))), whole, place);
    stack.skip(8.0);
    for (key, words) in
        [("fall", report.fall_on(day)), ("wind", report.wind(day.wind, day.wind_from)), ("sun", report.sun_on(day))]
    {
        paragraph(&mut stack, key, &words);
    }

    let height_of_the_tabs = HEIGHT_OF_THE_BAR + bottom;
    let header = HEADER * sizes.times.min(1.4);
    let screen = Screen {
        key: "day",
        visible_from_top_to_bottom: [top + header + 4.0, height - height_of_the_tabs - 4.0],
        is_covered: false,
    };
    title(&mut stack, "hours", "Hour by hour");
    let picked = hours::list(s, &mut stack, report, report.forecast.hours_of(day), screen, sliding(s, cx));
    title(&mut stack, "the day", "The day");
    details(&mut stack, &report.details_of(day));
    stack.skip(24.0);
    let content = stack.print(&mut own.day.borrow_mut(), turning).child(picked);
    col()
        .key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(BEHIND_THE_FLAPS.into())
        .pt(top)
        .child(header_of_a_day(s, cx, report.day_name(index), header))
        .child(col().key("day").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content))
        .child(days_to_step_between(s, cx, report, index).h(height_of_the_tabs))
}

fn header_of_a_day(s: &State, cx: &Cx<State>, name: &str, tall: f32) -> El {
    const ARROW: f32 = 48.0;
    let sizes = Sizes::new(cx, 1.4);
    let letters = sizes.letters(22.0, 600.0);
    let plate = Plate::new(
        sizes.margin + ARROW + BETWEEN_PLATES,
        (sizes.inner() - ARROW - BETWEEN_PLATES).max(1.0),
        Tone::Dark,
    );
    let words = Words::new(name, hours::letters_that_fit(letters, name, plate.wide - 20.0), Side::Left(FROM_THE_EDGE));
    let plates = vec![Plate::new(sizes.margin, ARROW, Tone::Dark), plate.in_strips().saying(words)];
    let rows = vec![Row { key: "header".into(), y: 0.0, tall: tall - 4.0, plates }];
    let board = &s.split_flap.header;
    let turning = turning(s, cx, board, &CHANGING);
    let flaps = board.borrow_mut().show(rows, [sizes.width, tall], sizes.pixels_per_point, turning);
    let back = button_that_leaves_the_day(el().child(Icon::Back.draw(24.0, Ink::White.color())));
    el().size(sizes.width, tall).child(flaps).child(back.absolute(sizes.margin, 0.0).size(ARROW, tall - 4.0))
}

fn days_to_step_between(s: &State, cx: &Cx<State>, report: &Report, shown: usize) -> El {
    let sizes = Sizes::new(cx, LARGEST_TIMES_THE_LETTERS_IN_A_BAR);
    let days = report.days.len();
    let step = (sizes.inner() + BETWEEN_PLATES) / days as f32;
    let tall = HEIGHT_OF_THE_BAR - 2.0 * ABOVE_AND_BELOW_A_BUTTON + 6.0;
    let y = 4.0;
    let wide = step - BETWEEN_PLATES;
    let name = |i: usize| report.day_name(i).chars().take(3).collect::<String>();
    let plate = |i: usize| {
        let tone = if i == shown { Tone::Light } else { Tone::Dark };
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        let letters =
            |size, weight, words: &str| hours::letters_that_fit(sizes.letters(size, weight), words, wide - 4.0);
        Plate::new(sizes.margin + i as f32 * step, wide, tone)
            .saying(Words::new(name(i), letters(14.0, 500.0, &name(i)), Side::Middle).lower_by(-tall * 0.25))
            .saying(Words::new(&date, letters(17.0, 600.0, &date), Side::Middle).lower_by(tall * 0.25))
    };
    let rows = vec![Row { key: "days".into(), y, tall, plates: (0..days).map(plate).collect() }];
    let board = &s.split_flap.tabs;
    let turning = (!cx.is_reduced_motion() && !board.borrow().is_blank()).then_some(&SLIDING);
    let flaps = board.borrow_mut().show(rows, [sizes.width, HEIGHT_OF_THE_BAR], sizes.pixels_per_point, turning);
    let tab =
        |i: usize| tab_of_a_day(report, i, i == shown).absolute(sizes.margin + i as f32 * step, y).size(wide, tall);
    el().key("tabs").w_full().fill(BEHIND_THE_FLAPS.into()).child(flaps).children((0..days).map(tab))
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    const SIDE: f32 = 56.0;
    let sizes = Sizes::new(cx, LARGEST_TIMES_THE_LETTERS_IN_A_BAR);
    let tall = HEIGHT_OF_THE_BAR - 2.0 * ABOVE_AND_BELOW_A_BUTTON;
    let name = name_of_the_city(s);
    let wide = (sizes.inner() - 2.0 * (SIDE + BETWEEN_PLATES)).max(1.0);
    let letters = hours::letters_that_fit(sizes.letters(20.0, 600.0), name, wide - 2.0 * FROM_THE_EDGE);
    let map = sizes.margin + sizes.inner() - SIDE;
    let plates = vec![
        Plate::new(sizes.margin, SIDE, Tone::Dark),
        Plate::new(sizes.margin + SIDE + BETWEEN_PLATES, wide, Tone::Dark).in_strips().saying(Words::new(
            name,
            letters,
            Side::Middle,
        )),
        Plate::new(map, SIDE, Tone::Dark),
    ];
    let rows = vec![Row { key: "bar".into(), y: ABOVE_AND_BELOW_A_BUTTON, tall, plates }];
    let board = &s.split_flap.bar;
    let turning = turning(s, cx, board, &OPENING);
    let flaps = board.borrow_mut().show(rows, [sizes.width, HEIGHT_OF_THE_BAR], sizes.pixels_per_point, turning);
    let icon = |icon: Icon, x: f32| {
        let at = [x + (SIDE - 24.0) / 2.0, ABOVE_AND_BELOW_A_BUTTON + (tall - 24.0) / 2.0];
        el().absolute(at[0], at[1]).child(icon.draw(24.0, Ink::White.color()))
    };
    let looks = el()
        .absolute(0.0, 0.0)
        .size(sizes.width, HEIGHT_OF_THE_BAR)
        .child(flaps)
        .child(icon(Icon::Sliders, sizes.margin))
        .child(icon(Icon::Globe, map));
    let side = || row().w(sizes.margin + SIDE);
    bar_across_the_bottom([side(), row(), side()], name)
        .h(height_of_the_bar(cx))
        .pb(cx.safe_area()[2])
        .fill(BEHIND_THE_FLAPS.into())
        .child(looks)
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let mut stack = Stack::new(Sizes::new(cx, LARGEST_TIMES_THE_LETTERS), 2.0);
    hours::list(s, &mut stack, report, hours, Screen::OF_AN_EXAMPLE, None);
    stack.skip(2.0);
    let hours = stack.print(&mut s.split_flap.day.borrow_mut(), None);
    el().w_full().fill(BEHIND_THE_FLAPS.into()).child(hours)
}

use super::BEHIND_THE_FLAPS;
use super::board::{Board, Turning};
use super::face::{
    DARK, DETAIL, Drawing, Figure, Line, Look, Side, blank, count_of_flaps, in_capitals, large_number, line_saying,
    line_with_a_value, sentence, side_by_side,
};
use super::grid::{Grid, Stack};
use super::hours;
use super::pace::{CHANGING, SLIDING};
use super::picture::{Picture, SHARE_OF_THE_COLUMNS_FOR_THE_LINES_OF_A_WHOLE_PICTURE};
use super::tables::{details, rain_soon, title, week};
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
use rune::{Cx, El, ScrollSpec, col, el, row};
use std::cell::RefCell;
use std::ops::Range;

const ABOVE_AND_BELOW_A_BAR: f32 = 6.0;
const ABOVE_THE_FIRST_LINE: f32 = 6.0;
const BELOW_THE_LAST_LINE: f32 = 16.0;
const LEAST_FOR_A_FINGER: f32 = 48.0;

fn lines_of_a_bar(grid: &Grid) -> usize {
    const TALLEST_FLAP_WITH_A_SECOND_LINE: f32 = 32.0;
    if grid.flap.tall() <= TALLEST_FLAP_WITH_A_SECOND_LINE { 2 } else { 1 }
}

fn columns_of_a_button(grid: &Grid) -> usize {
    ((LEAST_FOR_A_FINGER / grid.flap.wide()).ceil() as usize).clamp(2, 4)
}

fn height_of_a_bar(grid: &Grid) -> f32 {
    grid.tall(lines_of_a_bar(grid)) + 2.0 * ABOVE_AND_BELOW_A_BAR
}

fn may_turn(s: &State, cx: &Cx<State>, board: &RefCell<Board>) -> bool {
    let is_the_first_picture_of_a_scene = !s.plays_the_opening && board.borrow().is_blank();
    !cx.is_reduced_motion() && !is_the_first_picture_of_a_scene
}

fn turning(s: &State, cx: &Cx<State>, board: &RefCell<Board>) -> Turning {
    may_turn(s, cx, board).then_some(&CHANGING)
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let own = &s.split_flap;
    let grid = Grid::of_the_window(cx);
    let turning = if is_covered { None } else { turning(s, cx, &own.home) };
    let is_seen = !is_covered && !own.is_wall_out_of_sight;
    let motion = Motion { turning: turning.filter(|_| is_seen), goes_on: is_seen && !cx.is_reduced_motion() };
    let mut stack = Stack::new(grid, cx.safe_area()[0] + ABOVE_THE_FIRST_LINE);
    let key = match home {
        Home::Weather(report) => {
            let screen = Screen {
                key: "forecast",
                visible_from_top_to_bottom: [
                    cx.safe_area()[0] + 4.0,
                    cx.window_size().1 - height_of_a_bar(&grid) - cx.safe_area()[2] - 4.0,
                ],
                is_covered,
            };
            forecast(s, cx, &mut stack, report, motion, screen, turning);
            "forecast"
        }
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            quiet_night(s, cx, &mut stack, [&script.head.join(" "), &script.tail], *error, motion);
            "forecast"
        }
        Home::AdBreak(ad) => {
            quiet_night(s, cx, &mut stack, [&ad.said.head.join(" "), &ad.said.tail], None, motion);
            "break"
        }
    };
    let below = height_of_a_bar(&grid) + cx.safe_area()[2] + BELOW_THE_LAST_LINE;
    stack.blank_lines_down_to(cx.window_size().1 - below);
    let content = stack.print(&own.home, &own.signs, below, turning);
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default());
    let scroll =
        tell_when_the_top_is_out_of_sight(scroll, cx.window_size().1, |s| &mut s.split_flap.is_wall_out_of_sight);
    el().w_full().h_full().fill(BEHIND_THE_FLAPS.into()).child(scroll.child(content))
}

fn picture(
    s: &State,
    cx: &Cx<State>,
    stack: &mut Stack,
    wall: &RefCell<Wall>,
    sight: &Sight,
    motion: Motion,
    share: f32,
) {
    const MOST_OF_THE_SCREEN: f32 = 0.42;
    const FEWEST_LINES: usize = 4;
    let grid = stack.grid;
    let of_the_columns =
        (grid.columns as f32 * SHARE_OF_THE_COLUMNS_FOR_THE_LINES_OF_A_WHOLE_PICTURE * share).round() as usize;
    let most = grid.lines_that_fit(cx.window_size().1 * MOST_OF_THE_SCREEN).max(FEWEST_LINES);
    let lines = of_the_columns.clamp(FEWEST_LINES, most);
    let picture = Picture { weather: sight.weather, is_dark: sight.is_dark };
    let size = [grid.columns, lines];
    let view = wall.borrow_mut().show(&s.split_flap.signs, picture, size, grid.flap, motion);
    let place = stack.bare_lines(lines);
    stack.press(view, place);
}

fn name_and_sky(stack: &mut Stack, [name, sky]: [&str; 2], read_aloud: &str) {
    let columns = stack.grid.columns;
    let look = Look::USUAL;
    let place = if count_of_flaps(name) + 1 + count_of_flaps(sky) <= columns {
        let wide = count_of_flaps(sky);
        let name = vec![line_saying(name, columns - wide, Side::Left, look)];
        stack.lines(side_by_side([name, vec![line_saying(sky, wide, Side::Right, look)]]))
    } else {
        let from = stack.say(name, look).start;
        from..stack.say(sky, look.quietly()).end
    };
    stack.read_aloud(read_aloud, place);
}

fn number_and_facts(stack: &mut Stack, temperature: &str, facts: &[(&str, String)]) -> Range<usize> {
    const TALL: usize = 4;
    const MOST_BETWEEN: usize = 2;
    let columns = stack.grid.columns;
    let number = large_number(temperature, columns, TALL);
    let wide = number[0].len();
    let widest_fact =
        facts.iter().map(|(name, value)| count_of_flaps(name) + 1 + count_of_flaps(value)).max().unwrap_or(0);
    let room = columns - wide;
    let line = |fact: Option<&(&str, String)>, wide: usize| match fact {
        Some((name, value)) => line_with_a_value(name, value, wide, Look::USUAL),
        None => blank(wide, DARK),
    };
    let place = if widest_fact < room {
        let between = (room - widest_fact).min(MOST_BETWEEN);
        let facts = (0..TALL).map(|i| line(facts.get(i), room - between)).collect();
        stack.lines(side_by_side([number, vec![blank(between, DARK); TALL], facts]))
    } else {
        let number = side_by_side([number, vec![blank(room, DARK); TALL]]);
        let facts: Vec<Line> = facts.iter().map(|fact| line(Some(fact), columns)).collect();
        stack.lines(number.into_iter().chain(facts))
    };
    stack.over(el().label(temperature.to_owned()), 0..wide, place.start..place.start + TALL);
    place
}

fn headline(stack: &mut Stack, head: &str, remark: &str, look: Look) -> Range<usize> {
    stack.blank_line();
    let from = stack.say(head, look).start;
    if !remark.is_empty() {
        stack.say(remark, look.quietly());
    }
    from..stack.next()
}

fn forecast(
    s: &State,
    cx: &Cx<State>,
    stack: &mut Stack,
    report: &Report,
    motion: Motion,
    screen: Screen,
    turning: Turning,
) {
    let (units, now) = (report.units, &report.now);
    let (name, sky) = (report.place.name.as_str(), now.sky.name());
    name_and_sky(stack, [name, sky], &format!("{name}, {}. {sky}", report.clock(report.time)));
    picture(s, cx, stack, &s.split_flap.wall, &Sight::of_report(report), motion, 1.0);
    let temp = |celsius: Celsius| units.temp(celsius);
    let facts = [
        ("Feels", temp(now.feels)),
        ("High", temp(report.high)),
        ("Low", temp(report.low)),
        (units.wind_unit(), format!("{} {}", units.wind(now.wind), initials_of_the_compass(now.wind_from))),
    ];
    let place = number_and_facts(stack, &temp(now.temp), &facts);
    let wind = report.wind(now.wind, now.wind_from);
    let said = format!("Feels like {}, high {}, low {}. Wind {wind}.", facts[0].1, facts[1].1, facts[2].1);
    stack.read_aloud(&said, place);

    match report.headline() {
        Headline::Warning { title, remark } => {
            let place = headline(stack, title, remark, Look::ALARM);
            stack.press(severe_sign_that_opens_the_warnings(el(), title, remark), place);
        }
        Headline::Barry { rows, remark } => {
            let place = headline(stack, &rows.join(" "), remark, Look::USUAL);
            stack.read_aloud(&read_aloud(rows, remark), place);
        }
    }
    if let Some(alert) = report.advisory() {
        let from = stack.next();
        stack.blank_line();
        stack.say(&alert.title, Look::ADVICE);
        stack.press(sign_that_opens_the_warnings(el(), alert.title.clone()), from..stack.next());
    }
    if let Some(soon) = &report.soon {
        title(stack, &soon.sentence);
        rain_soon(stack, soon);
    }
    match report.about_hours() {
        Some(about) => title(stack, about),
        None => stack.blank_line(),
    }
    hours::list(s, stack, report, &report.ahead, screen, |s| &s.split_flap.hours, turning);

    title(stack, report.about_week().unwrap_or("The week"));
    week(stack, report);
    details(stack, "Right now", &report.details());
    if let Some(error) = s.error() {
        title(stack, &problem(error, report.forecast.source));
    }
    let (button, words) = button_that_updates_and_its_words(s, report);
    let from = stack.next();
    stack.blank_line();
    stack.say(&words, Look::USUAL.quietly());
    stack.press(button, from..stack.next());
}

fn quiet_night(
    s: &State,
    cx: &Cx<State>,
    stack: &mut Stack,
    [head, tail]: [&str; 2],
    error: Option<&Error>,
    motion: Motion,
) {
    let name = s.place().map_or("", |place| place.name.as_str());
    name_and_sky(stack, [name, ""], name);
    picture(s, cx, stack, &s.split_flap.wall, &Sight::sample(Scene::Night), motion, 1.0);
    let place = headline(stack, head, tail, Look::USUAL);
    stack.read_aloud(&format!("{head} {tail}"), place);
    let Some(error) = error else { return };
    title(stack, &problem(error, s.settings.source));
    stack.blank_line();
    let theme = s.theme(cx);
    let height = theme.height_of_a_button();
    let button = button_that_may_help(&theme, error);
    let lines = stack.bare_lines((height / stack.grid.flap.tall()).ceil() as usize);
    stack.press(button, lines);
}

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    const ABOVE_THE_PICTURE: f32 = 40.0;
    let own = &s.split_flap;
    let mut stack = Stack::new(Grid::of_the_window(cx), cx.safe_area()[0] + ABOVE_THE_PICTURE);
    picture(s, cx, &mut stack, &own.wall_of_the_day, &Sight::sample(scene), Motion::default(), 1.0);
    let place = headline(&mut stack, &spoken.head.join(" "), &spoken.tail, Look::USUAL);
    stack.read_aloud(&read_aloud(&spoken.head, &spoken.tail), place);
    let board = stack.print(&own.day, &own.signs, 0.0, None);
    el().w_full().h_full().fill(BEHIND_THE_FLAPS.into()).child(board)
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    const SHARE_OF_THE_PICTURE_OF_HOME: f32 = 0.66;
    let own = &s.split_flap;
    let grid = Grid::of_the_window(cx);
    let ([top, _, bottom, _], height) = (cx.safe_area(), cx.window_size().1);
    let (day, units) = (&report.days[index], report.units);
    let turning = turning(s, cx, &own.day);
    let mut stack = Stack::new(grid, 0.0);
    let (date, away, sky) = (report.date_of(index), report.away(index), day.sky.name());
    name_and_sky(&mut stack, [&away, sky], &format!("{date}, {away}. {sky}"));
    let motion = Motion { turning, goes_on: false };
    let sight = Sight::of_day(report, day);
    picture(s, cx, &mut stack, &own.wall_of_the_day, &sight, motion, SHARE_OF_THE_PICTURE_OF_HOME);
    let facts = [
        ("Low", units.temp(day.low)),
        (name_of_what_falls_on(&report.days[index..=index]), report.rain_on(day)),
        (units.wind_unit(), format!("{} {}", units.wind(day.wind), initials_of_the_compass(day.wind_from))),
    ];
    let place = number_and_facts(&mut stack, &units.temp(day.high), &facts);
    stack.read_aloud(&format!("{} to {}", units.temp(day.low), units.temp(day.high)), place);
    stack.blank_line();
    for words in [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)] {
        stack.say_aloud_too(&words, Look::USUAL);
    }

    let height_of_the_tabs = height_of_a_bar(&grid) + bottom;
    let screen = Screen {
        key: "day",
        visible_from_top_to_bottom: [top + height_of_a_bar(&grid) + 4.0, height - height_of_the_tabs - 4.0],
        is_covered: false,
    };
    title(&mut stack, "Hour by hour");
    let hours = report.forecast.hours_of(day);
    hours::list(s, &mut stack, report, hours, screen, |s| &s.split_flap.hours_of_the_day, turning);
    stack.blank_line();
    details(&mut stack, "The day", &report.details_of(day));
    let content = stack.print(&own.day, &own.signs, BELOW_THE_LAST_LINE, turning);
    col()
        .key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(BEHIND_THE_FLAPS.into())
        .pt(top)
        .child(header_of_a_day(s, cx, &grid, [report.day_name(index), &date]))
        .child(col().key("day").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content))
        .child(days_to_step_between(s, cx, &grid, report, index).h(height_of_the_tabs))
}

fn icon(icon: Icon, grid: &Grid) -> Vec<Line> {
    let drawing = Drawing {
        figure: Figure::Icon(icon),
        flaps_across: columns_of_a_button(grid) as u8,
        flaps_down: lines_of_a_bar(grid) as u8,
    };
    drawing.lines(Look::USUAL)
}

fn lines_in_a_bar(words: [&str; 2], columns: usize, side: Side, grid: &Grid) -> Vec<Line> {
    let looks = [Look::USUAL, Look::USUAL.quietly()];
    let lines = words.into_iter().zip(looks).map(|(words, look)| line_saying(words, columns, side, look));
    lines.take(lines_of_a_bar(grid)).collect()
}

fn board_of_a_bar(s: &State, grid: &Grid, board: &RefCell<Board>, lines: &[Line], turning: Turning) -> El {
    let flaps = board.borrow_mut().show(&s.split_flap.signs, lines, grid.flap, turning);
    el().absolute(0.0, ABOVE_AND_BELOW_A_BAR)
        .size(grid.width, grid.tall(lines.len()))
        .child(flaps.absolute(grid.left, 0.0))
}

fn header_of_a_day(s: &State, cx: &Cx<State>, grid: &Grid, words: [&str; 2]) -> El {
    let board = &s.split_flap.header;
    let for_the_arrow = columns_of_a_button(grid);
    let words = lines_in_a_bar(words, grid.columns - for_the_arrow, Side::Left, grid);
    let lines = side_by_side([icon(Icon::Back, grid), words]);
    let flaps = board_of_a_bar(s, grid, board, &lines, turning(s, cx, board));
    let back = grid.place(button_that_leaves_the_day(el()), 0..for_the_arrow, 0..lines.len());
    el().size(grid.width, height_of_a_bar(grid)).child(flaps.child(back))
}

fn days_to_step_between(s: &State, cx: &Cx<State>, grid: &Grid, report: &Report, shown: usize) -> El {
    const FEWEST_FLAPS_WITH_A_GAP: usize = 3;
    const LONGEST_NAME: usize = 3;
    let days = report.days.len();
    let step = (grid.columns / days).max(1);
    let gap = usize::from(step >= FEWEST_FLAPS_WITH_A_GAP);
    let wide = (step - gap).min(LONGEST_NAME);
    let tab = |i: usize| {
        let ground = if gap == 0 && i % 2 == 1 { DETAIL } else { DARK };
        let look = if i == shown { Look::PICKED } else { Look::USUAL.on(ground) };
        let name: String = report.day_name(i).chars().take(wide).collect();
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        let lines = [name, date].map(|words| line_saying(&words, wide, Side::Middle, look));
        let lines = lines.into_iter().skip(2 - lines_of_a_bar(grid)).collect();
        side_by_side([lines, vec![blank(step - wide, DARK); lines_of_a_bar(grid)]])
    };
    let before = (grid.columns + gap - (step * days).min(grid.columns)) / 2;
    let after = grid.columns.saturating_sub(before + step * days);
    let margin = |columns: usize| vec![blank(columns, DARK); lines_of_a_bar(grid)];
    let tabs = (0..days).map(tab);
    let lines = side_by_side(std::iter::once(margin(before)).chain(tabs).chain([margin(after)]));
    let lines: Vec<Line> = lines.into_iter().map(|line| line[..grid.columns].to_vec()).collect();
    let board = &s.split_flap.tabs;
    let turning = (!cx.is_reduced_motion() && !board.borrow().is_blank()).then_some(&SLIDING);
    let flaps = board_of_a_bar(s, grid, board, &lines, turning);
    let press = |i: usize| {
        let from = before + i * step;
        grid.place(tab_of_a_day(report, i, i == shown), from..from + step, 0..lines.len())
    };
    el().key("tabs").w_full().fill(BEHIND_THE_FLAPS.into()).child(flaps.children((0..days).map(press)))
}

fn name_that_fits(name: &str, columns: usize) -> String {
    let first = sentence(name, columns).into_iter().next().unwrap_or_default();
    if count_of_flaps(name) <= columns { in_capitals(name) } else { first }
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let grid = Grid::of_the_window(cx);
    let for_a_button = columns_of_a_button(&grid);
    let for_the_name = grid.columns - 2 * for_a_button;
    let name = name_of_the_city(s);
    let clock = s.place().map_or(String::new(), |place| s.units().clock(place.zone().hour(s.now)));
    let words = [&*name_that_fits(name, for_the_name), &*clock];
    let words = lines_in_a_bar(words, for_the_name, Side::Middle, &grid);
    let lines = side_by_side([icon(Icon::Sliders, &grid), words, icon(Icon::Globe, &grid)]);
    let board = &s.split_flap.bar;
    let looks = board_of_a_bar(s, &grid, board, &lines, turning(s, cx, board));
    let side = || row().w(grid.left + for_a_button as f32 * grid.flap.wide());
    bar_across_the_bottom([side(), row(), side()], name)
        .h(height_of_a_bar(&grid) + cx.safe_area()[2])
        .pb(cx.safe_area()[2])
        .fill(BEHIND_THE_FLAPS.into())
        .child(looks)
}

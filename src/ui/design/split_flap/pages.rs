use super::board::{Board, Turning};
use super::colours::{Colours, Look};
use super::face::{
    Drawing, Figure, Line, Side, blank, count_of_flaps, fit_on_a_line, large_number, line_saying, line_with_a_value,
    line_with_both, side_by_side,
};
use super::grid::{Grid, Stack};
use super::hours;
use super::pace::{CHANGING, TURNING};
use super::picture::{Picture, lines_of_a_whole_picture};
use super::tables::{details, rain_soon, title, week};
use super::wall::{Motion, Wall};
use crate::barry::read_aloud;
use crate::net::Error;
use crate::report::{Headline, Report, name_of_what_falls_on, problem};
use crate::ui::app::State;
use crate::ui::design::scroll::Scroll;
use crate::ui::design::sight::{Sight, WeatherInSight};
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_leaves_the_day, button_that_may_help, button_that_updates_and_its_words,
    name_of_the_city, page_of_a_day, severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::parts::Icon;
use crate::units::{Celsius, initials_of_the_compass};
use crate::weather::Hour;
use rune::{Cx, El, col, el, row};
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
    let own = &s.designs.split_flap;
    let (grid, colours) = (Grid::of_the_window(cx), Colours::on_screen(s));
    let turning = if is_covered { None } else { turning(s, cx, &own.home) };
    let top = &s.designs.top_of_home;
    let is_seen = !is_covered && !top.is_out_of_sight();
    let motion = Motion { turning: turning.filter(|_| is_seen), goes_on: top.moves(cx, is_covered) };
    let mut stack = Stack::new(grid, colours, cx.safe_area()[0] + ABOVE_THE_FIRST_LINE);
    let scroll = match home {
        Home::Weather(report) => {
            let screen = Screen {
                scroll: Scroll::Forecast,
                visible_from_top_to_bottom: [
                    cx.safe_area()[0] + 4.0,
                    cx.window_size().1 - height_of_a_bar(&grid) - cx.safe_area()[2] - 4.0,
                ],
                is_covered,
            };
            forecast(s, cx, &mut stack, report, motion, screen, turning);
            Scroll::Forecast
        }
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            quiet_night(s, cx, &mut stack, [&script.head.join(" "), &script.tail], *error, motion);
            Scroll::Forecast
        }
        Home::AdBreak(ad) => {
            quiet_night(s, cx, &mut stack, [&ad.said.head.join(" "), &ad.said.tail], None, motion);
            Scroll::AdBreak
        }
    };
    let covered_by_the_bar = height_of_a_bar(&grid) + cx.safe_area()[2];
    let top_of_the_bar = cx.window_size().1 - covered_by_the_bar;
    let below = covered_by_the_bar + if stack.is_taller_than(top_of_the_bar) { BELOW_THE_LAST_LINE } else { 0.0 };
    stack.blank_lines_down_to(top_of_the_bar);
    let content = stack.print(&own.home, &own.signs, below, turning);
    let scroll = scroll.past_the_scene_at_the_top(cx.window_size().1);
    el().w_full().h_full().fill(colours.behind_the_flaps.into()).child(scroll.child(content))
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
    let of_the_columns = (lines_of_a_whole_picture(grid.columns) * share).round() as usize;
    let most = grid.lines_that_fit(cx.window_size().1 * MOST_OF_THE_SCREEN).max(FEWEST_LINES);
    let lines = of_the_columns.clamp(FEWEST_LINES, most);
    let size = [grid.columns, lines];
    let picture = Picture::of(sight, stack.colours.flaps);
    let view =
        wall.borrow_mut().show(&s.designs.split_flap.signs, picture, stack.colours.flaps, size, grid.flap, motion);
    let place = stack.bare_lines(lines);
    stack.press(view, place);
}

fn name_and_sky(stack: &mut Stack, [name, sky]: [&str; 2], read_aloud: &str) {
    let columns = stack.grid.columns;
    let look = stack.colours.usual;
    let place = if fit_on_a_line(name, sky, columns) {
        stack.lines([line_with_both(name, sky, columns, look)])
    } else {
        let from = stack.say(name, look).start;
        from..stack.say(sky, look.quietly()).end
    };
    stack.read_aloud(read_aloud, place);
}

fn number_and_facts(stack: &mut Stack, temperature: &str, facts: &[(&str, String)]) -> Range<usize> {
    const TALL: usize = 4;
    const MOST_BETWEEN: usize = 2;
    let (columns, look) = (stack.grid.columns, stack.colours.usual);
    let number = large_number(temperature, columns, TALL, look);
    let wide = number[0].len();
    let widest_fact =
        facts.iter().map(|(name, value)| count_of_flaps(name) + 1 + count_of_flaps(value)).max().unwrap_or(0);
    let room = columns - wide;
    let line = |fact: Option<&(&str, String)>, wide: usize| match fact {
        Some((name, value)) => line_with_a_value(name, value, wide, look),
        None => blank(wide, look.ground),
    };
    let place = if widest_fact < room {
        let between = (room - widest_fact).min(MOST_BETWEEN);
        let facts = (0..TALL).map(|i| line(facts.get(i), room - between)).collect();
        stack.lines(side_by_side([number, vec![blank(between, look.ground); TALL], facts]))
    } else {
        let number = side_by_side([number, vec![blank(room, look.ground); TALL]]);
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
    picture(s, cx, stack, &s.designs.split_flap.wall, &Sight::of_report(report), motion, 1.0);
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
            let place = headline(stack, title, remark, stack.colours.alarm);
            stack.press(severe_sign_that_opens_the_warnings(el(), title, remark), place);
        }
        Headline::Barry { rows, remark } => {
            let place = headline(stack, &rows.join(" "), remark, stack.colours.usual);
            stack.read_aloud(&read_aloud(rows, remark), place);
        }
    }
    if let Some(alert) = report.advisory() {
        let from = stack.next();
        stack.blank_line();
        stack.say(&alert.title, stack.colours.advice);
        stack.press(sign_that_opens_the_warnings(el(), alert.title.clone()), from..stack.next());
    }
    if let Some(soon) = &report.soon {
        title(stack, &soon.sentence);
        rain_soon(stack, soon);
    }
    title(stack, "Next 24 hours");
    hours::list(s, stack, report, &report.ahead, screen, |s| &s.designs.split_flap.hours, turning);

    title(stack, "The week");
    week(stack, report);
    details(stack, "Right now", &report.details());
    if let Some(error) = s.error() {
        title(stack, &problem(error, report.forecast.source));
    }
    let (button, words) = button_that_updates_and_its_words(s, report);
    let from = stack.next();
    stack.blank_line();
    stack.say(&words, stack.colours.usual.quietly());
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
    picture(s, cx, stack, &s.designs.split_flap.wall, &WeatherInSight::NONE.sight(), motion, 1.0);
    let place = headline(stack, head, tail, stack.colours.usual);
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

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    const SHARE_OF_THE_PICTURE_OF_HOME: f32 = 0.66;
    let own = &s.designs.split_flap;
    let (grid, colours) = (Grid::of_the_window(cx), Colours::on_screen(s));
    let ([top, _, bottom, _], height) = (cx.safe_area(), cx.window_size().1);
    let (day, units) = (&report.days[index], report.units);
    let turning = turning(s, cx, &own.day);
    let mut stack = Stack::new(grid, colours, 0.0);
    let (date, away, sky) = (report.date_of(index), report.away(index), day.sky.name());
    name_and_sky(&mut stack, [&away, sky], &format!("{date}, {away}. {sky}"));
    let motion = Motion { turning, goes_on: false };
    let sight = Sight::of_day(report.forecast, day);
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
        stack.say_aloud_too(&words, colours.usual);
    }

    let height_of_the_tabs = height_of_a_bar(&grid) + bottom;
    let screen = Screen {
        scroll: Scroll::Day,
        visible_from_top_to_bottom: [top + height_of_a_bar(&grid) + 4.0, height - height_of_the_tabs - 4.0],
        is_covered: false,
    };
    title(&mut stack, "Hour by hour");
    let hours = report.forecast.hours_of(day);
    hours::list(s, &mut stack, report, hours, screen, |s| &s.designs.split_flap.hours_of_the_day, turning);
    stack.blank_line();
    details(&mut stack, "The day", &report.details_of(day));
    let content = stack.print(&own.day, &own.signs, BELOW_THE_LAST_LINE, turning);
    page_of_a_day(col())
        .fill(colours.behind_the_flaps.into())
        .pt(top)
        .child(header_of_a_day(s, cx, &grid, [report.day_name(index), &date]))
        .child(Scroll::Day.view().grow(1.0).min_h(0.0).child(content))
        .child(days_to_step_between(s, cx, &grid, report, index).h(height_of_the_tabs))
}

fn icon(icon: Icon, grid: &Grid, look: Look) -> Vec<Line> {
    let drawing = Drawing {
        figure: Figure::Icon(icon),
        flaps_across: columns_of_a_button(grid) as u8,
        flaps_down: lines_of_a_bar(grid) as u8,
    };
    drawing.lines(look)
}

fn lines_in_a_bar(words: [&str; 2], columns: usize, side: Side, grid: &Grid, look: Look) -> Vec<Line> {
    let looks = [look, look.quietly()];
    let lines = words.into_iter().zip(looks).map(|(words, look)| line_saying(words, columns, side, look));
    lines.take(lines_of_a_bar(grid)).collect()
}

fn board_of_a_bar(s: &State, grid: &Grid, board: &RefCell<Board>, lines: &[Line], turning: Turning) -> El {
    let flaps = board.borrow_mut().show(&s.designs.split_flap.signs, lines, grid.flap, Colours::on_screen(s), turning);
    el().absolute(0.0, ABOVE_AND_BELOW_A_BAR)
        .size(grid.width, grid.tall(lines.len()))
        .child(flaps.absolute(grid.left, 0.0))
}

fn header_of_a_day(s: &State, cx: &Cx<State>, grid: &Grid, words: [&str; 2]) -> El {
    let board = &s.designs.split_flap.header;
    let look = Colours::on_screen(s).usual;
    let for_the_arrow = columns_of_a_button(grid);
    let words = lines_in_a_bar(words, grid.columns - for_the_arrow, Side::Left, grid, look);
    let lines = side_by_side([icon(Icon::Back, grid, look), words]);
    let flaps = board_of_a_bar(s, grid, board, &lines, turning(s, cx, board));
    let back = grid.place(button_that_leaves_the_day(el()), 0..for_the_arrow, 0..lines.len());
    el().size(grid.width, height_of_a_bar(grid)).child(flaps.child(back))
}

fn days_to_step_between(s: &State, cx: &Cx<State>, grid: &Grid, report: &Report, shown: usize) -> El {
    const FEWEST_FLAPS_WITH_A_GAP: usize = 3;
    const LONGEST_NAME: usize = 3;
    let colours = Colours::on_screen(s);
    let days = report.days.len();
    let step = (grid.columns / days).max(1);
    let gap = usize::from(step >= FEWEST_FLAPS_WITH_A_GAP);
    let wide = (step - gap).min(LONGEST_NAME);
    let tab = |i: usize| {
        let ground = if gap == 0 && i % 2 == 1 { colours.of_a_detail.ground } else { colours.usual.ground };
        let look = if i == shown { colours.picked } else { colours.usual.on(ground) };
        let name: String = report.day_name(i).chars().take(wide).collect();
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        let lines = [name, date].map(|words| line_saying(&words, wide, Side::Middle, look));
        let lines = lines.into_iter().skip(2 - lines_of_a_bar(grid)).collect();
        side_by_side([lines, vec![blank(step - wide, colours.usual.ground); lines_of_a_bar(grid)]])
    };
    let before = (grid.columns + gap - (step * days).min(grid.columns)) / 2;
    let after = grid.columns.saturating_sub(before + step * days);
    let margin = |columns: usize| vec![blank(columns, colours.usual.ground); lines_of_a_bar(grid)];
    let tabs = (0..days).map(tab);
    let lines = side_by_side(std::iter::once(margin(before)).chain(tabs).chain([margin(after)]));
    let lines: Vec<Line> = lines.into_iter().map(|line| line[..grid.columns].to_vec()).collect();
    let board = &s.designs.split_flap.tabs;
    let turning = (!cx.is_reduced_motion() && !board.borrow().is_blank()).then_some(&TURNING);
    let flaps = board_of_a_bar(s, grid, board, &lines, turning);
    let press = |i: usize| {
        let from = before + i * step;
        grid.place(tab_of_a_day(report, i, i == shown), from..from + step, 0..lines.len())
    };
    el().key("tabs").w_full().fill(colours.behind_the_flaps.into()).child(flaps.children((0..days).map(press)))
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let (grid, colours) = (Grid::of_the_window(cx), Colours::on_screen(s));
    let for_a_button = columns_of_a_button(&grid);
    let for_the_name = grid.columns - 2 * for_a_button;
    let name = name_of_the_city(s);
    let clock = s.place().map_or(String::new(), |place| s.units().clock(place.zone().hour(s.now)));
    let words = lines_in_a_bar([name, &clock], for_the_name, Side::Middle, &grid, colours.usual);
    let lines =
        side_by_side([icon(Icon::Sliders, &grid, colours.usual), words, icon(Icon::Globe, &grid, colours.usual)]);
    let board = &s.designs.split_flap.bar;
    let looks = board_of_a_bar(s, &grid, board, &lines, turning(s, cx, board));
    let side = || row().w(grid.left + for_a_button as f32 * grid.flap.wide());
    bar_across_the_bottom([side(), row(), side()], name)
        .h(height_of_a_bar(&grid) + cx.safe_area()[2])
        .pb(cx.safe_area()[2])
        .fill(colours.behind_the_flaps.into())
        .child(looks)
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let own = &s.designs.split_flap;
    let mut stack = Stack::new(Grid::of_the_window(cx), Colours::on_screen(s), 0.0);
    hours::example(&mut stack, report, hours);
    stack.print(&own.example, &own.signs, 0.0, turning(s, cx, &own.example))
}

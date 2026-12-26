use super::block::{Block, SPACE_AND_MARK_AFTER_THE_WORDS, SignAt, count};
use super::hours;
use super::paper::{Inks, Paper};
use super::roll::Roll;
use super::scene::Scene as Picture;
use super::severe_title::SevereTitle;
use super::stage::Motion;
use super::tables::{BARRY, comment, details, rain_soon, title, week};
use super::vignettes::Vignette;
use super::{inks_on_screen, paper_for_a_bar, paper_for_a_page};
use crate::barry::{Scene, Spoken, read_aloud};
use crate::net::Error;
use crate::report::{Headline, Report, problem};
use crate::ui::app::State;
use crate::ui::design::rhythm::tell_when_the_top_is_out_of_sight;
use crate::ui::design::sight::Sight;
use crate::ui::design::slide::Screen;
use crate::ui::design::wrapping::{wrap, wrap_evenly};
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_leaves_the_day, button_that_may_help, button_that_updates_and_its_words,
    name_of_the_city, severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::weather::Hour;
use rune::{Cx, El, ScrollSpec, col, el, row};

const ROWS_OF_A_BAR: usize = 4;
const LEAST_ROWS_OF_A_BUTTON: f32 = 48.0;

fn height_of_the_bar(s: &State, cx: &Cx<State>) -> f32 {
    paper_for_a_bar(cx, inks_on_screen(s)).tall(ROWS_OF_A_BAR) + cx.safe_area()[2]
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let is_moving = !is_covered && !s.ascii.is_picture_out_of_sight && !cx.is_reduced_motion();
    let paper = paper_for_a_page(cx, inks_on_screen(s));
    let bar = height_of_the_bar(s, cx);
    let (key, (content, first_stripe)) = match home {
        Home::Weather(report) => ("forecast", forecast(s, cx, paper, report, is_moving, is_covered)),
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            ("forecast", barry_in_a_quiet_night(s, cx, paper, &script.head, &script.tail, *error, is_moving))
        }
        Home::AdBreak(ad) => {
            ("break", barry_in_a_quiet_night(s, cx, paper, &ad.said.head, &ad.said.tail, None, is_moving))
        }
    };
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default());
    let end_of_the_first_screen = cx.window_size().1 - bar;
    let scroll =
        tell_when_the_top_is_out_of_sight(scroll, end_of_the_first_screen, |s| &mut s.ascii.is_picture_out_of_sight);
    let content = content.on_striped_paper(first_stripe, cx.window_size().1);
    el().w_full().h_full().fill(paper.inks.paper.into()).child(scroll.child(content))
}

fn motion(s: &State, is_moving: bool) -> Motion {
    match is_moving {
        false => Motion::None,
        true if s.plays_the_opening => Motion::PrintsInFirst,
        true => Motion::OnlyTheWeather,
    }
}

fn rows_of_the_picture(paper: &Paper, height: f32) -> usize {
    const SHARE_OF_THE_SCREEN: f32 = 0.46;
    const LEAST: usize = 8;
    const TALLEST_PER_WIDTH: f32 = 0.62;
    let most = (paper.columns as f32 * TALLEST_PER_WIDTH) as usize;
    ((height * SHARE_OF_THE_SCREEN / paper.tall(1)).round() as usize).min(most).max(LEAST)
}

fn picture(sight: &Sight, paper: &Paper, temperature: String, rows: usize) -> Picture {
    Picture {
        weather: sight.weather,
        is_night: sight.is_dark,
        inks: paper.inks,
        temperature,
        size: [paper.columns, rows].map(|letters| letters * paper.finer()),
    }
}

fn forecast<'a>(
    s: &'a State,
    cx: &Cx<State>,
    paper: Paper,
    report: &Report,
    is_moving: bool,
    is_covered: bool,
) -> (Roll<'a>, usize) {
    const FROM_THE_EDGE: f32 = 4.0;
    let ([top, ..], height, bar) = (cx.safe_area(), cx.window_size().1, height_of_the_bar(s, cx));
    let own = &s.ascii;
    let mut roll = Roll::new(paper, &own.album, "forecast");
    roll.skip(paper.rows_to_cover(top));
    let first_stripe = roll.rows();
    let (units, now) = (report.units, &report.now);

    let rows = rows_of_the_picture(&paper, height);
    let temperature = units.temp(now.temp);
    let shown = picture(&Sight::of_report(report), &paper, temperature.clone(), rows);
    let view = own.home.borrow_mut().show(shown, paper, motion(s, is_moving), &own.album);
    roll.add(el().label(temperature).child(view), rows);
    roll.skip(1);

    match report.headline() {
        Headline::Warning { title, remark } => warning(&mut roll, paper, title, remark),
        Headline::Barry { rows, remark } => barry(s, &mut roll, paper, rows, remark, is_moving && s.plays_the_opening),
    }
    if let Some(alert) = report.advisory() {
        roll.skip(1);
        advisory(&mut roll, paper, &alert.title);
    }
    roll.skip(1);
    facts(&mut roll, paper, report);
    if let Some(soon) = &report.soon {
        title(&mut roll, paper, &soon.sentence);
        roll.print(rain_soon(paper, soon));
    }

    title(&mut roll, paper, "Next 24 hours");
    if let Some(about) = report.about_hours() {
        comment(&mut roll, paper, about);
    }
    let screen = Screen {
        key: "forecast",
        visible_from_top_to_bottom: [top + FROM_THE_EDGE, height - bar - FROM_THE_EDGE],
        is_covered,
    };
    let picked = hours_and_their_card(&mut roll, s, paper, report, &report.ahead, screen);

    title(&mut roll, paper, "The week");
    if let Some(about) = report.about_week() {
        comment(&mut roll, paper, about);
    }
    roll.skip(1);
    week(&mut roll, paper, report);
    details(&mut roll, paper, "Right now", &report.details());
    if let Some(error) = s.error() {
        roll.skip(1);
        paragraph(&mut roll, paper, &problem(error, report.forecast.source));
    }
    let (button, words) = button_that_updates_and_its_words(s, report);
    let words = wrap(&words, paper.inside());
    let mut block = Block::new(paper, (words.len() + 2).max(paper.rows_to_cover(LEAST_ROWS_OF_A_BUTTON)));
    for (i, row) in words.iter().enumerate() {
        block.say([paper.first, 1 + i], row, paper.inks.quiet);
    }
    roll.print_with(block, |view| button.child(view));
    roll.add_over_what_came_before(picked);
    roll.skip(1 + paper.rows_to_cover(bar));
    (roll, first_stripe)
}

fn hours_and_their_card(
    roll: &mut Roll,
    s: &State,
    paper: Paper,
    report: &Report,
    hours: &[Hour],
    screen: Screen,
) -> El {
    let top = paper.tall(roll.rows());
    let hours = hours::list(s, paper, report, hours, screen);
    roll.add(hours.view, hours.rows);
    el().absolute(0.0, top).child(hours.picked_hour_that_reaches_past_the_hours)
}

fn paragraph(roll: &mut Roll, paper: Paper, words: &str) {
    let rows = wrap_evenly(words, paper.inside());
    let mut block = Block::new(paper, rows.len());
    for (i, row) in rows.iter().enumerate() {
        block.say([paper.first, i], row, paper.inks.black);
    }
    roll.print(block);
}

fn barry(s: &State, roll: &mut Roll, paper: Paper, head: &[String], tail: &str, is_typing: bool) {
    const LEAST_BESIDE_THE_NAME: usize = 26;
    const INSIDE_THE_BUBBLE: usize = 2;
    const HALF_A_ROW: f32 = 0.5;
    const ROWS_AROUND_THE_WORDS: usize = 1;
    let Paper { inks, first, end, .. } = paper;
    let after_the_name = first + count(BARRY) + 1;
    let has_room_beside_the_name = end >= after_the_name + LEAST_BESIDE_THE_NAME;
    let (left, top) = if has_room_beside_the_name { (after_the_name, 0) } else { (first, 1) };
    let words_from = left + INSIDE_THE_BUBBLE;
    let wide = end - INSIDE_THE_BUBBLE - words_from;
    let head_in_a_row = head.join(" ");
    let headline = wrap_evenly(&head_in_a_row, wide);
    let remark = wrap_evenly(tail, wide - SPACE_AND_MARK_AFTER_THE_WORDS);
    let tall = headline.len() + remark.len() + ROWS_AROUND_THE_WORDS;
    let mut block = Block::new(paper, top + tall);

    let [corner, past_the_end] = [block.sign_at([left, top]), block.sign_at([end, top + tall])];
    let last = SignAt { column: past_the_end.column - 1, row: past_the_end.row - 1 };
    block.bubble(corner, last, inks.quiet);
    if has_room_beside_the_name {
        block.say_between_the_rows(first, HALF_A_ROW, BARRY, inks.red);
        block.draw(corner.down(paper.finer()), "<", inks.quiet);
    } else {
        block.say([first, 0], BARRY, inks.red);
        block.draw(corner.right(2 * paper.finer()), r"/\", inks.quiet);
    }
    let mut letters_left = s.ascii.typist.borrow_mut().letters_typed_of(head_in_a_row, is_typing);
    let row_of = |line: usize| (top + line) as f32 + HALF_A_ROW;
    for (i, row) in headline.iter().enumerate() {
        let typed: String = row.chars().take(letters_left).collect();
        letters_left = letters_left.saturating_sub(count(row));
        block.say_between_the_rows(words_from, row_of(i), typed, inks.black);
    }
    for (i, row) in remark.iter().enumerate() {
        block.say_between_the_rows(words_from, row_of(headline.len() + i), row, inks.quiet);
    }
    if let Some(last) = remark.last() {
        let last_row = top + headline.len() + remark.len() - 1;
        let after_the_words = block.sign_at([words_from + count(last) + 1, last_row]).down(paper.finer() / 2);
        block.draw_mark_after_the_words(after_the_words);
    }
    roll.print_with(block, |view| view.label(read_aloud(head, tail)));
}

fn warning(roll: &mut Roll, paper: Paper, title: &str, remark: &str) {
    const FROM_THE_BORDER: usize = 2;
    let ink = paper.inks.on_black;
    let on_red = paper.with_inks(Inks { black: ink, quiet: ink, ..paper.inks });
    let [from, to] = [paper.first + FROM_THE_BORDER, paper.end - FROM_THE_BORDER];
    let title_in_rows = SevereTitle::on_a_page(title, to - from);
    let rows_of_the_title = title_in_rows.rows();
    let remark = wrap_evenly(remark, to - from);
    let mut block = Block::new(on_red, rows_of_the_title + remark.len() + 2);
    let rows = block.rows();
    block.boxed([paper.first, paper.end], [0, rows], ink);
    title_in_rows.say(&mut block, [from, 1]);
    for (i, row) in remark.iter().enumerate() {
        block.say([from, 1 + rows_of_the_title + i], row, ink);
    }
    let ground = el()
        .absolute(paper.x(paper.first), 0.0)
        .size(paper.wide(paper.inside()), paper.tall(rows))
        .fill(paper.inks.red.into());
    let sign = severe_sign_that_opens_the_warnings(el(), title, lines_as_one(&remark).as_str());
    roll.print_with(block, |view| sign.child(ground).child(view.absolute(0.0, 0.0)));
}

fn lines_as_one(rows: &[String]) -> String {
    rows.join(" ")
}

fn advisory(roll: &mut Roll, paper: Paper, title: &str) {
    const INSIDE_THE_BORDER: usize = 2;
    const TRIANGLE: [usize; 2] = [4, 2];
    let from = paper.first + INSIDE_THE_BORDER;
    let after_the_sign = from + TRIANGLE[0] + 1;
    let rows = wrap(title, paper.end - INSIDE_THE_BORDER - after_the_sign);
    let tall = rows.len().max(TRIANGLE[1]);
    let mut block = Block::new(paper, tall + 2);
    block.boxed([paper.first, paper.end], [0, tall + 2], paper.inks.red);
    block.draw_vignette(block.sign_at([from, 1]), &Vignette::warning_triangle());
    let above_the_words = (tall - rows.len()) as f32 / 2.0;
    for (i, row) in rows.iter().enumerate() {
        block.say_between_the_rows(after_the_sign, (1 + i) as f32 + above_the_words, row, paper.inks.black);
    }
    roll.print_with(block, |view| sign_that_opens_the_warnings(el(), title.to_owned()).child(view));
}

fn facts(roll: &mut Roll, paper: Paper, report: &Report) {
    const VALUES_FROM: usize = 14;
    const BETWEEN: usize = 2;
    const LEAST_DOTS: usize = 2;
    let (units, now) = (report.units, &report.now);
    let sky = now.sky.name().to_lowercase();
    let [feels, high, low] = [now.feels, report.high, report.low].map(|celsius| units.temp(celsius));
    let wind = report.wind(now.wind, now.wind_from);
    let values_from = paper.first + VALUES_FROM;
    let second = (values_from + count(&sky).max(count(&feels)) + BETWEEN).max(24);
    let fits_twice = second + count("High") + LEAST_DOTS + 2 + count(&high).max(count(&low)) <= paper.end;
    let speed = units.wind_with_unit(now.wind);
    let from = wind.strip_prefix(&speed).map(str::trim_start).unwrap_or_default();
    if fits_twice {
        let fits = values_from + count(&wind) <= paper.end;
        let mut block = Block::new(paper, if fits { 3 } else { 4 });
        let wind = if fits {
            &wind
        } else {
            block.say([values_from, 3], from, paper.inks.black);
            &speed
        };
        for (row, (name, value)) in [("Sky", &sky), ("Feels like", &feels), ("Wind", wind)].into_iter().enumerate() {
            block.fact(row, [paper.first, values_from + count(value)], name, value);
        }
        for (row, (name, value)) in [("High", &high), ("Low", &low)].into_iter().enumerate() {
            block.fact(row, [second, paper.end], name, value);
        }
        return roll.print(block);
    }
    let fits_in_a_row = paper.first + count("Wind") + LEAST_DOTS + 2 + count(&wind) <= paper.end;
    let wind_from = (!fits_in_a_row).then_some(from);
    let wind = if fits_in_a_row { &wind } else { &speed };
    let rows = [("Sky", &sky), ("Feels like", &feels), ("High", &high), ("Low", &low), ("Wind", wind)];
    let mut block = Block::new(paper, rows.len() + usize::from(wind_from.is_some()));
    for (row, (name, value)) in rows.into_iter().enumerate() {
        block.fact(row, [paper.first, paper.end], name, value);
    }
    if let Some(from) = wind_from {
        block.say_up_to([paper.end, rows.len()], from, paper.inks.black);
    }
    roll.print(block);
}

fn barry_in_a_quiet_night<'a>(
    s: &'a State,
    cx: &Cx<State>,
    paper: Paper,
    head: &[String],
    tail: &str,
    error: Option<&Error>,
    is_moving: bool,
) -> (Roll<'a>, usize) {
    let own = &s.ascii;
    let mut roll = Roll::new(paper, &own.album, "quiet");
    roll.skip(paper.rows_to_cover(cx.safe_area()[0]));
    let first_stripe = roll.rows();
    let rows = rows_of_the_picture(&paper, cx.window_size().1);
    let night = picture(&Sight::sample(Scene::Night), &paper, String::new(), rows);
    let view = own.home.borrow_mut().show(night, paper, motion(s, is_moving), &own.album);
    roll.add(el().child(view), rows);
    roll.skip(1);
    barry(s, &mut roll, paper, head, tail, is_moving && s.plays_the_opening);
    if let Some(error) = error {
        roll.skip(1);
        paragraph(&mut roll, paper, &problem(error, s.settings.source));
        roll.skip(1);
        let side = paper.x(paper.first);
        roll.add_as_tall_as(
            el().px(side).child(button_that_may_help(&s.theme(cx), error)),
            s.theme(cx).height_of_a_button(),
        );
    }
    roll.skip(1 + paper.rows_to_cover(height_of_the_bar(s, cx)));
    (roll, first_stripe)
}

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let own = &s.ascii;
    let sight = Sight::sample(scene);
    let paper = paper_for_a_page(cx, Inks::under(&sight, s.appearance.is_dark));
    let mut roll = Roll::new(paper, &own.album, "line");
    roll.skip(paper.rows_to_cover(cx.safe_area()[0]));
    let first_stripe = roll.rows();
    let rows = rows_of_the_picture(&paper, cx.window_size().1);
    let view = own.day.borrow_mut().show(picture(&sight, &paper, String::new(), rows), paper, Motion::None, &own.album);
    roll.add(el().child(view), rows);
    roll.skip(1);
    let is_typing = false;
    barry(s, &mut roll, paper, &spoken.head, &spoken.tail, is_typing);
    el().w_full().h_full().fill(paper.inks.paper.into()).child(roll.on_striped_paper(first_stripe, cx.window_size().1))
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    const ROWS_OF_THE_HEADER: usize = 2;
    const SHARE_OF_THE_PICTURE_OF_HOME: f32 = 0.83;
    const FROM_THE_EDGE: f32 = 4.0;
    let own = &s.ascii;
    let ([top, _, bottom, _], height) = (cx.safe_area(), cx.window_size().1);
    let day = &report.days[index];
    let sight = Sight::of_day(report, day);
    let paper = paper_for_a_page(cx, Inks::under(&sight, s.appearance.is_dark));
    let Inks { black, blue, orange, .. } = paper.inks;
    let [low, high] = [day.low, day.high].map(|celsius| report.units.temp(celsius));

    let mut roll = Roll::new(paper, &own.album, "day");
    roll.skip(1);
    let rows = (rows_of_the_picture(&paper, height) as f32 * SHARE_OF_THE_PICTURE_OF_HOME) as usize;
    let view = own.day.borrow_mut().show(picture(&sight, &paper, high.clone(), rows), paper, Motion::None, &own.album);
    roll.add(el().label(format!("{low} to {high}")).child(view), rows);
    roll.skip(1);

    let facts = [
        (day.sky.name().to_owned(), black),
        (format!("High {high}, low {low}"), black),
        (report.fall_on(day), blue),
        (report.wind(day.wind, day.wind_from), black),
        (report.sun_on(day), orange),
    ];
    let facts: Vec<_> = facts
        .into_iter()
        .flat_map(|(words, ink)| wrap(&words, paper.inside()).into_iter().map(move |row| (row, ink)))
        .collect();
    let mut about = Block::new(paper, facts.len());
    for (i, (words, ink)) in facts.into_iter().enumerate() {
        about.say([paper.first, i], words, ink);
    }
    roll.print(about);

    title(&mut roll, paper, "Hour by hour");
    let bar = paper_for_a_bar(cx, paper.inks);
    let height_of_the_days = bar.tall(ROWS_OF_A_BAR) + bottom;
    let height_of_the_header = top + paper.tall(ROWS_OF_THE_HEADER);
    let screen = Screen {
        key: "day",
        visible_from_top_to_bottom: [height_of_the_header + FROM_THE_EDGE, height - height_of_the_days - FROM_THE_EDGE],
        is_covered: false,
    };
    let picked = hours_and_their_card(&mut roll, s, paper, report, report.forecast.hours_of(day), screen);
    details(&mut roll, paper, "The day", &report.details_of(day));
    roll.add_over_what_came_before(picked);
    roll.skip(2);

    let space_for_the_rest = height - height_of_the_header - height_of_the_days;
    let content = roll.on_striped_paper(0, space_for_the_rest).key(format!("day{}", day.start));
    col()
        .key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(paper.inks.paper.into())
        .pt(top)
        .child(header_of_a_day(own, paper, report, index, ROWS_OF_THE_HEADER))
        .child(col().key("day").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content))
        .child(days_to_step_between(own, bar, report, index).h(height_of_the_days))
}

fn header_of_a_day(own: &super::Own, paper: Paper, report: &Report, index: usize, rows: usize) -> El {
    const COLUMNS_OF_THE_ARROW: usize = 4;
    const IN_THE_MIDDLE: f32 = 0.5;
    let black = paper.inks.black;
    let name = report.day_name(index);
    let mut block = Block::new(paper, rows);
    block.draw_vignette(block.sign_at([paper.first, 0]), &Vignette::arrow_back());
    let left = paper.first + COLUMNS_OF_THE_ARROW + 1;
    let date = report.date_of(index);
    let dates = [format!("{date}, {}", report.away(index)), date];
    let ends = |from: usize, date: &String| from + count(date) <= paper.end;
    let after_the_name = left + count(name) + 1;
    if let Some(date) = dates.iter().find(|date| ends(after_the_name, date)) {
        block.say_between_the_rows(left, IN_THE_MIDDLE, name, black);
        block.say_between_the_rows(after_the_name, IN_THE_MIDDLE, date, paper.inks.quiet);
    } else {
        block.say([left, 0], name, black);
        let date = dates.iter().find(|date| ends(left, date)).unwrap_or(&dates[1]);
        block.say([left, 1], date, paper.inks.quiet);
    }
    let wide = paper.x(left).max(48.0);
    let back = button_that_leaves_the_day(el()).absolute(0.0, 0.0).size(wide, paper.tall(rows).max(48.0));
    block.print(&own.album, "header of the day").child(back)
}

fn days_to_step_between(own: &super::Own, paper: Paper, report: &Report, shown: usize) -> El {
    const BORDER: usize = 1;
    let days = report.days.len();
    let first = BORDER;
    let left_of = |i: usize| first + i * (paper.columns - 2 * BORDER - 1) / days;
    let mut block = Block::new(paper, ROWS_OF_A_BAR);
    let last_row = ROWS_OF_A_BAR * paper.finer() - 1;
    for i in 0..days {
        let [left, right] = [i, i + 1].map(|i| block.sign_at([left_of(i), 0]));
        block.boxed_from_sign_to_sign(left, right.down(last_row), paper.inks.black);
    }
    let border = paper.wide(1) / paper.finer() as f32;
    let height = paper.tall(ROWS_OF_A_BAR);
    let tabs = (0..days).map(|i| {
        let (from, wide) = (left_of(i), left_of(i + 1) - left_of(i));
        let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
        let ink = if i == shown { paper.inks.paper } else { paper.inks.black };
        let letters = wide - 1;
        let name: String = report.day_name(i).chars().take(letters.min(3)).collect();
        let words = |words: String, row: usize| {
            let in_the_middle = (paper.wide(wide) + border - paper.wide(count(&words))) / 2.0;
            el().absolute(in_the_middle, paper.tall(row)).child(paper.say(words, ink))
        };
        let picked = (i == shown).then(|| {
            let border_below = paper.tall(1) / paper.finer() as f32;
            el().absolute(border, border_below)
                .size(paper.wide(wide) - border, height - 2.0 * border_below)
                .fill(paper.inks.black.into())
        });
        tab_of_a_day(report, i, i == shown)
            .absolute(paper.x(from), 0.0)
            .size(paper.wide(wide), height)
            .child(el().absolute(0.0, 0.0).children(picked))
            .child(words(name, 1))
            .child(words(date, 2))
    });
    let tabs: Vec<El> = tabs.collect();
    el().key("tabs")
        .w_full()
        .fill(paper.inks.paper.into())
        .child(block.print(&own.album, "days").absolute(0.0, 0.0))
        .children(tabs)
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    const BORDER: usize = 1;
    const COLUMNS_WITH_ROOM_TO_SPARE: usize = 40;
    const COLUMNS_OF_THE_GLOBE: usize = 5;
    const COLUMNS_OF_THE_ARROW: usize = 2;
    const ROW_OF_THE_NAMES: f32 = 2.5;
    let paper = paper_for_a_bar(cx, inks_on_screen(s));
    let padding = usize::from(paper.columns >= COLUMNS_WITH_ROOM_TO_SPARE);
    let [settings, map] = [count("Settings"), COLUMNS_OF_THE_GLOBE].map(|wide| wide + 2 * (BORDER + padding));
    let black = paper.inks.black;
    let last = paper.columns - BORDER;
    let [settings_end, map_starts] = [BORDER + settings - 1, last.saturating_sub(map)];
    let mut block = Block::new(paper, ROWS_OF_A_BAR);
    let last_row = ROWS_OF_A_BAR * paper.finer() - 1;
    let borders = [BORDER, settings_end, map_starts, last - 1].map(|column| block.sign_at([column, 0]));
    let [first_border, before_the_city, after_the_city, last_border] = borders;
    let [settings_box, map_box] = [[first_border, before_the_city], [after_the_city, last_border]];
    for [left, right] in [settings_box, [before_the_city, after_the_city], map_box] {
        if left.column < right.column {
            block.boxed_from_sign_to_sign(left, right.down(last_row), black);
        }
    }
    block.draw_vignette(block.sign_at([BORDER + 2 + padding, 1]), &Vignette::sliders());
    block.say_in_the_middle(settings_box, ROW_OF_THE_NAMES, "Settings", black);
    block.draw_vignette(block.sign_at([map_starts + 1 + padding, 0]).down(1), &Vignette::globe());
    block.say_in_the_middle(map_box, ROW_OF_THE_NAMES, "Map", black);

    const ROWS_FOR_THE_CITY: usize = 2;
    let name = name_of_the_city(s);
    let from = settings_end + 1 + padding;
    let room = map_starts.saturating_sub(from);
    let rows: Vec<String> =
        wrap(name, room).iter().take(ROWS_FOR_THE_CITY).map(|row| row.chars().take(room).collect()).collect();
    let wide = rows.iter().map(|row| count(row)).max().unwrap_or(0);
    let with_the_arrow = wide + 1 + COLUMNS_OF_THE_ARROW;
    let left = from + room.saturating_sub(with_the_arrow) / 2;
    let first_row = (ROWS_OF_A_BAR - rows.len()) as f32 / 2.0;
    for (i, row) in rows.into_iter().enumerate() {
        block.say_between_the_rows(left, first_row + i as f32, row, black);
    }
    if with_the_arrow <= room {
        let in_the_middle = last_row / 2;
        block.draw_vignette(block.sign_at([left + wide + 1, 0]).down(in_the_middle), &Vignette::arrow_down());
    }

    let button = |columns: usize| el().w(paper.x(columns));
    let bottom = cx.safe_area()[2];
    let looks = [button(settings_end), row(), button(paper.columns - map_starts)];
    bar_across_the_bottom(looks, name)
        .h(paper.tall(ROWS_OF_A_BAR) + bottom)
        .fill(paper.inks.paper.into())
        .child(block.print(&s.ascii.album, "bar").absolute(0.0, 0.0).inert())
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let paper = paper_for_a_page(cx, inks_on_screen(s));
    let mut roll = Roll::new(paper, &s.ascii.album, "example");
    hours_and_their_card(&mut roll, s, paper, report, hours, Screen::OF_AN_EXAMPLE);
    roll.on_striped_paper(0, 0.0)
}

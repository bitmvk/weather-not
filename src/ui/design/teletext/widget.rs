use super::picture::{block_for_a_height, size_of_the_weather, weather};
use super::setting::Setting;
use super::widget_graph::graph;
use super::widget_table;
use super::{BLACK, BLUE, CYAN, Columns, GREEN, Grid, RED, WHITE, YELLOW};
use crate::barry::read_aloud;
use crate::report::{FactBesideTheTemperature, Headline};
use crate::ui::design::wrapping::wrap;
use crate::ui::face::{
    Face, LEAST_WIDTH_OF_AN_HOUR, SPACE_AT_THE_SIDES as SIDE, WIDE_FROM, facts_as_wide_as, on_tap, sheet,
};
use crate::ui::palette::Rgb;
use crate::ui::widget::{Kind, Tap, Widget};
use crate::weather::Sky;
use rune::{El, col, el, row};

pub const HEAD: f32 = 28.0;
pub const ALARM: f32 = 34.0;
pub const PLAIN: Grid = Grid { letter: 8.4 };
pub const HEIGHT_OF_A_PLAIN_ROW: f32 = 15.0;

pub fn view(widget: &Widget, size: [f32; 2]) -> El {
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else { return without_a_forecast(widget, size) };
    let has_room_for_a_chart = face.warning().is_none() || !face.is_low();
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => forecast(&face),
        Kind::Week if has_room_for_a_chart => widget_table::week(&face),
        Kind::Hours if has_room_for_a_chart => widget_table::hours(&face),
        Kind::Graph if has_room_for_a_chart => graph(&face),
        Kind::Barry => barry(&face),
        Kind::Forecast | Kind::Week | Kind::Hours | Kind::Graph | Kind::Small => small(&face),
    }
}

fn without_a_forecast(widget: &Widget, [width, height]: [f32; 2]) -> El {
    let page = on_tap(sheet(widget, [width, height], ground), Tap::Open, "weather not".into());
    let pick = ["Tap to pick".to_owned(), "a place".to_owned()];
    let head = if widget.place.is_some() { &widget.desk.script.head[..] } else { &pick[..] };
    let (banner, top) = banner_of_a_chosen_place(widget, width);
    let words = large_rows(widget, head, [width - 2.0 * SIDE, height - top - 16.0]).absolute(SIDE, top + 8.0);
    page.children(banner).child(words)
}

pub fn ground() -> El {
    el().absolute(0.0, 0.0).w_full().h_full().fill(BLACK.into())
}

pub fn ink(widget: &Widget, color: Rgb) -> Rgb {
    const DARKER_ON_A_LIGHT_WALLPAPER: f32 = 0.55;
    match color {
        _ if !widget.stands_on_a_light_wallpaper() => color,
        WHITE => BLACK,
        color => color.mix(BLACK, DARKER_ON_A_LIGHT_WALLPAPER),
    }
}

pub fn on_black_where_the_wallpaper_is_light(widget: &Widget, blocks: El) -> El {
    if widget.stands_on_a_light_wallpaper() { el().px(3.0).py(2.0).fill(BLACK.into()).child(blocks) } else { blocks }
}

pub fn picture(face: &Face, sky: Sky, is_dark: bool, block: f32) -> El {
    on_black_where_the_wallpaper_is_light(face.widget, weather(sky, is_dark, block))
}

fn picture_of_now(face: &Face, block: f32) -> El {
    picture(face, face.report.now.sky, face.report.sun.is_down(), block)
}

fn banner(widget: &Widget, name: &str, temp: &str, width: f32) -> El {
    const NARROWEST_LETTER: f32 = 5.6;
    let count = |words: &str| words.chars().count() as f32;
    let room = (width - 2.0 * SIDE) / PLAIN.letter;
    let has_no_room_for_both = width < WIDE_FROM && count(name) + 1.0 + count(temp) > room;
    let temp = if has_no_room_for_both { "" } else { temp };
    let beside_the_name = if temp.is_empty() { 0.0 } else { count(temp) + 1.0 };
    let letter = (room - beside_the_name) / count(name).max(1.0) * PLAIN.letter;
    let g = Grid { letter: letter.clamp(NARROWEST_LETTER, PLAIN.letter) };
    let mut name = g.tall(name, YELLOW).grow(1.0).min_w(0.0).truncate();
    if widget.place_to_name().is_some() {
        name = name.key("place");
    }
    row()
        .absolute(0.0, 0.0)
        .size(width, HEAD)
        .px(SIDE)
        .gap(PLAIN.letter)
        .items_center()
        .fill(BLUE.into())
        .child(name)
        .children((!temp.is_empty()).then(|| PLAIN.tall(temp, WHITE)))
}

pub fn banner_with_the_temperature(face: &Face) -> El {
    banner(face.widget, &face.report.place.name, &face.temperature_now(), face.size[0])
}

fn banner_of_a_chosen_place(widget: &Widget, width: f32) -> (Option<El>, f32) {
    let banner = widget.place_to_name().map(|place| banner(widget, &place.name, "", width));
    let height = if banner.is_some() { HEAD } else { 0.0 };
    (banner, height)
}

fn large_rows(widget: &Widget, head: &[String], room: [f32; 2]) -> El {
    let color = |i: usize| ink(widget, if i.is_multiple_of(2) { WHITE } else { YELLOW });
    let words = Setting::keeping_the_rows_if_large_enough(head, room).draw(color);
    col().size(room[0], room[1]).justify_center().child(words)
}

pub fn alarm(title: &str, [width, height]: [f32; 2]) -> El {
    let words = Setting::filling(title, [width - 2.0 * SIDE, height - 6.0]).draw(|_| WHITE);
    let sign = col().size(width, height).px(SIDE).justify_center().fill(RED.into()).child(words);
    on_tap(sign, Tap::Alerts, title.into())
}

pub fn plain_rows(face: &Face, rows: Vec<String>) -> impl Iterator<Item = El> {
    let color = ink(face.widget, CYAN);
    rows.into_iter().map(move |row| PLAIN.say(row, color).h(HEIGHT_OF_A_PLAIN_ROW))
}

fn words(face: &Face, [left, top]: [f32; 2], [width, height]: [f32; 2]) -> El {
    const MOST_OF_THE_HEIGHT_FOR_THE_REMARK: f32 = 0.4;
    const LEAST_LEFT_FOR_THE_HEADLINE: f32 = 64.0;
    let headline = face.report.headline();
    let (Headline::Warning { remark, .. } | Headline::Barry { remark, .. }) = headline;
    let inner = width - 2.0 * SIDE;
    let rows = wrap(remark, (inner / PLAIN.letter) as usize);
    let tall = rows.len() as f32 * HEIGHT_OF_A_PLAIN_ROW;
    let has_remark = tall < height * MOST_OF_THE_HEIGHT_FOR_THE_REMARK && height - tall > LEAST_LEFT_FOR_THE_HEADLINE;
    let below = if has_remark { tall + 14.0 } else { 0.0 };
    let part = el().absolute(left, top).size(width, height);
    let part = match headline {
        Headline::Warning { title, .. } => part.child(alarm(title, [width, height - below])),
        Headline::Barry { rows: head, .. } => {
            let line = large_rows(face.widget, head, [inner, height - below - 8.0]).absolute(SIDE, 4.0);
            on_tap(part, Tap::Open, read_aloud(head, remark)).child(line)
        }
    };
    part.children(has_remark.then(|| col().absolute(SIDE, height - below).children(plain_rows(face, rows))))
}

pub fn width_of_plain_words(words: &str) -> f32 {
    PLAIN.x(words.chars().count() as Columns)
}

fn forecast(face: &Face) -> El {
    let [width, height] = face.size;
    let least_width = face.width_of_an_hour_with_the_chosen_fact(LEAST_WIDTH_OF_AN_HOUR, width_of_plain_words);
    let hours = face.every_third_hour_that_fits(face.size[0] - 2.0 * SIDE, least_width);
    let wide = (width - 2.0 * SIDE) / hours.len() as f32;
    let facts = if face.is_low() { None } else { facts_as_wide_as(wide, &hours, width_of_plain_words) };
    let tall = if facts.is_some() { 66.0 } else { 50.0 };
    let color = |color| ink(face.widget, color);
    let hours = hours.into_iter().enumerate().map(|(i, hour)| {
        let fact = facts.as_ref().map(|facts| PLAIN.say(&facts[i], color(CYAN)).h(16.0));
        let column = col()
            .absolute(SIDE + wide * i as f32, height - tall)
            .size(wide, tall)
            .child(PLAIN.say(&hour.name, color(GREEN)).h(16.0))
            .child(PLAIN.tall(face.report.units.temp(hour.high), color(WHITE)))
            .children(fact);
        on_tap(column, hour.tap, hour.label)
    });
    face.sheet_that_opens_the_app(ground)
        .child(banner_with_the_temperature(face))
        .child(words(face, [0.0, HEAD], [width, height - HEAD - tall]))
        .children(hours)
}

fn barry(face: &Face) -> El {
    let [width, height] = face.size;
    let (banner, top) = banner_of_a_chosen_place(face.widget, width);
    face.sheet_that_opens_the_app(ground).children(banner).child(words(face, [0.0, top], [width, height - top]))
}

fn small(face: &Face) -> El {
    let (banner, top) = banner_of_a_chosen_place(face.widget, face.size[0]);
    let page = face.sheet_that_opens_the_app(ground).children(banner);
    if face.is_wide() {
        page.children(temperature_beside_the_words(face, top))
    } else {
        page.children(temperature_under_the_words(face, top))
    }
}

const MOST_TIMES_AS_BIG: f32 = 3.0;

fn number(face: &Face, times: f32) -> El {
    PLAIN.big(face.temperature_now(), times, ink(face.widget, WHITE))
}

fn letters_of_the_number(face: &Face) -> f32 {
    face.temperature_now().chars().count() as f32
}

fn chosen_fact(face: &Face) -> Option<El> {
    let FactBesideTheTemperature { name, value } = face.chosen_fact_beside_the_temperature()?;
    let words = row().gap(PLAIN.letter).child(PLAIN.say(name, ink(face.widget, CYAN)));
    Some(words.child(PLAIN.say(value, ink(face.widget, WHITE))).h(HEIGHT_OF_A_PLAIN_ROW))
}

fn temperature_beside_the_words(face: &Face, top: f32) -> [El; 2] {
    const PART_FOR_THE_TEMPERATURE: f32 = 0.36;
    let ([width, height], left) = (face.size, face.size[0] * PART_FOR_THE_TEMPERATURE);
    let room = height - top;
    let times = ((left - SIDE) / (letters_of_the_number(face) + 0.5) / PLAIN.letter).min(MOST_TIMES_AS_BIG);
    let block = block_for_a_height(room - times * HEIGHT_OF_A_PLAIN_ROW - 26.0).clamp(1.5, 5.0);
    let part = col()
        .absolute(SIDE, top)
        .size(left - SIDE, room)
        .items_start()
        .justify_center()
        .gap(6.0)
        .child(picture_of_now(face, block))
        .child(number(face, times))
        .children(chosen_fact(face));
    [part, words(face, [left, top], [width - left, room])]
}

fn temperature_under_the_words(face: &Face, top: f32) -> Vec<El> {
    const BLOCK: f32 = 2.6;
    const ROOM_FOR_THE_PICTURE: f32 = 52.0;
    let [width, height] = face.size;
    let room = height - top;
    let is_tight = room < 100.0 || (face.is_low() && face.warning().is_some());
    let has_picture = !is_tight && width >= 130.0;
    let beside = if has_picture { ROOM_FOR_THE_PICTURE } else { 0.0 };
    let most = (width - 2.0 * SIDE - beside) / letters_of_the_number(face) / PLAIN.letter;
    let times = if is_tight { 1.5 } else { most.min(MOST_TIMES_AS_BIG) };
    let fact = chosen_fact(face).filter(|_| !is_tight);
    let below_the_number = if fact.is_some() { HEIGHT_OF_A_PLAIN_ROW + 2.0 } else { 0.0 };
    let foot = times * HEIGHT_OF_A_PLAIN_ROW + 16.0 + below_the_number;
    let mut parts =
        vec![words(face, [0.0, top], [width, room - foot]), number(face, times).absolute(SIDE, height - foot + 2.0)];
    if has_picture {
        let left = width - SIDE - size_of_the_weather(BLOCK)[0];
        parts.push(
            picture_of_now(face, BLOCK).absolute(left, height - foot + (foot - below_the_number - 14.0 - 31.0) / 2.0),
        );
    }
    parts.extend(fact.map(|fact| fact.absolute(SIDE, height - 12.0 - HEIGHT_OF_A_PLAIN_ROW)));
    parts
}

use super::hole::Hole;
use super::hours;
use super::look::{BODY, FOOT_OF_THE_SCENE, HEADLINE, Look, MARGIN, NAME, Shown, TITLE, TITLE_OF_THE_WEEK};
use super::sheets::{self, HALF_OF_THE_OUTLINE, Window};
use super::tables::{details, rain_soon, week};
use crate::barry::{Scene, Spoken, read_aloud};
use crate::net::Error;
use crate::report::{Headline, Report, problem};
use crate::ui::app::State;
use crate::ui::design::bars::{Days, SettingsCityAndMap};
use crate::ui::design::grouped::{LEAST_FOR_A_FINGER, Letters, Size};
use crate::ui::design::hours_on_a_page::Hours;
use crate::ui::design::kept::Kept;
use crate::ui::design::sight::Sight;
use crate::ui::design::slide::Screen;
use crate::ui::design::{
    Home, button_that_leaves_the_day, button_that_may_help, button_that_updates_and_its_words, name_of_the_city,
    severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings,
};
use crate::ui::parts::{Icon, always_in_its_place, family};
use crate::weather::Hour;
use rune::{Cx, El, Live, Pixels, ScrollPos, ScrollSpec, Tx, col, el, row};

const BAR: f32 = 56.0;
const BELOW_A_PART: f32 = 26.0;
const NUMBER: Size = Size::new(128.0, 116.0, 300.0);
const SKY: Size = Size::new(19.0, 25.0, 400.0);

pub struct Scenery {
    shown: Kept<(Sight, bool), Shown>,
    pixels: Kept<(Sight, bool), Pixels>,
    hole: Kept<Hole, Pixels>,
    scrolled: Live<f32>,
    is_out_of_sight: bool,
}

impl Default for Scenery {
    fn default() -> Scenery {
        Scenery {
            shown: Kept::default(),
            pixels: Kept::default(),
            hole: Kept::default(),
            scrolled: Live::new(0.0),
            is_out_of_sight: false,
        }
    }
}

type FindTheScenery = fn(&mut State) -> &mut Scenery;

impl Scenery {
    pub fn show(&self, s: &State, sight: Sight) -> std::rc::Rc<Shown> {
        self.shown.get(&(sight, s.appearance_on_screen().is_dark), |(sight, is_dark)| Shown::of(sight, *is_dark))
    }
}

struct Page<'a> {
    key: &'static str,
    scenery: &'a Scenery,
    find: FindTheScenery,
    shown: &'a Shown,
    zoom: f32,
    is_covered: bool,
    words: [f32; 2],
    over_the_scene: El,
    on_the_front: El,
}

fn page(cx: &Cx<State>, look: &Look, page: Page) -> El {
    let Page { key, scenery, find, shown, zoom, is_covered, words, over_the_scene, on_the_front } = page;
    let is_moving = !is_covered && !scenery.is_out_of_sight && !cx.is_reduced_motion();
    let tall = FOOT_OF_THE_SCENE * zoom;
    let below_the_foot_so_no_seam_shows = 1.0;
    let window = Window {
        size: [look.width, tall + below_the_foot_so_no_seam_shows],
        zoom,
        top: 0.0,
        words,
        scrolled: &scenery.scrolled,
        is_moving,
    };
    let sight = (shown.sight, shown.is_in_dark_mode);
    let pixels = scenery.pixels.get(&sight, |_| sheets::pixels(&shown.scene));
    let picture = sheets::view(&shown.scene, &pixels, window);
    let has_sheets_that_part = !cx.is_reduced_motion();
    let scroll = col().key(key).w_full().h_full().scroll(ScrollSpec::default()).on_scroll_offset_state(
        move |s: &mut State, at: ScrollPos, tx: &mut Tx| {
            let scenery = find(s);
            let y = at.offset[1];
            scenery.scrolled.set(if has_sheets_that_part { y.clamp(0.0, tall) } else { 0.0 });
            let is_out_of_sight = y > tall;
            if std::mem::replace(&mut scenery.is_out_of_sight, is_out_of_sight) == is_out_of_sight {
                tx.live_only();
            }
        },
    );
    let scene = el().size(look.width, tall).child(picture.absolute(0.0, 0.0)).child(over_the_scene.absolute(0.0, 0.0));
    let paper = look.front(shown, zoom).pin(Some(0.0), Some(tall), Some(0.0), Some(0.0));
    let content = col().w_full().child(paper).child(scene).child(on_the_front);
    el().w_full()
        .h_full()
        .fill(look.colours.front.into())
        .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(scroll.child(content)))
}

struct Read {
    over_the_scene: El,
    below_it: Option<El>,
    right_and_foot: [f32; 2],
}

struct Reading<'a> {
    temperature: &'a str,
    words: &'a [String],
    top: f32,
    zoom: f32,
    left_of_the_sun: Option<f32>,
}

fn reading(look: &Look, Reading { temperature, words, top, zoom, left_of_the_sun }: Reading) -> Read {
    const WIDEST_NUMBER: f32 = 210.0;
    const WIDTH_BESIDE_THE_MOON: f32 = 158.0;
    const INTO_THE_FIRST_RING: f32 = 8.0;
    let ink = look.colours.on_the_scene.ink;
    let letters = Letters { family: family::NUMBER_IN_THE_NEWS, times: zoom };
    let size = letters.so_that_words_fit(temperature, NUMBER, WIDEST_NUMBER * zoom);
    let across = MARGIN + letters.width(temperature, size);
    let foot_of_the_number = top + letters.height(size);
    let mut number = letters.style(size);
    number.tracking = -0.045 * number.size;
    let number = rune::text(temperature.to_owned()).font(number).color(ink.into());
    let over = col().w(look.width).pt(top).child(row().pl(MARGIN - 3.0).child(number));
    let tell = |width: f32, ink| {
        let words = words.iter().map(move |words| look.news.tell_within(width, words, SKY, ink));
        col().w(width).children(words.collect::<Vec<_>>())
    };
    if look.has_large_letters() {
        let words = tell(look.inner(), look.colours.on_the_front.ink).mx(MARGIN).mb(14.0);
        return Read { over_the_scene: over, below_it: Some(words), right_and_foot: [across, foot_of_the_number] };
    }
    let beside_the_sun = |left: f32| look.width / 2.0 + (left - 180.0) * zoom + INTO_THE_FIRST_RING - MARGIN;
    let width = left_of_the_sun.map_or(WIDTH_BESIDE_THE_MOON, beside_the_sun).min(WIDTH_BESIDE_THE_MOON);
    let lines: f32 = words.iter().map(|words| (look.news.width(words, SKY) / width).ceil()).sum();
    let foot = foot_of_the_number + lines * look.news.height(SKY);
    let over = over.child(tell(width, ink).ml(MARGIN + 2.0).mt(4.0));
    Read { over_the_scene: over, below_it: None, right_and_foot: [across.max(MARGIN + width), foot] }
}

fn barry(look: &Look, head: &str, tail: &str) -> El {
    let ink = look.colours.on_the_front.ink;
    let tail = (!tail.is_empty()).then(|| look.news.tell_in_even_lines(look.inner(), tail, BODY, ink));
    col().w_full().px(MARGIN).gap(6.0).child(look.news.tell_within(look.inner(), head, HEADLINE, ink)).children(tail)
}

fn in_a_row_if_they_fit(look: &Look, facts: &[String]) -> El {
    const LEAST_BETWEEN: f32 = 12.0;
    let ink = look.colours.on_the_front.quiet;
    let wide: f32 = facts.iter().map(|fact| look.label.width(fact, NAME) + LEAST_BETWEEN).sum();
    let place = if wide - LEAST_BETWEEN <= look.inner() {
        row().justify_between().children(facts.iter().map(|fact| look.label.say(fact, NAME, ink)))
    } else {
        col().gap(2.0).children(facts.iter().map(|fact| look.label.tell(fact, NAME, ink)))
    };
    place.w_full().px(MARGIN)
}

fn title(look: &Look, words: &str, size: Size) -> El {
    el().w_full().px(MARGIN).child(look.tell(words, size))
}

fn height_of_the_bar(cx: &Cx<State>) -> f32 {
    BAR + cx.safe_area()[2]
}

fn zoom_that_leaves_room_for_barry(cx: &Cx<State>) -> f32 {
    const ROOM_FOR_BARRY: f32 = 136.0;
    const SMALLEST: f32 = 0.72;
    ((cx.window_size().1 - height_of_the_bar(cx) - ROOM_FOR_BARRY) / FOOT_OF_THE_SCENE)
        .clamp(SMALLEST, 1.0)
        .max(zoom_that_fills_the_width(cx))
}

fn zoom_of_a_day(cx: &Cx<State>) -> f32 {
    const USUAL: f32 = 0.6;
    zoom_that_fills_the_width(cx).max(USUAL)
}

fn zoom_that_fills_the_width(cx: &Cx<State>) -> f32 {
    const NOT_SEEN_AT_THE_ENDS: f32 = 60.0;
    cx.window_size().0 / (2.0 * HALF_OF_THE_OUTLINE - NOT_SEEN_AT_THE_ENDS)
}

pub fn home(s: &State, cx: &Cx<State>, home: &Home, is_covered: bool) -> El {
    let scenery = &s.shadow_box.home;
    let sight = match home {
        Home::Weather(report) => Sight::of_report(report),
        Home::WaitingForAForecast(_) | Home::AdBreak(_) => Sight::sample(Scene::Night),
    };
    let shown = scenery.show(s, sight);
    let look = Look::new(shown.colours, cx);
    let zoom = zoom_that_leaves_room_for_barry(cx);
    let nothing = [0.0, 0.0];
    let (key, words, over_the_scene, on_the_front) = match home {
        Home::Weather(report) => {
            let (units, now) = (report.units, &report.now);
            let temperature = units.temp(now.temp);
            let words = [
                format!("{} in {}", now.sky.name(), report.place.name),
                format!("Feels like {}", units.temp(now.feels)),
            ];
            let top = cx.safe_area()[0] + 12.0;
            let left_of_the_sun = shown.scene.left_of_the_sun();
            let place = Reading { temperature: &temperature, words: &words, top, zoom, left_of_the_sun };
            let read = reading(&look, place);
            let over = read.over_the_scene.h_full().claims_drag_axis(true).on_drag(State::swipe_to_another_city);
            (
                "forecast",
                read.right_and_foot,
                over,
                col().w_full().children(read.below_it).child(forecast(s, cx, &look, report, is_covered)),
            )
        }
        Home::WaitingForAForecast(error) => {
            let script = &s.desk.script;
            ("forecast", nothing, el(), quiet_night(s, cx, &look, [&script.head.join(" "), &script.tail], *error))
        }
        Home::AdBreak(ad) => {
            ("break", nothing, el(), quiet_night(s, cx, &look, [&ad.said.head.join(" "), &ad.said.tail], None))
        }
    };
    page(
        cx,
        &look,
        Page {
            key,
            scenery,
            find: |s| &mut s.shadow_box.home,
            shown: &shown,
            zoom,
            is_covered,
            words,
            over_the_scene,
            on_the_front: on_the_front.pb(height_of_the_bar(cx) + 24.0),
        },
    )
}

fn quiet_night(s: &State, cx: &Cx<State>, look: &Look, [head, tail]: [&str; 2], error: Option<&Error>) -> El {
    let help = error.map(|error| {
        col()
            .w_full()
            .px(MARGIN)
            .pt(16.0)
            .gap(18.0)
            .child(look.news.tell(problem(error, s.settings.source), BODY, look.colours.on_the_front.ink))
            .child(button_that_may_help(&s.theme(cx), error))
    });
    col().w_full().child(barry(look, head, tail).label(format!("{head} {tail}"))).children(help)
}

fn forecast(s: &State, cx: &Cx<State>, look: &Look, report: &Report, is_covered: bool) -> El {
    let (units, now, colours) = (report.units, &report.now, look.colours);
    let headline = match report.headline() {
        Headline::Warning { title, remark } => {
            let ink = colours.on_a_warning.ink;
            let sign = severe_sign_that_opens_the_warnings(col(), title, remark)
                .w_full()
                .px(16.0)
                .py(14.0)
                .gap(6.0)
                .radius(2.0)
                .fill(colours.warning.into())
                .shadow(8.0, 16.0, colours.shadow(0.4))
                .child(look.news.tell_within(look.inner() - 32.0, title, TITLE_OF_THE_WEEK, ink))
                .child(look.news.tell(remark, BODY, ink));
            el().w_full().px(MARGIN).child(sign)
        }
        Headline::Barry { rows, remark } => barry(look, &rows.join(" "), remark).label(read_aloud(rows, remark)),
    };
    let facts = [
        format!("High {}", units.temp(report.high)),
        format!("Low {}", units.temp(report.low)),
        report.wind(now.wind, now.wind_from),
    ];
    let advisory = report.advisory().map(|alert| {
        let ink = colours.on_the_card.ink;
        let sign = sign_that_opens_the_warnings(row(), alert.title.clone())
            .w_full()
            .min_h(LEAST_FOR_A_FINGER)
            .px(14.0)
            .py(10.0)
            .gap(10.0)
            .items_center()
            .radius(2.0)
            .fill(colours.card.into())
            .shadow(6.0, 12.0, colours.shadow(0.3))
            .child(Icon::Warning.draw(22.0, ink))
            .child(look.news.say(&alert.title, BODY, ink).wrap().grow(1.0).shrink())
            .child(Icon::Right.draw(16.0, ink));
        el().w_full().px(MARGIN).pt(20.0).child(sign)
    });
    let soon = report.soon.as_ref().map(|soon| el().w_full().pt(BELOW_A_PART).child(rain_soon(look, soon)));
    let trouble = s
        .error()
        .map(|error| el().w_full().px(MARGIN).pt(16.0).child(look.note(problem(error, report.forecast.source))));
    let (button, words_of_the_button) = button_that_updates_and_its_words(s, report);
    let button = button.min_h(LEAST_FOR_A_FINGER).mt(12.0).px(MARGIN).items_center();
    let after_the_hours = col()
        .w_full()
        .child(title(look, "The week", TITLE_OF_THE_WEEK).pt(14.0))
        .children(report.about_week().map(|words| title(look, words, BODY).pt(2.0)))
        .child(el().h(8.0))
        .child(week(look, report))
        .child(details(look, title(look, "Right now", TITLE_OF_THE_WEEK).pt(BELOW_A_PART).pb(10.0), &report.details()))
        .children(trouble)
        .child(button.child(look.note(words_of_the_button)));
    let hours = Hours {
        hours: &report.ahead,
        after_the_hours,
        screen: Screen {
            key: "forecast",
            visible_from_top_to_bottom: [cx.safe_area()[0] + 4.0, cx.window_size().1 - height_of_the_bar(cx) - 4.0],
            is_covered,
        },
    };
    col()
        .w_full()
        .child(headline)
        .child(in_a_row_if_they_fit(look, &facts).pt(12.0))
        .child(always_in_its_place(advisory))
        .child(always_in_its_place(soon))
        .child(title(look, report.about_hours().unwrap_or("Next 24 hours"), TITLE).pt(BELOW_A_PART + 8.0))
        .child(hours::view(s, *look, report, hours, &s.shadow_box.home.hole))
}

pub fn line(s: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let scenery = Scenery::default();
    let shown = scenery.show(s, Sight::sample(scene));
    let look = Look::new(shown.colours, cx);
    let words = barry(&look, &spoken.head.join(" "), &spoken.tail).label(read_aloud(&spoken.head, &spoken.tail));
    page(
        cx,
        &look,
        Page {
            key: "line",
            scenery: &scenery,
            find: |s| &mut s.shadow_box.day,
            shown: &shown,
            zoom: zoom_that_leaves_room_for_barry(cx),
            is_covered: true,
            words: [0.0, 0.0],
            over_the_scene: el(),
            on_the_front: words,
        },
    )
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    const HEADER: f32 = 52.0;
    let scenery = &s.shadow_box.day;
    let zoom = zoom_of_a_day(cx);
    let (day, units) = (&report.days[index], report.units);
    let shown = scenery.show(s, Sight::of_day(report, day));
    let look = Look::new(shown.colours, cx);
    let [top, _, bottom, _] = cx.safe_area();
    let in_the_header = look.for_a_bar();
    let height_of_the_tabs = bottom + days(&in_the_header).tall();
    let words = [day.sky.name().to_owned(), format!("Low {}", units.temp(day.low))];
    let temperature = units.temp(day.high);
    let place = Reading {
        temperature: &temperature,
        words: &words,
        top: top + HEADER + 14.0,
        zoom,
        left_of_the_sun: shown.scene.left_of_the_sun(),
    };
    let read = reading(&look, place);
    let date = format!("{}, {}", report.date_of(index), report.away(index));
    let facts = [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)];
    let facts = facts.map(|fact| look.news.tell(fact, BODY, look.colours.on_the_front.ink));
    let title_of_the_day = title(&look, "The day", TITLE_OF_THE_WEEK).pt(14.0).pb(10.0);
    let after_the_hours = details(&look, title_of_the_day, &report.details_of(day));
    let hours = Hours {
        hours: report.forecast.hours_of(day),
        after_the_hours,
        screen: Screen {
            key: "day",
            visible_from_top_to_bottom: [top + HEADER, cx.window_size().1 - height_of_the_tabs - 4.0],
            is_covered: false,
        },
    };
    let on_the_front = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pt(6.0)
        .pb(height_of_the_tabs + 24.0)
        .children(read.below_it)
        .child(title(&look, &date, TITLE))
        .child(col().w_full().px(MARGIN).pt(6.0).children(facts))
        .child(title(&look, "Hour by hour", TITLE).pt(BELOW_A_PART))
        .child(hours::view(s, look, report, hours, &scenery.hole));
    let paper = paper_at_the_foot(&in_the_header, &shown, zoom, height_of_the_tabs);
    let content = page(
        cx,
        &look,
        Page {
            key: "day",
            scenery,
            find: |s| &mut s.shadow_box.day,
            shown: &shown,
            zoom,
            is_covered: false,
            words: read.right_and_foot,
            over_the_scene: read.over_the_scene,
            on_the_front,
        },
    );
    el().key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(content)
        .child(header_of_a_day(&in_the_header, report.day_name(index), top))
        .child(days_to_step_between(&in_the_header, paper, report, index, bottom))
}

fn header_of_a_day(look: &Look, name: &str, top: f32) -> El {
    let ink = look.colours.on_the_card.ink;
    let back = button_that_leaves_the_day(el().size(LEAST_FOR_A_FINGER, LEAST_FOR_A_FINGER))
        .press_scale(0.94)
        .child(Icon::Back.draw(24.0, ink));
    let words = look.news.say(name, TITLE, ink).truncate();
    row()
        .key("title")
        .pin(Some(10.0), Some(top + 2.0), None, None)
        .h(LEAST_FOR_A_FINGER)
        .pr(18.0)
        .items_center()
        .radius(2.0)
        .fill(look.colours.card.into())
        .shadow(6.0, 12.0, look.colours.shadow(0.35))
        .child(back)
        .child(words)
}

fn days(look: &Look) -> Days {
    let colours = look.colours;
    Days {
        width: look.width,
        name: (look.label, NAME),
        date: (look.news, BODY),
        ink: colours.on_the_front.ink,
        ink_when_shown: colours.on_the_card.ink,
        dressed: Box::new(move |tab, is_shown| {
            let tab = tab.radius(2.0);
            if is_shown { tab.fill(colours.card.into()).shadow(4.0, 8.0, colours.shadow(0.35)) } else { tab }
        }),
    }
}

fn paper_at_the_foot(look: &Look, shown: &Shown, zoom: f32, tall: f32) -> El {
    look.front(shown, zoom).pin(Some(0.0), None, Some(0.0), Some(0.0)).h(tall).shadow(
        -3.0,
        14.0,
        look.colours.shadow(0.28),
    )
}

fn days_to_step_between(look: &Look, paper: El, report: &Report, picked: usize, bottom: f32) -> El {
    let days = days(look);
    el().pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(days.tall() + bottom)
        .key("tabs")
        .child(paper)
        .child(days.view(report, picked))
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let shown = s.shadow_box.home.show(s, Sight::on_screen(s));
    let look = Look::new(shown.colours, cx).for_a_bar();
    let ink = look.colours.on_the_front.ink;
    let letters = (look.news, TITLE.weighing(400.0));
    let bar = SettingsCityAndMap { city: name_of_the_city(s), letters, ink, wide_at_the_sides: 68.0 };
    let tall = height_of_the_bar(cx);
    el().pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(tall)
        .child(paper_at_the_foot(&look, &shown, zoom_that_leaves_room_for_barry(cx), tall))
        .child(bar.view().pb(cx.safe_area()[2]).h(tall))
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, hours: &[Hour]) -> El {
    let look = Look::new(s.shadow_box.home.show(s, Sight::of_report(report)).colours, cx);
    let hours = Hours { hours, after_the_hours: el(), screen: Screen::OF_AN_EXAMPLE };
    let hours = hours::view(s, look, report, hours, &s.shadow_box.day.hole);
    el().w_full().fill(look.colours.front.into()).child(hours)
}

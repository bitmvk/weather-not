//! The page of one day of the week. It has its own sky, that day's at noon, and no Barry: a
//! calendar across the top and the day's name in print say that this is not now.

use super::app::State;
use super::forecast::{SIDE, daylight, grid, humidity, peak_uv, sky_icon};
use super::palette::{Rgb, WHITE, rgb};
use super::parts::{Icon, Press, icon_button, print};
use super::sheet::{self, LIP, Sheet};
use super::sky::Look;
use super::strip;
use crate::barry::Scene;
use crate::place::{Place, Zone};
use crate::units::compass;
use crate::weather::{Day, Forecast, HOUR, Hour, sun};
use rune::{Curve, Cx, Easing, Edge, El, Transition, col, el, row};

/// Height of the calendar.
const CALENDAR: f32 = 68.0;

pub fn view(s: &State, cx: &Cx<State>, start: i64) -> El {
    let page = el()
        .key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::move_edge(Edge::Trailing).fade_last(0.01));
    let Some((place, forecast)) = s.place().zip(s.forecast()) else { return page };
    let zone = place.zone();
    let days = forecast.days(&zone, s.now);
    // Midnight may have passed since the page was opened.
    let Some(index) = days.iter().position(|day| day.start == start).or((!days.is_empty()).then_some(0)) else {
        return page;
    };
    let day = &days[index];
    let look = look(place, forecast, day);

    let [top, _, bottom, _] = cx.safe_area();
    let (width, height) = cx.window_size();
    let tall = top + CALENDAR;
    let mut sheet =
        Sheet { key: "day", width, start: 0.0, room: [6.0, height - tall - bottom.max(6.0) - 6.0], covered: false };
    let hero;
    (hero, sheet.start) = self::hero(s, place, &zone, day, index, &look, width);
    let hours = strip::view(s, place, forecast, &zone, Some(day.hours.clone()), look.mood, sheet);
    let rest =
        col().w_full().fill(look.mood.foot().into()).pb(bottom + 32.0).child(cards(s, place, forecast, &zone, day));
    let content = col()
        .key(format!("day{start}"))
        .w_full()
        // Another day is there at once and the old one fades off it. Were both see-through, the
        // sky would shine through the hours.
        .transition(Transition::opacity())
        .transition_motion(Curve::tween(0.01, Easing::EASE_OUT), Curve::tween(0.2, Easing::EASE_OUT))
        .child(hero)
        .child(hours.view)
        .child(rest)
        .child(hours.bubble);
    let moving = !cx.is_reduced_motion();
    let below = sheet::view(s, sheet, &look, moving, hours.picked, content);
    page.child(
        col()
            .w_full()
            .h_full()
            .child(calendar(&zone, &days, index, look.mood.foot(), top))
            .child(el().w_full().grow(1.0).min_h(0.0).child(below)),
    )
}

/// The sky over the day's noon, with the day's main weather in it.
pub fn look(place: &Place, forecast: &Forecast, day: &Day) -> Look {
    let hours = &forecast.hours[day.hours.clone()];
    let noon = day.start + 12 * HOUR;
    let nearest = hours.iter().min_by_key(|h| (h.time - noon).abs()).expect("a day has hours");
    let water = if day.sky.is_wet() { hours.iter().map(|h| h.water).fold(0.0, f32::max) } else { 0.0 };
    let hour =
        Hour { sky: day.sky, temp: day.high, water, wind: day.wind, wind_from: day.wind_from, ..nearest.clone() };
    let scene = Scene::read(&hour, std::slice::from_ref(&hour), false);
    Look::of(&hour, scene, sun::height(place.lat, place.lon, noon))
}

/// The way back, and the days to step between.
fn calendar(zone: &Zone, days: &[Day], shown: usize, foot: Rgb, top: f32) -> El {
    let days = days.iter().enumerate().map(|(i, day)| {
        let (start, noon) = (day.start, day.start + 12 * HOUR);
        let (fill, ink) = if i == shown { (WHITE.alpha(1.0), foot) } else { (WHITE.alpha(0.0), WHITE) };
        let date = zone.date(noon);
        let number = date.split(' ').next().unwrap_or_default().to_owned();
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .h(52.0)
            .center()
            .radius(16.0)
            .fill(fill)
            .role("tab")
            .checked(i == shown)
            .label(format!("{}, {date}", zone.weekday(noon)))
            .press_scale(0.94)
            .pick(move |s, _| s.open_day(start))
            .child(print(&zone.weekday(noon)[..3], 12.5, 500.0, ink.alpha(0.8)))
            .child(print(number, 17.0, 700.0, ink))
    });
    row()
        .w_full()
        .h(top + CALENDAR)
        .pt(top)
        .pr(10.0)
        .items_center()
        .fill(foot.mix(rgb(0), 0.22).into())
        .child(icon_button(Icon::Back, "Back to now", |s, _| {
            // Whatever is open on the page goes with it.
            s.hour = None;
            s.back();
        }))
        .children(days)
}

/// The day's name and the main numbers on its sky, and how tall that is.
fn hero(s: &State, place: &Place, zone: &Zone, day: &Day, index: usize, look: &Look, width: f32) -> (El, f32) {
    const HEIGHT: f32 = 262.0 + LIP;
    let units = s.units();
    let ink = look.ink();
    let noon = day.start + 12 * HOUR;
    let away = match index {
        0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        days => format!("in {days} days"),
    };
    let mut name = super::parts::style(super::parts::family::PRINT, 50.0, 800.0);
    (name.tracking, name.line_height) = (-1.2, 54.0);
    let title = col().child(rune::text(zone.weekday(noon)).font(name).color(ink.into())).child(print(
        format!("{}, {away}", zone.date(noon)),
        17.0,
        500.0,
        ink,
    ));

    let fact = |words: String| print(words, 15.0, 400.0, ink);
    let chance = day.chance.map_or(String::new(), |c| format!(", {:.0}% chance", c * 100.0));
    let fall = if day.snow >= 1.0 {
        format!("Snow, {}{chance}", units.snow(day.snow))
    } else if day.is_wet() {
        format!("Rain, {}{chance}", units.rain(day.water))
    } else {
        "Dry".to_owned()
    };
    let sun = match sun::day(place.lat, place.lon, day.start) {
        sun::Sun::Rises { rise, set } => {
            format!("Sun from {} to {}", units.clock(zone.hour(rise)), units.clock(zone.hour(set)))
        }
        sun::Sun::Up => "The sun never sets".to_owned(),
        sun::Sun::Down => "The sun never rises".to_owned(),
    };
    let facts = col()
        .child(fact(fall))
        .child(fact(format!("{} {} {} wind", units.wind(day.wind), units.wind_unit(), compass(day.wind_from))))
        .child(fact(sun));
    let mut temp = super::parts::style(super::parts::family::PRINT, 46.0, 600.0);
    (temp.tracking, temp.line_height) = (-1.6, 50.0);
    let big = |celsius: f32, alpha: f32| {
        // A hyphen here: the minus sign leaves a hole at this size.
        rune::text(units.temp(celsius).replace('−', "-")).font(temp).color(ink.alpha(alpha))
    };
    let range = row().gap(12.0).child(big(day.high, 1.0)).child(big(day.low, 0.62));
    let view = el()
        .size(width, HEIGHT)
        .child(title.absolute(SIDE - 1.0, 22.0))
        .child(
            el().absolute(width - SIDE - 64.0, 116.0)
                .size(64.0, 64.0)
                .radius(20.0)
                .center()
                .fill(look.mood.foot().alpha(0.55))
                .child(sky_icon(day.sky, false, 44.0, WHITE)),
        )
        .child(range.absolute(SIDE - 1.0, 118.0))
        .child(facts.absolute(SIDE, 176.0));
    (view, HEIGHT)
}

/// Six details about the day; the first six that the source knows.
fn cards(s: &State, place: &Place, forecast: &Forecast, zone: &Zone, day: &Day) -> El {
    let units = s.units();
    let hours = &forecast.hours[day.hours.clone()];
    let mean = |values: Vec<f32>| (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32);
    let known = |value: fn(&Hour) -> Option<f32>| hours.iter().filter_map(value).collect::<Vec<_>>();
    let gust = known(|h| h.gust).into_iter().reduce(f32::max);
    let cards = [
        mean(known(|h| Some(h.humidity))).map(humidity),
        peak_uv(hours),
        gust.map(|g| (units.wind(g), "Top gust", units.wind_unit().into())),
        Some(daylight(place, zone, day.start)),
        mean(known(|h| h.cloud)).map(|c| (format!("{:.0}%", c * 100.0), "Cloud cover", String::new())),
        mean(known(|h| h.margin)).map(|m| (units.margin(m), "Likely range", String::new())),
        mean(known(|h| h.pressure)).map(|p| (format!("{p:.0} hPa"), "Pressure", String::new())),
        mean(known(|h| h.dew)).map(|d| (units.temp(d), "Dew point", String::new())),
        Some((units.wind(day.wind), "Strongest wind", units.wind_unit().into())),
        Some((units.rain(day.water), "Rain and snow", String::new())),
    ];
    grid(&cards.into_iter().flatten().take(6).collect::<Vec<_>>())
}

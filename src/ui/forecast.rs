//! The page under everything: the headline, the next hours, the week and the details.

use super::ad;
use super::app::{Page, State};
use super::bar;
use super::hand::Hand;
use super::hand::PRINT;
use super::palette::{Rgb, WHITE, heat, rgb};
use super::parts::{Icon, Press, button, print};
use super::sheet::{self, LIP, Sheet};
use super::sky::{self, Look};
use super::strip;
use crate::barry::{Level, Scene, lines};
use crate::net::Error;
use crate::place::{Place, Zone};
use crate::units::compass;
use crate::weather::{Day, Forecast, HOUR, Hour, Sky, Source, sun};
use rune::{Cx, El, LineCap, Shape, Transition, canvas, col, el, row};
use std::f32::consts::PI;

/// Space on both sides of the page.
pub const SIDE: f32 = 24.0;
/// Room the bottom bar needs at the end of the page.
const BAR_ROOM: f32 = 96.0;

/// `covered` is whether another page is on top.
pub fn view(s: &State, cx: &Cx<State>, covered: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let (width, height) = cx.window_size();
    let moving = !cx.is_reduced_motion();
    let mut sheet =
        Sheet { key: "forecast", width, start: 900.0, room: [top + 6.0, height - bar::reach(bottom) - 6.0], covered };

    if let Some(ad) = &s.ad {
        // Its own key, so that it starts at the top, and so does the forecast after it.
        (sheet.key, sheet.start) = ("break", height);
        let look = Look::sample(Scene::Night);
        let content = ad::view(s, ad, &look, [width, height], [top, bottom]);
        return sheet::view(s, sheet, &look, moving, None, content);
    }

    let shown = s.place().zip(s.forecast()).and_then(|(place, f)| Some((place, f, s.conditions(place)?)));
    let Some((place, forecast, (now, look))) = shown else {
        let look = Look::sample(Scene::Night);
        return sheet::view(s, sheet, &look, moving, None, waiting(s, &look, width, top));
    };
    let zone = place.zone();
    let days = forecast.days(&zone, s.now);
    let hero;
    (hero, sheet.start) = self::hero(s, forecast, &now, &look, [width, top], moving && !covered && !s.sky_hidden);
    let hours = strip::view(s, place, forecast, &zone, None, look.mood, sheet);
    let foot = look.mood.foot();
    let rest = col()
        .w_full()
        .fill(foot.into())
        .pb(bottom + BAR_ROOM)
        .child(week(s, &zone, &days, width))
        .child(cards(s, place, forecast, &zone, &now))
        .child(footer(s, forecast, &zone));
    let content = col().w_full().child(hero).child(hours.view).child(rest).child(hours.bubble);
    // Keeps the words that scroll by out of the phone's own clock and icons.
    let shade = (s.sky_hidden && top > 0.0).then(|| {
        el().key("shade")
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(top + 10.0)
            .linear_gradient(PI, [(0.0, foot.alpha(0.96)), (0.6, foot.alpha(0.9)), (1.0, foot.alpha(0.0))])
            .transition(Transition::opacity())
    });
    sheet::view(s, sheet, &look, moving, hours.picked, content).children(shade)
}

/// Barry's words on a moving sky. Also used by the line preview.
pub fn headline(s: &State, head: &[String], tail: &str, look: &Look, size: [f32; 2]) -> El {
    written_by(s.hand(), s.desk.writing, head, tail, look, size)
}

/// A headline in a given hand. It is written afresh whenever `writing` changes.
pub fn written_by(hand: &Hand, writing: u64, head: &[String], tail: &str, look: &Look, [width, top]: [f32; 2]) -> El {
    let ink = look.ink().into();
    let words = hand.headline(head, look.slip(), [width, 372.0], ink, writing);
    let tail = hand.remark(tail, [width - SIDE - 22.0, 104.0], 1.0, ink);
    el().size(width, 500.0 + top)
        .child(words.absolute(0.0, top + 8.0))
        .child(tail.key(format!("tail{writing}")).enter_delay(0.9).absolute(SIDE, top + 388.0))
}

/// Shown until the first forecast arrives, or when it cannot.
fn waiting(s: &State, look: &Look, width: f32, top: f32) -> El {
    let mut page = el()
        .size(width, 900.0)
        .child(headline(s, &s.desk.script.head, &s.desk.script.tail, look, [width, top]).absolute(0.0, 0.0));
    if let Some(error) = &s.error {
        let mut help = col().w(width - 2.0 * SIDE).gap(12.0).child(problem(error, s.settings.source));
        if *error == Error::NotCovered {
            help = help.child(button("Use Open-Meteo instead", true, |s, _| s.set_source(Source::OpenMeteo)));
        } else {
            help = help.child(button("Try again", true, |s, _| s.refresh(true)));
        }
        page = page.child(help.absolute(SIDE, top + 510.0));
    }
    page
}

/// What went wrong, in plain words.
fn problem(error: &Error, source: Source) -> El {
    let words = match error {
        Error::Offline(_) => "The forecast could not be reached.".to_owned(),
        Error::NotCovered => format!("{} has no forecast for this place.", source.name()),
        Error::Bad(why) => format!("{} is having trouble. {why}.", source.name()),
    };
    print(words, 15.0, 400.0, WHITE).wrap().w_full()
}

/// What stands on the sky, and its height, which ends where the hours begin.
fn hero(s: &State, forecast: &Forecast, now: &Hour, look: &Look, [width, top]: [f32; 2], moving: bool) -> (El, f32) {
    let units = s.units();
    let ink: Rgb = look.ink();
    let serious = forecast.alerts.iter().find(|a| a.severe);
    let words = match serious {
        // Print, not handwriting: this one matters.
        Some(alert) => {
            let head = in_rows(&alert.title);
            let head = PRINT.headline(&head, "", [width, 372.0], ink.into(), 0);
            let tail = PRINT.remark(lines::SERIOUS, [width - SIDE - 22.0, 104.0], 1.0, ink.into());
            el().size(width, 500.0 + top)
                .child(head.absolute(0.0, top + 8.0))
                .child(tail.absolute(SIDE, top + 388.0))
                .label(format!("{}. {}", alert.title, lines::SERIOUS))
                .tap(|s, _| s.open(Page::Alerts))
        }
        None => headline(s, &s.desk.script.head, &s.desk.script.tail, look, [width, top]).label(format!(
            "{} {}",
            s.desk.script.head.join(" "),
            s.desk.script.tail
        )),
    };

    let hours = &forecast.hours[forecast.next_day(s.now)];
    let high = hours.iter().map(|h| h.temp).fold(now.temp, f32::max);
    let low = hours.iter().map(|h| h.temp).fold(now.temp, f32::min);
    let fact = |words: String| print(words, 15.0, 400.0, ink);
    let facts = col()
        .child(fact(format!("Feels like {}", units.temp(now.feels))))
        .child(fact(format!("High {}, low {}", units.temp(high), units.temp(low))))
        .child(fact(format!("{} {} {} wind", units.wind(now.wind), units.wind_unit(), compass(now.wind_from))));
    let mut temp = super::parts::style(super::parts::family::PRINT, 72.0, 600.0);
    (temp.tracking, temp.line_height) = (-3.6, 72.0);
    let reading = row()
        .items_center()
        .gap(16.0)
        // A hyphen here: the minus sign leaves a hole at this size.
        .child(rune::text(units.temp(now.temp).replace('−', "-")).font(temp).color(ink.into()))
        .child(facts);

    let mut height = 612.0 + top;
    let mut page = el().w(width);
    let mut extras = Vec::new();
    if let Some((sentence, rates)) = next_hours(forecast, now, s.now) {
        extras.push(print(sentence, 15.0, 600.0, ink).absolute(SIDE, top + 600.0));
        extras.push(sky::water(&rates, [width, 62.0 + LIP], moving).absolute(0.0, top + 626.0));
        height += 76.0;
    }
    if let (None, Some(alert)) = (serious, forecast.alerts.first()) {
        let pill = row()
            .h(44.0)
            .px(14.0)
            .gap(6.0)
            .items_center()
            .radius(22.0)
            .fill(ink.alpha(0.14))
            .role("button")
            .tap(|s, _| s.open(Page::Alerts))
            .child(print(&alert.title, 15.0, 700.0, ink))
            .child(Icon::Right.draw(15.0, ink));
        extras.push(pill.absolute(SIDE - 4.0, height - 14.0));
        height += 46.0;
    }
    height += LIP;
    page = page.h(height).child(words.absolute(0.0, 0.0));
    (page.child(reading.absolute(SIDE - 3.0, top + 508.0)).children(extras), height)
}

/// Breaks a warning's name into at most two rows.
pub fn in_rows(title: &str) -> Vec<String> {
    let words: Vec<&str> = title.split_whitespace().collect();
    let per_row = words.len().div_ceil(2).max(1);
    words.chunks(per_row).map(|row| row.join(" ")).collect()
}

/// A sentence about rain in the next two hours, and the rates to draw, in mm per hour. Nothing
/// when it stays dry or the source has no such detail.
pub fn next_hours(forecast: &Forecast, now: &Hour, time: i64) -> Option<(String, Vec<f32>)> {
    let (start, quarters) = forecast.soon.as_ref()?;
    let passed = usize::try_from((time - start) / 900).ok()?;
    let rates: Vec<f32> = quarters.get(passed..)?.iter().map(|q| q * 4.0).collect();
    if rates.len() < 4 || rates.iter().all(|&r| r < 0.3) {
        return None;
    }
    let what = if matches!(now.sky, Sky::Snow) || now.temp <= 0.0 { "Snow" } else { "Rain" };
    let minutes = |quarter: usize| quarter * 15;
    let wet = |r: &f32| *r >= 0.3;
    let sentence = if !wet(&rates[0]) {
        let begins = rates.iter().position(wet)?;
        format!("{what} in about {} minutes", minutes(begins))
    } else if let Some(ends) = rates.iter().position(|r| !wet(r)) {
        format!("{what} stops in about {} minutes", minutes(ends))
    } else {
        let (first, peak) = (rates[0], rates.iter().copied().fold(0.0, f32::max));
        let last = rates[rates.len() - 1];
        if peak > first * 1.6 && peak - first > 0.8 {
            format!("{what} getting heavier")
        } else if last < first * 0.6 {
            format!("{what} easing slowly")
        } else {
            format!("{what} for the next two hours")
        }
    };
    Some((sentence, rates))
}

fn week(s: &State, zone: &Zone, days: &[Day], width: f32) -> El {
    let units = s.units();
    let lowest = days.iter().map(|d| d.low).fold(f32::MAX, f32::min);
    let highest = days.iter().map(|d| d.high).fold(f32::MIN, f32::max);
    let span = (highest - lowest).max(1.0);
    let room = width - 2.0 * SIDE;
    let title = if s.is_serious() {
        print("The week", 19.0, 600.0, WHITE)
    } else {
        s.hand().remark(&s.desk.script.week, [room, 90.0], 1.0, WHITE.into())
    };
    // What is left for the bar once every other column has its place.
    let bar = (room - 46.0 - 22.0 - 42.0 - 38.0 - 38.0 - 50.0).max(24.0);
    let rows = days.iter().enumerate().map(|(i, day)| {
        let name = if i == 0 { "Today" } else { &zone.weekday(day.start + 12 * HOUR)[..3] };
        let chance = day.chance.filter(|&c| c >= 0.05).map(|c| format!("{:.0}%", c * 100.0));
        let wet = match chance {
            Some(chance) => chance,
            None if day.chance.is_none() && day.water >= 0.5 => {
                if units == crate::units::Units::American {
                    format!("{:.1}\"", day.water / 25.4)
                } else {
                    format!("{:.0} mm", day.water)
                }
            }
            None => String::new(),
        };
        let start = day.start;
        let at = |t: f32| (t - lowest) / span * bar;
        // Coloured like the line of the hours, end to end.
        let heats = [0.0, 0.25, 0.5, 0.75, 1.0].map(|k| (k, heat(day.low + (day.high - day.low) * k).into()));
        let range = el().size(bar, 8.0).radius(4.0).fill(WHITE.alpha(0.14)).child(
            el().absolute(at(day.low), 0.0)
                .size((at(day.high) - at(day.low)).max(8.0), 8.0)
                .radius(4.0)
                .linear_gradient(PI / 2.0, heats),
        );
        let cell = |w: f32, child: El| row().w(w).items_center().child(child);
        let right = |w: f32, child: El| row().w(w).items_center().justify_end().child(child);
        row()
            .w(width - 28.0)
            .h(36.0)
            .px(10.0)
            .items_center()
            .radius(12.0)
            .press_scale(0.98)
            .role("button")
            .label(format!(
                "{}, {} to {}",
                zone.weekday(day.start + 12 * HOUR),
                units.temp(day.low),
                units.temp(day.high)
            ))
            .tap(move |s, _| s.open_day(start))
            .child(cell(46.0, print(name, 14.0, 700.0, WHITE)))
            .child(cell(22.0, sky_icon(day.sky, false, 20.0, WHITE)))
            .child(right(42.0, print(wet, 13.0, 400.0, rgb(0xBFE2FF)).pr(4.0)))
            .child(right(38.0, print(units.temp(day.low), 14.0, 400.0, WHITE.alpha(0.8)).pr(8.0)))
            .child(range)
            .child(right(38.0, print(units.temp(day.high), 14.0, 700.0, WHITE)))
            .child(right(
                50.0,
                row().gap(4.0).items_center().child(wind_arrow(day.wind_from, WHITE)).child(print(
                    units.wind(day.wind),
                    14.0,
                    400.0,
                    WHITE,
                )),
            ))
    });
    col().w_full().pt(6.0).child(el().px(SIDE).pb(10.0).child(title)).child(col().px(14.0).children(rows))
}

/// Points where the wind is going.
pub fn wind_arrow(from: f32, color: Rgb) -> El {
    let (sin, cos) = (from + 180.0).to_radians().sin_cos();
    let turn = |[x, y]: [f32; 2]| [6.5 + x * cos - y * sin, 6.5 + x * sin + y * cos];
    let points = [[0.0, -6.0], [4.0, 5.0], [0.0, 2.5], [-4.0, 5.0]].map(turn).to_vec();
    canvas(Shape::new().fill(points, color.into())).size(13.0, 13.0)
}

/// A small picture of the weather, on a 20 by 20 grid, with clouds in `ink`. A clear sky has a moon in
/// it when `dark`.
pub fn sky_icon(sky: Sky, dark: bool, size: f32, ink: Rgb) -> El {
    const CLOUD: &str = "M5 11A3.6 3.6 0 0 1 5.3 4A4.6 4.6 0 0 1 14.1 5A3.1 3.1 0 0 1 14 11Z";
    const LOW_CLOUD: &str = "M4.5 16A3.3 3.3 0 0 1 4.8 9.6A4.2 4.2 0 0 1 12.8 10.5A2.8 2.8 0 0 1 12.8 16Z";
    // Rain that shows on what the ink is for.
    let blue = if ink == WHITE { rgb(0xBFE2FF) } else { rgb(0x3B7FC0) };
    let (white, blue, gold) = (ink.into(), blue.into(), rgb(0xFFD27A).into());
    let dot = |shape: Shape, x: f32, y: f32| shape.line([x, y], [x, y + 0.01], 2.6, LineCap::Round, white);
    let shape = Shape::new();
    let shape = match sky {
        Sky::Clear if dark => {
            shape.fill_svg("M12.500 2.500A7.600 7.600 0 1 0 17.500 13A6.400 6.400 0 0 1 12.500 2.500Z", gold)
        }
        Sky::Partly if dark => {
            shape.fill_svg("M13 2A5 5 0 1 0 18.300 9.500A4.300 4.300 0 0 1 13 2Z", gold).fill_svg(LOW_CLOUD, white)
        }
        Sky::Clear => shape.line([10.0, 10.0], [10.0, 10.01], 9.2, LineCap::Round, gold).stroke_svg(
            "M10 1.5V3M10 17V18.5M1.5 10H3M17 10H18.5M4 4L5 5M15 15L16 16M4 16L5 15M15 5L16 4",
            1.7,
            LineCap::Round,
            gold,
        ),
        Sky::Partly => shape.line([13.0, 7.0], [13.0, 7.01], 7.6, LineCap::Round, gold).fill_svg(LOW_CLOUD, white),
        Sky::Cloudy => {
            shape.fill_svg("M5 14.5A3.6 3.6 0 0 1 5.3 7.5A4.6 4.6 0 0 1 14.1 8.5A3.1 3.1 0 0 1 14 14.5Z", white)
        }
        Sky::Fog => shape.stroke_svg("M3 6H15M5 10H17M3 14H13", 2.0, LineCap::Round, white),
        Sky::Drizzle => shape.fill_svg(CLOUD, white).stroke_svg(
            "M8 13.500L7.300 16.300M12.500 13.500L11.800 16.300",
            1.7,
            LineCap::Round,
            blue,
        ),
        Sky::Rain => {
            shape.fill_svg(CLOUD, white).stroke_svg("M6 13L5 17M10.5 13L9.5 17M15 13L14 17", 1.7, LineCap::Round, blue)
        }
        Sky::Ice => dot(
            shape.fill_svg(CLOUD, white).stroke_svg("M6 13L5 17M14.5 13L13.5 17", 1.7, LineCap::Round, blue),
            10.0,
            15.0,
        ),
        Sky::Snow => dot(dot(dot(shape.fill_svg(CLOUD, white), 6.0, 14.6), 10.0, 17.0), 14.0, 14.6),
        Sky::Thunder => {
            shape.fill_svg(CLOUD, white).fill_svg("M10.5 11.5L6.500 16.500H9.500L8.500 19.800L13 14.500H10Z", gold)
        }
    };
    canvas(shape.view_box(20.0, 20.0)).size(size, size)
}

/// A detail: its value, its name, and a word about it.
pub type Card = (String, &'static str, String);

pub fn humidity(percent: f32) -> Card {
    let word = match percent {
        h if h < 35.0 => "Dry",
        h if h < 65.0 => "Normal",
        h if h < 85.0 => "Damp",
        _ => "Humid",
    };
    (format!("{percent:.0}%"), "Humidity", word.into())
}

/// The strongest sun in some hours, if the source knows.
pub fn peak_uv(hours: &[Hour]) -> Option<Card> {
    let uv = hours.iter().filter_map(|h| h.uv).reduce(f32::max)?;
    let word = match uv.round() as i32 {
        ..=2 => "Low",
        3..=5 => "Moderate",
        6..=7 => "High",
        8..=10 => "Very high",
        _ => "Extreme",
    };
    Some((format!("{uv:.0}"), "Peak UV", word.into()))
}

/// Up to six details about now. Sources differ in what they publish, so the first six that are known are
/// shown.
fn cards(s: &State, place: &Place, forecast: &Forecast, zone: &Zone, now: &Hour) -> El {
    let units = s.units();
    let ahead = &forecast.hours[forecast.next_day(s.now)];
    let mut cards = vec![humidity(now.humidity)];
    if let Some(dew) = now.dew {
        let feel = match dew {
            d if d < 10.0 => "Crisp",
            d if d < 16.0 => "Pleasant",
            d if d < 21.0 => "Sticky",
            _ => "Swampy",
        };
        cards.push((units.temp(dew), "Dew point", feel.into()));
    }
    cards.extend(peak_uv(ahead));
    if let Some(air) = forecast.air {
        let (crate::weather::Air::European(index) | crate::weather::Air::American(index)) = air;
        cards.push((air.word().into(), "Air quality", format!("{index:.0}")));
    }
    if let Some(pressure) = now.pressure {
        let later = ahead.get(3).and_then(|h| h.pressure).unwrap_or(pressure) - pressure;
        let trend = if later > 0.8 {
            "Rising"
        } else if later < -0.8 {
            "Falling"
        } else {
            "Steady"
        };
        cards.push((format!("{pressure:.0} hPa"), "Pressure", trend.into()));
    }
    if let Some(km) = now.visibility {
        let word = match km {
            km if km < 1.0 => "Fog",
            km if km < 5.0 => "Poor",
            km if km < 15.0 => "Fair",
            _ => "Clear",
        };
        cards.push((units.distance(km), "Visibility", word.into()));
    }
    if let Some(gust) = now.gust {
        cards.push((units.wind(gust), "Gusts now", units.wind_unit().into()));
    }
    if let Some(cloud) = now.cloud {
        cards.push((format!("{:.0}%", cloud * 100.0), "Cloud cover", String::new()));
    }
    cards.push(daylight(place, zone, s.now));
    cards.push((units.wind(now.wind), "Wind now", units.wind_unit().into()));
    grid(&cards[..cards.len().min(6)])
}

/// Details in two columns.
pub fn grid(cards: &[Card]) -> El {
    let card = |(value, name, note): &Card| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .px(16.0)
            .py(14.0)
            .radius(20.0)
            .fill(WHITE.alpha(0.09))
            .child(print(value, 26.0, 600.0, WHITE))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .justify_between()
                    .child(print(*name, 14.0, 400.0, WHITE))
                    .child(print(note, 14.0, 400.0, WHITE.alpha(0.75)).shrink().truncate()),
            )
    };
    let rows = cards.chunks(2).map(|pair| row().w_full().gap(8.0).children(pair.iter().map(card)));
    col().w_full().px(16.0).pt(20.0).gap(8.0).children(rows)
}

/// Length of the day, or the next sunrise during a polar night.
pub fn daylight(place: &Place, zone: &Zone, now: i64) -> Card {
    let midnight = zone.midnight(now);
    match sun::day(place.lat, place.lon, midnight) {
        sun::Sun::Rises { rise, set } => {
            let minutes = (set - rise) / 60;
            (format!("{} h {:02}", minutes / 60, minutes % 60), "Daylight", String::new())
        }
        sun::Sun::Up => ("24 h".into(), "Daylight", "Midnight sun".into()),
        sun::Sun::Down => {
            let next = (1..200)
                .map(|day| midnight + day * 24 * HOUR)
                .find(|&day| sun::day(place.lat, place.lon, day) != sun::Sun::Down);
            (next.map_or("None".into(), |day| zone.date(day)), "Next sunrise", String::new())
        }
    }
}

fn footer(s: &State, forecast: &Forecast, zone: &Zone) -> El {
    let updated = s.units().clock(zone.hour(forecast.fetched));
    let line = if s.is_fetching() {
        "Updating".to_owned()
    } else {
        format!("Forecast from {}, updated {updated}", forecast.source.name())
    };
    let mut foot = col().w_full().px(SIDE).pt(14.0).gap(4.0);
    if let Some(error) = &s.error {
        foot = foot.child(problem(error, forecast.source));
    }
    foot.child(
        el().w_full()
            .min_h(44.0)
            .items_center()
            .role("button")
            .label(format!("{line}. Tap to update."))
            .tap(|s, _| s.refresh(true))
            .child(print(line, 14.0, 400.0, WHITE.alpha(0.8)).wrap().w_full()),
    )
}

/// How each level sounds, for the first-run page and settings: one line about ordinary rain.
pub fn taste(level: Level) -> &'static str {
    match level {
        Level::OnAir => "Chucking it down. Grab a brolly.",
        Level::OffAir => "Strewth, it's wet.",
        Level::Drunk => "Pissing down, wet wipe!",
        Level::Fired => "The rain knows your PIN.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raining(quarters: &[f32]) -> Option<String> {
        let forecast = Forecast {
            source: Source::OpenMeteo,
            fetched: 0,
            expires: None,
            hours: Vec::new(),
            current: None,
            soon: Some((0, quarters.to_vec())),
            air: None,
            alerts: Vec::new(),
        };
        next_hours(&forecast, &Hour { temp: 9.0, ..Hour::default() }, 60).map(|(sentence, _)| sentence)
    }

    #[test]
    fn describes_the_next_two_hours() {
        assert_eq!(raining(&[0.0; 9]), None);
        assert_eq!(raining(&[0.0, 0.0, 0.5, 0.5, 0.5]).unwrap(), "Rain in about 30 minutes");
        assert_eq!(raining(&[0.5, 0.5, 0.5, 0.0, 0.0]).unwrap(), "Rain stops in about 45 minutes");
        assert_eq!(raining(&[0.2, 0.4, 0.9, 1.0, 1.0]).unwrap(), "Rain getting heavier");
        assert_eq!(raining(&[0.5; 9]).unwrap(), "Rain for the next two hours");
    }

    #[test]
    fn warnings_fit_in_three_rows() {
        assert_eq!(in_rows("Tornado Warning"), ["Tornado", "Warning"]);
        assert_eq!(in_rows("Extreme Cold Warning Now"), ["Extreme Cold", "Warning Now"]);
        assert!(in_rows("A very long name of a warning").len() <= 3);
    }
}

use super::app::{Page, State, Step};
use super::map::{Map, Panel};
use super::widget::{self, Placed};
use crate::appearance::Palettes;
use crate::barry::{Level, Scene};
use crate::map::{Kind, Layers, Lines, Style};
use crate::place::Place;
use crate::ui::palette::rgb;
use crate::units::Units;
use crate::weather::{Air, Alert, DAY, Forecast, HOUR, Hour, RainByQuarterHour, Sky, Source};
use std::f32::consts::PI;

type NameAndSetup = (&'static str, fn(&mut State));

pub const SCENES: &[NameAndSetup] = &[
    ("welcome", |s| s.step = Some(Step::Level)),
    ("where", |s| s.step = Some(Step::Place)),
    ("source", |s| {
        rain(s, 0);
        s.step = Some(Step::Source);
    }),
    ("rain", |s| rain(s, 2)),
    ("rain-fired", |s| {
        s.settings.level = Level::Fired;
        rain(s, 0);
    }),
    ("rain-day", |s| {
        rain(s, 3);
        open_day(s, 2);
    }),
    ("mild-day", |s| {
        mild_with_uneven_steps(s, 1);
        open_day(s, 3);
    }),
    ("snow-day", |s| {
        snow(s, 4);
        open_day(s, 1);
    }),
    ("hot", |s| {
        s.settings.level = Level::Fired;
        hot(s, 0);
    }),
    ("hot-clean", |s| {
        s.settings.level = Level::OnAir;
        hot(s, 0);
    }),
    ("mild", |s| mild_with_uneven_steps(s, 1)),
    ("snow", |s| {
        s.settings.level = Level::Drunk;
        snow(s, 4);
    }),
    ("print", |s| {
        s.settings.always_print = true;
        rain(s, 0);
    }),
    ("american", |s| {
        s.settings.units = Units::American;
        hot(s, 1);
    }),
    ("warning", |s| {
        snow(s, 4);
        warn(s, true);
    }),
    ("advisory", |s| {
        snow(s, 2);
        warn(s, false);
    }),
    ("cities", |s| {
        rain(s, 2);
        s.open_cities();
    }),
    ("map", |s| {
        rain(s, 2);
        s.show_map(Kind::Rain);
    }),
    ("map-layers", |s| {
        rain(s, 2);
        let over_rain = crate::map::Over { clouds: true, lines: Lines::Still };
        s.settings.map_layers = Layers { over_rain, night: true, grid: true, ..Layers::default() };
        s.show_map(Kind::Rain);
        s.map.open = Some(Panel::Sheet);
    }),
    ("map-feels", |s| {
        rain(s, 2);
        s.show_map(Kind::FeelsLike);
        s.map.open = Some(Panel::Sheet);
    }),
    ("map-storms", |s| {
        rain(s, 2);
        s.show_map(Kind::Humidity);
        s.map.open = Some(Panel::AllStorms);
    }),
    ("map-wind", |s| {
        s.settings.level = Level::Fired;
        mild_with_uneven_steps(s, 0);
        s.show_map(Kind::Wind);
    }),
    ("map-live", |s| live_map(s, Style::Night)),
    ("map-street", |s| live_map(s, Style::Street)),
    ("map-satellite", |s| live_map(s, Style::Satellite)),
    ("settings", |s| {
        rain(s, 2);
        s.open(Page::Settings);
    }),
    ("widget", |s| {
        spring_week_with_some_of_everything(s, 2);
        s.widgets = vec![
            Placed { id: 4, kind: widget::Kind::Week, size_in_points: [360.0, 180.0] },
            Placed { id: 7, kind: widget::Kind::Small, size_in_points: [170.0, 180.0] },
        ];
        s.open(Page::Settings);
        s.open_widget(4);
    }),
    ("lines", |s| {
        rain(s, 2);
        s.level_of_all_lines = Some(Level::Fired);
        s.open(Page::Lines);
    }),
    ("about", |s| {
        rain(s, 2);
        s.open(Page::About);
    }),
    ("preview", |s| {
        rain(s, 2);
        s.level_of_all_lines = Some(Level::Fired);
        s.open(Page::Preview(Scene::Storm, 2));
    }),
    ("week", |s| spring_week_with_some_of_everything(s, 2)),
    ("loading", |s| {
        rain(s, 2);
        s.forget();
    }),
    ("teletext", |s| teletext(s, |s| rain(s, 2))),
    ("teletext-hour", |s| {
        teletext(s, |s| rain(s, 2));
        s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
    }),
    ("teletext-week", |s| teletext(s, |s| spring_week_with_some_of_everything(s, 2))),
    ("teletext-warning", |s| {
        teletext(s, |s| snow(s, 4));
        warn(s, true);
    }),
    ("teletext-day", |s| {
        teletext(s, |s| spring_week_with_some_of_everything(s, 3));
        open_day(s, 3);
    }),
    ("teletext-settings", |s| {
        teletext(s, |s| rain(s, 2));
        s.open(Page::Settings);
    }),
    ("pixel", |s| pixel(s, |s| spring_week_with_some_of_everything(s, 2))),
    ("pixel-rain", |s| pixel(s, |s| rain(s, 2))),
    ("pixel-hour", |s| {
        pixel(s, |s| rain(s, 2));
        s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
    }),
    ("pixel-warning", |s| {
        pixel(s, |s| snow(s, 4));
        warn(s, true);
    }),
    ("pixel-advisory", |s| {
        pixel(s, |s| rain(s, 2));
        warn(s, false);
    }),
    ("pixel-alerts", |s| {
        pixel(s, |s| snow(s, 4));
        warn(s, true);
        s.open(Page::Alerts);
    }),
    ("pixel-day", |s| {
        pixel(s, |s| spring_week_with_some_of_everything(s, 3));
        open_day(s, 3);
    }),
    ("pixel-settings", |s| {
        pixel(s, |s| rain(s, 2));
        s.open(Page::Settings);
    }),
    ("material", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        rain(s, 2);
    }),
    ("material-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        rain(s, 2);
    }),
    ("material-warning", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        snow(s, 4);
        warn(s, true);
    }),
    ("material-warning-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        snow(s, 4);
        warn(s, true);
    }),
    ("material-clear", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-night", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Clear, 23), 18.0);
    }),
    ("material-dusk", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Clear, 20), 18.0);
    }),
    ("material-cloudy", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Cloudy, 13), 18.0);
    }),
    ("material-rainy-night", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Rain, 23), 18.0);
    }),
    ("material-snow", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Snow, 13), -2.0);
    }),
    ("material-fog", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Fog, 13), 18.0);
    }),
    ("material-storm", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Thunder, 13), 18.0);
    }),
    ("material-hot", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        one_sky_all_day(s, (Sky::Clear, 14), 32.0);
    }),
    ("material-clear-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-night-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Clear, 23), 18.0);
    }),
    ("material-dusk-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Clear, 20), 18.0);
    }),
    ("material-cloudy-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Cloudy, 13), 18.0);
    }),
    ("material-rainy-night-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Rain, 23), 18.0);
    }),
    ("material-snow-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Snow, 13), -2.0);
    }),
    ("material-fog-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Fog, 13), 18.0);
    }),
    ("material-storm-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Thunder, 13), 18.0);
    }),
    ("material-hot-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        one_sky_all_day(s, (Sky::Clear, 14), 32.0);
    }),
    ("one-ui-clear", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("one-ui-night", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Clear, 23), 18.0);
    }),
    ("one-ui-dusk", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Clear, 20), 18.0);
    }),
    ("one-ui-cloudy", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Cloudy, 13), 18.0);
    }),
    ("one-ui-rainy-night", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Rain, 23), 18.0);
    }),
    ("one-ui-snow", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Snow, 13), -2.0);
    }),
    ("one-ui-fog", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Fog, 13), 18.0);
    }),
    ("one-ui-storm", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Thunder, 13), 18.0);
    }),
    ("one-ui-hot", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        one_sky_all_day(s, (Sky::Clear, 14), 32.0);
    }),
    ("one-ui-clear-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("one-ui-night-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Clear, 23), 18.0);
    }),
    ("one-ui-dusk-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Clear, 20), 18.0);
    }),
    ("one-ui-cloudy-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Cloudy, 13), 18.0);
    }),
    ("one-ui-rainy-night-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Rain, 23), 18.0);
    }),
    ("one-ui-snow-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Snow, 13), -2.0);
    }),
    ("one-ui-fog-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Fog, 13), 18.0);
    }),
    ("one-ui-storm-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Thunder, 13), 18.0);
    }),
    ("one-ui-hot-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        one_sky_all_day(s, (Sky::Clear, 14), 32.0);
    }),
    ("material-green", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        s.appearance.palettes = Palettes::sample(rgb(0x3E7D32));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-green-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        s.appearance.palettes = Palettes::sample(rgb(0x3E7D32));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-orange", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        s.appearance.palettes = Palettes::sample(rgb(0xB85C00));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-orange-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        s.appearance.palettes = Palettes::sample(rgb(0xB85C00));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-red", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        s.appearance.palettes = Palettes::sample(rgb(0xB3261E));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-red-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        s.appearance.palettes = Palettes::sample(rgb(0xB3261E));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-grey", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        s.appearance.palettes = Palettes::sample(rgb(0x757575));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-grey-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        s.appearance.palettes = Palettes::sample(rgb(0x757575));
        one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    }),
    ("material-advisory", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        snow(s, 2);
        warn(s, false);
    }),
    ("material-hour", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        rain(s, 2);
        s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
    }),
    ("material-hour-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        rain(s, 2);
        s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
    }),
    ("material-day", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        spring_week_with_some_of_everything(s, 3);
        open_day(s, 3);
    }),
    ("material-day-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        spring_week_with_some_of_everything(s, 3);
        open_day(s, 3);
    }),
    ("material-settings", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        rain(s, 2);
        s.open(Page::Settings);
    }),
    ("material-settings-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        rain(s, 2);
        s.open(Page::Settings);
    }),
    ("material-week", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        spring_week_with_some_of_everything(s, 2);
    }),
    ("material-break", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        rain(s, 2);
        s.forget();
        s.hide_a_stale_forecast_behind_an_ad_break();
    }),
    ("material-map", |s| {
        in_a_design_that_follows_the_phone(s, "material", false);
        rain(s, 2);
        s.show_map(Kind::FeelsLike);
        s.map.open = Some(Panel::Sheet);
    }),
    ("material-map-dark", |s| {
        in_a_design_that_follows_the_phone(s, "material", true);
        rain(s, 2);
        s.show_map(Kind::FeelsLike);
        s.map.open = Some(Panel::Sheet);
    }),
    ("one-ui", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        rain(s, 2);
        follow_two_more_cities(s);
    }),
    ("one-ui-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        rain(s, 2);
        follow_two_more_cities(s);
    }),
    ("one-ui-warning", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        snow(s, 4);
        warn(s, true);
    }),
    ("one-ui-warning-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        snow(s, 4);
        warn(s, true);
    }),
    ("one-ui-advisory", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        snow(s, 2);
        warn(s, false);
    }),
    ("one-ui-hour", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        rain(s, 2);
        s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
    }),
    ("one-ui-hour-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        rain(s, 2);
        s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
    }),
    ("one-ui-day", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        spring_week_with_some_of_everything(s, 3);
        open_day(s, 3);
    }),
    ("one-ui-day-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        spring_week_with_some_of_everything(s, 3);
        open_day(s, 3);
    }),
    ("one-ui-settings", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        rain(s, 2);
        s.open(Page::Settings);
    }),
    ("one-ui-settings-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        rain(s, 2);
        s.open(Page::Settings);
    }),
    ("one-ui-week", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        spring_week_with_some_of_everything(s, 2);
    }),
    ("one-ui-break", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        rain(s, 2);
        s.forget();
        s.hide_a_stale_forecast_behind_an_ad_break();
    }),
    ("one-ui-map", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", false);
        rain(s, 2);
        s.show_map(Kind::FeelsLike);
        s.map.open = Some(Panel::Sheet);
    }),
    ("one-ui-map-dark", |s| {
        in_a_design_that_follows_the_phone(s, "one-ui", true);
        rain(s, 2);
        s.show_map(Kind::FeelsLike);
        s.map.open = Some(Panel::Sheet);
    }),
    ("break", |s| {
        rain(s, 2);
        s.forget();
        s.hide_a_stale_forecast_behind_an_ad_break();
    }),
];

fn teletext(s: &mut State, weather: fn(&mut State)) {
    s.settings.design_id = "teletext".into();
    weather(s);
}

fn in_a_design_that_follows_the_phone(s: &mut State, design_id: &str, is_dark: bool) {
    s.settings.design_id = design_id.into();
    s.appearance.is_dark = is_dark;
}

fn follow_two_more_cities(s: &mut State) {
    let more = ["Bristol", "Edinburgh"].map(|name| Place { name: name.into(), ..s.settings.places[0].clone() });
    s.settings.places[0].follows_the_phone = true;
    s.settings.places.extend(more);
}

fn pixel(s: &mut State, weather: fn(&mut State)) {
    s.settings.design_id = "pixel".into();
    weather(s);
}

fn one_sky_all_day(s: &mut State, (sky, hour): (Sky, i64), temp: f32) {
    let start = time("2026-04-14T00:00:00+01:00");
    let now = start + hour * HOUR + 600;
    let water = if sky.is_wet() { 2.0 } else { 0.0 };
    let forecast = eight_days(start, now, |i| Hour {
        temp: temp + 4.0 * ((i - 15.0) / 12.0 * PI).cos(),
        feels: temp,
        sky,
        chance: Some(if sky.is_wet() { 0.9 } else { 0.0 }),
        water,
        wind: 12.0,
        gust: Some(20.0),
        wind_from: 250.0,
        humidity: 60.0,
        cloud: Some(if sky == Sky::Clear { 0.1 } else { 0.95 }),
        pressure: Some(1012.0),
        visibility: Some(20.0),
        ..Hour::default()
    });
    s.show_sample(place("Bristol", 51.45, -2.59, "GB", "Europe/London"), forecast, now, 2);
}

fn open_day(s: &mut State, days_ahead: i64) {
    let zone = s.place().expect("a sample place").zone();
    s.open_day(zone.midnight(s.now + days_ahead * DAY));
}

fn live_map(s: &mut State, style: Style) {
    rain(s, 2);
    s.now = jiff::Timestamp::now().as_second();
    s.frozen = false;
    s.settings.map_style = style;
    s.map = Map::new(style);
    s.open_map();
}

fn time(text: &str) -> i64 {
    text.parse::<jiff::Timestamp>().expect("a time").as_second()
}

fn place(name: &str, lat: f64, lon: f64, country: &str, zone: &str) -> Place {
    Place {
        name: name.into(),
        area: String::new(),
        country_code: country.into(),
        lat,
        lon,
        zone_name: zone.into(),
        follows_the_phone: false,
    }
}

fn eight_days(start: i64, now: i64, hour_by_number: impl Fn(f32) -> Hour) -> Forecast {
    Forecast {
        source: Source::OpenMeteo,
        fetched: now - 300,
        expires: None,
        hours: (0..8 * 24)
            .map(|i| Hour { time: start + i * HOUR, margin: Some(0.6 + 0.02 * i as f32), ..hour_by_number(i as f32) })
            .collect(),
        current: None,
        soon: None,
        air: Some(Air::European(18.0)),
        alerts: Vec::new(),
    }
}

fn rain(s: &mut State, hand: usize) {
    let start = time("2026-10-13T00:00:00+01:00");
    let now = start + 14 * HOUR + 600;
    let mut forecast = eight_days(start, now, |i| {
        let ahead = i - 14.0;
        let wet = match ahead {
            a if a < 0.0 => 0.6,
            a if a < 4.0 => 0.9 - 0.12 * a,
            a if (14.0..19.0).contains(&a) => 0.45,
            _ if (i / 24.0) as i32 == 2 => 0.0,
            _ => (0.7 * ((i - 6.0) / 17.0).sin()).max(0.0),
        };
        let temp = 7.6 + 1.8 * ((i - 15.0) / 12.0 * PI).cos() + (i / 40.0).sin() * 2.0;
        let wind = 24.0 * (1.0 + 0.3 * (i * 0.4).sin());
        Hour {
            temp,
            feels: temp - 4.0,
            sky: if wet > 0.3 {
                Sky::Rain
            } else if i > 40.0 && i < 70.0 {
                Sky::Partly
            } else {
                Sky::Cloudy
            },
            chance: Some(wet),
            water: (wet * 2.4 - 0.5).max(0.0),
            wind,
            gust: Some(wind * 1.6),
            wind_from: 250.0 + 18.0 * (i * 0.4).sin(),
            humidity: 85.0,
            dew: Some(temp - 2.0),
            uv: Some((2.0 * ((i % 24.0 - 6.0) / 12.0 * PI).sin()).max(0.0)),
            cloud: Some(0.95),
            pressure: Some(998.0 - i * 0.4),
            visibility: Some(6.0),
            ..Hour::default()
        }
    });
    forecast.soon = Some(RainByQuarterHour {
        start: start + 14 * HOUR,
        amounts: vec![1.9, 2.0, 1.8, 1.4, 0.9, 0.5, 0.4, 0.3, 0.2],
    });
    s.show_sample(place("Glasgow", 55.86, -4.25, "GB", "Europe/London"), forecast, now, hand);
}

fn hot(s: &mut State, hand: usize) {
    let start = time("2026-07-14T00:00:00+02:00");
    let now = start + 15 * HOUR + 600;
    let forecast = eight_days(start, now, |i| {
        let temp = 29.0 + 8.0 * ((i - 16.5) / 12.0 * PI).cos();
        Hour {
            temp,
            feels: temp + 2.0,
            chance: Some(0.0),
            wind: 9.0 + 3.0 * (i * 0.5).sin(),
            gust: Some(16.0),
            wind_from: 180.0,
            humidity: 26.0,
            dew: Some(11.0),
            uv: Some((9.0 * ((i % 24.0 - 7.0) / 13.0 * PI).sin()).max(0.0)),
            cloud: Some(0.05),
            pressure: Some(1014.0),
            visibility: Some(30.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Seville", 37.39, -5.99, "ES", "Europe/Madrid"), forecast, now, hand);
}

fn spring_week_with_some_of_everything(s: &mut State, hand: usize) {
    const HIGH_LOW_SKY_AND_CHANCE: [(f32, f32, Sky, f32); 8] = [
        (14.0, 7.0, Sky::Partly, 0.1),
        (18.0, 8.0, Sky::Clear, 0.0),
        (23.0, 12.0, Sky::Clear, 0.0),
        (21.0, 14.0, Sky::Thunder, 0.8),
        (13.0, 8.0, Sky::Rain, 0.95),
        (10.0, 3.0, Sky::Drizzle, 0.45),
        (12.0, 1.0, Sky::Partly, 0.05),
        (15.0, 5.0, Sky::Clear, 0.0),
    ];
    let start = time("2026-04-14T00:00:00+02:00");
    let now = start + 10 * HOUR + 600;
    let forecast = eight_days(start, now, |i| {
        let (high, low, sky, chance) = HIGH_LOW_SKY_AND_CHANCE[i as usize / 24];
        let bump = (((i % 24.0) - 9.0) / 12.0 * PI).sin();
        let temp = (high + low) / 2.0 + (high - low) / 2.0 * bump;
        let wet = chance * (0.55 + 0.45 * ((i % 24.0 - 8.0) / 12.0 * PI).sin());
        Hour {
            temp,
            feels: temp - 1.0,
            sky: if sky.is_wet() && wet < 0.25 { Sky::Cloudy } else { sky },
            chance: Some(wet),
            water: (wet * 2.4 - 0.5).max(0.0),
            wind: 14.0,
            wind_from: 220.0,
            humidity: 60.0,
            cloud: Some(if sky.is_wet() { 0.9 } else { 0.3 }),
            dew: Some(temp - 7.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Paris", 48.85, 2.35, "FR", "Europe/Paris"), forecast, now, hand);
}

fn mild_with_uneven_steps(s: &mut State, hand: usize) {
    const TEMPS: [f32; 24] = [
        20.6, 20.4, 20.2, 19.9, 19.6, 19.2, 19.1, 20.1, 22.0, 24.1, 25.4, 26.3, 27.1, 27.3, 26.8, 26.1, 25.1, 24.2,
        23.9, 23.4, 23.1, 22.8, 21.9, 21.2,
    ];
    let start = time("2026-12-22T00:00:00+05:30");
    let now = start + 13 * HOUR + 1500;
    let forecast = eight_days(start, now, |i| {
        let hour = i as usize % 24;
        Hour {
            temp: TEMPS[hour],
            feels: TEMPS[hour] + [2.0, 1.4, 1.1, 2.6][hour / 2 % 4],
            sky: if i < 40.0 { Sky::Clear } else { Sky::Partly },
            chance: Some(0.0),
            wind: 7.0 + 3.0 * (i * 0.4).cos(),
            wind_from: 60.0 - 50.0 * (i * 0.26).cos(),
            humidity: 62.0,
            dew: Some(17.0),
            uv: Some((6.0 * ((i % 24.0 - 6.0) / 12.0 * PI).sin()).max(0.0)),
            cloud: Some(0.1),
            pressure: Some(1013.0),
            visibility: Some(10.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Mumbai", 19.08, 72.88, "IN", "Asia/Kolkata"), forecast, now, hand);
}

fn snow(s: &mut State, hand: usize) {
    let start = time("2026-12-08T00:00:00+01:00");
    let now = start + 21 * HOUR + 600;
    let forecast = eight_days(start, now, |i| {
        let ahead = i - 21.0;
        let wet = if (0.0..12.0).contains(&ahead) { 0.6 + 0.3 * (ahead * 0.7).sin() } else { 0.0 };
        let temp = -9.8 + 2.4 * ((i - 13.0) / 12.0 * PI).cos();
        Hour {
            temp,
            feels: temp - 6.0,
            sky: if wet > 0.3 { Sky::Snow } else { Sky::Partly },
            chance: Some(wet),
            water: wet,
            snow: wet * 1.2,
            wind: 14.0,
            wind_from: 45.0,
            humidity: 79.0,
            dew: Some(-14.0),
            cloud: Some(if wet > 0.3 { 1.0 } else { 0.4 }),
            pressure: Some(1003.0 + i * 0.4),
            visibility: Some(2.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Tromsø", 69.65, 18.96, "NO", "Europe/Oslo"), forecast, now, hand);
}

pub fn warn(s: &mut State, severe: bool) {
    let place = s.place().expect("a sample place").clone();
    let mut forecast = (**s.forecast().expect("a sample forecast")).clone();
    forecast.alerts = vec![Alert {
        title: if severe { "Winter Storm Warning" } else { "Winter Weather Advisory" }.into(),
        text: "Heavy snow expected.".into(),
        advice: "Travel only in an emergency.".into(),
        sender: "National Weather Service".into(),
        severe,
    }];
    s.show_sample(place, forecast, s.now, 4);
}

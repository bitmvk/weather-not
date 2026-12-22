//! MET Norway's Locationforecast: worldwide, no key, data under CC BY 4.0.

use super::{Forecast, HOUR, Hour, Sky, Source, feels_like, hourly};
use crate::net::{self, Error};
use crate::place::Place;
use serde::Deserialize;

#[derive(Deserialize)]
struct Body {
    properties: Properties,
}

#[derive(Deserialize)]
struct Properties {
    timeseries: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    time: jiff::Timestamp,
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    instant: Instant,
    next_1_hours: Option<Period>,
    next_6_hours: Option<Period>,
}

#[derive(Deserialize)]
struct Instant {
    details: Details,
}

#[derive(Deserialize)]
struct Details {
    air_temperature: f32,
    /// Only for the Nordics.
    air_temperature_percentile_10: Option<f32>,
    air_temperature_percentile_90: Option<f32>,
    apparent_air_temperature: Option<f32>,
    air_pressure_at_sea_level: Option<f32>,
    cloud_area_fraction: Option<f32>,
    dew_point_temperature: Option<f32>,
    relative_humidity: Option<f32>,
    ultraviolet_index_clear_sky: Option<f32>,
    wind_from_direction: Option<f32>,
    /// Metres per second, as is the gust.
    wind_speed: Option<f32>,
    wind_speed_of_gust: Option<f32>,
}

#[derive(Deserialize)]
struct Period {
    summary: Option<Summary>,
    #[serde(default)]
    details: Amounts,
}

#[derive(Deserialize)]
struct Summary {
    symbol_code: String,
}

#[derive(Default, Deserialize)]
struct Amounts {
    precipitation_amount: Option<f32>,
    probability_of_precipitation: Option<f32>,
}

pub fn fetch(place: &Place) -> Result<Forecast, Error> {
    let url = format!(
        "https://api.met.no/weatherapi/locationforecast/2.0/complete?lat={:.2}&lon={:.2}",
        place.lat, place.lon
    );
    let answer = net::get::<Body>(&url)?;
    let mut forecast = read(answer.body)?;
    forecast.expires = answer.expires;
    Ok(forecast)
}

fn read(body: Body) -> Result<Forecast, Error> {
    // The last step has no period after it, so it only marks where the forecast ends.
    let hours = hourly(&body.properties.timeseries.iter().map(hour).collect::<Vec<_>>());
    if hours.is_empty() {
        return Err(Error::Bad("The forecast was empty".into()));
    }
    Ok(Forecast {
        source: Source::MetNorway,
        fetched: jiff::Timestamp::now().as_second(),
        expires: None,
        hours,
        current: None,
        soon: None,
        air: None,
        alerts: Vec::new(),
    })
}

fn hour(step: &Step) -> Hour {
    let d = &step.data.instant.details;
    // The first days come hour by hour, the rest in blocks of six hours.
    let (period, length) = match (&step.data.next_1_hours, &step.data.next_6_hours) {
        (Some(one), _) => (Some(one), 1.0),
        (None, six) => (six.as_ref(), 6.0),
    };
    let symbol = period.and_then(|p| p.summary.as_ref()).map_or("cloudy", |s| &s.symbol_code);
    let sky = sky(symbol);
    let water = period.and_then(|p| p.details.precipitation_amount).unwrap_or(0.0) / length;
    let wind = d.wind_speed.unwrap_or(0.0) * 3.6;
    let humidity = d.relative_humidity.unwrap_or(60.0);
    let time = step.time.as_second();
    Hour {
        time: time - time.rem_euclid(HOUR),
        temp: d.air_temperature,
        margin: d
            .air_temperature_percentile_10
            .zip(d.air_temperature_percentile_90)
            .map(|(low, high)| (high - low) / 2.0),
        feels: d.apparent_air_temperature.unwrap_or_else(|| feels_like(d.air_temperature, humidity, wind)),
        sky,
        chance: period.and_then(|p| p.details.probability_of_precipitation).map(|p| p / 100.0),
        water,
        // Roughly one centimetre of snow for each millimetre of water.
        snow: if sky == Sky::Snow { water } else { 0.0 },
        wind,
        gust: d.wind_speed_of_gust.map(|g| g * 3.6),
        wind_from: d.wind_from_direction.unwrap_or(0.0),
        humidity,
        dew: d.dew_point_temperature,
        uv: d.ultraviolet_index_clear_sky,
        cloud: d.cloud_area_fraction.map(|c| c / 100.0),
        pressure: d.air_pressure_at_sea_level,
        visibility: None,
    }
}

/// Reads a symbol name such as `lightrainshowersandthunder_day`.
fn sky(symbol: &str) -> Sky {
    let has = |word| symbol.contains(word);
    if has("thunder") {
        Sky::Thunder
    } else if has("sleet") {
        Sky::Ice
    } else if has("snow") {
        Sky::Snow
    } else if has("lightrain") {
        Sky::Drizzle
    } else if has("rain") {
        Sky::Rain
    } else if has("fog") {
        Sky::Fog
    } else if has("partlycloudy") {
        Sky::Partly
    } else if has("cloudy") {
        Sky::Cloudy
    } else {
        Sky::Clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_real_answer() {
        let body = serde_json::from_str(include_str!("../../tests/data/met.json")).unwrap();
        let forecast = read(body).unwrap();
        assert!(forecast.hours.len() > 7 * 24);
        assert!(forecast.hours.windows(2).all(|w| w[1].time - w[0].time == HOUR));
        let first = &forecast.hours[0];
        assert_eq!((first.temp, first.feels, first.sky), (2.3, -1.1, Sky::Clear));
        assert!((first.wind - 3.4 * 3.6).abs() < 0.01);
    }

    #[test]
    fn reads_symbols() {
        assert_eq!(sky("lightrainshowersandthunder_day"), Sky::Thunder);
        assert_eq!(sky("heavysnowshowers_night"), Sky::Snow);
        assert_eq!(sky("partlycloudy_day"), Sky::Partly);
        assert_eq!(sky("fair_day"), Sky::Clear);
    }
}

//! The US National Weather Service: United States only, no key, public domain. The one source
//! here that carries official warnings.

use super::{Alert, Forecast, HOUR, Hour, Sky, Source, feels_like};
use crate::net::{self, Error};
use crate::place::Place;
use serde::Deserialize;

#[derive(Deserialize)]
struct Points {
    properties: PointsProperties,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PointsProperties {
    forecast_grid_data: String,
}

#[derive(Deserialize)]
struct Grid {
    properties: Layers,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layers {
    temperature: Layer<f32>,
    dewpoint: Layer<f32>,
    relative_humidity: Layer<f32>,
    apparent_temperature: Layer<f32>,
    sky_cover: Layer<f32>,
    wind_direction: Layer<f32>,
    wind_speed: Layer<f32>,
    wind_gust: Layer<f32>,
    weather: Layer<Vec<Condition>>,
    probability_of_precipitation: Layer<f32>,
    quantitative_precipitation: Layer<f32>,
    snowfall_amount: Layer<f32>,
    visibility: Layer<f32>,
    pressure: Layer<f32>,
}

/// Values that each hold for a stretch of time.
#[derive(Deserialize)]
struct Layer<T> {
    #[serde(default = "Vec::new")]
    values: Vec<Stretch<T>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stretch<T> {
    /// Start and length, such as `2026-12-22T02:00:00+00:00/PT3H`.
    valid_time: String,
    value: Option<T>,
}

#[derive(Clone, Deserialize)]
struct Condition {
    weather: Option<String>,
}

#[derive(Deserialize)]
struct Alerts {
    features: Vec<Feature>,
}

#[derive(Deserialize)]
struct Feature {
    properties: AlertProperties,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlertProperties {
    event: String,
    severity: Option<String>,
    description: Option<String>,
    instruction: Option<String>,
    sender_name: Option<String>,
}

pub fn fetch(place: &Place) -> Result<Forecast, Error> {
    let at = format!("{:.2},{:.2}", place.lat, place.lon);
    let points = net::get::<Points>(&format!("https://api.weather.gov/points/{at}"))?;
    let grid = net::get::<Grid>(&points.body.properties.forecast_grid_data)?;
    let mut forecast = read(&grid.body.properties, jiff::Timestamp::now().as_second())?;
    // A failed warning check must not look like "no warnings", so it fails the whole fetch.
    let alerts = net::get::<Alerts>(&format!("https://api.weather.gov/alerts/active?status=actual&point={at}"))?;
    forecast.alerts = read_alerts(alerts.body);
    Ok(forecast)
}

/// Splits a time stretch into its start and its length in hours.
fn stretch(text: &str) -> Option<(i64, i64)> {
    let (start, length) = text.split_once('/')?;
    let start = start.parse::<jiff::Timestamp>().ok()?.as_second();
    let length = length.parse::<jiff::Span>().ok()?;
    Some((start, i64::from(length.get_days()) * 24 + i64::from(length.get_hours())))
}

impl<T: Clone> Layer<T> {
    /// Lays the values out one per hour from `start`. `share` splits a total over its hours.
    fn hours(&self, start: i64, count: usize, share: fn(&T, i64) -> T) -> Vec<Option<T>> {
        let mut out = vec![None; count];
        for item in &self.values {
            let (Some(value), Some((from, length))) = (&item.value, stretch(&item.valid_time)) else { continue };
            let first = (from - start) / HOUR;
            for i in first.max(0)..(first + length).min(count as i64) {
                out[i as usize] = Some(share(value, length));
            }
        }
        out
    }
}

fn read(grid: &Layers, now: i64) -> Result<Forecast, Error> {
    let empty = || Error::Bad("The forecast was empty".into());
    let start = grid.temperature.values.first().and_then(|v| stretch(&v.valid_time)).ok_or_else(empty)?.0;
    let count = 8 * 24;
    let same = |v: &f32, _: i64| *v;
    let split = |v: &f32, hours: i64| *v / hours as f32;
    let [temp, dew, humidity, feels, cloud, wind_from, wind, gust, chance, visibility, pressure] = [
        &grid.temperature,
        &grid.dewpoint,
        &grid.relative_humidity,
        &grid.apparent_temperature,
        &grid.sky_cover,
        &grid.wind_direction,
        &grid.wind_speed,
        &grid.wind_gust,
        &grid.probability_of_precipitation,
        &grid.visibility,
        &grid.pressure,
    ]
    .map(|layer| layer.hours(start, count, same));
    let water = grid.quantitative_precipitation.hours(start, count, split);
    let snow = grid.snowfall_amount.hours(start, count, split);
    let weather = grid.weather.hours(start, count, |v, _| v.clone());
    let hours: Vec<Hour> = (0..count)
        .map_while(|i| {
            let temp = temp[i]?;
            let humidity = humidity[i].unwrap_or(60.0);
            let wind = wind[i].unwrap_or(0.0);
            let cloud = cloud[i].map(|c| c / 100.0);
            Some(Hour {
                time: start + i as i64 * HOUR,
                temp,
                margin: None,
                feels: feels[i].unwrap_or_else(|| feels_like(temp, humidity, wind)),
                sky: sky(weather[i].as_deref().unwrap_or(&[]), cloud, chance[i]),
                chance: chance[i].map(|p| p / 100.0),
                water: water[i].unwrap_or(0.0),
                snow: snow[i].unwrap_or(0.0) / 10.0,
                wind,
                gust: gust[i],
                wind_from: wind_from[i].unwrap_or(0.0),
                humidity,
                dew: dew[i],
                uv: None,
                cloud,
                pressure: pressure[i],
                visibility: visibility[i].map(|m| m / 1000.0),
            })
        })
        .collect();
    if hours.len() < 2 {
        return Err(empty());
    }
    Ok(Forecast {
        source: Source::Nws,
        fetched: now,
        expires: None,
        hours,
        current: None,
        soon: None,
        air: None,
        alerts: Vec::new(),
    })
}

/// The most serious condition of the hour. Unlikely rain is left out, so a 5% chance does not
/// draw a rain cloud.
fn sky(conditions: &[Condition], cloud: Option<f32>, chance: Option<f32>) -> Sky {
    let has = |word: &str| conditions.iter().any(|c| c.weather.as_deref().is_some_and(|w| w.contains(word)));
    let likely = chance.is_none_or(|c| c >= 30.0);
    if likely && has("thunder") {
        return Sky::Thunder;
    } else if likely && (has("freezing_rain") || has("sleet") || has("freezing_drizzle")) {
        return Sky::Ice;
    } else if likely && has("snow") {
        return Sky::Snow;
    } else if likely && has("rain") {
        return Sky::Rain;
    } else if likely && has("drizzle") {
        return Sky::Drizzle;
    } else if has("fog") {
        return Sky::Fog;
    }
    match cloud.unwrap_or(0.5) {
        c if c < 0.3 => Sky::Clear,
        c if c < 0.7 => Sky::Partly,
        _ => Sky::Cloudy,
    }
}

fn read_alerts(alerts: Alerts) -> Vec<Alert> {
    let mut alerts: Vec<Alert> = alerts
        .features
        .into_iter()
        .map(|f| f.properties)
        .map(|a| Alert {
            severe: matches!(a.severity.as_deref(), Some("Severe" | "Extreme")),
            title: a.event,
            text: a.description.unwrap_or_default(),
            advice: a.instruction.unwrap_or_default(),
            sender: a.sender_name.unwrap_or_else(|| "National Weather Service".into()),
        })
        .collect();
    alerts.sort_by_key(|a| !a.severe);
    alerts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_real_answer() {
        let grid: Grid = serde_json::from_str(include_str!("../../tests/data/nws_grid.json")).unwrap();
        let forecast = read(&grid.properties, 0).unwrap();
        assert!(forecast.hours.len() > 6 * 24, "{}", forecast.hours.len());
        assert!((forecast.hours[0].temp - 2.222).abs() < 0.01);
        // The first value lasts three hours.
        assert_eq!(forecast.hours[0].temp, forecast.hours[2].temp);
        assert_ne!(forecast.hours[0].temp, forecast.hours[3].temp);
    }

    #[test]
    fn splits_totals_over_their_hours() {
        assert_eq!(stretch("2026-12-22T00:00:00+00:00/P1DT6H").unwrap().1, 30);
        let layer = Layer {
            values: vec![Stretch { valid_time: "1970-01-01T01:00:00+00:00/PT2H".into(), value: Some(3.0_f32) }],
        };
        assert_eq!(layer.hours(0, 4, |v, n| v / n as f32), [None, Some(1.5), Some(1.5), None]);
    }

    #[test]
    fn reads_alerts() {
        let alerts = read_alerts(serde_json::from_str(include_str!("../../tests/data/nws_alerts.json")).unwrap());
        assert_eq!(alerts.len(), 3);
        assert!(!alerts[0].title.is_empty() && !alerts[0].text.is_empty());
    }
}

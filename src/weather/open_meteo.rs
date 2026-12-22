//! Open-Meteo: free for non-commercial use, no key, data under CC BY 4.0.

use super::{Air, Forecast, Hour, Sky, Source, feels_like};
use crate::net::{self, Error};
use crate::place::Place;
use serde::Deserialize;

pub const SERVER: &str = "https://api.open-meteo.com";

#[derive(Deserialize)]
struct Body {
    current: Now,
    minutely_15: Option<Quarters>,
    hourly: Hours,
}

#[derive(Deserialize)]
struct Now {
    time: i64,
    temperature_2m: f32,
    apparent_temperature: Option<f32>,
    relative_humidity_2m: Option<f32>,
    precipitation: Option<f32>,
    weather_code: Option<i32>,
    wind_speed_10m: Option<f32>,
    wind_direction_10m: Option<f32>,
    wind_gusts_10m: Option<f32>,
}

#[derive(Deserialize)]
struct Quarters {
    time: Vec<i64>,
    precipitation: Vec<Option<f32>>,
}

type Series = Vec<Option<f32>>;

#[derive(Deserialize)]
struct Hours {
    time: Vec<i64>,
    temperature_2m: Series,
    apparent_temperature: Series,
    relative_humidity_2m: Series,
    dew_point_2m: Series,
    precipitation_probability: Series,
    precipitation: Series,
    snowfall: Series,
    weather_code: Vec<Option<i32>>,
    pressure_msl: Series,
    visibility: Series,
    wind_speed_10m: Series,
    wind_direction_10m: Series,
    wind_gusts_10m: Series,
    uv_index: Series,
    cloud_cover: Series,
}

#[derive(Deserialize)]
struct SpreadBody {
    hourly: Spreads,
}

#[derive(Deserialize)]
struct Spreads {
    time: Vec<i64>,
    temperature_2m_spread: Series,
}

#[derive(Deserialize)]
struct AirBody {
    current: AirNow,
}

#[derive(Deserialize)]
struct AirNow {
    european_aqi: Option<f32>,
    us_aqi: Option<f32>,
}

pub fn fetch(place: &Place, server: &str) -> Result<Forecast, Error> {
    let at = format!("latitude={:.2}&longitude={:.2}&timeformat=unixtime", place.lat, place.lon);
    let url = format!(
        "{server}/v1/forecast?{at}&timezone=auto&forecast_days=8&forecast_minutely_15=9&current=temperature_2m,\
         apparent_temperature,relative_humidity_2m,precipitation,weather_code,wind_speed_10m,wind_direction_10m,\
         wind_gusts_10m&minutely_15=precipitation&hourly=temperature_2m,apparent_temperature,relative_humidity_2m,\
         dew_point_2m,precipitation_probability,precipitation,snowfall,weather_code,pressure_msl,visibility,\
         wind_speed_10m,wind_direction_10m,wind_gusts_10m,uv_index,cloud_cover"
    );
    let answer = net::get::<Body>(&url)?;
    let mut forecast = read(answer.body)?;
    // Air quality and margins are a bonus: the forecast is fine without them. They have their own
    // servers, so someone running their own forecast server does not get them.
    if server == SERVER {
        let url = format!("https://air-quality-api.open-meteo.com/v1/air-quality?{at}&current=european_aqi,us_aqi");
        forecast.air = net::get::<AirBody>(&url).ok().and_then(|a| air(a.body, &place.country));
        // ECMWF runs its forecast fifty times over; this is how much those runs disagree.
        let url = format!(
            "https://ensemble-api.open-meteo.com/v1/ensemble?{at}&timezone=auto&forecast_days=8\
             &models=ecmwf_ifs025_ensemble_mean&hourly=temperature_2m_spread"
        );
        if let Ok(answer) = net::get::<SpreadBody>(&url) {
            add_margins(&mut forecast.hours, &answer.body.hourly);
        }
    }
    Ok(forecast)
}

fn add_margins(hours: &mut [Hour], spreads: &Spreads) {
    // The spread is one standard deviation. This many hold eight answers in ten.
    const EIGHT_IN_TEN: f32 = 1.28;
    let mut found = spreads.time.iter().zip(&spreads.temperature_2m_spread).peekable();
    for hour in hours {
        while found.next_if(|(time, _)| **time < hour.time).is_some() {}
        hour.margin =
            found.peek().filter(|(time, _)| **time == hour.time).and_then(|(_, s)| s.map(|s| s * EIGHT_IN_TEN));
    }
}

fn air(body: AirBody, country: &str) -> Option<Air> {
    let american = body.current.us_aqi.map(Air::American);
    let european = body.current.european_aqi.map(Air::European);
    if country == "US" { american.or(european) } else { european.or(american) }
}

fn read(body: Body) -> Result<Forecast, Error> {
    let h = &body.hourly;
    let get = |series: &Series, i: usize| series.get(i).copied().flatten();
    let hours: Vec<Hour> = (0..h.time.len())
        // The far end of the forecast can be empty.
        .map_while(|i| {
            let temp = get(&h.temperature_2m, i)?;
            let humidity = get(&h.relative_humidity_2m, i).unwrap_or(60.0);
            let wind = get(&h.wind_speed_10m, i).unwrap_or(0.0);
            Some(Hour {
                time: h.time[i],
                temp,
                margin: None,
                feels: get(&h.apparent_temperature, i).unwrap_or_else(|| feels_like(temp, humidity, wind)),
                sky: Sky::from_wmo(h.weather_code.get(i).copied().flatten().unwrap_or(3)),
                chance: get(&h.precipitation_probability, i).map(|p| p / 100.0),
                water: get(&h.precipitation, i).unwrap_or(0.0),
                snow: get(&h.snowfall, i).unwrap_or(0.0),
                wind,
                gust: get(&h.wind_gusts_10m, i),
                wind_from: get(&h.wind_direction_10m, i).unwrap_or(0.0),
                humidity,
                dew: get(&h.dew_point_2m, i),
                uv: get(&h.uv_index, i),
                cloud: get(&h.cloud_cover, i).map(|c| c / 100.0),
                pressure: get(&h.pressure_msl, i),
                visibility: get(&h.visibility, i).map(|m| m / 1000.0),
            })
        })
        .collect();
    if hours.len() < 2 {
        return Err(Error::Bad("The forecast was empty".into()));
    }
    let mut forecast = Forecast {
        source: Source::OpenMeteo,
        fetched: jiff::Timestamp::now().as_second(),
        expires: None,
        hours,
        current: None,
        soon: body
            .minutely_15
            .filter(|q| q.time.len() > 4)
            .map(|q| (q.time[0], q.precipitation.iter().map(|p| p.unwrap_or(0.0)).collect())),
        air: None,
        alerts: Vec::new(),
    };
    let now = body.current;
    let hour = forecast.at(now.time);
    forecast.current = Some(Hour {
        time: now.time,
        temp: now.temperature_2m,
        feels: now.apparent_temperature.unwrap_or(hour.feels),
        humidity: now.relative_humidity_2m.unwrap_or(hour.humidity),
        water: now.precipitation.unwrap_or(hour.water),
        sky: now.weather_code.map_or(hour.sky, Sky::from_wmo),
        wind: now.wind_speed_10m.unwrap_or(hour.wind),
        wind_from: now.wind_direction_10m.unwrap_or(hour.wind_from),
        gust: now.wind_gusts_10m.or(hour.gust),
        ..hour
    });
    Ok(forecast)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_real_answer() {
        let body = serde_json::from_str(include_str!("../../tests/data/open_meteo.json")).unwrap();
        let forecast = read(body).unwrap();
        assert_eq!(forecast.hours.len(), 8 * 24);
        assert!(forecast.hours.windows(2).all(|w| w[1].time - w[0].time == super::super::HOUR));
        assert!(forecast.soon.is_some());
        assert!(forecast.current.is_some());
        assert!(forecast.hours.iter().all(|h| h.chance.is_none_or(|c| (0.0..=1.0).contains(&c))));
    }

    #[test]
    fn matches_margins_by_time() {
        let mut hours = [0, 3600, 7200, 10800].map(|time| Hour { time, ..Hour::default() });
        let spreads = r#"{"time": [3600, 7200, 14400], "temperature_2m_spread": [1.0, null, 2.0]}"#;
        add_margins(&mut hours, &serde_json::from_str(spreads).unwrap());
        assert_eq!(hours.map(|h| h.margin), [None, Some(1.28), None, None]);
    }

    #[test]
    fn picks_the_local_air_scale() {
        let body = || serde_json::from_str::<AirBody>(include_str!("../../tests/data/air.json")).unwrap();
        assert_eq!(air(body(), "GB"), Some(Air::European(21.0)));
        assert_eq!(air(body(), "US"), Some(Air::American(31.0)));
        assert_eq!(Air::European(21.0).word(), "Fair");
    }
}

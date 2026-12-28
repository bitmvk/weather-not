use super::field::Moment;
use super::scale::{WIND_METRES_PER_SECOND, celsius, heat_part, speed_part, wind_component, wind_kmh};
use super::world::{Point, degrees};
use crate::interpolation::lerp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Rain,
    Clouds,
    Temperature,
    Wind,
    Gusts,
    Humidity,
}

impl Element {
    pub const ALL: [Element; 6] =
        [Element::Rain, Element::Clouds, Element::Temperature, Element::Wind, Element::Gusts, Element::Humidity];

    pub fn name_on_server(self) -> &'static str {
        match self {
            Element::Rain => "rain",
            Element::Clouds => "clouds",
            Element::Temperature => "temperature",
            Element::Wind => "wind",
            Element::Gusts => "gusts",
            Element::Humidity => "humidity",
        }
    }

    pub fn planes(self) -> usize {
        match self {
            Element::Wind => 2,
            _ => 1,
        }
    }

    pub fn moves_on_between_frames(self) -> bool {
        matches!(self, Element::Rain | Element::Clouds)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Rain,
    Temperature,
    Wind,
    Humidity,
}

impl Topic {
    pub const ALL: [Topic; 4] = [Topic::Rain, Topic::Temperature, Topic::Wind, Topic::Humidity];

    pub fn name(self) -> &'static str {
        match self {
            Topic::Rain => "Rain",
            Topic::Temperature => "Temp",
            Topic::Wind => "Wind",
            Topic::Humidity => "Humidity",
        }
    }

    pub fn types(self) -> &'static [Kind] {
        match self {
            Topic::Rain => &[],
            Topic::Temperature => &[Kind::Temperature, Kind::FeelsLike],
            Topic::Wind => &[Kind::Wind, Kind::Gusts],
            Topic::Humidity => &[Kind::Humidity, Kind::DewPoint],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Rain,
    Temperature,
    FeelsLike,
    Wind,
    Gusts,
    Humidity,
    DewPoint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    Celsius(f32),
    Kmh(f32),
    Percent(f32),
}

impl Number {
    pub fn on_the_way_to(self, next: Number, part: f32) -> Number {
        match (self, next) {
            (Number::Celsius(a), Number::Celsius(b)) => Number::Celsius(lerp(a, b, part)),
            (Number::Kmh(a), Number::Kmh(b)) => Number::Kmh(lerp(a, b, part)),
            (Number::Percent(a), Number::Percent(b)) => Number::Percent(lerp(a, b, part)),
            _ => unreachable!("{self:?} never becomes {next:?}"),
        }
    }
}

impl Kind {
    pub fn topic(self) -> Topic {
        match self {
            Kind::Rain => Topic::Rain,
            Kind::Temperature | Kind::FeelsLike => Topic::Temperature,
            Kind::Wind | Kind::Gusts => Topic::Wind,
            Kind::Humidity | Kind::DewPoint => Topic::Humidity,
        }
    }

    pub fn type_name(self) -> Option<&'static str> {
        match self {
            Kind::Rain => None,
            Kind::Temperature => Some("Actual"),
            Kind::FeelsLike => Some("Feels like"),
            Kind::Wind => Some("Average"),
            Kind::Gusts => Some("Gusts"),
            Kind::Humidity => Some("Relative"),
            Kind::DewPoint => Some("Dew point"),
        }
    }

    pub fn is_degrees(self) -> bool {
        matches!(self, Kind::Temperature | Kind::FeelsLike | Kind::DewPoint)
    }

    pub fn made_of(self) -> &'static [Element] {
        match self {
            Kind::Rain => &[Element::Rain],
            Kind::Temperature => &[Element::Temperature],
            Kind::FeelsLike => &[Element::Temperature, Element::Humidity, Element::Wind],
            Kind::Wind => &[Element::Wind],
            Kind::Gusts => &[Element::Gusts],
            Kind::Humidity => &[Element::Humidity],
            Kind::DewPoint => &[Element::Temperature, Element::Humidity],
        }
    }

    pub fn timed_by(self) -> Element {
        self.made_of()[0]
    }

    pub fn reading(self, parts: &[f32]) -> f32 {
        match (self, parts) {
            (Kind::Wind, &[east, north]) => speed_part(east, north),
            (Kind::FeelsLike, &[air, humidity, east, north]) => {
                let felt = apparent_temperature_by_steadman(celsius(air), humidity, speed_part(east, north));
                heat_part(felt).clamp(0.0, 1.0)
            }
            (Kind::DewPoint, &[air, humidity]) => heat_part(dew_point(celsius(air), humidity)).clamp(0.0, 1.0),
            (_, &[only]) => only,
            _ => unreachable!("{self:?} is not made of {} planes", parts.len()),
        }
    }

    pub fn number(self, weather: &[&Moment], at: Point) -> Option<Number> {
        let [lon, lat] = degrees(at);
        let parts = self.made_of().iter().zip(weather).flat_map(|(element, moment)| {
            let values = moment.at::<2>(lon, lat);
            values.into_iter().take(element.planes())
        });
        let reading = self.reading(&parts.collect::<Vec<_>>());
        match self {
            Kind::Rain => None,
            Kind::Temperature | Kind::FeelsLike | Kind::DewPoint => Some(Number::Celsius(celsius(reading))),
            Kind::Wind | Kind::Gusts => Some(Number::Kmh(wind_kmh(reading))),
            Kind::Humidity => Some(Number::Percent(reading * 100.0)),
        }
    }
}

pub fn wind_to_the_east_and_north(wind: &Moment, at: Point) -> [f32; 2] {
    let [lon, lat] = degrees(at);
    wind.at::<2>(lon, lat).map(wind_component)
}

mod magnus_with_alduchov_and_eskridge {
    pub const HECTOPASCALS_AT_ZERO: f32 = 6.1094;
    pub const SLOPE: f32 = 17.625;
    pub const CELSIUS_OFFSET: f32 = 243.04;
}

fn vapour_pressure_of_full_air(celsius: f32) -> f32 {
    use magnus_with_alduchov_and_eskridge::*;
    HECTOPASCALS_AT_ZERO * (SLOPE * celsius / (celsius + CELSIUS_OFFSET)).exp()
}

fn dew_point(celsius: f32, humidity: f32) -> f32 {
    use magnus_with_alduchov_and_eskridge::*;
    const DRIEST_AIR: f32 = 0.01;
    let water = (humidity.max(DRIEST_AIR) * vapour_pressure_of_full_air(celsius) / HECTOPASCALS_AT_ZERO).ln();
    CELSIUS_OFFSET * water / (SLOPE - water)
}

fn apparent_temperature_by_steadman(shade_celsius: f32, humidity: f32, speed_part: f32) -> f32 {
    let full = vapour_pressure_of_full_air(shade_celsius);
    shade_celsius + 0.33 * humidity * full - 0.7 * speed_part * WIND_METRES_PER_SECOND - 4.0
}

#[cfg(test)]
mod tests {
    use super::super::field::Field;
    use super::*;
    use std::sync::Arc;

    #[test]
    fn works_out_what_the_server_has_not() {
        let celsius = |kind: Kind, parts: &[f32]| celsius(kind.reading(parts));
        let blow = |speed: f32| 0.5 + speed / WIND_METRES_PER_SECOND / 2.0;
        let published_dew_point_at_30_and_half_full = 18.4;
        let dew_point = celsius(Kind::DewPoint, &[heat_part(30.0), 0.5]);
        assert!((dew_point - published_dew_point_at_30_and_half_full).abs() < 0.2);
        assert!((celsius(Kind::DewPoint, &[heat_part(-5.0), 1.0]) + 5.0).abs() < 0.1, "full air is at its dew point");
        let wet_heat = celsius(Kind::FeelsLike, &[heat_part(30.0), 0.5, blow(2.0), blow(0.0)]);
        let cold_wind = celsius(Kind::FeelsLike, &[heat_part(3.0), 0.89, blow(0.0), blow(-10.0)]);
        assert!((wet_heat - 31.6).abs() < 0.2 && (cold_wind + 5.8).abs() < 0.2, "{wet_heat} {cold_wind}");
    }

    #[test]
    fn reads_numbers() {
        let everywhere = |planes: &[u8]| {
            let planes = planes.iter().map(|&value| vec![value; 12]).collect();
            Moment(vec![(Arc::new(Field { width: 4, height: 3, west: 0.0, north: 90.0, step: 90.0, planes }), 1.0)])
        };
        let mild = everywhere(&[(heat_part(12.0) * 255.0).round() as u8]);
        let Some(Number::Celsius(celsius)) = Kind::Temperature.number(&[&mild], [0.3, 0.4]) else { panic!() };
        assert!((celsius - 12.0).abs() < 0.5);
        let strongest_from_the_west = everywhere(&[255, 128]);
        let Some(Number::Kmh(kmh)) = Kind::Wind.number(&[&strongest_from_the_west], [0.3, 0.4]) else { panic!() };
        assert!((kmh - 216.0).abs() < 2.0);
        assert_eq!(Kind::Rain.number(&[&mild], [0.3, 0.4]), None);
    }

    #[test]
    fn every_type_belongs_to_its_topic() {
        for topic in Topic::ALL {
            assert!(topic.types().iter().all(|kind| kind.topic() == topic && kind.type_name().is_some()));
        }
    }
}

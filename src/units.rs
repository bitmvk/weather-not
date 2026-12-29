use crate::saved;
use serde::{Deserialize, Serialize};
use std::fmt;

pub type Celsius = f32;
pub type KilometresPerHour = f32;
pub type Kilometres = f32;
pub type Millimetres = f32;
pub type Centimetres = f32;
pub type Hectopascals = f32;
pub type Percent = f32;
pub type ZeroToOne = f32;
pub type DegreesFromNorth = f32;
pub type UnixSeconds = i64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub least: f32,
    pub most: f32,
}

impl Extent {
    pub fn of(values: impl IntoIterator<Item = f32>) -> Extent {
        let nothing = Extent { least: f32::MAX, most: f32::MIN };
        values.into_iter().fold(nothing, |all, v| Extent { least: all.least.min(v), most: all.most.max(v) })
    }

    pub fn length(self) -> f32 {
        self.most - self.least
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rounded {
    value: f32,
    decimals: u8,
}

impl Rounded {
    pub(crate) fn if_more_than_nothing(self) -> Option<String> {
        let in_steps_of_the_last_decimal = f64::from(self.value) * 10_f64.powi(i32::from(self.decimals));
        (in_steps_of_the_last_decimal.round_ties_even() != 0.0).then(|| self.to_string())
    }
}

impl fmt::Display for Rounded {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:.*}", usize::from(self.decimals), self.value)
    }
}

const MILES_PER_KILOMETRE: f32 = 0.621_371;
const METRES_PER_SECOND_IN_A_KILOMETRE_PER_HOUR: f32 = 1.0 / 3.6;
const KNOTS_IN_A_KILOMETRE_PER_HOUR: f32 = 1.0 / 1.852;
const INCHES_OF_MERCURY_IN_A_HECTOPASCAL: f32 = 0.029_53;
const MILLIMETRES_PER_INCH: f32 = 25.4;
const CENTIMETRES_PER_INCH: f32 = 2.54;
const FAHRENHEIT_PER_CELSIUS: f32 = 1.8;
const FREEZING_IN_FAHRENHEIT: f32 = 32.0;
const LEAST_CHANCE_WORTH_SAYING: ZeroToOne = 0.05;
const LEAST_MARGIN_AFTER_ROUNDING: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetOfUnits {
    #[default]
    Metric,
    British,
    American,
}

impl SetOfUnits {
    pub const ALL: [SetOfUnits; 3] = [SetOfUnits::Metric, SetOfUnits::British, SetOfUnits::American];

    pub fn expected_in(country_code: &str) -> SetOfUnits {
        match country_code {
            "US" | "LR" | "BS" | "BZ" | "KY" | "PW" | "FM" | "MH" | "PR" | "GU" | "VI" => SetOfUnits::American,
            "GB" | "GG" | "JE" | "IM" => SetOfUnits::British,
            _ => SetOfUnits::Metric,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SetOfUnits::Metric => "Metric",
            SetOfUnits::British => "British",
            SetOfUnits::American => "American",
        }
    }

    pub const fn units(self) -> Units {
        match self {
            SetOfUnits::Metric => Units {
                temperature: UnitOfTemperature::Celsius,
                wind: UnitOfWind::KilometresPerHour,
                rain: UnitOfRain::Millimetres,
                pressure: UnitOfPressure::Hectopascals,
                distance: UnitOfDistance::Kilometres,
                clock: Clock::OfTwentyFourHours,
            },
            SetOfUnits::British => {
                Units { wind: UnitOfWind::MilesPerHour, distance: UnitOfDistance::Miles, ..SetOfUnits::Metric.units() }
            }
            SetOfUnits::American => Units {
                temperature: UnitOfTemperature::Fahrenheit,
                rain: UnitOfRain::Inches,
                clock: Clock::OfTwelveHours,
                ..SetOfUnits::British.units()
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitOfTemperature {
    Celsius,
    Fahrenheit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitOfWind {
    KilometresPerHour,
    MilesPerHour,
    MetresPerSecond,
    Knots,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitOfRain {
    Millimetres,
    Inches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitOfPressure {
    Hectopascals,
    InchesOfMercury,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitOfDistance {
    Kilometres,
    Miles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clock {
    OfTwentyFourHours,
    OfTwelveHours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Units {
    pub temperature: UnitOfTemperature,
    pub wind: UnitOfWind,
    pub rain: UnitOfRain,
    pub pressure: UnitOfPressure,
    pub distance: UnitOfDistance,
    pub clock: Clock,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnitsChosenOneByOne {
    #[serde(deserialize_with = "saved::if_this_version_knows_it")]
    pub temperature: Option<UnitOfTemperature>,
    #[serde(deserialize_with = "saved::if_this_version_knows_it")]
    pub wind: Option<UnitOfWind>,
    #[serde(deserialize_with = "saved::if_this_version_knows_it")]
    pub rain: Option<UnitOfRain>,
    #[serde(deserialize_with = "saved::if_this_version_knows_it")]
    pub pressure: Option<UnitOfPressure>,
    #[serde(deserialize_with = "saved::if_this_version_knows_it")]
    pub distance: Option<UnitOfDistance>,
    #[serde(deserialize_with = "saved::if_this_version_knows_it")]
    pub clock: Option<Clock>,
}

impl UnitsChosenOneByOne {
    pub fn that_turn(set: SetOfUnits, into: Units) -> UnitsChosenOneByOne {
        fn if_another<T: PartialEq>(of_the_set: T, chosen: T) -> Option<T> {
            (chosen != of_the_set).then_some(chosen)
        }
        let of_the_set = set.units();
        UnitsChosenOneByOne {
            temperature: if_another(of_the_set.temperature, into.temperature),
            wind: if_another(of_the_set.wind, into.wind),
            rain: if_another(of_the_set.rain, into.rain),
            pressure: if_another(of_the_set.pressure, into.pressure),
            distance: if_another(of_the_set.distance, into.distance),
            clock: if_another(of_the_set.clock, into.clock),
        }
    }

    pub fn over(self, set: SetOfUnits) -> Units {
        let of_the_set = set.units();
        Units {
            temperature: self.temperature.unwrap_or(of_the_set.temperature),
            wind: self.wind.unwrap_or(of_the_set.wind),
            rain: self.rain.unwrap_or(of_the_set.rain),
            pressure: self.pressure.unwrap_or(of_the_set.pressure),
            distance: self.distance.unwrap_or(of_the_set.distance),
            clock: self.clock.unwrap_or(of_the_set.clock),
        }
    }
}

impl UnitOfTemperature {
    pub const ALL: [UnitOfTemperature; 2] = [UnitOfTemperature::Celsius, UnitOfTemperature::Fahrenheit];

    pub fn name(self) -> &'static str {
        match self {
            UnitOfTemperature::Celsius => "°C",
            UnitOfTemperature::Fahrenheit => "°F",
        }
    }
}

impl UnitOfWind {
    pub const ALL: [UnitOfWind; 4] =
        [UnitOfWind::KilometresPerHour, UnitOfWind::MilesPerHour, UnitOfWind::MetresPerSecond, UnitOfWind::Knots];

    pub fn name(self) -> &'static str {
        match self {
            UnitOfWind::KilometresPerHour => "km/h",
            UnitOfWind::MilesPerHour => "mph",
            UnitOfWind::MetresPerSecond => "m/s",
            UnitOfWind::Knots => "knots",
        }
    }

    fn in_a_kilometre_per_hour(self) -> f32 {
        match self {
            UnitOfWind::KilometresPerHour => 1.0,
            UnitOfWind::MilesPerHour => MILES_PER_KILOMETRE,
            UnitOfWind::MetresPerSecond => METRES_PER_SECOND_IN_A_KILOMETRE_PER_HOUR,
            UnitOfWind::Knots => KNOTS_IN_A_KILOMETRE_PER_HOUR,
        }
    }
}

impl UnitOfRain {
    pub const ALL: [UnitOfRain; 2] = [UnitOfRain::Millimetres, UnitOfRain::Inches];

    pub fn name(self) -> &'static str {
        match self {
            UnitOfRain::Millimetres => "mm",
            UnitOfRain::Inches => "inches",
        }
    }
}

impl UnitOfPressure {
    pub const ALL: [UnitOfPressure; 2] = [UnitOfPressure::Hectopascals, UnitOfPressure::InchesOfMercury];

    pub fn name(self) -> &'static str {
        match self {
            UnitOfPressure::Hectopascals => "hPa",
            UnitOfPressure::InchesOfMercury => "inHg",
        }
    }
}

impl UnitOfDistance {
    pub const ALL: [UnitOfDistance; 2] = [UnitOfDistance::Kilometres, UnitOfDistance::Miles];

    pub fn name(self) -> &'static str {
        match self {
            UnitOfDistance::Kilometres => "km",
            UnitOfDistance::Miles => "miles",
        }
    }
}

impl Clock {
    pub const ALL: [Clock; 2] = [Clock::OfTwentyFourHours, Clock::OfTwelveHours];

    pub fn name(self) -> &'static str {
        match self {
            Clock::OfTwentyFourHours => "24 hours",
            Clock::OfTwelveHours => "12 hours",
        }
    }
}

impl Units {
    pub fn about_with_the_name_of_their_set(self) -> String {
        let name = SetOfUnits::ALL.into_iter().find(|set| set.units() == self).map_or("Your own", SetOfUnits::name);
        format!("{name}: {}", self.about())
    }

    pub fn about(self) -> String {
        format!("{}, {}, {}", self.temperature.name(), self.wind.name(), self.rain.name())
    }

    pub fn temp(self, celsius: Celsius) -> String {
        const MINUS_SIGN: &str = "−";
        let value = match self.temperature {
            UnitOfTemperature::Fahrenheit => celsius * FAHRENHEIT_PER_CELSIUS + FREEZING_IN_FAHRENHEIT,
            UnitOfTemperature::Celsius => celsius,
        };
        let value = value.round() as i32;
        format!("{}{}°", if value < 0 { MINUS_SIGN } else { "" }, value.abs())
    }

    pub fn margin(self, celsius: Celsius) -> String {
        let value = match self.temperature {
            UnitOfTemperature::Fahrenheit => celsius * FAHRENHEIT_PER_CELSIUS,
            UnitOfTemperature::Celsius => celsius,
        };
        format!("±{}°", value.round().max(LEAST_MARGIN_AFTER_ROUNDING))
    }

    pub fn wind_unit(self) -> &'static str {
        self.wind.name()
    }

    pub fn wind(self, speed: KilometresPerHour) -> String {
        format!("{:.0}", speed * self.wind.in_a_kilometre_per_hour())
    }

    pub fn wind_with_unit(self, speed: KilometresPerHour) -> String {
        format!("{} {}", self.wind(speed), self.wind_unit())
    }

    pub fn rain_unit(self) -> &'static str {
        match self.rain {
            UnitOfRain::Millimetres => "mm",
            UnitOfRain::Inches => "in",
        }
    }

    pub(crate) fn rain_rounded(self, amount: Millimetres) -> Rounded {
        match self.rain {
            UnitOfRain::Millimetres => Rounded { value: amount, decimals: 1 },
            UnitOfRain::Inches => Rounded { value: amount / MILLIMETRES_PER_INCH, decimals: 2 },
        }
    }

    pub fn rain_number(self, amount: Millimetres) -> String {
        self.rain_rounded(amount).to_string()
    }

    pub(crate) fn rain_rounded_where_room_is_short(self, amount: Millimetres) -> Rounded {
        const MOST_WITH_A_PART_OF_A_MILLIMETRE: Millimetres = 9.95;
        match self.rain {
            UnitOfRain::Millimetres if amount >= MOST_WITH_A_PART_OF_A_MILLIMETRE => {
                Rounded { value: amount, decimals: 0 }
            }
            UnitOfRain::Millimetres | UnitOfRain::Inches => self.rain_rounded(amount),
        }
    }

    pub fn rain(self, amount: Millimetres) -> String {
        format!("{} {}", self.rain_number(amount), self.rain_unit())
    }

    fn rain_rounded_in_short(self, amount: Millimetres) -> Rounded {
        match self.rain {
            UnitOfRain::Millimetres => Rounded { value: amount, decimals: 0 },
            UnitOfRain::Inches => Rounded { value: amount / MILLIMETRES_PER_INCH, decimals: 1 },
        }
    }

    pub(crate) fn rain_in_short_if_more_than_nothing(self, amount: Millimetres) -> Option<String> {
        self.rain_rounded_in_short(amount).if_more_than_nothing().map(|number| self.rain_in_short_with(&number))
    }

    pub fn rain_in_short(self, amount: Millimetres) -> String {
        self.rain_in_short_with(&self.rain_rounded_in_short(amount).to_string())
    }

    fn rain_in_short_with(self, number: &str) -> String {
        match self.rain {
            UnitOfRain::Millimetres => format!("{number} mm"),
            UnitOfRain::Inches => format!("{number}\""),
        }
    }

    pub fn snow_unit(self) -> &'static str {
        match self.rain {
            UnitOfRain::Millimetres => "cm",
            UnitOfRain::Inches => "in",
        }
    }

    pub(crate) fn snow_rounded(self, depth: Centimetres) -> Rounded {
        let depth = match self.rain {
            UnitOfRain::Millimetres => depth,
            UnitOfRain::Inches => depth / CENTIMETRES_PER_INCH,
        };
        Rounded { value: depth, decimals: 1 }
    }

    pub fn snow_number(self, depth: Centimetres) -> String {
        self.snow_rounded(depth).to_string()
    }

    pub fn snow(self, depth: Centimetres) -> String {
        format!("{} {}", self.snow_number(depth), self.snow_unit())
    }

    pub fn pressure_unit(self) -> &'static str {
        self.pressure.name()
    }

    pub fn pressure_number(self, pressure: Hectopascals) -> String {
        match self.pressure {
            UnitOfPressure::Hectopascals => format!("{pressure:.0}"),
            UnitOfPressure::InchesOfMercury => format!("{:.2}", pressure * INCHES_OF_MERCURY_IN_A_HECTOPASCAL),
        }
    }

    pub fn pressure(self, pressure: Hectopascals) -> String {
        format!("{} {}", self.pressure_number(pressure), self.pressure_unit())
    }

    pub fn distance_unit(self) -> &'static str {
        self.distance.name()
    }

    pub fn distance_number(self, distance: Kilometres) -> String {
        let distance = match self.distance {
            UnitOfDistance::Kilometres => distance,
            UnitOfDistance::Miles => distance * MILES_PER_KILOMETRE,
        };
        format!("{distance:.0}")
    }

    pub fn distance(self, distance: Kilometres) -> String {
        format!("{} {}", self.distance_number(distance), self.distance_unit())
    }

    pub fn clock(self, hour_of_day: f32) -> String {
        const MINUTES_IN_A_DAY: u32 = 24 * 60;
        let minutes = (hour_of_day * 60.0).round() as u32 % MINUTES_IN_A_DAY;
        let (h, m) = (minutes / 60, minutes % 60);
        match self.clock {
            Clock::OfTwentyFourHours => format!("{h:02}:{m:02}"),
            Clock::OfTwelveHours => {
                let (on_a_dial, half) = ((h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" });
                if m == 0 { format!("{on_a_dial} {half}") } else { format!("{on_a_dial}:{m:02} {half}") }
            }
        }
    }
}

pub fn percent(share: ZeroToOne) -> String {
    format!("{:.0}%", share * 100.0)
}

pub fn chance_worth_saying(chance: Option<ZeroToOne>) -> Option<String> {
    chance.filter(|&chance| chance >= LEAST_CHANCE_WORTH_SAYING).map(percent)
}

pub fn compass(direction: DegreesFromNorth) -> &'static str {
    const NAMES: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    const DEGREES_EACH: f32 = 360.0 / NAMES.len() as f32;
    NAMES[(direction.rem_euclid(360.0) / DEGREES_EACH).round() as usize % NAMES.len()]
}

pub fn initials_of_the_compass(direction: DegreesFromNorth) -> String {
    compass(direction).split('-').filter_map(|part| part.chars().next()).flat_map(char::to_uppercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRIC: Units = SetOfUnits::Metric.units();
    const BRITISH: Units = SetOfUnits::British.units();
    const AMERICAN: Units = SetOfUnits::American.units();

    #[test]
    fn converts() {
        assert_eq!(METRIC.temp(-0.4), "0°");
        assert_eq!(METRIC.temp(-3.0), "−3°");
        assert_eq!(AMERICAN.temp(-40.0), "−40°");
        assert_eq!(METRIC.margin(0.4), "±1°");
        assert_eq!(AMERICAN.margin(2.0), "±4°");
        assert_eq!(BRITISH.wind(100.0), "62");
        assert_eq!(AMERICAN.clock(0.0), "12 AM");
        assert_eq!(AMERICAN.clock(13.5), "1:30 PM");
        assert_eq!(METRIC.clock(23.999), "00:00");
        assert_eq!(compass(350.0), "north");
        assert_eq!(compass(-90.0), "west");
    }

    #[test]
    fn an_amount_is_nothing_exactly_when_it_is_written_as_nothing() {
        let is_written_as_nothing = |words: &str| !words.contains(|digit: char| matches!(digit, '1'..='9'));
        for units in [METRIC, AMERICAN] {
            for hundredths in 0..200 {
                let amount = hundredths as f32 / 100.0;
                for rounded in
                    [units.rain_rounded(amount), units.snow_rounded(amount), units.rain_rounded_in_short(amount)]
                {
                    let words = rounded.to_string();
                    assert_eq!(rounded.if_more_than_nothing().is_none(), is_written_as_nothing(&words), "{words}");
                }
            }
        }
        assert_eq!(METRIC.rain_in_short_if_more_than_nothing(0.5), None);
        assert_eq!(METRIC.rain_in_short_if_more_than_nothing(0.51).as_deref(), Some("1 mm"));
    }

    #[test]
    fn units_of_no_set_convert() {
        let of_a_sailor = Units { wind: UnitOfWind::Knots, ..METRIC };
        assert_eq!(of_a_sailor.wind_with_unit(100.0), "54 knots");
        assert_eq!(Units { wind: UnitOfWind::MetresPerSecond, ..METRIC }.wind_with_unit(36.0), "10 m/s");
        assert_eq!(Units { pressure: UnitOfPressure::InchesOfMercury, ..AMERICAN }.pressure(1013.25), "29.92 inHg");
        assert_eq!(AMERICAN.pressure(1013.25), "1013 hPa");
    }

    #[test]
    fn a_set_says_what_it_said_before_units_were_chosen_one_by_one() {
        let about = SetOfUnits::ALL.map(|set| set.units().about());
        assert_eq!(about, ["°C, km/h, mm", "°C, mph, mm", "°F, mph, inches"]);
    }

    #[test]
    fn units_of_no_set_are_called_your_own() {
        let of_a_sailor = Units { wind: UnitOfWind::Knots, ..SetOfUnits::Metric.units() };
        assert_eq!(of_a_sailor.about_with_the_name_of_their_set(), "Your own: °C, knots, mm");
        let british = SetOfUnits::British.units();
        assert_eq!(british.about_with_the_name_of_their_set(), "British: °C, mph, mm");
    }

    #[test]
    fn only_units_that_are_not_of_the_set_are_kept_and_one_of_a_later_version_is_left_out_alone() {
        let chosen = Units { wind: UnitOfWind::Knots, clock: Clock::OfTwelveHours, ..METRIC };
        let one_by_one = UnitsChosenOneByOne::that_turn(SetOfUnits::Metric, chosen);
        let only_these = UnitsChosenOneByOne {
            wind: Some(UnitOfWind::Knots),
            clock: Some(Clock::OfTwelveHours),
            ..Default::default()
        };
        assert_eq!(one_by_one, only_these);
        assert_eq!(one_by_one.over(SetOfUnits::Metric), chosen);
        let saved = r#"{"wind": "Beaufort", "clock": "OfTwelveHours", "rain": null}"#;
        let read: UnitsChosenOneByOne = serde_json::from_str(saved).unwrap();
        assert_eq!(read, UnitsChosenOneByOne { clock: Some(Clock::OfTwelveHours), ..Default::default() });
    }
}

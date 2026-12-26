use serde::{Deserialize, Serialize};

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

const MILES_PER_KILOMETRE: f32 = 0.621_371;
const MILLIMETRES_PER_INCH: f32 = 25.4;
const CENTIMETRES_PER_INCH: f32 = 2.54;
const FAHRENHEIT_PER_CELSIUS: f32 = 1.8;
const FREEZING_IN_FAHRENHEIT: f32 = 32.0;
const LEAST_CHANCE_WORTH_SAYING: ZeroToOne = 0.05;
const LEAST_MARGIN_AFTER_ROUNDING: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Units {
    #[default]
    Metric,
    British,
    American,
}

impl Units {
    pub const ALL: [Units; 3] = [Units::Metric, Units::British, Units::American];

    pub fn expected_in(country_code: &str) -> Units {
        match country_code {
            "US" | "LR" | "BS" | "BZ" | "KY" | "PW" | "FM" | "MH" | "PR" | "GU" | "VI" => Units::American,
            "GB" | "GG" | "JE" | "IM" => Units::British,
            _ => Units::Metric,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Units::Metric => "Metric",
            Units::British => "British",
            Units::American => "American",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Units::Metric => "°C, km/h, mm",
            Units::British => "°C, mph, mm",
            Units::American => "°F, mph, inches",
        }
    }

    pub fn temp(self, celsius: Celsius) -> String {
        const MINUS_SIGN: &str = "−";
        let value = match self {
            Units::American => celsius * FAHRENHEIT_PER_CELSIUS + FREEZING_IN_FAHRENHEIT,
            Units::Metric | Units::British => celsius,
        };
        let value = value.round() as i32;
        format!("{}{}°", if value < 0 { MINUS_SIGN } else { "" }, value.abs())
    }

    pub fn margin(self, celsius: Celsius) -> String {
        format!("±{}", self.degrees_of_a_margin(celsius))
    }

    pub fn margin_in_words(self, celsius: Celsius) -> String {
        format!("within {}", self.degrees_of_a_margin(celsius))
    }

    fn degrees_of_a_margin(self, celsius: Celsius) -> String {
        let value = if self == Units::American { celsius * FAHRENHEIT_PER_CELSIUS } else { celsius };
        format!("{}°", value.round().max(LEAST_MARGIN_AFTER_ROUNDING))
    }

    pub fn wind_unit(self) -> &'static str {
        if self == Units::Metric { "km/h" } else { "mph" }
    }

    pub fn wind(self, speed: KilometresPerHour) -> String {
        format!("{:.0}", if self == Units::Metric { speed } else { speed * MILES_PER_KILOMETRE })
    }

    pub fn wind_with_unit(self, speed: KilometresPerHour) -> String {
        format!("{} {}", self.wind(speed), self.wind_unit())
    }

    pub fn rain_unit(self) -> &'static str {
        if self == Units::American { "in" } else { "mm" }
    }

    pub fn rain_number(self, amount: Millimetres) -> String {
        if self == Units::American { format!("{:.2}", amount / MILLIMETRES_PER_INCH) } else { format!("{amount:.1}") }
    }

    pub fn rain(self, amount: Millimetres) -> String {
        format!("{} {}", self.rain_number(amount), self.rain_unit())
    }

    pub fn rain_in_short(self, amount: Millimetres) -> String {
        if self == Units::American {
            format!("{:.1}\"", amount / MILLIMETRES_PER_INCH)
        } else {
            format!("{amount:.0} mm")
        }
    }

    pub fn snow_unit(self) -> &'static str {
        if self == Units::American { "in" } else { "cm" }
    }

    pub fn snow(self, depth: Centimetres) -> String {
        let depth = if self == Units::American { depth / CENTIMETRES_PER_INCH } else { depth };
        format!("{depth:.1} {}", self.snow_unit())
    }

    pub fn distance_unit(self) -> &'static str {
        if self == Units::Metric { "km" } else { "miles" }
    }

    pub fn distance_number(self, distance: Kilometres) -> String {
        format!("{:.0}", if self == Units::Metric { distance } else { distance * MILES_PER_KILOMETRE })
    }

    pub fn distance(self, distance: Kilometres) -> String {
        format!("{} {}", self.distance_number(distance), self.distance_unit())
    }

    pub fn clock(self, hour_of_day: f32) -> String {
        const MINUTES_IN_A_DAY: u32 = 24 * 60;
        let minutes = (hour_of_day * 60.0).round() as u32 % MINUTES_IN_A_DAY;
        let (h, m) = (minutes / 60, minutes % 60);
        if self != Units::American {
            return format!("{h:02}:{m:02}");
        }
        let (on_a_dial, half) = ((h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" });
        if m == 0 { format!("{on_a_dial} {half}") } else { format!("{on_a_dial}:{m:02} {half}") }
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

    #[test]
    fn converts() {
        assert_eq!(Units::Metric.temp(-0.4), "0°");
        assert_eq!(Units::Metric.temp(-3.0), "−3°");
        assert_eq!(Units::American.temp(-40.0), "−40°");
        assert_eq!(Units::Metric.margin(0.4), "±1°");
        assert_eq!(Units::American.margin(2.0), "±4°");
        assert_eq!(Units::British.wind(100.0), "62");
        assert_eq!(Units::American.clock(0.0), "12 AM");
        assert_eq!(Units::American.clock(13.5), "1:30 PM");
        assert_eq!(Units::Metric.clock(23.999), "00:00");
        assert_eq!(compass(350.0), "north");
        assert_eq!(compass(-90.0), "west");
    }
}

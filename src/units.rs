//! Turns the app's °C, km/h, mm, cm and km into what the user picked.

use serde::{Deserialize, Serialize};

/// A ready-made set of units. Three cover nearly everybody without a page of switches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Units {
    #[default]
    Metric,
    British,
    American,
}

impl Units {
    pub const ALL: [Units; 3] = [Units::Metric, Units::British, Units::American];

    /// What people in a country expect.
    pub fn of_country(code: &str) -> Units {
        match code {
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

    /// A rounded temperature with a true minus sign, such as `−3°`.
    pub fn temp(self, celsius: f32) -> String {
        let value = if self == Units::American { celsius * 1.8 + 32.0 } else { celsius };
        let value = value.round() as i32;
        format!("{}{}°", if value < 0 { "−" } else { "" }, value.abs())
    }

    /// How far off a temperature may be, such as `±2°`. Never less than a degree, since
    /// temperatures are rounded.
    pub fn margin(self, celsius: f32) -> String {
        let value = if self == Units::American { celsius * 1.8 } else { celsius };
        format!("±{}°", value.round().max(1.0))
    }

    pub fn wind_unit(self) -> &'static str {
        if self == Units::Metric { "km/h" } else { "mph" }
    }

    /// Wind speed without its unit.
    pub fn wind(self, kmh: f32) -> String {
        format!("{:.0}", if self == Units::Metric { kmh } else { kmh * 0.621_371 })
    }

    pub fn rain(self, mm: f32) -> String {
        if self == Units::American { format!("{:.2} in", mm / 25.4) } else { format!("{mm:.1} mm") }
    }

    pub fn snow(self, cm: f32) -> String {
        if self == Units::American { format!("{:.1} in", cm / 2.54) } else { format!("{cm:.1} cm") }
    }

    pub fn distance(self, km: f32) -> String {
        if self == Units::Metric { format!("{km:.0} km") } else { format!("{:.0} miles", km * 0.621_371) }
    }

    /// A time of day from local hours: `18:00`, or `6 PM` for Americans.
    pub fn clock(self, hour: f32) -> String {
        let minutes = (hour * 60.0).round() as u32 % 1440;
        let (h, m) = (minutes / 60, minutes % 60);
        if self != Units::American {
            return format!("{h:02}:{m:02}");
        }
        let (twelve, half) = ((h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" });
        if m == 0 { format!("{twelve} {half}") } else { format!("{twelve}:{m:02} {half}") }
    }
}

/// A direction in words, such as `north west`.
pub fn compass(degrees: f32) -> &'static str {
    const NAMES: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    NAMES[(degrees.rem_euclid(360.0) / 45.0).round() as usize % 8]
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

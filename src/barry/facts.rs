use crate::units::Units;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub temp: String,
    pub feels: String,
    pub high: String,
    pub low: String,
    pub end: String,
    pub start: String,
    pub back: String,
    pub peak: String,
    pub heavy: String,
    pub gust: String,
    pub dry: String,
    pub wet: String,
}

impl Facts {
    pub fn made_up_to_show_every_line(units: Units) -> Facts {
        Facts {
            temp: units.temp(4.0),
            feels: units.temp(1.0),
            high: units.temp(12.0),
            low: units.temp(-2.0),
            end: units.clock(18.0),
            start: units.clock(15.0),
            back: units.clock(4.0),
            peak: units.clock(16.0),
            heavy: units.clock(5.0),
            gust: units.wind_with_unit(80.0),
            dry: "Thursday".into(),
            wet: "Saturday".into(),
        }
    }

    fn known(&self, word: &str) -> Option<&str> {
        let value = match word {
            "temp" => &self.temp,
            "feels" => &self.feels,
            "high" => &self.high,
            "low" => &self.low,
            "end" => &self.end,
            "start" => &self.start,
            "back" => &self.back,
            "peak" => &self.peak,
            "heavy" => &self.heavy,
            "gust" => &self.gust,
            "dry" => &self.dry,
            "wet" => &self.wet,
            _ => return None,
        };
        (!value.is_empty()).then_some(value.as_str())
    }

    pub fn fill(&self, line: &str) -> Option<String> {
        let mut out = String::with_capacity(line.len());
        let mut rest = line;
        while let Some((before, after)) = rest.split_once('{') {
            let (word, after) = after.split_once('}')?;
            out.push_str(before);
            out.push_str(self.known(word)?);
            rest = after;
        }
        out.push_str(rest);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_given_up_when_one_of_its_facts_is_missing() {
        let facts = Facts { temp: "4°".into(), ..Facts::default() };
        assert_eq!(facts.fill("Only {temp}. Lovely.").as_deref(), Some("Only 4°. Lovely."));
        assert_eq!(facts.fill("{temp}, dry from {end}."), None);
        assert_eq!(facts.fill("{nonsense}"), None);
    }
}

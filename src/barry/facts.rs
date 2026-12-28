#[cfg(test)]
use crate::units::Units;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub temp: String,
    pub feels: String,
    pub high: String,
    pub low: String,
    pub end: Option<String>,
    pub start: Option<String>,
    pub peak: String,
    pub heavy: Option<String>,
    pub gust: Option<String>,
}

impl Facts {
    #[cfg(test)]
    pub fn made_up_to_show_every_line(units: Units) -> Facts {
        Facts {
            temp: units.temp(4.0),
            feels: units.temp(1.0),
            high: units.temp(12.0),
            low: units.temp(-2.0),
            end: Some(units.clock(18.0)),
            start: Some(units.clock(15.0)),
            peak: units.clock(16.0),
            heavy: Some(units.clock(5.0)),
            gust: Some(units.wind_with_unit(80.0)),
        }
    }

    fn known(&self, word: &str) -> Option<&str> {
        match word {
            "temp" => Some(&self.temp),
            "feels" => Some(&self.feels),
            "high" => Some(&self.high),
            "low" => Some(&self.low),
            "peak" => Some(&self.peak),
            "end" => self.end.as_deref(),
            "start" => self.start.as_deref(),
            "heavy" => self.heavy.as_deref(),
            "gust" => self.gust.as_deref(),
            _ => None,
        }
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

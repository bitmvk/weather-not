use crate::net::Error;
use crate::place::Place;
use crate::store;
use crate::weather::Source;
use serde::{Deserialize, Serialize};

const FILE_FOR_THE_WIDGETS: &str = "widget_failures.json";

type KeyOfAPlace = String;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Failures(Vec<(KeyOfAPlace, Source, Error)>);

impl Failures {
    pub fn read_those_of_the_widgets() -> Failures {
        store::read(FILE_FOR_THE_WIDGETS).unwrap_or_default()
    }

    pub fn save_for_the_widgets(&self) {
        store::write(FILE_FOR_THE_WIDGETS, self);
    }

    pub fn of(&self, place: &Place, source: Source) -> Option<&Error> {
        let key = place.key();
        self.0.iter().find(|(other, from, _)| *other == key && *from == source).map(|(_, _, error)| error)
    }

    pub fn note(&mut self, place: &Place, source: Source, error: Error) {
        self.forget(place, source);
        self.0.push((place.key(), source, error));
    }

    pub fn forget(&mut self, place: &Place, source: Source) {
        let key = place.key();
        self.0.retain(|(other, from, _)| *other != key || *from != source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place;

    #[test]
    fn a_failure_counts_only_for_its_own_place_and_source() {
        let town = place::nearest_built_in_town(55.86, -4.25).unwrap();
        let elsewhere = Place { lat: 1.0, ..town.clone() };
        let mut failures = Failures::default();
        failures.note(&town, Source::OpenMeteo, Error::Offline("no route".into()));
        failures.note(&town, Source::OpenMeteo, Error::NotCovered);
        assert_eq!(failures.of(&town, Source::OpenMeteo), Some(&Error::NotCovered), "the last one counts");
        assert_eq!(failures.of(&town, Source::MetNorway), None);
        assert_eq!(failures.of(&elsewhere, Source::OpenMeteo), None);
        let read: Failures = serde_json::from_str(&serde_json::to_string(&failures).unwrap()).unwrap();
        assert_eq!(read, failures, "lost in the file");
        failures.forget(&town, Source::OpenMeteo);
        assert_eq!(failures, Failures::default());
    }
}

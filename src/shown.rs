use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    FeelsLike,
    ChanceOfRain,
    AmountOfRain,
    Wind,
    Gusts,
    Humidity,
    DewPoint,
    Uv,
    Cloud,
    Pressure,
    Visibility,
    LikelyRange,
    AirQuality,
    Daylight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceForFacts {
    TheHours,
    AnOpenHour,
    BelowTheWeek,
    ADaysPage,
}

impl PlaceForFacts {
    #[cfg(test)]
    pub const ALL: [PlaceForFacts; 4] =
        [PlaceForFacts::TheHours, PlaceForFacts::AnOpenHour, PlaceForFacts::BelowTheWeek, PlaceForFacts::ADaysPage];

    pub const fn facts_from_the_most_usual_on(self) -> &'static [Fact] {
        use Fact::*;
        match self {
            PlaceForFacts::TheHours => &[
                FeelsLike,
                ChanceOfRain,
                Wind,
                AmountOfRain,
                Gusts,
                Humidity,
                DewPoint,
                Uv,
                Cloud,
                Pressure,
                Visibility,
                LikelyRange,
            ],
            PlaceForFacts::AnOpenHour => &[Gusts, Humidity, Uv, Cloud, DewPoint, Pressure, Visibility, Wind, FeelsLike],
            PlaceForFacts::BelowTheWeek => {
                &[Humidity, DewPoint, Uv, AirQuality, Pressure, Visibility, Gusts, Cloud, Daylight, Wind]
            }
            PlaceForFacts::ADaysPage => {
                &[Humidity, Uv, Gusts, Daylight, Cloud, LikelyRange, Pressure, DewPoint, Wind, AmountOfRain]
            }
        }
    }

    fn facts_that_may_be_usual(self) -> &'static [Fact] {
        let all = self.facts_from_the_most_usual_on();
        match self {
            PlaceForFacts::TheHours => &all[..self.usual_number()],
            PlaceForFacts::AnOpenHour => {
                let wind_and_feels_like_are_in_its_row = 2;
                &all[..all.len() - wind_and_feels_like_are_in_its_row]
            }
            PlaceForFacts::BelowTheWeek | PlaceForFacts::ADaysPage => all,
        }
    }

    pub fn usual_number(self) -> usize {
        match self {
            PlaceForFacts::TheHours => 3,
            PlaceForFacts::AnOpenHour => 5,
            PlaceForFacts::BelowTheWeek | PlaceForFacts::ADaysPage => 6,
        }
    }

    pub const fn most(self) -> usize {
        match self {
            PlaceForFacts::TheHours => 4,
            PlaceForFacts::AnOpenHour => 6,
            PlaceForFacts::BelowTheWeek | PlaceForFacts::ADaysPage => self.facts_from_the_most_usual_on().len(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum FactsToShow {
    #[default]
    TheUsual,
    Chosen(Vec<Fact>),
}

impl Serialize for FactsToShow {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let chosen = match self {
            FactsToShow::TheUsual => None,
            FactsToShow::Chosen(facts) => Some(facts),
        };
        chosen.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for FactsToShow {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<FactsToShow, D::Error> {
        let saved: Option<Vec<SavedFact>> = Deserialize::deserialize(deserializer)?;
        Ok(saved.map_or(FactsToShow::TheUsual, |facts| {
            FactsToShow::Chosen(facts.into_iter().filter_map(SavedFact::known).collect())
        }))
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SavedFact {
    Known(Fact),
    OfALaterVersion(IgnoredAny),
}

impl SavedFact {
    fn known(self) -> Option<Fact> {
        match self {
            SavedFact::Known(fact) => Some(fact),
            SavedFact::OfALaterVersion(IgnoredAny) => None,
        }
    }
}

pub fn fact_if_this_version_knows_it<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Fact>, D::Error> {
    let saved: Option<SavedFact> = Deserialize::deserialize(deserializer)?;
    Ok(saved.and_then(SavedFact::known))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shown {
    pub in_the_hours: FactsToShow,
    pub in_an_open_hour: FactsToShow,
    pub below_the_week: FactsToShow,
    pub on_a_days_page: FactsToShow,
}

impl Shown {
    pub const THE_USUAL: &Shown = &Shown {
        in_the_hours: FactsToShow::TheUsual,
        in_an_open_hour: FactsToShow::TheUsual,
        below_the_week: FactsToShow::TheUsual,
        on_a_days_page: FactsToShow::TheUsual,
    };

    pub fn at(&self, place: PlaceForFacts) -> &FactsToShow {
        match place {
            PlaceForFacts::TheHours => &self.in_the_hours,
            PlaceForFacts::AnOpenHour => &self.in_an_open_hour,
            PlaceForFacts::BelowTheWeek => &self.below_the_week,
            PlaceForFacts::ADaysPage => &self.on_a_days_page,
        }
    }

    pub fn known_facts<T>(&self, place: PlaceForFacts, if_known: impl Fn(Fact) -> Option<T>) -> Vec<T> {
        match self.at(place) {
            FactsToShow::TheUsual => {
                let usual = place.facts_that_may_be_usual().iter();
                usual.filter_map(|&fact| if_known(fact)).take(place.usual_number()).collect()
            }
            FactsToShow::Chosen(facts) => {
                let possible = place.facts_from_the_most_usual_on();
                let chosen = facts.iter().filter(|fact| possible.contains(fact)).take(place.most());
                chosen.filter_map(|&fact| if_known(fact)).collect()
            }
        }
    }

    pub fn most_facts(&self, place: PlaceForFacts) -> usize {
        match self.at(place) {
            FactsToShow::TheUsual => place.usual_number(),
            FactsToShow::Chosen(facts) => facts.len().min(place.most()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> FactsToShow {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_fact_of_a_later_version_is_left_out_alone() {
        assert_eq!(read(r#"["Wind", "Pollen", {"Moon": 3}, "Uv"]"#), FactsToShow::Chosen(vec![Fact::Wind, Fact::Uv]));
    }

    #[test]
    fn nothing_chosen_and_nothing_wanted_are_saved_apart() {
        for facts in [FactsToShow::TheUsual, FactsToShow::Chosen(vec![]), FactsToShow::Chosen(vec![Fact::Cloud])] {
            assert_eq!(read(&serde_json::to_string(&facts).unwrap()), facts);
        }
    }

    #[test]
    fn the_usual_facts_give_way_to_the_next_known_one() {
        let known = |fact| (fact != Fact::Gusts && fact != Fact::Uv).then_some(fact);
        let facts = Shown::THE_USUAL.known_facts(PlaceForFacts::AnOpenHour, known);
        assert_eq!(facts, [Fact::Humidity, Fact::Cloud, Fact::DewPoint, Fact::Pressure, Fact::Visibility]);
    }

    #[test]
    fn chosen_facts_keep_their_order_and_an_unknown_one_leaves_no_hole() {
        let in_an_open_hour = FactsToShow::Chosen(vec![Fact::Wind, Fact::Uv, Fact::Humidity]);
        let shown = Shown { in_an_open_hour, ..Shown::default() };
        let facts = shown.known_facts(PlaceForFacts::AnOpenHour, |fact| (fact != Fact::Uv).then_some(fact));
        assert_eq!(facts, [Fact::Wind, Fact::Humidity]);
    }

    #[test]
    fn a_place_never_shows_more_than_it_has_room_for_or_a_fact_it_does_not_have() {
        let everything = || {
            FactsToShow::Chosen([&[Fact::AirQuality], PlaceForFacts::TheHours.facts_from_the_most_usual_on()].concat())
        };
        let shown = Shown {
            in_the_hours: everything(),
            in_an_open_hour: everything(),
            below_the_week: everything(),
            on_a_days_page: everything(),
        };
        for place in PlaceForFacts::ALL {
            let facts = shown.known_facts(place, Some);
            assert!(facts.len() <= place.most(), "{place:?}");
            assert!(facts.iter().all(|fact| place.facts_from_the_most_usual_on().contains(fact)), "{place:?}");
        }
    }

    #[test]
    fn no_place_offers_a_fact_twice() {
        for place in PlaceForFacts::ALL {
            let facts = place.facts_from_the_most_usual_on();
            let is_first = |(i, fact): (usize, &Fact)| !facts[..i].contains(fact);
            assert!(facts.iter().enumerate().all(is_first), "{place:?}");
            assert!(place.usual_number() <= place.most() && place.most() <= facts.len(), "{place:?}");
        }
    }
}

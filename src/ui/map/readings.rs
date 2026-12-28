use super::Map;
use super::downloads::Reading;
use super::painter::On;
use super::stills::WeatherAtHand;
use crate::map::world::Canvas;
use crate::map::{Element, Kind, Layer, Layers};
use crate::units::UnixSeconds;
use crate::weather::HOUR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    WaitsForIt,
    GoesOnWithoutIt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WantedReading {
    pub element: Element,
    pub time: UnixSeconds,
    pub play: Play,
}

impl Map {
    pub(super) fn readings_wanted(
        &self,
        on: On,
        kind: Kind,
        layers: Layers,
        time: UnixSeconds,
    ) -> impl Iterator<Item = WantedReading> + use<'_> {
        let own = kind.made_of().iter().map(move |&element| WantedReading { element, time, play: Play::WaitsForIt });
        own.chain(self.extras(on, kind, layers, time))
    }

    pub(super) fn extras(
        &self,
        on: On,
        kind: Kind,
        layers: Layers,
        time: UnixSeconds,
    ) -> impl Iterator<Item = WantedReading> + use<'_> {
        let topic = kind.topic();
        let has_room_for_city_temps = on == On::Picture && self.has_room_for_city_temps();
        let wanted = [
            (Element::Clouds, layers.has(Layer::Clouds, topic)),
            (Element::Wind, layers.has(Layer::Wind, topic) && kind != Kind::Wind),
            (Element::Temperature, layers.temps && has_room_for_city_temps && !kind.is_degrees()),
        ];
        wanted
            .into_iter()
            .filter(|&(element, is_wanted)| is_wanted && !self.stock.index.times(element).is_empty())
            .map(move |(element, _)| self.extra(on, element, time))
    }

    fn extra(&self, on: On, element: Element, time: UnixSeconds) -> WantedReading {
        let is_playing = self.tape.is_playing();
        let is_the_wind_of_the_world = on == On::Atlas && element == Element::Wind;
        if is_the_wind_of_the_world {
            let time = if is_playing { self.time_of_the_wind_from_afar(time) } else { time };
            return WantedReading { element, time, play: Play::GoesOnWithoutIt };
        }
        let would_show_twice_between_frames = element.moves_on_between_frames() && !is_playing;
        let time = if would_show_twice_between_frames { self.stock.index.times(element).stop_near(time) } else { time };
        WantedReading { element, time, play: Play::WaitsForIt }
    }

    pub(super) fn time_of_the_wind_from_afar(&self, time: UnixSeconds) -> UnixSeconds {
        const RARELY_AS_IT_IS_LARGE: i64 = 12 * HOUR;
        let nearest = (time + RARELY_AS_IT_IS_LARGE / 2).div_euclid(RARELY_AS_IT_IS_LARGE) * RARELY_AS_IT_IS_LARGE;
        self.stock.index.times(Element::Wind).stop_near(nearest)
    }

    pub(super) fn at_hand(
        &self,
        on: On,
        canvas: &Canvas,
        kind: Kind,
        layers: Layers,
        time: UnixSeconds,
    ) -> Option<WeatherAtHand> {
        let known = || self.print(on).weather();
        let own = kind.made_of().iter().map(|&element| self.stock.reading(element, time)).collect();
        let known_of_this_kind = known().filter(|known| known.kind == kind).map(|known| known.own.clone());
        let own = self.covered_or_else(own, known_of_this_kind.collect(), canvas)?;
        let extras = self.extras(on, kind, layers, time).filter_map(|WantedReading { element, time, .. }| {
            let known = known().filter_map(|known| known.extra(element)).map(|known| vec![known.clone()]);
            self.covered_or_else(vec![self.stock.reading(element, time)], known.collect(), canvas)
        });
        let extras = extras.flatten().collect();
        Some(self.counted(kind, own, extras, canvas))
    }

    fn counted(&self, kind: Kind, own: Vec<Reading>, extras: Vec<Reading>, canvas: &Canvas) -> WeatherAtHand {
        let count = |reading: &Reading| self.stock.count_if_covered(std::slice::from_ref(reading), canvas);
        let pieces = own.iter().chain(&extras).filter_map(count).sum();
        WeatherAtHand { kind, own, extras, pieces }
    }

    fn covered_or_else(&self, wanted: Vec<Reading>, known: Vec<Vec<Reading>>, canvas: &Canvas) -> Option<Vec<Reading>> {
        let pieces_of = |readings: &Vec<Reading>| self.stock.count_if_covered(readings, canvas);
        let is_of_the_same_times = |known: &Vec<Reading>| {
            known.iter().map(|reading| reading.time).eq(wanted.iter().map(|reading| reading.time))
        };
        let Some(pieces) = pieces_of(&wanted) else {
            return known.into_iter().find(|known| pieces_of(known).is_some());
        };
        let is_sharper = |known: &Vec<Reading>| is_of_the_same_times(known) && pieces_of(known) > Some(pieces);
        let sharper = known.iter().find(|known| is_sharper(known)).cloned();
        Some(sharper.unwrap_or(wanted))
    }
}

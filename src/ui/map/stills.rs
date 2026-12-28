use super::breeze::Flow;
use super::downloads::Reading;
use crate::map::world::{Canvas, Point};
use crate::map::{Element, Fields, Kind, Moment, Number, PackedMoment, Style, Texels, Unreadable, paint_weather};
use crate::units::UnixSeconds;

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherAtHand {
    pub kind: Kind,
    pub own: Vec<Reading>,
    pub extras: Vec<Reading>,
    pub pieces: usize,
}

impl WeatherAtHand {
    pub fn time(&self) -> UnixSeconds {
        self.own.first().expect("weather is made of something").time
    }

    pub fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.own.iter().chain(&self.extras)
    }

    pub fn times(&self) -> impl Iterator<Item = (Element, UnixSeconds)> {
        self.readings().map(|reading| (reading.element, reading.time))
    }

    pub fn extra(&self, element: Element) -> Option<&Reading> {
        self.extras.iter().find(|reading| reading.element == element)
    }
}

#[derive(Clone, Copy)]
pub struct Between<T> {
    pub first: T,
    pub next: T,
    pub part_of_the_next: f32,
}

impl<T: Copy> Between<T> {
    pub fn only(first: T) -> Between<T> {
        Between { first, next: first, part_of_the_next: 0.0 }
    }

    pub fn map<U>(self, of: impl Fn(T) -> Option<U>) -> Option<Between<U>> {
        let Between { first, next, part_of_the_next } = self;
        Some(Between { first: of(first)?, next: of(next)?, part_of_the_next })
    }
}

pub struct Still {
    canvas: Canvas,
    style: Style,
    pub weather: WeatherAtHand,
    moments: Vec<(Element, Moment)>,
    flow: Option<Flow>,
    pub picture: Texels,
}

pub struct StillToPaint {
    pub canvas: Canvas,
    pub style: Style,
    pub weather: WeatherAtHand,
    pub packed: Vec<(Element, PackedMoment)>,
}

fn find(moments: &[(Element, Moment)], element: Element) -> Option<&Moment> {
    moments.iter().find(|(known, _)| *known == element).map(|(_, moment)| moment)
}

fn find_all(moments: &[(Element, Moment)], kind: Kind) -> Option<Vec<&Moment>> {
    kind.made_of().iter().map(|&element| find(moments, element)).collect()
}

impl StillToPaint {
    pub fn paint(self, fields: &Fields, unreadable: &mut Vec<Unreadable>) -> Still {
        const PIXELS_TO_A_POINT: f32 = 1.0;
        let StillToPaint { canvas, style, weather, packed } = self;
        let mut moments = Vec::new();
        for (element, packed) in packed {
            match fields.unpack(&packed) {
                Ok(moment) => moments.push((element, moment)),
                Err(error) => unreadable.push(error),
            }
        }
        let own = find_all(&moments, weather.kind);
        let map = own.as_ref().map(|own| (weather.kind, own.as_slice()));
        let on_paper = Canvas { scale: PIXELS_TO_A_POINT, ..canvas };
        let picture = paint_weather(&on_paper, style, map, find(&moments, Element::Clouds));
        let flow = find(&moments, Element::Wind).map(|wind| Flow::new(&canvas, wind));
        Still { canvas, style, weather, moments, flow, picture }
    }
}

impl Still {
    pub fn is_of(&self, canvas: &Canvas, style: Style, weather: &WeatherAtHand) -> bool {
        (&self.canvas, self.style, &self.weather) == (canvas, style, weather)
    }

    pub fn flow(&self) -> Option<&Flow> {
        self.flow.as_ref()
    }
}

impl Between<&Still> {
    pub fn number(self, kind: Kind, at: Point) -> Option<Number> {
        let Between { first, next, part_of_the_next } =
            self.map(|still| kind.number(&find_all(&still.moments, kind)?, at))?;
        Some(first.on_the_way_to(next, part_of_the_next))
    }
}

pub fn between(stills: &[std::sync::Arc<Still>], time: UnixSeconds) -> Option<Between<&Still>> {
    let time_of = |still: &Still| still.weather.time();
    let first: &Still = stills.iter().rfind(|still| time_of(still) <= time).or(stills.first())?;
    let next = stills.iter().find(|still| time_of(still) > time);
    Some(match next {
        Some(next) if time > time_of(first) => {
            let part_of_the_next = (time - time_of(first)) as f32 / (time_of(next) - time_of(first)) as f32;
            Between { first, next, part_of_the_next }
        }
        _ => Between::only(first),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::world::View;
    use std::sync::Arc;

    fn still(time: UnixSeconds) -> Arc<Still> {
        let canvas = Canvas { view: View { center: [0.5; 2], zoom: 360.0 }, size: [8.0; 2], scale: 1.0 };
        let own = vec![Reading { element: Element::Rain, time, frames: Vec::new() }];
        let weather = WeatherAtHand { kind: Kind::Rain, own, extras: Vec::new(), pieces: 0 };
        let still = StillToPaint { canvas, style: Style::Night, weather, packed: Vec::new() };
        Arc::new(still.paint(&Fields::default(), &mut Vec::new()))
    }

    #[test]
    fn a_time_lies_between_the_stills_around_it() {
        let stills = [100, 200, 400].map(still);
        let around = |time: UnixSeconds| {
            let Between { first, next, part_of_the_next } = between(&stills, time).expect("a still");
            (first.weather.time(), next.weather.time(), part_of_the_next)
        };
        assert_eq!(around(150), (100, 200, 0.5));
        assert_eq!(around(250), (200, 400, 0.25));
        assert_eq!([around(200), around(400), around(900)], [(200, 200, 0.0), (400, 400, 0.0), (400, 400, 0.0)]);
        assert_eq!(around(50), (100, 100, 0.0), "nothing is painted for a time before the first");
        assert!(between(&[], 100).is_none());
    }
}

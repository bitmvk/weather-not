use super::breeze::Flow;
use super::downloads::Reading;
use crate::map::world::{Canvas, Point};
use crate::map::{
    Between, Element, Fields, Kind, Moment, Number, PackedMoment, Style, Texels, Unreadable, paint_weather,
};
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

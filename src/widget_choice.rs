use crate::barry::Level;
use crate::place::Place;
use crate::saved;
use crate::shown::Fact;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Forecast,
    Barry,
    Week,
    Hours,
    Graph,
    Small,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Forecast, Kind::Barry, Kind::Week, Kind::Hours, Kind::Graph, Kind::Small];

    pub fn at_its_place_in_kotlin(place: i32) -> Result<Kind, String> {
        let kind = usize::try_from(place).ok().and_then(|place| Kind::ALL.get(place));
        kind.copied().ok_or_else(|| format!("there is no kind of widget at place {place}"))
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Forecast => "Forecast",
            Kind::Barry => "Just Barry",
            Kind::Week => "Week",
            Kind::Hours => "Hours",
            Kind::Graph => "Graph",
            Kind::Small => "Small",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Kind::Forecast => "His line, the temperature and the next hours.",
            Kind::Barry => "Only his words, as big as they go.",
            Kind::Week => "Seven days, with their highs, lows and rain.",
            Kind::Hours => "The next hours one by one, with their sky, temperature and rain.",
            Kind::Graph => "Temperature, rain and daylight over the next 24 hours.",
            Kind::Small => "His line and the temperature. Fits two by two.",
        }
    }

    pub fn usual_size_in_points(self) -> [f32; 2] {
        const HEIGHT: f32 = 180.0;
        match self {
            Kind::Small => [170.0, HEIGHT],
            Kind::Forecast | Kind::Barry | Kind::Week | Kind::Hours | Kind::Graph => [360.0, HEIGHT],
        }
    }

    pub fn facts_to_choose_from(self) -> &'static [Fact] {
        use Fact::*;
        match self {
            Kind::Forecast | Kind::Week | Kind::Hours => &[ChanceOfRain, AmountOfRain, Wind, Uv],
            Kind::Small => &[FeelsLike, ChanceOfRain, AmountOfRain, Wind, Uv],
            Kind::Barry | Kind::Graph => &[],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Spot {
    #[default]
    App,
    Here,
    City(Place),
    #[serde(rename = "At")]
    KeyFromBeforeAlpha32(String),
}

impl Spot {
    pub fn of(place: &Place) -> Spot {
        if place.follows_the_phone { Spot::Here } else { Spot::City(place.clone()) }
    }

    pub fn is(&self, place: &Place) -> bool {
        match self {
            Spot::App => false,
            Spot::Here => place.follows_the_phone,
            Spot::City(city) => !place.follows_the_phone && place.key() == city.key(),
            Spot::KeyFromBeforeAlpha32(key) => !place.follows_the_phone && place.key() == *key,
        }
    }

    pub fn city(&self) -> Option<&Place> {
        if let Spot::City(city) = self { Some(city) } else { None }
    }

    pub fn find_or_app_place<'a>(&'a self, places: &'a [Place], app_place: Option<&'a Place>) -> Option<&'a Place> {
        let found = match self {
            Spot::App | Spot::KeyFromBeforeAlpha32(_) => None,
            Spot::Here => places.iter().find(|place| place.follows_the_phone),
            Spot::City(city) => Some(city),
        };
        found.or(app_place)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub kind: Option<Kind>,
    pub spot: Spot,
    pub level: Option<Level>,
    pub see_through: bool,
    #[serde(deserialize_with = "saved::if_this_version_knows_it")]
    pub fact: Option<Fact>,
}

impl Choice {
    pub fn kind(&self) -> Kind {
        self.kind.unwrap_or_default()
    }

    pub fn fact(&self) -> Option<Fact> {
        self.fact.filter(|fact| self.kind().facts_to_choose_from().contains(fact))
    }

    pub fn fact_under_every_hour_or_day(&self) -> Fact {
        self.fact().unwrap_or(Fact::ChanceOfRain)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub id: i32,
    #[serde(default)]
    pub kind: Kind,
    #[serde(rename = "size")]
    pub size_in_points: [f32; 2],
}

impl Placed {
    pub fn not_drawn_yet(id: i32) -> Placed {
        let kind = Kind::default();
        Placed { id, kind, size_in_points: kind.usual_size_in_points() }
    }
}

use super::{Kind, Topic};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Clouds,
    Wind,
    Tropical,
    CityTemps,
    Labels,
    Night,
    Grid,
}

impl Layer {
    pub const WEATHER: [Layer; 4] = [Layer::Clouds, Layer::Wind, Layer::Tropical, Layer::CityTemps];
    pub const MARKS: [Layer; 3] = [Layer::Labels, Layer::Night, Layer::Grid];

    pub fn name(self) -> &'static str {
        match self {
            Layer::Clouds => "Clouds",
            Layer::Wind => "Wind",
            Layer::Tropical => "Tropical",
            Layer::CityTemps => "City temps",
            Layer::Labels => "Labels",
            Layer::Night => "Night",
            Layer::Grid => "Grid",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lines {
    #[default]
    Off,
    Still,
    Moving,
}

impl Lines {
    fn next(self) -> Lines {
        match self {
            Lines::Off => Lines::Still,
            Lines::Still => Lines::Moving,
            Lines::Moving => Lines::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Over {
    pub clouds: bool,
    pub lines: Lines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layers {
    pub labels: bool,
    pub temps: bool,
    pub night: bool,
    pub grid: bool,
    pub tropical: bool,
    pub over_rain: Over,
    pub over_temp: Over,
    pub over_wind: Over,
    pub over_humidity: Over,
    pub temp: Kind,
    pub wind: Kind,
    pub humidity: Kind,
}

impl Default for Layers {
    fn default() -> Layers {
        let none = Over::default();
        Layers {
            labels: true,
            temps: true,
            night: false,
            grid: false,
            tropical: true,
            over_rain: none,
            over_temp: none,
            over_wind: Over { lines: Lines::Moving, ..none },
            over_humidity: none,
            temp: Kind::Temperature,
            wind: Kind::Wind,
            humidity: Kind::Humidity,
        }
    }
}

impl Layers {
    pub fn over(self, topic: Topic) -> Over {
        match topic {
            Topic::Rain => self.over_rain,
            Topic::Temperature => self.over_temp,
            Topic::Wind => self.over_wind,
            Topic::Humidity => self.over_humidity,
        }
    }

    fn over_mut(&mut self, topic: Topic) -> &mut Over {
        match topic {
            Topic::Rain => &mut self.over_rain,
            Topic::Temperature => &mut self.over_temp,
            Topic::Wind => &mut self.over_wind,
            Topic::Humidity => &mut self.over_humidity,
        }
    }

    pub fn has(self, layer: Layer, topic: Topic) -> bool {
        match layer {
            Layer::Clouds => self.over(topic).clouds,
            Layer::Wind => self.over(topic).lines != Lines::Off,
            Layer::Tropical => self.tropical,
            Layer::CityTemps => self.temps,
            Layer::Labels => self.labels,
            Layer::Night => self.night,
            Layer::Grid => self.grid,
        }
    }

    pub fn switch(&mut self, layer: Layer, topic: Topic) {
        let switch = match layer {
            Layer::Wind => {
                let lines = &mut self.over_mut(topic).lines;
                *lines = lines.next();
                return;
            }
            Layer::Clouds => &mut self.over_mut(topic).clouds,
            Layer::Tropical => &mut self.tropical,
            Layer::CityTemps => &mut self.temps,
            Layer::Labels => &mut self.labels,
            Layer::Night => &mut self.night,
            Layer::Grid => &mut self.grid,
        };
        *switch = !*switch;
    }

    pub fn last_type_of(self, topic: Topic) -> Kind {
        match topic {
            Topic::Rain => Kind::Rain,
            Topic::Temperature => self.temp,
            Topic::Wind => self.wind,
            Topic::Humidity => self.humidity,
        }
    }

    pub fn keep_type(&mut self, kind: Kind) {
        match kind.topic() {
            Topic::Rain => {}
            Topic::Temperature => self.temp = kind,
            Topic::Wind => self.wind = kind,
            Topic::Humidity => self.humidity = kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_choices_keep_their_names() {
        let mut layers = Layers::default();
        layers.switch(Layer::Wind, Topic::Rain);
        layers.keep_type(Kind::FeelsLike);
        let saved = serde_json::to_string(&layers).unwrap();
        for part in [r#""over_rain":{"clouds":false,"lines":"Still"}"#, r#""temp":"FeelsLike""#, r#""tropical":true"#] {
            assert!(saved.contains(part), "no {part} in {saved}");
        }
        assert_eq!(serde_json::from_str::<Layers>(&saved).unwrap(), layers);
    }
}

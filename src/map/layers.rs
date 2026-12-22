//! What can be switched on over any map.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Clouds,
    Labels,
    Flow,
    Night,
    Grid,
    Temps,
    Tropical,
}

impl Layer {
    pub const ALL: [Layer; 7] =
        [Layer::Clouds, Layer::Labels, Layer::Flow, Layer::Night, Layer::Grid, Layer::Temps, Layer::Tropical];

    pub fn name(self) -> &'static str {
        match self {
            Layer::Clouds => "Clouds",
            Layer::Labels => "Labels",
            Layer::Flow => "Wind flow",
            Layer::Night => "Night",
            Layer::Grid => "Grid",
            Layer::Temps => "City temps",
            Layer::Tropical => "Tropical",
        }
    }
}

/// How the wind is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowStyle {
    #[default]
    Moving,
    Arrows,
    Both,
}

impl FlowStyle {
    pub const ALL: [FlowStyle; 3] = [FlowStyle::Moving, FlowStyle::Arrows, FlowStyle::Both];

    pub fn name(self) -> &'static str {
        match self {
            FlowStyle::Moving => "Moving",
            FlowStyle::Arrows => "Arrows",
            FlowStyle::Both => "Both",
        }
    }
}

/// Which layers are on. They stay the same from map to map, and are remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layers {
    pub clouds: bool,
    pub labels: bool,
    pub flow: bool,
    pub flow_style: FlowStyle,
    pub night: bool,
    pub grid: bool,
    pub temps: bool,
    pub tropical: bool,
}

impl Default for Layers {
    fn default() -> Layers {
        Layers {
            clouds: false,
            labels: true,
            flow: false,
            flow_style: FlowStyle::default(),
            night: false,
            grid: false,
            temps: true,
            tropical: true,
        }
    }
}

impl Layers {
    pub fn has(mut self, layer: Layer) -> bool {
        *self.switch(layer)
    }

    pub fn switch(&mut self, layer: Layer) -> &mut bool {
        match layer {
            Layer::Clouds => &mut self.clouds,
            Layer::Labels => &mut self.labels,
            Layer::Flow => &mut self.flow,
            Layer::Night => &mut self.night,
            Layer::Grid => &mut self.grid,
            Layer::Temps => &mut self.temps,
            Layer::Tropical => &mut self.tropical,
        }
    }
}

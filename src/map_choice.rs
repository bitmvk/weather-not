use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Surface {
    #[default]
    #[serde(rename = "Night")]
    Drawing,
    Street,
    Satellite,
}

impl Surface {
    pub const ALL: [Surface; 3] = [Surface::Drawing, Surface::Street, Surface::Satellite];
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawnLike {
    #[default]
    TheDesign,
    Dark,
    Always(String),
}

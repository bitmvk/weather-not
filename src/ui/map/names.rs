use super::camera::Camera;
use crate::map::{Ground, Town, towns_from_the_largest};
use rune::Live;

pub const GROUPS: usize = 3;
const LEAST_SCALE_WITHOUT_OVERLAPS: [f32; GROUPS] = [0.25, 0.5, 0.85];
const ROOM_FOR_A_NAME: [f32; 2] = [96.0, 44.0];

pub struct NameGroup {
    pub towns: Vec<Town>,
    pub opacity: Live<f32>,
}

impl Default for NameGroup {
    fn default() -> NameGroup {
        NameGroup { towns: Vec::new(), opacity: Live::new(1.0) }
    }
}

pub fn fade(groups: &[NameGroup; GROUPS], scale: f32) {
    const FADES_OVER: f32 = 0.15;
    for (group, least) in groups.iter().zip(LEAST_SCALE_WITHOUT_OVERLAPS) {
        group.opacity.snap(((scale - least) / (FADES_OVER * least) + 1.0).clamp(0.0, 1.0));
    }
}

pub fn spread(camera: &Camera, ground: &Ground) -> [Vec<Town>; GROUPS] {
    let canvas = ground.site.canvas;
    let (towns, smallest_rank) = match &ground.towns_of_tiles {
        Some(towns) => (towns.as_slice(), u8::MAX),
        None => (towns_from_the_largest(), (canvas.view.zoom / 256.0).log2() as u8 + 2),
    };
    let edge = std::array::from_fn::<f32, 2, _>(|i| (canvas.size[i] - camera.size[i]) / 2.0);
    let is_on_picture = |at: &[f32; 2]| (0..2).all(|i| (-edge[i]..camera.size[i] + edge[i]).contains(&at[i]));
    let mut taken: Vec<[f32; 2]> = Vec::new();
    let mut groups: [Vec<Town>; GROUPS] = Default::default();
    for town in towns.iter().filter(|town| town.rank_from_largest <= smallest_rank) {
        let at = camera.place_on_page(town.at);
        if !is_on_picture(&at) {
            continue;
        }
        let scale_where_they_meet = |larger: &[f32; 2]| {
            let [across, down] = std::array::from_fn(|i| ROOM_FOR_A_NAME[i] / (at[i] - larger[i]).abs());
            across.min(down)
        };
        let least_scale = taken.iter().map(scale_where_they_meet).fold(0.0, f32::max);
        if least_scale < 1.0 {
            taken.push(at);
            let group = LEAST_SCALE_WITHOUT_OVERLAPS.iter().position(|&group| least_scale <= group);
            groups[group.unwrap_or(GROUPS - 1)].push(town.clone());
        }
    }
    groups
}

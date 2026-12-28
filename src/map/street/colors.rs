use super::Feature;
use crate::ui::palette::{Rgb, rgb};

#[derive(Debug)]
struct Road {
    ground: Rgb,
    edge: Rgb,
}

const fn road(ground: u32, edge: u32) -> Road {
    Road { ground: rgb(ground), edge: rgb(edge) }
}

#[derive(Debug)]
pub struct StreetColors {
    pub is_light: bool,
    pub land: Rgb,
    pub water: Rgb,
    pub space_past_the_poles: Rgb,
    pub coasts_and_borders: Rgb,
    pub small_picture: &'static [u8],
    town: Rgb,
    wood: Rgb,
    grass: Rgb,
    sand: Rgb,
    ice: Rgb,
    park: Rgb,
    airport: Rgb,
    building: Rgb,
    rail: Rgb,
    path: Road,
    street: Road,
    side: Road,
    main: Road,
    motorway: Road,
    border: Rgb,
}

pub static STREETS_BY_DAY: StreetColors = StreetColors {
    is_light: true,
    land: rgb(0xF4F1EA),
    water: rgb(0xA9CBE6),
    space_past_the_poles: rgb(0xD5DEE6),
    coasts_and_borders: rgb(0x5D6B80),
    small_picture: include_bytes!("../../../assets/maps/streets.webp"),
    town: rgb(0xE9E4DC),
    wood: rgb(0xCFE2BE),
    grass: rgb(0xDDEACB),
    sand: rgb(0xF3EACB),
    ice: rgb(0xF5FAFC),
    park: rgb(0xCDE5BC),
    airport: rgb(0xE3E1E6),
    building: rgb(0xDFD8CE),
    rail: rgb(0xC3BFC4),
    path: road(0xE3DACB, 0xE3DACB),
    street: road(0xFFFFFF, 0xDAD5CB),
    side: road(0xFFFFFF, 0xD3CCBF),
    main: road(0xFBE6A8, 0xDFC583),
    motorway: road(0xF6C177, 0xDB9F57),
    border: rgb(0x9A8FA6),
};

pub static STREETS_BY_NIGHT: StreetColors = StreetColors {
    is_light: false,
    land: rgb(0x252B35),
    water: rgb(0x10202F),
    space_past_the_poles: rgb(0x0A1119),
    coasts_and_borders: rgb(0x9FB2CA),
    small_picture: include_bytes!("../../../assets/maps/streets-dark.webp"),
    town: rgb(0x2D3440),
    wood: rgb(0x22382E),
    grass: rgb(0x283A30),
    sand: rgb(0x3A372D),
    ice: rgb(0x3A4551),
    park: rgb(0x233D2F),
    airport: rgb(0x333444),
    building: rgb(0x363E4B),
    rail: rgb(0x555B68),
    path: road(0x424957, 0x424957),
    street: road(0x475061, 0x1C222B),
    side: road(0x566176, 0x1C222B),
    main: road(0x837650, 0x2B281E),
    motorway: road(0xB48645, 0x3B2C18),
    border: rgb(0x9186A8),
};

impl PartialEq for StreetColors {
    fn eq(&self, other: &StreetColors) -> bool {
        std::ptr::eq(self, other)
    }
}

impl StreetColors {
    pub(super) fn of(&self, feature: Feature) -> Rgb {
        match feature {
            Feature::Town => self.town,
            Feature::Wood => self.wood,
            Feature::Grass => self.grass,
            Feature::Sand => self.sand,
            Feature::Ice => self.ice,
            Feature::Park => self.park,
            Feature::Water | Feature::River => self.water,
            Feature::Airport => self.airport,
            Feature::Building => self.building,
            Feature::Rail => self.rail,
            Feature::Border => self.border,
            Feature::Path | Feature::Street | Feature::Side | Feature::Main | Feature::Motorway => {
                self.road(feature).ground
            }
        }
    }

    pub(super) fn edge_of(&self, feature: Feature) -> Rgb {
        self.road(feature).edge
    }

    fn road(&self, feature: Feature) -> &Road {
        match feature {
            Feature::Path => &self.path,
            Feature::Street => &self.street,
            Feature::Side => &self.side,
            Feature::Main => &self.main,
            Feature::Motorway => &self.motorway,
            _ => unreachable!("{feature:?} is no road"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roads_and_water_stand_out_from_the_land_by_day_and_by_night() {
        for colors in [&STREETS_BY_DAY, &STREETS_BY_NIGHT] {
            assert!(colors.main.ground.contrast(colors.main.edge) > 1.3);
            assert!(colors.motorway.ground.contrast(colors.land) > 1.4);
            assert!(colors.water.contrast(colors.land) > 1.15);
        }
    }

    #[test]
    fn every_feature_is_darker_by_night() {
        const BLACK: Rgb = rgb(0);
        const ALL: [Feature; 17] = [
            Feature::Town,
            Feature::Wood,
            Feature::Grass,
            Feature::Sand,
            Feature::Ice,
            Feature::Park,
            Feature::Water,
            Feature::River,
            Feature::Airport,
            Feature::Building,
            Feature::Rail,
            Feature::Path,
            Feature::Street,
            Feature::Side,
            Feature::Main,
            Feature::Motorway,
            Feature::Border,
        ];
        for feature in ALL {
            let [day, night] = [&STREETS_BY_DAY, &STREETS_BY_NIGHT].map(|colors| colors.of(feature).contrast(BLACK));
            assert!(night < day, "{feature:?}");
        }
    }
}

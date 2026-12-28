use super::look::INK;
use crate::map::look::{
    Drawing, Edge, Lettering, Look, Paint, StandsOut, Terrain, part, rises, stripe, width_of_a_line,
};
use crate::map::street::Streets;
use crate::ui::design::noise::{noise, noise_with_smaller_waves};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};

const PAPER: Rgb = rgb(0xF1EFE8);
const WASH: Rgb = rgb(0xB9C6CA);

pub static LOOK: Look = Look {
    is_light: true,
    land: PAPER,
    water: WASH,
    space_past_the_poles: INK,
    lettering: Lettering {
        ink: INK,
        around: PAPER,
        font: family::BOOK_IN_ITALICS,
        times_the_size: 1.14,
        heaviest: 500.0,
        stands_out: StandsOut::OnAPlate {
            edge: Edge::DrawnWithABrush(INK),
            corner: 0.0,
            padding: 4.0,
            is_lifted: false,
        },
    },
    draw,
    lens: None,
};

const BETWEEN_WAVES: f32 = 3.4;
const BETWEEN_SHADES: f32 = 2.9;

fn draw(terrain: &Terrain) -> Drawing {
    let scale = terrain.pixels_per_point;
    let (is_close, streets) = (terrain.is_close(), terrain.streets.as_ref());
    let inland = terrain.points_inland();
    let coast = inland.blurred(if is_close { 0.0 } else { 0.4 * scale });
    let soft = inland.blurred(2.4 * scale);
    let hand = terrain.smooth(4, |x, y| (noise(x / 9.0, y / 9.0) - 0.5) * 0.8);
    let press = terrain.smooth(4, |x, y| noise(x / 13.0 + 4.0, y / 13.0));
    let reach_of_the_waves =
        terrain.smooth(16, |x, y| if is_close { 400.0 } else { 19.0 + 26.0 * noise(x / 70.0, y / 40.0 + 9.0) });
    let water = if is_close { WASH.mix(INK, 0.12) } else { WASH };
    let ink_of_the_waves = if is_close { 0.6 } else { 1.0 };

    Drawing::pixel_by_pixel(terrain, |x, y| {
        let (left, top) = (x as f32, y as f32);
        let [px, py] = terrain.points_in_the_world(left, top);
        let hand = hand.at(left, top);
        let (at_x, at_y) = (left + hand * scale, top - hand * scale);
        let here = terrain.pixel_near(at_x, at_y);
        let far_inland = coast.at(at_x, at_y);
        let press = press.at(left, top);
        let is_land = rises(-0.3, 0.3, far_inland);
        let mut ground = water.mix(PAPER, is_land);
        let mut ink = Paint::NONE;

        if is_land < 1.0 {
            let row = (py + hand * 1.4) / BETWEEN_WAVES;
            let reach = reach_of_the_waves.at(left, top);
            let near = rises(-reach, -reach * 0.35, soft.at(at_x, at_y));
            let widest = 0.17 + 0.27 * (0.20 + 0.75 * near);
            if stripe(row, BETWEEN_WAVES, widest, scale) > 0.0 {
                let breaks = noise_with_smaller_waves(px / 60.0, row.floor() * 0.77);
                let half = widest * rises(0.62, 0.42, breaks - near * 0.55);
                let wave = stripe(row, BETWEEN_WAVES, half, scale) * rises(0.04, 0.25, half);
                ink = ink.under(INK, wave * (0.42 + 0.33 * near) * (1.0 - is_land) * ink_of_the_waves);
            }
        } else if !is_close {
            let reach = 5.0 + 6.0 * press;
            let softly_inland = soft.at(at_x, at_y);
            let faces_south_east = || soft.at(at_x + 5.0 * scale, at_y + 5.0 * scale) < softly_inland - 1.2;
            if far_inland < reach && faces_south_east() {
                let across = (px - py) / BETWEEN_SHADES / std::f32::consts::SQRT_2;
                ink = ink.under(INK, stripe(across, BETWEEN_SHADES, 0.52 * (1.0 - far_inland / reach), scale) * 0.85);
            }
        }
        if let Some(streets) = streets {
            let pen = Pen { terrain, streets, at: [at_x, at_y], here, points: [px, py] };
            ground = ground.mix(PAPER, pen.any_road() * is_land);
            ink = pen.draw_the_city(ink, is_land);
        }
        ink = ink.under(INK, width_of_a_line(far_inland, if is_close { 0.32 } else { 0.38 + 0.5 * press }, scale));
        let border = part(&terrain.borders, here);
        let is_dash = || (px + py).rem_euclid(9.0) < 5.6;
        (ground, if border > 0.0 && is_dash() { ink.under(INK, border) } else { ink })
    })
}

struct Pen<'a> {
    terrain: &'a Terrain,
    streets: &'a Streets,
    at: [f32; 2],
    here: usize,
    points: [f32; 2],
}

impl Pen<'_> {
    fn cover(&self, mask: &[u8]) -> f32 {
        part(mask, self.here)
    }

    fn wide_road(&self) -> f32 {
        self.cover(&self.streets.main).max(self.cover(&self.streets.motorway))
    }

    fn any_road(&self) -> f32 {
        self.wide_road().max(self.cover(&self.streets.small)).max(self.cover(&self.streets.side))
    }

    fn edge_of_a_wide_road(&self) -> f32 {
        let reach = 0.9 * self.terrain.pixels_per_point;
        let [x, y] = self.at;
        let beside = [[reach, 0.0], [-reach, 0.0], [0.0, reach], [0.0, -reach]];
        let widest = |[dx, dy]: [f32; 2]| {
            let there = self.terrain.pixel_near(x + dx, y + dy);
            part(&self.streets.main, there).max(part(&self.streets.motorway, there))
        };
        beside.map(widest).into_iter().fold(0.0, f32::max) * (1.0 - self.wide_road())
    }

    fn draw_the_city(&self, ink: Paint, is_land: f32) -> Paint {
        const BETWEEN_ROOFS: f32 = 3.4;
        let (streets, scale, [px, py]) = (self.streets, self.terrain.pixels_per_point, self.points);
        let beside_the_roads = (1.0 - self.any_road()) * is_land;
        let mut ink = ink;
        let built = self.cover(&streets.built) * beside_the_roads;
        if built > 0.0 {
            ink = ink.under(INK, built * stripe((px + py) / BETWEEN_ROOFS, BETWEEN_ROOFS, 0.26, scale) * 0.38);
        }
        let green = self.cover(&streets.green) * beside_the_roads;
        if green > 0.0 {
            ink = ink.under(INK, green * rises(0.60, 0.70, noise(px / 1.7, py / 1.7)) * 0.34);
        }
        ink.under(INK, self.cover(&streets.small) * 0.4)
            .under(INK, self.cover(&streets.side) * 0.62)
            .under(INK, self.edge_of_a_wide_road())
            .under(PAPER, self.cover(&streets.main))
            .under(INK, self.cover(&streets.motorway))
    }
}

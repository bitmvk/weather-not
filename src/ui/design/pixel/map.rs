use super::dots::threshold;
use crate::map::look::{
    Cell, Drawing, Edge, Grid, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, Paint, StandsOut, Terrain, rises,
};
use crate::ui::design::noise::noise_with_smaller_waves;
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

const FROM_DARK_TO_LIGHT: [Rgb; 4] = [rgb(0x10263A), rgb(0x2B5568), rgb(0x7FA58E), rgb(0xF4EDCF)];
const DARKEST: Rgb = FROM_DARK_TO_LIGHT[0];
const UNDER_A_LINE: Rgb = FROM_DARK_TO_LIGHT[DEEP];
const LIGHTEST: Rgb = FROM_DARK_TO_LIGHT[BRIGHT];
const DEEP: usize = 1;
const QUIET: usize = 2;
const BRIGHT: usize = 3;

pub static LOOK: Look = Look {
    is_light: false,
    land: rgb(0x3F6B70),
    water: rgb(0x142C41),
    space_past_the_poles: rgb(0x0A1826),
    lettering: Lettering {
        ink: LIGHTEST,
        around: DARKEST,
        font: family::PIXEL,
        times_the_size: 1.42,
        heaviest: 400.0,
        stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 3.0, is_lifted: false },
    },
    draw,
    lens: Some(&LENS),
};

static LENS: Lens = Lens {
    source: Source::new(
        concat!(include_str!("../../map/facts.wgsl"), include_str!("map.wgsl")),
        &HOW_FACTS_ARE_WRITTEN,
    ),
    colors: &FROM_DARK_TO_LIGHT,
};

const SIDE_OF_A_DOT: i64 = 4;
const DOT: [i64; 2] = [SIDE_OF_A_DOT; 2];

#[derive(Clone, Copy)]
enum Dot {
    Ground(usize),
    Line(usize),
}

fn draw(terrain: &Terrain) -> Drawing {
    let grid = Grid::of(terrain, DOT);
    let inland = terrain.points_inland();
    let dots = grid.fill(Dot::Ground(0), |cell| {
        let far_inland = inland.at(cell.corner[0] as f32 + 1.5, cell.corner[1] as f32 + 1.5);
        dot(terrain, cell, far_inland)
    });
    Drawing::pixel_by_pixel(terrain, |x, y| match dots[grid.cell_under(x, y).0] {
        Dot::Ground(color) => (FROM_DARK_TO_LIGHT[color], Paint::NONE),
        Dot::Line(color) => (UNDER_A_LINE, Paint { color: FROM_DARK_TO_LIGHT[color], cover: 0.95 }),
    })
}

fn dot(terrain: &Terrain, cell: Cell, far_inland: f32) -> Dot {
    const LEAST_OF_A_ROAD: f32 = 0.4;
    let [column, row] = cell.in_the_world.map(|v| v.rem_euclid(1 << 18) as i32);
    let has = |mask: &[u8], least: f32| terrain.mean(mask, cell.corner, DOT) > least;
    let wave = || noise_with_smaller_waves(column as f32 / 26.0, row as f32 / 9.0);
    let dithered = |tone: f32| Dot::Ground((tone + threshold(column, row)).clamp(0.0, 3.0) as usize);
    let is_land = has(&terrain.land, 0.5);
    let is_every_second = (column + row) % 2 == 0;
    match &terrain.streets {
        None if is_land && far_inland < 1.9 => Dot::Line(BRIGHT),
        None if is_land && has(&terrain.borders, 0.2) => Dot::Line(if (column + row) % 3 == 0 { DEEP } else { BRIGHT }),
        None if is_land => dithered(1.02 + 0.5 * rises(26.0, 2.0, far_inland) + 0.7 * (wave() - 0.42)),
        None if row % 6 == 0 && far_inland < -9.0 && wave() > 0.6 => Dot::Ground(DEEP),
        None => dithered(0.03 + 0.62 * rises(-16.0, -1.0, far_inland)),
        Some(_) if !is_land && row % 5 == 0 && wave() > 0.56 => Dot::Ground(QUIET),
        Some(_) if !is_land => dithered(0.12),
        Some(streets) if has(&streets.motorway, LEAST_OF_A_ROAD) || has(&streets.main, LEAST_OF_A_ROAD) => {
            Dot::Line(BRIGHT)
        }
        Some(streets) if has(&streets.side, LEAST_OF_A_ROAD) => Dot::Line(QUIET),
        Some(streets) if has(&streets.small, LEAST_OF_A_ROAD) => Dot::Line(if is_every_second { QUIET } else { DEEP }),
        Some(_) if far_inland < 1.6 => Dot::Line(QUIET),
        Some(streets) => dithered(0.92 + 0.62 * terrain.mean(&streets.green, cell.corner, DOT)),
    }
}

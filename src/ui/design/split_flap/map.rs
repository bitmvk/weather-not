use super::BEHIND_THE_FLAPS;
use super::face::SIGNAL;
use crate::map::look::{Cell, Drawing, Edge, Grid, Lettering, Look, Paint, StandsOut, Terrain, rises};
use crate::ui::design::noise::grain;
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};

const SEA: Rgb = rgb(0x1B1B1E);
const LAND: Rgb = rgb(0x66676C);
const BORDER: Rgb = rgb(0xE8E8E4);
const RIVER: Rgb = rgb(0x121214);
const SHORE: Rgb = rgb(0x232326);
const CITY: Rgb = rgb(0x3F4044);
const PARK: Rgb = rgb(0x35443B);
const SIDE_STREET: Rgb = rgb(0x8A8B90);
const MAIN_STREET: Rgb = rgb(0xD8D8D4);

pub static LOOK: Look = Look {
    is_light: false,
    land: LAND,
    water: SEA,
    space_past_the_poles: BEHIND_THE_FLAPS,
    lettering: Lettering {
        ink: rgb(0xF4F4F2),
        around: BEHIND_THE_FLAPS,
        font: family::ONE_UI,
        times_the_size: 0.94,
        heaviest: 600.0,
        stands_out: StandsOut::OnAPlate { edge: Edge::Line(rgb(0x050505)), corner: 2.0, padding: 4.0, is_lifted: true },
    },
    draw,
    lens: None,
};

const WIDTH: i64 = 14;
const HEIGHT: i64 = 16;
const HALF: i64 = HEIGHT / 2;

#[derive(Clone, Copy)]
struct Half {
    color: Rgb,
    is_land: bool,
}

fn draw(terrain: &Terrain) -> Drawing {
    let halves = Grid::of(terrain, [WIDTH, HALF]);
    let colors = halves.fill(Half { color: SEA, is_land: false }, |cell| half(terrain, cell));
    let is_close = terrain.is_close();
    Drawing::pixel_by_pixel(terrain, |x, y| {
        let (index, [column, row]) = halves.cell_under(x, y);
        let Half { color, is_land } = colors[index];
        let is_lower = (y as i64 + terrain.origin[1]).rem_euclid(HEIGHT) >= HALF;
        let row = if is_lower { row + HALF } else { row };
        let light = if is_lower { 0.86 } else { 1.0 + 0.10 * (1.0 - row as f32 / HALF as f32) };
        let lit = Rgb(color.0.map(|v| (v * light).min(1.0)));
        let is_gap = column == 0 || column == WIDTH - 1 || row == 0 || row == HEIGHT - 1;
        let is_hinge = row == HALF - 1;
        let is_upper_edge = row == 1;
        let over = match (is_land && !is_close, is_lower) {
            _ if is_gap => Paint { color: BEHIND_THE_FLAPS, cover: 0.55 },
            _ if is_hinge => Paint { color: BEHIND_THE_FLAPS, cover: 0.45 },
            (true, _) if is_upper_edge => Paint { color: WHITE, cover: 0.34 },
            (true, false) => Paint { color: WHITE, cover: 0.17 },
            (true, true) => Paint { color: WHITE, cover: 0.10 },
            (false, _) if is_upper_edge => Paint { color: WHITE, cover: 0.12 },
            (false, _) => Paint::NONE,
        };
        (lit, over)
    })
}

fn half(terrain: &Terrain, cell: Cell) -> Half {
    let mean = |mask: &[u8]| terrain.mean(mask, cell.corner, [WIDTH, HALF]);
    let [column, row] = cell.in_the_world.map(|v| v as i32);
    let wear = 0.05 * (grain(column, row) - 0.5);
    let share_of_land = mean(&terrain.land);
    let (is_land, land) = (share_of_land > 0.5, rises(0.25, 0.75, share_of_land));
    let color = match &terrain.streets {
        Some(_) if !is_land => RIVER,
        Some(streets) => SHORE
            .mix(CITY, land)
            .mix(PARK, mean(&streets.green))
            .mix(SIDE_STREET, (mean(&streets.side) * 2.0).min(1.0) * 0.6)
            .mix(MAIN_STREET, (mean(&streets.main) * 2.4).min(1.0))
            .mix(SIGNAL, (mean(&streets.motorway) * 2.4).min(1.0)),
        None => {
            let ground = SEA.mix(LAND, land * (1.0 + 3.0 * wear));
            if mean(&terrain.borders) > 0.05 { ground.mix(BORDER, 0.6) } else { ground }
        }
    };
    Half { color: color.mix(WHITE, wear.max(0.0)), is_land }
}

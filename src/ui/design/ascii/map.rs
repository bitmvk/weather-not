use super::paper::{Inks, ON_CARBON_PAPER, ON_LIGHT_PAPER};
use super::signs::{ACROSS, DOWN, Sign, TALL_PER_WIDE, ink_of_a_sign, signs_that_look_like};
use crate::map::look::{Cell, Drawing, Edge, Grid, Lettering, Look, Paint, StandsOut, Terrain, part, rises};
use crate::map::street::Streets;
use crate::ui::design::letterpress::Typeface;
use crate::ui::design::noise::{grain, noise_with_smaller_waves};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use std::collections::HashMap;

const WIDTH_IN_POINTS: f32 = 4.0;
const ROWS_OF_A_STRIPE: i64 = 3;
const HIGH_GROUND: Rgb = rgb(0x39407A);

struct FromAfar {
    land: Rgb,
    water: Rgb,
}

const LIGHT_PAPER_FROM_AFAR: FromAfar = FromAfar { land: rgb(0xEEEFED), water: rgb(0xE8F0E0) };
const CARBON_PAPER_FROM_AFAR: FromAfar = FromAfar { land: rgb(0x323762), water: rgb(0x192043) };

pub static LIGHT: Look = look(&ON_LIGHT_PAPER, LIGHT_PAPER_FROM_AFAR, |terrain| draw(terrain, &ON_LIGHT_PAPER, WHITE));
pub static DARK: Look = look(&ON_CARBON_PAPER, CARBON_PAPER_FROM_AFAR, |terrain| {
    draw(terrain, &ON_CARBON_PAPER, ON_CARBON_PAPER.paper.mix(HIGH_GROUND, 0.55))
});

const fn look(inks: &Inks, FromAfar { land, water }: FromAfar, draw: fn(&Terrain) -> Drawing) -> Look {
    Look {
        is_light: !inks.is_dark,
        land,
        water,
        space_past_the_poles: inks.stripe,
        lettering: Lettering {
            ink: inks.black,
            around: inks.paper,
            font: family::LINE_PRINTER,
            times_the_size: 0.94,
            heaviest: 700.0,
            stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 2.0, is_lifted: false },
        },
        draw,
        lens: None,
    }
}

#[derive(Clone, Copy)]
struct Struck {
    sign: Sign,
    ink: Rgb,
    strength: f32,
}

fn draw(terrain: &Terrain, inks: &Inks, land: Rgb) -> Drawing {
    let width = (WIDTH_IN_POINTS * terrain.pixels_per_point).round() as usize;
    let letter = [width, width * TALL_PER_WIDE];
    let grid = Grid::of(terrain, letter.map(|v| v as i64));
    let printer = Printer { terrain, inks, letter: letter.map(|v| v as i64) };
    let struck = match &terrain.streets {
        Some(streets) => grid.fill(printer.blank(), |cell| printer.city(streets, cell)),
        None => printer.country(&grid),
    };
    let typeface = Typeface::cousine();
    let mut shapes: HashMap<Sign, Vec<u8>> = HashMap::new();
    for Struck { sign, .. } in &struck {
        shapes.entry(*sign).or_insert_with(|| ink_of_a_sign(&typeface, *sign, letter));
    }
    let shapes: Vec<&[u8]> = struck.iter().map(|struck| shapes[&struck.sign].as_slice()).collect();
    Drawing::pixel_by_pixel(terrain, |x, y| {
        let (index, [column, row]) = grid.cell_under(x, y);
        let Struck { ink, strength, .. } = struck[index];
        let ink = Paint { color: ink, cover: part(shapes[index], row as usize * width + column as usize) * strength };
        if terrain.is_close() {
            return (inks.paper, ink);
        }
        let line = (y as i64 + terrain.origin[1]).div_euclid(letter[1] as i64);
        let is_striped = line.div_euclid(ROWS_OF_A_STRIPE).rem_euclid(2) == 0;
        let paper = if is_striped { inks.stripe } else { inks.paper };
        (paper.mix(land, part(&terrain.land, terrain.pixel(x, y)) * 0.85), ink)
    })
}

struct Printer<'a> {
    terrain: &'a Terrain,
    inks: &'a Inks,
    letter: [i64; 2],
}

impl Printer<'_> {
    fn blank(&self) -> Struck {
        Struck { sign: Sign::BLANK, ink: self.inks.black, strength: 0.0 }
    }

    fn mean(&self, mask: &[u8], cell: Cell) -> f32 {
        self.terrain.mean(mask, cell.corner, self.letter)
    }

    fn country(&self, grid: &Grid) -> Vec<Struck> {
        const NEAR_THE_COAST: f32 = 5.0;
        let inland = self.terrain.points_inland();
        let middle_of = |cell: Cell| -> [f32; 2] {
            std::array::from_fn(|i| cell.corner[i] as f32 + (self.letter[i] - 1) as f32 / 2.0)
        };
        let drawn = self.hills(grid, |x, y| inland.at(x, y));
        grid.fill(self.blank(), |cell| {
            let [x, y] = middle_of(cell);
            let far_inland = inland.at(x, y);
            if self.mean(&self.terrain.land, cell) < 0.2 {
                return Struck { sign: sea(cell, far_inland), ink: self.inks.blue, strength: 0.62 };
            }
            if self.mean(&self.terrain.borders, cell) > 0.03 {
                return Struck { sign: Sign::of('+'), ink: self.inks.red, strength: 1.0 };
            }
            let strength = if far_inland < NEAR_THE_COAST { 0.95 } else { 0.5 };
            Struck { sign: drawn[cell.index], ink: self.inks.black, strength }
        })
    }

    fn hills(&self, grid: &Grid, inland: impl Fn(f32, f32) -> f32 + Sync) -> Vec<Sign> {
        let [columns, rows] = grid.count();
        let [across, down] = [columns * ACROSS, rows * DOWN];
        let corner = grid.cell(0, 0).corner;
        let [width, height] = self.letter.map(|v| v as f32);
        let density = crate::map::filled_in_parallel(0.0, [across, down], |column, row| {
            let x = corner[0] as f32 + (column as f32 + 0.5) * width / ACROSS as f32;
            let y = corner[1] as f32 + (row as f32 + 0.5) * height / DOWN as f32;
            let far_inland = inland(x, y);
            if far_inland < 0.0 {
                return 0.0;
            }
            let [px, py] = self.terrain.points_in_the_world(x, y);
            let height = rises(0.42, 0.75, noise_with_smaller_waves(px / 46.0, py / 46.0));
            let country = 0.10 + 0.18 * rises(40.0, 2.0, far_inland) + 0.34 * height;
            country.max(0.95 * rises(3.0, 0.8, far_inland))
        });
        signs_that_look_like(density, [across, down])
    }

    fn city(&self, streets: &Streets, cell: Cell) -> Struck {
        let [column, row] = cell.in_the_world;
        let struck = |sign: char, ink: Rgb, strength: f32| Struck { sign: Sign::of(sign), ink, strength };
        if self.mean(&self.terrain.land, cell) < 0.2 {
            let is_every_second = (column + row).rem_euclid(2) == 0;
            return struck(if is_every_second { '~' } else { ' ' }, self.inks.blue, 0.8);
        }
        if self.mean(&streets.motorway, cell) > 0.22 {
            return struck('#', self.inks.red, 1.0);
        }
        if self.mean(&streets.main, cell) > 0.22 {
            return struck('#', self.inks.black, 1.0);
        }
        if self.mean(&streets.side, cell) > 0.16 {
            return struck(self.sign_that_runs_like(&streets.side, cell), self.inks.black, 0.75);
        }
        if self.mean(&streets.green, cell) > 0.5 {
            const GRASS: [char; 4] = ['"', ',', '"', '\''];
            let blade = (grain(column as i32, row as i32) * GRASS.len() as f32) as usize % GRASS.len();
            return struck(GRASS[blade], self.inks.quiet, 0.4);
        }
        self.blank()
    }

    fn sign_that_runs_like(&self, road: &[u8], cell: Cell) -> char {
        let [width, height] = self.letter;
        let [x, y] = cell.corner;
        let both_ends = |one: [i64; 2], other: [i64; 2], size: [i64; 2]| {
            [one, other].map(|[dx, dy]| self.terrain.mean(road, [x + dx, y + dy], size)).iter().sum::<f32>()
        };
        let (half, end) = ([width / 2, height / 4], [width * 3 / 8, height / 4]);
        let signs = [
            ('|', both_ends([width / 4, 0], [width / 4, height - half[1]], half)),
            ('-', both_ends([0, height * 3 / 8], [width - end[0], height * 3 / 8], end)),
            ('/', both_ends([0, height - half[1]], [width - half[0], 0], half)),
            ('\\', both_ends([0, 0], [width - half[0], height - half[1]], half)),
        ];
        signs.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or('+', |(sign, _)| sign)
    }
}

fn sea(cell: Cell, far_inland: f32) -> Sign {
    let [column, row] = cell.in_the_world;
    let wave = noise_with_smaller_waves(column as f32 / 13.0, row as f32 * 0.9);
    Sign::of(match (column + 2 * row).rem_euclid(4) {
        _ if wave > 0.58 => '~',
        _ if far_inland > -14.0 => '-',
        0 => '.',
        _ => ' ',
    })
}

use super::look::{DARK as SHADOW, DARK_INK, LIGHT_INK};
use crate::map::look::{Drawing, Edge, Lettering, Look, Paint, Smooth, StandsOut, Terrain, part, rises};
use crate::ui::design::noise::{grain, noise};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::units::ZeroToOne;

const SHEETS: usize = 5;
const FLOOR: usize = 0;
const FURTHEST_A_SHADOW_REACHES: f32 = 9.0;
const LAND: usize = SHEETS - 1;

struct Papers {
    from_the_floor: [Rgb; SHEETS],
    moss: Rgb,
    groove: Rgb,
    deep_in_a_groove: Rgb,
    crease: Rgb,
    strength_of_a_shadow: f32,
    light_on_an_edge: f32,
    light_beside_a_crease: f32,
}

const LIGHT_PAPERS: Papers = Papers {
    from_the_floor: [rgb(0x7FA0B4), rgb(0x95B3C3), rgb(0xACC5D1), rgb(0xC4D6DC), rgb(0xF3EFE4)],
    moss: rgb(0xD2DDC2),
    groove: rgb(0xBFB8A6),
    deep_in_a_groove: rgb(0x8F8776),
    crease: rgb(0x6F6A5C),
    strength_of_a_shadow: 0.34,
    light_on_an_edge: 0.55,
    light_beside_a_crease: 0.7,
};

const DARK_PAPERS: Papers = Papers {
    from_the_floor: [rgb(0x0B1420), rgb(0x101C2B), rgb(0x172638), rgb(0x203347), rgb(0x3B5066)],
    moss: rgb(0x3D5E58),
    groove: rgb(0x16222F),
    deep_in_a_groove: rgb(0x0B121B),
    crease: rgb(0x0B121B),
    strength_of_a_shadow: 0.62,
    light_on_an_edge: 0.16,
    light_beside_a_crease: 0.14,
};

pub static LIGHT: Look = Look {
    is_light: true,
    land: LIGHT_PAPERS.from_the_floor[LAND],
    water: LIGHT_PAPERS.from_the_floor[1],
    space_past_the_poles: LIGHT_PAPERS.from_the_floor[FLOOR],
    lettering: lettering(DARK_INK, rgb(0xFBF9F2)),
    draw: |terrain| draw(terrain, &LIGHT_PAPERS),
    lens: None,
};

pub static DARK: Look = Look {
    is_light: false,
    land: DARK_PAPERS.from_the_floor[LAND],
    water: DARK_PAPERS.from_the_floor[1],
    space_past_the_poles: DARK_PAPERS.from_the_floor[FLOOR],
    lettering: lettering(LIGHT_INK, rgb(0x26374A)),
    draw: |terrain| draw(terrain, &DARK_PAPERS),
    lens: None,
};

const fn lettering(ink: Rgb, around: Rgb) -> Lettering {
    let stands_out = StandsOut::OnAPlate { edge: Edge::None, corner: 1.0, padding: 5.0, is_lifted: true };
    Lettering { ink, around, font: family::NEWS, times_the_size: 1.12, heaviest: 500.0, stands_out }
}

struct Sheets {
    nearest: Smooth,
    middle: Smooth,
    furthest: Smooth,
}

impl Sheets {
    fn cut(terrain: &Terrain) -> Sheets {
        let scale = terrain.pixels_per_point;
        let inland = terrain.points_inland();
        let sharpness_of_the_coast = if terrain.is_close() { 0.0 } else { 0.5 };
        Sheets {
            nearest: inland.blurred(sharpness_of_the_coast * scale),
            middle: inland.blurred(4.0 * scale),
            furthest: inland.blurred(9.0 * scale),
        }
    }

    fn points_from_the_edge(&self, sheet: usize, [x, y]: [f32; 2]) -> f32 {
        match sheet {
            1 => self.furthest.at(x, y) + 34.0,
            2 => self.furthest.at(x, y) + 18.0,
            3 => self.middle.at(x, y) + 7.0,
            LAND => self.nearest.at(x, y),
            _ => f32::INFINITY,
        }
    }

    fn all_that_show(&self, at: [f32; 2], pixels_per_point: f32) -> Showing {
        let mut from_the_edge = [f32::INFINITY; SHEETS];
        let mut lowest = LAND;
        loop {
            from_the_edge[lowest] = self.points_from_the_edge(lowest, at);
            if lowest == FLOOR || cover(from_the_edge[lowest], pixels_per_point) == 1.0 {
                return Showing { lowest, from_the_edge };
            }
            lowest -= 1;
        }
    }
}

struct Showing {
    lowest: usize,
    from_the_edge: [f32; SHEETS],
}

fn cover(points_from_the_edge: f32, pixels_per_point: f32) -> ZeroToOne {
    (points_from_the_edge * pixels_per_point + 0.5).clamp(0.0, 1.0)
}

fn draw(terrain: &Terrain, papers: &Papers) -> Drawing {
    let scale = terrain.pixels_per_point;
    let sheets = Sheets::cut(terrain);
    let fibres = terrain.smooth(2, |x, y| (noise(x / 2.2, y / 9.0) - 0.5) * 0.022);
    Drawing::pixel_by_pixel(terrain, |x, y| {
        let at = [x as f32, y as f32];
        let [px, py] = terrain.points_in_the_world(at[0], at[1]);
        let here = terrain.pixel(x, y);
        let Showing { lowest, from_the_edge } = sheets.all_that_show(at, scale);

        let mut color = papers.from_the_floor[FLOOR];
        let mut shadow = 0.0;
        for (sheet, &from_the_edge) in from_the_edge.iter().enumerate().skip(lowest) {
            let cover = cover(from_the_edge, scale);
            if cover < 1.0 && from_the_edge > -FURTHEST_A_SHADOW_REACHES {
                let shade = shade_under(&sheets, sheet, at, scale);
                color = color.mix(SHADOW, shade * papers.strength_of_a_shadow * 0.45);
                shadow = 1.0 - (1.0 - shadow) * (1.0 - shade * papers.strength_of_a_shadow * 0.55);
            }
            if cover == 0.0 {
                continue;
            }
            let is_mossy = if sheet == LAND { moss_and_its_edge(terrain, at, here) } else { None };
            let paper = papers.from_the_floor[sheet];
            let paper = is_mossy.map_or(paper, |[moss, edge]| paper.mix(SHADOW, edge * 0.16).mix(papers.moss, moss));
            let light = rises(1.2, 0.1, from_the_edge) * 0.5 * papers.light_on_an_edge;
            color = color.mix(paper.mix(WHITE, light), cover);
            shadow *= 1.0 - cover;
        }
        if let Some([groove, light_in_it]) = groove(terrain, at, here) {
            color = color.mix(papers.groove.mix(papers.deep_in_a_groove, 1.0 - light_in_it), groove);
        }
        let fibre = (grain((px * 2.0) as i32, (py * 2.0) as i32) - 0.5) * 0.018 + fibres.at(at[0], at[1]);
        let color = Rgb(color.0.map(|v| (v + fibre).clamp(0.0, 1.0)));

        let crease = part(&terrain.borders, here);
        let crease_above = part(&terrain.borders, terrain.pixel_near(at[0], at[1] - scale));
        let mut over = Paint::NONE.under(SHADOW, shadow).under(papers.crease, crease * 0.75);
        over = over.under(WHITE, crease_above * (1.0 - crease) * papers.light_beside_a_crease);
        if !terrain.is_close() {
            let rim = rises(0.9, 0.0, from_the_edge[LAND].abs());
            over = over.under(papers.crease, rim * 0.35);
        }
        (color, over)
    })
}

fn shade_under(sheets: &Sheets, sheet: usize, [x, y]: [f32; 2], scale: f32) -> f32 {
    let height = if sheet == LAND { 3.4 } else { 2.6 };
    let edge_towards_the_lamp = |share: f32| {
        let away = height * share * scale;
        sheets.points_from_the_edge(sheet, [x - away * 0.8, y - away])
    };
    0.65 * rises(-2.8, 1.6, edge_towards_the_lamp(1.0)) + 0.35 * rises(-1.2, 0.8, edge_towards_the_lamp(0.45))
}

fn moss_and_its_edge(terrain: &Terrain, [x, y]: [f32; 2], here: usize) -> Option<[f32; 2]> {
    let green = &terrain.streets.as_ref()?.green;
    let scale = terrain.pixels_per_point;
    let moss = part(green, here);
    let moss_towards_the_lamp = part(green, terrain.pixel_near(x - 1.8 * scale, y - 2.2 * scale));
    Some([moss, moss_towards_the_lamp * (1.0 - moss)])
}

fn groove(terrain: &Terrain, [x, y]: [f32; 2], here: usize) -> Option<[f32; 2]> {
    let streets = terrain.streets.as_ref()?;
    let scale = terrain.pixels_per_point;
    let wide = |at: usize| part(&streets.main, at).max(part(&streets.motorway, at));
    let groove = wide(here).max(part(&streets.side, here)).max(part(&streets.small, here) * 0.45);
    let towards_the_lamp = terrain.pixel_near(x - 0.8 * scale, y - scale);
    let light_in_it = wide(towards_the_lamp).max(part(&streets.side, towards_the_lamp) * 0.8);
    Some([groove * part(&terrain.land, here), light_in_it])
}

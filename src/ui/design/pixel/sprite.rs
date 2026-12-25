use super::dots::{Dots, Raster, show};
use crate::ui::palette::{Rgb, WHITE};
use crate::weather::Sky;
use rune::{El, Pixels};
use std::cell::RefCell;
use std::collections::HashMap;

pub const SIZE: i32 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sprite {
    Sun,
    Moon,
    SunCloud,
    MoonCloud,
    Cloud,
    Drizzle,
    Rain,
    Storm,
    Snow,
    Ice,
    Fog,
    Settings,
    Map,
    Back,
}

impl Sprite {
    pub fn of(sky: Sky, is_dark: bool) -> Sprite {
        match sky {
            Sky::Clear if is_dark => Sprite::Moon,
            Sky::Clear => Sprite::Sun,
            Sky::Partly if is_dark => Sprite::MoonCloud,
            Sky::Partly => Sprite::SunCloud,
            Sky::Cloudy => Sprite::Cloud,
            Sky::Drizzle => Sprite::Drizzle,
            Sky::Rain => Sprite::Rain,
            Sky::Thunder => Sprite::Storm,
            Sky::Snow => Sprite::Snow,
            Sky::Ice => Sprite::Ice,
            Sky::Fog => Sprite::Fog,
        }
    }

    #[rustfmt::skip]
    fn rows(self) -> [&'static str; SIZE as usize] {
        match self {
            Sprite::Sun => [
                ".....#.....", ".#.......#.", "...#####...", "..#######..", "..#######..", "#.#######.#",
                "..#######..", "..#######..", "...#####...", ".#.......#.", ".....#.....",
            ],
            Sprite::Moon => [
                "....####...", "..####.....", ".####......", ".###.......", "####.......", "####.......",
                "####......#", ".####....##", ".#########.", "..#######..", "....###....",
            ],
            Sprite::SunCloud => [
                ".......#...", "...#.....#.", "......###..", ".....#####.", "..###.####.", ".#####.###.",
                "#######....", "#########..", "##########.", "##########.", ".########..",
            ],
            Sprite::MoonCloud => [
                "......###..", ".....##....", ".....##....", "..###.##..#", ".#####.####", "#######....",
                "#########..", "##########.", "##########.", ".########..", "...........",
            ],
            Sprite::Cloud => [
                "...........", "....###....", "...#####...", ".########..", ".#########.", "###########",
                "###########", "###########", ".#########.", "...........", "...........",
            ],
            Sprite::Drizzle => [
                "..#........", "..#.....#..", ".###....#..", ".###...###.", ".###...###.", "..#....###.",
                "........#..", ".....#.....", ".....#.....", "....###....", ".....#.....",
            ],
            Sprite::Rain => [
                ".....#.....", ".....#.....", "....###....", "...#####...", "..#######..", "..#######..",
                ".#########.", ".#########.", ".#########.", "..#######..", "...#####...",
            ],
            Sprite::Storm => [
                "......####.", ".....####..", "....####...", "...####....", "..########.", ".########..",
                "....####...", "...####....", "..####.....", ".###.......", ".#.........",
            ],
            Sprite::Snow => [
                ".....#.....", ".#...#...#.", "..#..#..#..", "...#.#.#...", "....###....", "###########",
                "....###....", "...#.#.#...", "..#..#..#..", ".#...#...#.", ".....#.....",
            ],
            Sprite::Ice => [
                "....###....", "..#######..", ".#########.", "###########", ".#########.", "...........",
                ".#...#...#.", "###.###.###", ".#...#...#.", "...#...#...", "..###.###..",
            ],
            Sprite::Fog => [
                "...........", ".#######...", "...........", "..#########", "...........", "########...",
                "...........", "..########.", "...........", ".######....", "...........",
            ],
            Sprite::Settings => [
                "...........", "..###......", "###.#######", "..###......", "...........", "......###..",
                "#######.###", "......###..", "...........", "...........", "...........",
            ],
            Sprite::Map => [
                "...#####...", "..#..#..#..", ".#..#.#..#.", "#...#.#...#", "###########", "#...#.#...#",
                "###########", "#...#.#...#", ".#..#.#..#.", "..#..#..#..", "...#####...",
            ],
            Sprite::Back => [
                "...........", "....##.....", "...##......", "..##.......", ".##########", "###########",
                ".##########", "..##.......", "...##......", "....##.....", "...........",
            ],
        }
    }

    pub fn dots(self) -> impl Iterator<Item = [i32; 2]> {
        let rows = (0..).zip(self.rows());
        rows.flat_map(|(y, row)| (0..).zip(row.bytes()).filter(|&(_, dot)| dot == b'#').map(move |(x, _)| [x, y]))
    }

    pub fn draw(self, raster: Raster, ink: Rgb) -> El {
        thread_local!(static PAINTED_IN_WHITE: RefCell<HashMap<Sprite, Pixels>> = RefCell::default());
        let paint = || {
            let mut dots = Dots::see_through(SIZE as usize, SIZE as usize);
            self.dots().for_each(|[x, y]| dots.set(x, y, WHITE));
            let pixels = Pixels::new();
            dots.put_on(&pixels);
            pixels
        };
        let pixels = PAINTED_IN_WHITE.with_borrow_mut(|painted| painted.entry(self).or_insert_with(paint).clone());
        show(&pixels, [SIZE, SIZE], raster).pixels_tint(ink.into())
    }
}

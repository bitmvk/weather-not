use super::paper::{Ink, Inks};
use crate::weather::Sky;

pub const SIGNS_PER_LETTER: usize = 2;
pub const COLUMNS_OF_A_SKY: usize = 5;
pub const ROWS_OF_A_SKY: usize = 2;

type Layer = (Ink, &'static [&'static str]);

pub struct Vignette(Vec<Layer>);

fn twice_as_large(letter: char) -> [[char; 2]; 2] {
    match letter {
        '/' => [[' ', '/'], ['/', ' ']],
        '\\' => [['\\', ' '], [' ', '\\']],
        '(' => [['/', ' '], ['\\', ' ']],
        ')' => [[' ', '\\'], [' ', '/']],
        '*' => [['\\', '/'], ['/', '\\']],
        'o' => [['/', '\\'], ['\\', '/']],
        '-' => [['_', '_'], [' ', ' ']],
        '\'' | '`' | '~' => [[letter, letter], [' ', ' ']],
        '_' | '.' => [[' ', ' '], [letter, letter]],
        filled => [[filled, filled], [filled, filled]],
    }
}

impl Vignette {
    pub fn letters_for(&self, finer: usize) -> Vec<([usize; 2], char, Ink)> {
        match finer / SIGNS_PER_LETTER {
            1 => self.letters().collect(),
            2 => self
                .letters()
                .flat_map(|([x, y], letter, ink)| {
                    let enlarged = twice_as_large(letter);
                    [[0, 0], [1, 0], [0, 1], [1, 1]]
                        .map(|[right, down]| ([2 * x + right, 2 * y + down], enlarged[down][right], ink))
                })
                .filter(|(_, letter, _)| *letter != ' ')
                .collect(),
            _ => unreachable!("a letter is as wide as two signs or four"),
        }
    }

    fn letters(&self) -> impl Iterator<Item = ([usize; 2], char, Ink)> {
        self.0.iter().flat_map(|&(ink, rows)| {
            let row = move |(y, row): (usize, &'static &'static str)| {
                row.chars().enumerate().map(move |(x, letter)| ([x, y], letter, ink))
            };
            rows.iter().enumerate().flat_map(row).filter(|(_, letter, _)| *letter != ' ')
        })
    }

    pub fn sky(sky: Sky, is_dark: bool, inks: Inks) -> Vignette {
        const RAIN_CLOUD: Layer = (Ink::Black, &[r"  .(:;|}. ", r" (:;|}@@@)"]);
        let under_a_cloud = |ink: Ink, falls: &'static [&'static str]| vec![RAIN_CLOUD, (ink, falls)];
        Vignette(match sky {
            Sky::Clear if is_dark => vec![(Ink::Orange, &[r"   .@@'   ", r"  @@@     ", r"  @@@.  . ", r"   '@@@'  "])],
            Sky::Clear => vec![
                (Ink::Rays, &[r"  \    /  ", r" -      - ", r" -      - ", r"  /    \  "]),
                (Ink::Orange, &[r"    __    ", r"  .@@@@.  ", r"  `@@@@'  ", r"    `'    "]),
            ],
            Sky::Partly if is_dark => vec![
                (Ink::Orange, &[r"      .@' ", r"     @@.  ", r"      .@@'"]),
                (Ink::Black, &[r"          ", r"  .-.     ", r" (:;|)    ", r"(:;|}@@@) "]),
            ],
            Sky::Partly => vec![
                (Ink::Rays, &[r"    \    /", r"         -", r"         -"]),
                (Ink::Orange, &[r"      __  ", r"     @@@@ ", r"       @@ "]),
                (Ink::Black, &[r"          ", r"  .-.     ", r" (:;|).   ", r"(:;|}@@@) "]),
            ],
            Sky::Cloudy => vec![(Ink::Black, &[r"    .--.  ", r" .-(:;|}. ", r"(:;;|}}@@)", r" `~~~~~~' "])],
            Sky::Fog => vec![(Ink::Quiet, &[r" -=====-  ", r"   -=====-", r" -=====-  ", r"  -====-  "])],
            Sky::Drizzle => under_a_cloud(Ink::Blue, &["", "", r"   '  '  '", r"  '  '  ' "]),
            Sky::Rain => under_a_cloud(Ink::Blue, &["", "", r"  / / / / ", r" / / / /  "]),
            Sky::Ice => under_a_cloud(Ink::Blue, &["", "", r"  o / o / ", r" / o / o  "]),
            Sky::Snow => under_a_cloud(Ink::Blue, &["", "", r"  *  *  * ", r"    *  *  "]),
            Sky::Thunder => under_a_cloud(inks.ink_of_a_bolt(), &["", "", r"     /_   ", r"      /'  "]),
        })
    }

    pub fn sky_on_one_row(sky: Sky, is_dark: bool, inks: Inks) -> Vignette {
        const RAIN_CLOUD: Layer = (Ink::Black, &[r"  .(:|).  "]);
        let under_a_cloud = |ink: Ink, falls: &'static [&'static str]| vec![RAIN_CLOUD, (ink, falls)];
        Vignette(match sky {
            Sky::Clear if is_dark => vec![(Ink::Orange, &[r"   .@'    ", r"   `@@-'  "])],
            Sky::Clear => {
                vec![(Ink::Rays, &[r"  \    /  ", r"  /    \  "]), (Ink::Orange, &[r"   .@@.   ", r"   `@@'   "])]
            }
            Sky::Partly => {
                vec![(Ink::Orange, &[r"      @@. ", r"        ' "]), (Ink::Black, &[r"   .-.    ", r"  (:;|})  "])]
            }
            Sky::Cloudy => vec![(Ink::Black, &[r"   .--.   ", r"  (:|}@)  "])],
            Sky::Fog => vec![(Ink::Quiet, &[r"  -====-  ", r" -====-   "])],
            Sky::Drizzle => under_a_cloud(Ink::Blue, &["", r"   ' ' '  "]),
            Sky::Rain => under_a_cloud(Ink::Blue, &["", r"  / / /   "]),
            Sky::Ice => under_a_cloud(Ink::Blue, &["", r"  o / o   "]),
            Sky::Snow => under_a_cloud(Ink::Blue, &["", r"  * * *   "]),
            Sky::Thunder => under_a_cloud(inks.ink_of_a_bolt(), &["", r"    /_/   "]),
        })
    }

    pub fn sun_on_the_horizon() -> Vignette {
        Vignette(vec![(Ink::Rays, &[r" \      / ", r"-        -"]), (Ink::Orange, &[r"   .--.   ", r"  (@@@@)  "])])
    }

    pub fn warning_triangle() -> Vignette {
        Vignette(vec![(Ink::Red, &[r"   /\   ", r"  /||\  ", r" / '' \ ", r"/__()__\"])])
    }

    pub fn arrow_back() -> Vignette {
        Vignette(vec![(Ink::Red, &[r"  /", r" /______", r" \", r"  \"])])
    }

    pub fn arrow_down() -> Vignette {
        Vignette(vec![(Ink::Red, &[r"\  /", r" \/ "])])
    }

    pub fn sliders() -> Vignette {
        Vignette(vec![(Ink::Black, &["--(@)-------", "-------(@)--", "----(@)-----"])])
    }

    pub fn globe() -> Vignette {
        Vignette(vec![(Ink::Black, &[r" .-'|`-. ", r"(---|---)", r"(---|---)", r" `-.|.-' "])])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::ascii::paper::tests::paper;

    const SKIES: [Sky; 10] = [
        Sky::Clear,
        Sky::Partly,
        Sky::Cloudy,
        Sky::Fog,
        Sky::Drizzle,
        Sky::Rain,
        Sky::Ice,
        Sky::Snow,
        Sky::Thunder,
        Sky::Clear,
    ];

    #[test]
    fn every_sky_fits_its_columns_and_no_two_look_alike() {
        let inks = paper(360.0, 1.0).inks;
        for (tall, draw) in
            [(ROWS_OF_A_SKY, Vignette::sky as fn(Sky, bool, Inks) -> Vignette), (1, Vignette::sky_on_one_row)]
        {
            let mut drawn: Vec<Vec<_>> = Vec::new();
            for (i, sky) in SKIES.into_iter().enumerate() {
                let is_dark = i + 1 == SKIES.len();
                let letters: Vec<_> = draw(sky, is_dark, inks).letters().collect();
                let fits = |&([x, y], ..): &([usize; 2], char, Ink)| {
                    x < COLUMNS_OF_A_SKY * SIGNS_PER_LETTER && y < tall * SIGNS_PER_LETTER
                };
                assert!(letters.iter().all(fits), "{sky:?}");
                let shape: Vec<_> = letters.into_iter().map(|(at, letter, _)| (at, letter)).collect();
                assert!(!drawn.contains(&shape), "{sky:?}");
                drawn.push(shape);
            }
        }
    }
}

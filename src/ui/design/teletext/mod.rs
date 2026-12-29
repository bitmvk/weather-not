mod map;
mod pages;
mod picture;
mod setting;
mod tables;
mod widget;
mod widget_graph;
mod widget_table;

use super::Design;
use crate::ui::app::State;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{Icon, family, style};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, LARGE_AND_HEAVY, Roundness, Theme, Titles, WholeColours};
use rune::tok::TextStyle;
use rune::{El, col, el, row, text};

const BLACK: Rgb = rgb(0x000000);
const RED: Rgb = rgb(0xFF0000);
const GREEN: Rgb = rgb(0x00FF00);
const YELLOW: Rgb = rgb(0xFFFF00);
const BLUE: Rgb = rgb(0x0000FF);
const CYAN: Rgb = rgb(0x00FFFF);
const WHITE: Rgb = rgb(0xFFFFFF);

pub const DESIGN: Design = Design {
    id: "teletext",
    name: "Teletext",
    about: "Page 100 of an old television. Print only.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    widget: |widget, size, _| widget::view(widget, size),
    step: |_, _, _| false,
    small_picture_by_day_and_by_night: [
        include_bytes!("../../../../assets/designs/teletext.webp"),
        include_bytes!("../../../../assets/designs/teletext-dark.webp"),
    ],
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_handwritten: false,
};

fn theme(_: &State) -> Theme {
    Theme {
        page: BLACK,
        bar_and_cities: BLACK,
        panel_over_the_map: BLACK,
        ink: WHITE,
        picked: YELLOW,
        ink_on_picked: BLACK,
        font: family::TELETEXT_NARROW,
        titles: Titles {
            font: family::TELETEXT_NARROW,
            times_the_size: 1.0,
            of_a_page: LARGE_AND_HEAVY,
            of_a_section: LARGE_AND_HEAVY,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(0.0),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: None },
        button: Button { height: 54.0, corner: 0.0, letters: 17.0, weight: 700.0 },
        corner_of_a_panel: 0.0,
        least_for_a_finger: 0.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: 20.0,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: CYAN,
            box_ground: BLUE,
            edge: CYAN,
            layer_that_is_on: BLUE,
            ink_on_a_layer: WHITE,
            control_that_is_on: WHITE,
            track: BLACK,
        }),
    }
}

const COLUMNS_OF_A_PAGE: f32 = 40.0;
const PLAIN_WIDTH_PER_SIZE: f32 = 0.6;
const TALL_WIDTH_PER_SIZE: f32 = 0.3;
const LEADING_OF_BIG_LETTERS: f32 = 1.05;

type Columns = f32;

#[derive(Clone, Copy)]
struct Grid {
    letter: f32,
}

impl Grid {
    fn of_a_page(width: f32) -> Grid {
        Grid { letter: width / COLUMNS_OF_A_PAGE }
    }

    fn x(self, columns: Columns) -> f32 {
        columns * self.letter
    }

    fn say(self, words: impl Into<String>, ink: Rgb) -> El {
        let font = style(family::TELETEXT, self.letter / PLAIN_WIDTH_PER_SIZE, 400.0);
        text(words.into()).font(font).color(ink.into())
    }

    fn height_of_tall_letters(self) -> f32 {
        self.letter / TALL_WIDTH_PER_SIZE
    }

    fn tall(self, words: impl Into<String>, ink: Rgb) -> El {
        let size = self.height_of_tall_letters();
        let font = TextStyle { line_height: size, ..style(family::TELETEXT_TALL, size, 400.0) };
        text(words.into()).font(font).color(ink.into())
    }

    fn height_of_big_letters(self, times: f32) -> f32 {
        self.letter / PLAIN_WIDTH_PER_SIZE * times * LEADING_OF_BIG_LETTERS
    }

    fn big(self, words: impl Into<String>, times: f32, ink: Rgb) -> El {
        let size = self.letter / PLAIN_WIDTH_PER_SIZE * times;
        let font = TextStyle { line_height: self.height_of_big_letters(times), ..style(family::TELETEXT, size, 400.0) };
        text(words.into()).font(font).color(ink.into())
    }

    fn tell_across_the_page(self, words: impl Into<String>, ink: Rgb) -> El {
        col().w_full().px(self.letter).child(self.say(words, ink).wrap().w_full())
    }

    fn from(self, column: Columns, child: El) -> El {
        row().pin(Some(self.x(column)), Some(0.0), None, Some(0.0)).items_center().child(child)
    }

    fn up_to(self, column: Columns, child: El) -> El {
        let right = self.x(COLUMNS_OF_A_PAGE - column);
        row().pin(None, Some(0.0), Some(right), Some(0.0)).items_center().child(child)
    }

    fn band(self, title: &str, page_number: usize, ground: Rgb, ink: Rgb) -> El {
        el().w_full()
            .h(36.0)
            .fill(ground.into())
            .child(self.from(1.0, self.tall(title, ink)))
            .child(self.up_to(39.0, self.say(page_number.to_string(), ink)))
    }
}

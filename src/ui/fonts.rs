use rune_font::FontRef;

pub mod family {
    pub const PRINT: &str = "Archivo";
    pub const TELETEXT: &str = "Bedstead";
    pub const TELETEXT_NARROW: &str = "Bedstead Condensed";
    pub const TELETEXT_TALL: &str = "Bedstead Ultra Condensed";
    pub const PIXEL: &str = "Jersey 10";
    pub const MATERIAL: &str = "Google Sans Flex";
    pub const ONE_UI: &str = "Inter";
    pub const LINE_PRINTER: &str = "Cousine";
    pub const NEWS: &str = "Newsreader";
    pub const NUMBER_IN_THE_NEWS: &str = "Newsreader Display";
    pub const POSTER: &str = "League Gothic";
    pub const BOOK: &str = "Spectral";
    pub const BOOK_IN_ITALICS: &str = "Spectral Italic";
    pub const LABEL_IN_THE_NEWS: &str = "Libre Franklin";
    pub const BARRYS_NEATEST_HAND: &str = "Gloria Hallelujah";
}

struct Font {
    family: &'static str,
    file: &'static [u8],
}

macro_rules! font {
    ($family:expr, $file:literal) => {
        Font { family: $family, file: include_bytes!(concat!("../../assets/fonts/", $file)) }
    };
}

const FONTS: [Font; 20] = [
    font!(family::PRINT, "Archivo.ttf"),
    font!("Yellowtail", "Yellowtail.ttf"),
    font!("Nothing You Could Do", "NothingYouCouldDo.ttf"),
    font!("Just Me Again Down Here", "JustMeAgainDownHere.ttf"),
    font!(family::BARRYS_NEATEST_HAND, "GloriaHallelujah.ttf"),
    font!("Protest Revolution", "ProtestRevolution.ttf"),
    font!(family::TELETEXT, "Bedstead.otf"),
    font!(family::TELETEXT_NARROW, "BedsteadCondensed.otf"),
    font!(family::TELETEXT_TALL, "BedsteadUltraCondensed.otf"),
    font!(family::PIXEL, "Jersey10.ttf"),
    font!(family::MATERIAL, "GoogleSansFlex.ttf"),
    font!(family::ONE_UI, "Inter.ttf"),
    font!(family::LINE_PRINTER, "Cousine-Bold.ttf"),
    font!(family::NEWS, "Newsreader.ttf"),
    font!(family::NUMBER_IN_THE_NEWS, "NewsreaderDisplay.ttf"),
    font!(family::LABEL_IN_THE_NEWS, "LibreFranklin.ttf"),
    font!(family::POSTER, "LeagueGothic.ttf"),
    font!(family::BOOK, "Spectral-Medium.ttf"),
    font!(family::BOOK, "Spectral-SemiBold.ttf"),
    font!(family::BOOK_IN_ITALICS, "Spectral-MediumItalic.ttf"),
];

pub static FILES: [&[u8]; FONTS.len()] = {
    let mut files: [&[u8]; FONTS.len()] = [&[]; FONTS.len()];
    let mut i = 0;
    while i < FONTS.len() {
        files[i] = FONTS[i].file;
        i += 1;
    }
    files
};

pub fn first_file_of(family: &str) -> &'static [u8] {
    FONTS.iter().find(|font| font.family == family).expect("a family that the app brings along").file
}

pub fn that_has_every_letter_of(words: &str, wanted: &'static str) -> &'static str {
    let is_in_every_font = |letter: char| (' '..='~').contains(&letter);
    if words.chars().all(is_in_every_font) || has_every_letter_of(words, wanted) { wanted } else { family::PRINT }
}

fn has_every_letter_of(words: &str, family: &str) -> bool {
    const FAULTLESS: &str = "a font that the app brings along";
    let font = FontRef::from_data(first_file_of(family)).expect(FAULTLESS);
    let letters = font.cmap().expect(FAULTLESS);
    words.chars().all(|letter| letters.map(letter).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::DESIGNS;

    #[test]
    fn a_name_is_drawn_in_one_font_that_has_all_its_letters() {
        for look in DESIGNS.iter().flat_map(|design| design.map_by_day_and_by_night) {
            let wanted = look.lettering.font;
            for town in crate::map::towns_from_the_largest() {
                let font = that_has_every_letter_of(&town.name, wanted);
                assert!(has_every_letter_of(&town.name, font), "{} in {font}", town.name);
            }
            assert_eq!(that_has_every_letter_of("Tromsø", wanted), wanted);
        }
    }
}

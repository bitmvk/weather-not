use super::paper::Inks;
use super::signs::Sheet;
use crate::ui::palette::Rgb;
use crate::weather::Sky;

pub const WIDE: usize = 3;

type Letters = (&'static str, Rgb);

fn in_two_rows(sky: Sky, is_dark: bool, inks: Inks) -> [Letters; 2] {
    let Inks { black, orange, blue, red, quiet, .. } = inks;
    match sky {
        Sky::Clear if is_dark => [(" _ ", orange), ("(_(", orange)],
        Sky::Clear => [("\\|/", orange), ("-O-", orange)],
        Sky::Partly => [(" _*", orange), ("(_)", black)],
        Sky::Cloudy => [(" _ ", black), ("(_)", black)],
        Sky::Fog => [("---", quiet), (" --", quiet)],
        Sky::Drizzle => [("(_)", black), ("' '", blue)],
        Sky::Rain => [("(_)", black), ("'/'", blue)],
        Sky::Ice => [("(_)", black), ("o/o", blue)],
        Sky::Snow => [("(_)", black), ("* *", blue)],
        Sky::Thunder => [("(_)", black), ("/_/", red)],
    }
}

pub fn draw(sheet: &mut Sheet, [column, row]: [usize; 2], sky: Sky, is_dark: bool, inks: Inks) {
    for (i, (letters, ink)) in in_two_rows(sky, is_dark, inks).into_iter().enumerate() {
        sheet.write(column, row + i, letters, ink);
    }
}

pub fn draw_in_one_row(sheet: &mut Sheet, [column, row]: [usize; 2], sky: Sky, is_dark: bool, inks: Inks) {
    let [_, below] = in_two_rows(sky, is_dark, inks);
    let (letters, ink) = if sky == Sky::Partly { ("(_*", inks.orange) } else { below };
    sheet.write(column, row, letters, ink);
}

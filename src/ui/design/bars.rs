use super::grouped::{Letters, Size};
use super::{bar_across_the_bottom, tab_of_a_day};
use crate::report::Report;
use crate::ui::palette::Rgb;
use crate::ui::parts::Icon;
use rune::{El, el, row};

const BESIDE_THE_DAYS: f32 = 8.0;

pub struct Days {
    pub width: f32,
    pub name: (Letters, Size),
    pub date: (Letters, Size),
    pub ink: Rgb,
    pub ink_when_shown: Rgb,
    pub dressed: Box<dyn Fn(El, bool) -> El>,
}

impl Days {
    pub fn tall(&self) -> f32 {
        const AROUND_THE_WORDS: f32 = 18.0;
        self.name.0.height(self.name.1) + self.date.0.height(self.date.1) + AROUND_THE_WORDS
    }

    pub fn view(&self, report: &Report, picked: usize) -> El {
        const NARROWEST_SO_A_WEEK_FITS: f32 = 44.0;
        const AROUND_A_TAB: f32 = 8.0;
        let tall = self.tall();
        let tabs = (0..report.days.len()).map(|i| {
            let is_shown = i == picked;
            let ink = if is_shown { self.ink_when_shown } else { self.ink };
            let date = report.zone.day_of_the_month(report.days[i].noon()).to_string();
            let tab = tab_of_a_day(report, i, is_shown)
                .min_w(NARROWEST_SO_A_WEEK_FITS * self.name.0.times.max(1.0))
                .h(tall - AROUND_A_TAB)
                .child(self.name.0.say(&report.day_name(i)[..3], self.name.1, ink))
                .child(self.date.0.say(date, self.date.1, ink));
            (self.dressed)(tab, is_shown)
        });
        let days = row().min_w(self.width).px(BESIDE_THE_DAYS).items_center().children(tabs);
        row().w_full().h(tall).items_center().scroll_x().child(days)
    }
}

pub struct SettingsCityAndMap<'a> {
    pub city: &'a str,
    pub letters: (Letters, Size),
    pub ink: Rgb,
    pub wide_at_the_sides: f32,
}

impl SettingsCityAndMap<'_> {
    pub fn view(self) -> El {
        let SettingsCityAndMap { city, letters: (letters, size), ink, wide_at_the_sides } = self;
        let side = |icon: Icon| el().w(wide_at_the_sides).press_scale(0.94).child(icon.draw(24.0, ink));
        let words = letters.say(city, size, ink).truncate().shrink().min_w(0.0);
        let arrow = Icon::Down.draw(14.0, ink);
        let city_and_arrow = row().gap(8.0).items_center().min_w(0.0).child(words).child(arrow);
        bar_across_the_bottom([side(Icon::Sliders), el().child(city_and_arrow), side(Icon::Globe)], city)
    }
}

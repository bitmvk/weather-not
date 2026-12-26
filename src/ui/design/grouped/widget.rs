use super::{LEAST_FOR_A_FINGER, Letters, Pair, Size};
use crate::barry::{Scene, read_aloud};
use crate::interpolation::curve_past_hours;
use crate::report::{FactBesideTheTemperature, Headline};
use crate::ui::brush::Brush;
use crate::ui::design::chart::{likely_range, values_under_a_label};
use crate::ui::face::{Face, Part, facts_as_wide_as, on_tap, sheet, temperatures_of};
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::parts::{Icon, SkyInks, sky_icon_in};
use crate::ui::sky;
use crate::ui::theme::Surface;
use crate::ui::widget::{Kind, Tap, Widget};
use crate::units::{Celsius, Extent, ZeroToOne};
use crate::weather::forecast::temperatures;
use crate::weather::{Hour, Sky};
use rune::text::measure;
use rune::{Color, El, LineCap, Shape, canvas, col, el, row};
use std::f32::consts::FRAC_PI_2;

const SIDE: f32 = 12.0;
const ICON: f32 = 24.0;
const PADDING_OF_A_SIGN: f32 = 8.0;
const SPACE_IN_A_COLUMN: f32 = 12.0;
const AROUND_A_BAR: f32 = 8.0;
const LEAST_FOR_A_BAR: f32 = 26.0 + AROUND_A_BAR;
const STRENGTH_OF_A_TRACK: f32 = 0.3;
const HEIGHT_OF_A_LABEL: f32 = 22.0;
const BELOW_THE_COLUMNS: f32 = 8.0;
const GAP_ABOVE_A_REMARK: f32 = 4.0;
const LOST_BY_ROUNDING_TO_WHOLE_PIXELS: f32 = 1.0;
const HEIGHT_OF_A_NAME: f32 = 20.0;
const SPACE_ABOVE_A_FACT: f32 = 6.0;
const LEAST_FOR_A_NUMBER_AND_ITS_SKY: f32 = 96.0;
const INK_ON_A_LIGHT_WALLPAPER: Rgb = rgb(0x16181C);

#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub letters: Letters,
    pub letters_of_a_headline: Letters,
    pub ground: Rgb,
    pub weather: &'a dyn Fn([f32; 2]) -> El,
    pub inks: Pair,
    pub accent: Rgb,
    pub track: Color,
    pub sky: SkyInks,
    pub warning: Pair,
    pub now: Option<Pair>,
    pub headlines_from_the_largest: &'static [Size],
    pub number: Size,
    pub body: Size,
    pub small: Size,
    pub weight_of_a_name: f32,
    pub thickness_of_a_line: f32,
    pub roundness: ZeroToOne,
    pub brush: Option<Brush>,
    pub emblem: &'a dyn Fn(&Look, Reading, [f32; 2]) -> El,
}

pub struct Reading {
    pub temperature: String,
    pub sky: Sky,
    pub is_dark: bool,
}

impl<'a> Look<'a> {
    fn on(self, widget: &Widget) -> Look<'a> {
        if !widget.choice.see_through {
            return self;
        }
        let ink = if widget.stands_on_a_light_wallpaper() { INK_ON_A_LIGHT_WALLPAPER } else { WHITE };
        let inks = Pair { ink, quiet: ink, ..self.inks };
        Look {
            inks,
            accent: ink,
            track: ink.alpha(STRENGTH_OF_A_TRACK),
            sky: SkyInks { cloud: ink, rain: ink, gold: ink },
            now: None,
            emblem: &number_beside_its_sky,
            ..self
        }
    }

    fn painted(&self, el: El, name: &str, ground: impl Into<Color>) -> El {
        Surface::filled(ground).under(el, name, self.brush)
    }

    fn height_of_a_headline(&self, words: &str, size: Size, width: f32) -> f32 {
        height_of_words(self.letters_of_a_headline, words, size, width)
    }

    fn fits(&self, words: &str, size: Size, [width, height]: [f32; 2]) -> bool {
        let width_of = |word: &str| measure(word, &[], self.letters_of_a_headline.style(size), None).0;
        words.split(' ').all(|word| width_of(word) <= width) && self.height_of_a_headline(words, size, width) <= height
    }

    fn headline(&self, words: &str, ink: Rgb, room: [f32; 2]) -> (El, f32) {
        let sizes = self.headlines_from_the_largest;
        let size = *sizes.iter().find(|size| self.fits(words, **size, room)).unwrap_or(&sizes[sizes.len() - 1]);
        let lines = (room[1] / self.letters_of_a_headline.height(size)).floor().max(1.0);
        let tall = self.height_of_a_headline(words, size, room[0]).min(lines * self.letters_of_a_headline.height(size));
        (self.letters_of_a_headline.tell(words, size, ink).max_lines(lines as usize), tall)
    }

    fn headline_and_remark(&self, [words, remark]: [&str; 2], inks: Pair, room: [f32; 2]) -> Vec<El> {
        let sizes = self.headlines_from_the_largest;
        let above_the_remark = room[1] - GAP_ABOVE_A_REMARK - height_of_words(self.letters, remark, self.body, room[0]);
        let size_with_a_remark = sizes.iter().find(|size| self.fits(words, **size, [room[0], above_the_remark]));
        match size_with_a_remark {
            Some(&size) => {
                vec![
                    self.letters_of_a_headline.tell(words, size, inks.ink),
                    self.letters.tell(remark, self.body, inks.quiet),
                ]
            }
            None => vec![self.headline(words, inks.ink, room).0],
        }
    }
}

fn height_of_words(letters: Letters, words: &str, size: Size, width: f32) -> f32 {
    measure(words, &[], letters.style(size), Some(width.max(1.0))).1
}

pub fn number_beside_its_sky(
    look: &Look,
    Reading { temperature, sky, is_dark }: Reading,
    [width, height]: [f32; 2],
) -> El {
    const GAP: f32 = 6.0;
    const ICON_PER_LETTER: f32 = 0.65;
    let of = |letters: f32| Size::new(letters, letters * 1.15, look.number.weight);
    let as_high_as_the_room = look.number.letters.min(height * 0.85);
    let wide =
        look.letters_of_a_headline.width(&temperature, of(as_high_as_the_room)) + ICON_PER_LETTER * as_high_as_the_room;
    let letters = as_high_as_the_room * ((width - GAP) / wide).clamp(0.0, 1.0);
    let number = look.letters_of_a_headline.say(temperature, of(letters), look.inks.ink);
    row().gap(GAP).items_center().child(number).child(sky_icon_in(look.sky, sky, is_dark, letters * ICON_PER_LETTER))
}

pub fn view(widget: &Widget, size: [f32; 2], look: Look) -> El {
    let look = look.on(widget);
    let Some(face) = Face::once_there_is_a_forecast(widget, size) else {
        return without_a_forecast(widget, size, look);
    };
    let page = Page { look, face: &face };
    let has_room_for_a_chart = face.warning().is_none() || !face.is_low();
    match widget.choice.kind() {
        Kind::Forecast if face.is_wide() => page.forecast(),
        Kind::Week if has_room_for_a_chart => {
            page.side_by_side(face.report.about_week(), face.week(), LEAST_FOR_A_FINGER)
        }
        Kind::Hours if has_room_for_a_chart => {
            page.side_by_side(face.report.about_hours(), face.hours(), page.least_width_of_an_hour())
        }
        Kind::Graph if has_room_for_a_chart => page.graph(),
        Kind::Barry => page.barry(),
        Kind::Forecast | Kind::Week | Kind::Hours | Kind::Graph | Kind::Small => page.small(),
    }
}

fn whole() -> El {
    col().absolute(0.0, 0.0).w_full().h_full()
}

fn ground(look: Look, size: [f32; 2]) -> El {
    whole().fill(look.ground.into()).child((look.weather)(size))
}

pub fn sky_over(widget: &Widget) -> sky::Look {
    match (&widget.place, &widget.forecast) {
        (Some(place), Some(forecast)) => sky::Look::over(place, forecast, widget.now),
        _ => sky::Look::sample(Scene::Night),
    }
}

fn without_a_forecast(widget: &Widget, [width, height]: [f32; 2], look: Look) -> El {
    let words = if widget.place.is_some() { widget.desk.script.head.join(" ") } else { "Tap to pick a place".into() };
    let room = [(width - 2.0 * SIDE).max(1.0), height - 2.0 * SIDE - HEIGHT_OF_A_NAME];
    let page =
        on_tap(sheet(widget, [width, height], || ground(look, [width, height])), Tap::Open, "weather not".into());
    page.child(
        whole().px(SIDE).py(SIDE).children(name(widget, look)).child(look.headline(&words, look.inks.ink, room).0),
    )
}

fn name(widget: &Widget, look: Look) -> Option<El> {
    const PIN: f32 = 14.0;
    let place = widget.place_to_name()?;
    let pin = place.follows_the_phone.then(|| Icon::Pin.draw(PIN, look.inks.quiet));
    let words =
        look.letters.say(&place.name, look.body.weighing(look.weight_of_a_name), look.inks.quiet).shrink().truncate();
    let line = row().key("place").max_w_full().h(HEIGHT_OF_A_NAME).gap(4.0).items_center();
    Some(row().w_full().child(line.min_w(0.0).shrink().child(words).children(pin)))
}

struct Page<'a> {
    look: Look<'a>,
    face: &'a Face<'a>,
}

impl Page<'_> {
    fn sheet(&self) -> El {
        self.face.sheet_that_opens_the_app(|| ground(self.look, self.face.size))
    }

    fn name(&self) -> (Option<El>, f32) {
        let name = name(self.face.widget, self.look);
        let tall = if name.is_some() { HEIGHT_OF_A_NAME } else { 0.0 };
        (name, tall)
    }

    fn emblem(&self, room: [f32; 2]) -> El {
        (self.look.emblem)(&self.look, self.reading(), room)
    }

    fn reading(&self) -> Reading {
        let report = &self.face.report;
        Reading { temperature: self.face.temperature_now(), sky: report.now.sky, is_dark: report.sun.is_down() }
    }

    fn words(&self, room: [f32; 2]) -> El {
        let [width, height] = room;
        let Page { look, face } = self;
        let (width, height) = (width.max(1.0), height.max(1.0));
        let (words, remark, label, tap) = match face.report.headline() {
            Headline::Warning { title, remark } => {
                (title.to_owned(), remark, format!("{title}. {remark}"), Tap::Alerts)
            }
            Headline::Barry { rows, remark } => (rows.join(" "), remark, read_aloud(rows, remark), Tap::Open),
        };
        let is_a_sign = tap == Tap::Alerts && self.warnings_have_their_own_ground();
        let is_a_warning_in_its_own_colours = tap == Tap::Alerts && !face.widget.choice.see_through;
        let inks = if is_a_warning_in_its_own_colours { look.warning } else { look.inks };
        let padding = if is_a_sign { PADDING_OF_A_SIGN } else { 0.0 };
        let room = [(width - 2.0 * padding).max(1.0), (height - 2.0 * padding).max(1.0)];
        let part = col().w(width).h(height).gap(GAP_ABOVE_A_REMARK).px(padding).py(padding);
        let part =
            if is_a_sign { look.painted(part.radius(16.0 * look.roundness), "warning", inks.ground) } else { part };
        let part = if is_a_sign || self.is_mostly_words() { part.justify_center() } else { part };
        on_tap(part, tap, label).children(look.headline_and_remark([&words, remark], inks, room))
    }

    fn is_mostly_words(&self) -> bool {
        match self.face.widget.choice.kind() {
            Kind::Barry => true,
            Kind::Small => self.face.is_wide(),
            _ => false,
        }
    }

    fn warnings_have_their_own_ground(&self) -> bool {
        !self.face.widget.choice.see_through && self.look.warning.ground != self.look.ground
    }

    fn height_of_a_whole_warning(&self, title: &str, width: f32) -> f32 {
        let sizes = self.look.headlines_from_the_largest;
        let padding = if self.warnings_have_their_own_ground() { 2.0 * PADDING_OF_A_SIGN } else { 0.0 };
        let words = self.look.height_of_a_headline(title, sizes[sizes.len() - 1], width - padding);
        (words + padding).max(LEAST_FOR_A_FINGER)
    }

    fn barry(&self) -> El {
        let [width, height] = self.face.size;
        let (name, above) = self.name();
        let room = [width - 2.0 * SIDE, height - 2.0 * SIDE - above];
        let words = self.words(room);
        self.sheet().child(whole().px(SIDE).py(SIDE).children(name).child(words))
    }

    fn small(&self) -> El {
        const GAP: f32 = 8.0;
        let [width, height] = self.face.size.map(|edge| (edge - 2.0 * SIDE).max(1.0));
        let (name, above) = self.name();
        let page = self.sheet();
        if self.face.is_wide() {
            let emblem = height.min(width * 0.36).min(140.0);
            let beside = width - emblem - 2.0 * GAP;
            let words = col().w(beside).children(name).child(self.words([beside, height - above]));
            let side = col().w(emblem).h_full().items_center().justify_center().gap(GAP);
            let side = side.child(self.emblem([emblem; 2])).children(self.chosen_fact());
            return page.child(row().absolute(SIDE, SIDE).size(width, height).gap(2.0 * GAP).child(side).child(words));
        }
        let emblem = (height * 0.42).clamp(28.0, 88.0).min(width);
        let fact = self.chosen_fact();
        let below = if fact.is_some() { self.look.letters.height(self.look.small) + SPACE_ABOVE_A_FACT } else { 0.0 };
        let words = self.words([width, height - above - emblem - GAP - below]);
        let foot = row().w_full().h(emblem).items_center().child(self.emblem([width, emblem]));
        page.child(whole().px(SIDE).py(SIDE).children(name).child(words).child(el().h(GAP)).child(foot).children(fact))
    }

    fn chosen_fact(&self) -> Option<El> {
        let FactBesideTheTemperature { name, value } = self.face.chosen_fact_beside_the_temperature()?;
        let Look { letters, small, inks, .. } = self.look;
        let words = row().gap(4.0).child(letters.say(name, small, inks.quiet));
        Some(words.child(letters.say(value, small.weighing(700.0), inks.ink)).pt(SPACE_ABOVE_A_FACT))
    }

    fn has_a_chosen_fact_in(&self, parts: &[Part]) -> bool {
        self.face.widget.choice.fact().is_some() && parts.iter().any(Part::has_a_fact)
    }

    fn height_of_an_hour_and_its_fact(&self) -> f32 {
        let Look { letters, small, body, .. } = self.look;
        BELOW_THE_COLUMNS + SPACE_IN_A_COLUMN + 2.0 * letters.height(small) + letters.height(body)
    }

    fn least_width_of_an_hour(&self) -> f32 {
        let Look { letters, small, .. } = self.look;
        self.face.width_of_an_hour_with_the_chosen_fact(LEAST_FOR_A_FINGER, |fact| letters.width(fact, small))
    }

    fn forecast(&self) -> El {
        const GAP: f32 = 12.0;
        let [width, height] = self.face.size;
        let room = width - 2.0 * SIDE;
        let least_width = self.least_width_of_an_hour();
        let hours = self.face.every_third_hour_that_fits(room + LOST_BY_ROUNDING_TO_WHOLE_PIXELS, least_width);
        let tall = (height * 0.45).clamp(LEAST_FOR_A_FINGER + BELOW_THE_COLUMNS, 112.0);
        let tall =
            tall.max(if self.has_a_chosen_fact_in(&hours) { self.height_of_an_hour_and_its_fact() } else { 0.0 });
        let (name, above) = self.name();
        let top = (height - tall - SIDE).max(1.0);
        let emblem = (top - 4.0).clamp(1.0, 112.0);
        let wide = emblem.max(LEAST_FOR_A_NUMBER_AND_ITS_SKY);
        let beside = room - wide - GAP;
        let words = col().w(beside).children(name).child(self.words([beside, top - above - 4.0]));
        let side = col().grow(1.0).h(top).items_end().child(self.emblem([wide, emblem]));
        self.sheet()
            .child(row().absolute(SIDE, SIDE).size(room, top).gap(GAP).child(words).child(side))
            .child(self.columns(hours, tall, 1).absolute(SIDE, height - tall))
    }

    fn side_by_side(&self, comment: Option<&str>, parts: Vec<Part>, least_width: f32) -> El {
        const GAP: f32 = 6.0;
        const SPACE_BETWEEN_ROWS: f32 = 8.0;
        let [width, height] = self.face.size;
        let room = width - 2.0 * SIDE;
        let count = (((room + LOST_BY_ROUNDING_TO_WHOLE_PIXELS) / least_width) as usize).clamp(1, parts.len());
        let (head, above) = self.head(comment, room);
        let top = if above > 0.0 { SIDE + above + GAP } else { SIDE / 2.0 };
        let (count_of_all, tall) = (parts.len(), height - top);
        let tall_enough = self.height_of_a_column(&parts) + SPACE_BETWEEN_ROWS;
        let rows = ((tall / tall_enough) as usize).clamp(1, (count_of_all / count).max(1));
        let parts = parts.into_iter().take(rows * count).collect();
        self.sheet()
            .child(col().absolute(SIDE, SIDE).size(room, above).children(head))
            .child(self.columns(parts, tall, rows).absolute(SIDE, top))
    }

    fn height_of_a_column(&self, parts: &[Part]) -> f32 {
        let has_lows = parts.iter().any(|part| part.low.is_some());
        let (lines_of_small_words, bar) = if has_lows { (3.0, LEAST_FOR_A_BAR) } else { (2.0, 0.0) };
        let letters = self.look.letters;
        let words = lines_of_small_words * letters.height(self.look.small) + letters.height(self.look.body);
        words + ICON + bar + 2.0 * SPACE_IN_A_COLUMN + BELOW_THE_COLUMNS
    }

    fn head(&self, comment: Option<&str>, room: f32) -> (Vec<El>, f32) {
        let Page { look, face } = self;
        let (name, above) = self.name();
        let has_room_for_a_comment = face.size[1] - above >= 150.0;
        let part = match (face.warning(), comment) {
            (Some(title), _) => {
                let tall = self.height_of_a_whole_warning(title, room);
                Some((self.words([room, tall]), tall))
            }
            (None, Some(comment)) if has_room_for_a_comment => {
                const PART_OF_THE_HEIGHT: f32 = 0.2;
                let two_lines = 2.0 * look.letters_of_a_headline.height(look.body);
                let tall = (face.size[1] * PART_OF_THE_HEIGHT).max(two_lines);
                Some(look.headline(comment, look.inks.ink, [room, tall]))
            }
            _ => None,
        };
        let tall = above + part.as_ref().map_or(0.0, |part| part.1);
        (name.into_iter().chain(part.map(|part| part.0)).collect(), tall)
    }

    fn columns(&self, parts: Vec<Part>, tall: f32, rows: usize) -> El {
        const MOST_TIMES_LARGER: f32 = 1.3;
        let Page { look, face } = self;
        let wide = (face.size[0] - 2.0 * SIDE).max(1.0);
        let (tall, in_a_row) = (tall / rows as f32, parts.len().div_ceil(rows).max(1));
        let has_lows = parts.iter().any(|part| part.low.is_some());
        let widest_name = look.letters.widest(parts.iter().map(|part| part.name.clone()), look.small).max(1.0);
        let is_chosen = self.has_a_chosen_fact_in(&parts);
        let widest_fact =
            |look: &Look| look.letters.widest(parts.iter().map(|part| part.fact.in_full.clone()), look.small);
        let widest = if is_chosen { widest_name.max(widest_fact(look) + 3.0) } else { widest_name };
        let times = (tall / self.height_of_a_column(&parts))
            .min(wide / in_a_row as f32 / (widest + 4.0))
            .clamp(1.0, MOST_TIMES_LARGER);
        let look = &Look { letters: Letters { times, ..look.letters }, ..*look };
        let icon = ICON * times;
        let (small, body) = (look.letters.height(look.small), look.letters.height(look.body));
        let mut left = tall - BELOW_THE_COLUMNS - SPACE_IN_A_COLUMN - small - body - if has_lows { small } else { 0.0 };
        let mut has_room_for = |height: f32| {
            let fits = left >= height;
            left -= if fits { height } else { 0.0 };
            fits
        };
        let facts = facts_as_wide_as(wide / in_a_row as f32, &parts, |fact| look.letters.width(fact, look.small));
        let comes_before_the_sky = is_chosen && has_room_for(small);
        let has_icons = has_room_for(icon + 2.0);
        let has_facts = comes_before_the_sky || (!is_chosen && facts.is_some() && has_room_for(small));
        let facts = facts.filter(|_| has_facts);
        let bar = if has_lows && has_room_for(LEAST_FOR_A_BAR) {
            (left + LEAST_FOR_A_BAR - AROUND_A_BAR).min(120.0)
        } else {
            0.0
        };
        let temps = temperatures_of(&parts);
        let mut columns = parts.into_iter().enumerate().map(|(i, part)| {
            let inks = look.now.filter(|_| i == 0).unwrap_or(look.inks);
            let track = if inks == look.inks { look.track } else { inks.ink.alpha(STRENGTH_OF_A_TRACK) };
            let ink_of_a_fact = if inks == look.inks { look.accent } else { inks.ink };
            let print = |words: String, size: Size, ink: Rgb| look.letters.say(words, size, ink);
            let fact = facts.as_ref().map(|facts| print(facts[i].clone(), look.small, ink_of_a_fact));
            let low = part.low.map(|low| print(face.report.units.temp(low), look.small, inks.quiet));
            let range = part.low.filter(|_| bar > 0.0).map(|low| self.range([low, part.high], temps, bar, track));
            let words = col()
                .w_full()
                .py(SPACE_IN_A_COLUMN / 2.0)
                .items_center()
                .child(print(part.name, look.small, inks.quiet))
                .children(has_icons.then(|| el().py(1.0).child(sky_icon_in(look.sky, part.sky, part.is_dark, icon))))
                .child(print(face.report.units.temp(part.high), look.body.weighing(700.0), inks.ink))
                .children(range)
                .children(low)
                .children(fact);
            let words = match look.now.filter(|_| i == 0) {
                Some(now) => words.radius(16.0 * look.roundness).fill(now.ground.into()),
                None => words,
            };
            let column =
                col().grow(1.0).flex_basis(0.0).min_w(0.0).h(tall).pb(BELOW_THE_COLUMNS).justify_center().child(words);
            on_tap(column, part.tap, part.label)
        });
        col().children(
            (0..rows).map(|_| row().size(wide, tall).children(columns.by_ref().take(in_a_row))).collect::<Vec<_>>(),
        )
    }

    fn range(&self, [low, high]: [Celsius; 2], temps: Extent, tall: f32, track: Color) -> El {
        const WIDE: f32 = 6.0;
        let part = |temp: Celsius| (temp - temps.least) / temps.length().max(1.0);
        let (from, to) = (tall * (1.0 - part(high)), tall * (1.0 - part(low)));
        let range = el()
            .absolute(0.0, from.min(tall - WIDE))
            .size(WIDE, (to - from).max(WIDE))
            .radius(WIDE / 2.0 * self.look.roundness);
        let range = self.look.painted(range, &format!("from {low} to {high}"), self.look.accent);
        let whole = el().size(WIDE, tall).radius(WIDE / 2.0 * self.look.roundness);
        el().py(3.0).child(self.look.painted(whole, "track", track).child(range))
    }

    fn graph(&self) -> El {
        const LEAST_BESIDE_THE_NUMBER: f32 = 100.0;
        let Page { look, face } = self;
        let [width, height] = face.size;
        let ahead = &face.report.ahead;
        let hours = &ahead[..if width < 260.0 { ahead.len().min(13) } else { ahead.len() }];
        let wide = width / hours.len() as f32;
        let middle = |i: usize| (i as f32 + 0.5) * wide;
        let room = width - 2.0 * SIDE;
        let number = if face.is_low() { 28.0 } else { 36.0 };
        let beside = room - LEAST_FOR_A_NUMBER_AND_ITS_SKY - SIDE;
        let has_words = beside >= LEAST_BESIDE_THE_NUMBER;
        let (head, above) = if has_words || face.warning().is_some() || face.widget.place_to_name().is_some() {
            self.head(face.report.about_hours(), if has_words { beside } else { room })
        } else {
            (Vec::new(), 0.0)
        };
        let has_number = has_words || above == 0.0;
        let foot = look.letters.height(look.small) + SIDE;
        let top = SIDE + above.max(if has_number { number } else { 0.0 });
        let room_for_the_line = (height - foot - top).max(1.0);
        let scale = Scale::of(hours, top, room_for_the_line);
        let y = |temp: Celsius| scale.y(temp);
        let hourly = |value: fn(&Hour) -> f32| {
            let points: Vec<_> = hours.iter().enumerate().map(|(i, hour)| [middle(i), value(hour)]).collect();
            curve_past_hours(&points, wide)
        };
        let (temps, margins) = (hourly(|hour| hour.temp), hourly(|hour| hour.margin.unwrap_or(0.0)));
        let spot = |[x, temp]: [f32; 2]| [x, y(temp)];
        let band = Shape::new().triangles(likely_range(&temps, &margins, spot), [look.track]);
        let line = match look.brush {
            Some(brush) => {
                let spots: Vec<[f32; 2]> = temps.iter().map(|&temp| spot(temp)).collect();
                brush.line_through(&spots, look.thickness_of_a_line, look.accent.into())
            }
            None => temps.windows(2).fold(Shape::new(), |shape, pair| {
                shape.line(spot(pair[0]), spot(pair[1]), look.thickness_of_a_line, LineCap::Round, look.accent.into())
            }),
        };
        let mut ends_at = 0;
        let nights = hours.chunk_by(|a, b| face.report.is_dark(a) == face.report.is_dark(b)).filter_map(|part| {
            const HOURS_OF_TWILIGHT: f32 = 1.5;
            ends_at += part.len();
            let left = (ends_at - part.len()) as f32 * wide;
            let night = el().absolute(left, 0.0).size(part.len() as f32 * wide, height);
            let [day, dark] = [0.0, 0.08].map(|strength| look.inks.ink.alpha(strength));
            let twilight = (HOURS_OF_TWILIGHT / part.len() as f32).min(0.5);
            let stops = [(0.0, day), (twilight, dark), (1.0 - twilight, dark), (1.0, day)];
            face.report.is_dark(&part[0]).then(|| night.linear_gradient(FRAC_PI_2, stops))
        });
        let rain = hours.iter().enumerate().filter_map(|(i, hour)| {
            const STRENGTH: f32 = 0.35;
            let tall = (height - foot - top) * 0.5 * hour.chance.filter(|_| hour.wetness() > 0.0)?;
            let bar = el().absolute((i as f32 + 0.2) * wide, height - foot - tall).size(wide * 0.6, tall);
            let bar = bar.radius(wide * 0.2 * look.roundness);
            Some(look.painted(bar, &face.report.name_of(hour), look.accent.alpha(STRENGTH)))
        });
        let left_and_right_of = |words: &str, size: Size, x: f32| {
            let wide = look.letters.width(words, size).ceil();
            let left = (x - wide / 2.0).clamp(SIDE / 2.0, (width - SIDE / 2.0 - wide).max(SIDE / 2.0));
            [left, left + wide]
        };
        let label = |words: String, size: Size, ink: Rgb, x: f32, top: f32| {
            let [left, _] = left_and_right_of(&words, size, x);
            el().absolute(left, top).child(look.letters.say(words, size, ink))
        };
        let ends = [(scale.extent.most, true), (scale.extent.least, false)].map(|(temp, is_above)| {
            let x = middle(hours.iter().position(|hour| hour.temp == temp).unwrap_or(0));
            let line = values_under_a_label(&temps, x);
            let top = if is_above { y(line.most) - HEIGHT_OF_A_LABEL - 2.0 } else { y(line.least) + 4.0 };
            let words = face.report.units.temp(temp);
            let size = look.body.weighing(700.0);
            let [left, right] = left_and_right_of(&words, size, x);
            let tag = (!face.widget.choice.see_through).then(|| {
                const BESIDE_THE_WORDS: f32 = 4.0;
                let wide = right - left + 2.0 * BESIDE_THE_WORDS;
                let tag = el().absolute(left - BESIDE_THE_WORDS, top).size(wide, HEIGHT_OF_A_LABEL);
                look.painted(tag.radius(2.0 * look.roundness), &words, look.ground)
            });
            el().absolute(0.0, 0.0).children(tag).child(label(words, size, look.inks.ink, x, top))
        });
        let every = if width < 330.0 { 6 } else { 4 };
        let mut free_from = 0.0;
        let times = hours.iter().enumerate().step_by(every).filter_map(|(i, hour)| {
            const SPACE: f32 = 6.0;
            let words = face.report.name_of(hour);
            let [left, right] = left_and_right_of(&words, look.small, middle(i));
            if left < free_from {
                return None;
            }
            free_from = right + SPACE;
            Some(label(words, look.small, look.inks.quiet, middle(i), height - foot + SIDE / 4.0))
        });
        let count = (((width + LOST_BY_ROUNDING_TO_WHOLE_PIXELS) / LEAST_FOR_A_FINGER) as usize).max(1);
        let taps = face.taps_on_equal_parts(hours, count, |hours| {
            let left = hours.start as f32 * wide;
            el().absolute(left, top).size(hours.len() as f32 * wide, height - top)
        });
        let reading = has_number.then(|| {
            let reading = col().absolute(width - SIDE - LEAST_FOR_A_NUMBER_AND_ITS_SKY, SIDE);
            let number = number_beside_its_sky(look, self.reading(), [LEAST_FOR_A_NUMBER_AND_ITS_SKY, number]);
            reading.w(LEAST_FOR_A_NUMBER_AND_ITS_SKY).items_end().child(number)
        });
        self.sheet()
            .children(nights)
            .child(canvas(band).absolute(0.0, 0.0).size(width, height))
            .children(rain)
            .child(canvas(line).absolute(0.0, 0.0).size(width, height))
            .child(col().absolute(SIDE, SIDE).size(if has_words { beside } else { room }, above).children(head))
            .children(reading)
            .children(scale.has_labels.then_some(ends).into_iter().flatten())
            .children(times)
            .children(taps)
    }
}

struct Scale {
    extent: Extent,
    has_labels: bool,
    middle: f32,
    points_per_degree: f32,
}

impl Scale {
    fn of(hours: &[Hour], top: f32, room: f32) -> Scale {
        const LEAST_FOR_A_LINE_THAT_SHOWS_ITS_SHAPE: f32 = 24.0;
        const DEGREES_THAT_KEEP_A_STEADY_DAY_LEVEL: Celsius = 4.0;
        let extent = temperatures(hours);
        let degrees = extent.length().max(DEGREES_THAT_KEEP_A_STEADY_DAY_LEVEL);
        let widest_margin = hours.iter().filter_map(|hour| hour.margin).fold(0.0, f32::max);
        let between_the_margins = room * degrees / (degrees + 2.0 * widest_margin);
        let between_the_labels = room - 2.0 * HEIGHT_OF_A_LABEL;
        let has_labels = between_the_labels >= LEAST_FOR_A_LINE_THAT_SHOWS_ITS_SHAPE;
        let tall = if has_labels { between_the_labels.min(between_the_margins) } else { between_the_margins };
        Scale { extent, has_labels, middle: top + room / 2.0, points_per_degree: tall / degrees }
    }

    fn y(&self, temp: Celsius) -> f32 {
        let middle_temperature = self.extent.least + self.extent.length() / 2.0;
        self.middle - (temp - middle_temperature) * self.points_per_degree
    }
}

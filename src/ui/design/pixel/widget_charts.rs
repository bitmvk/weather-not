use super::colors::{Colors, Palette};
use super::dots::{Dots, Fill, color_of_a_tone, threshold};
use super::lettering::{print, print_width};
use super::loch::{Loch, Moment};
use super::sprite::Sprite;
use super::tables::bar_from_to;
use super::widget::{ALARM, Behind, Brush, alarm, height_of_the_name};
use crate::report::{greatest_chance_in, name_of_what_falls};
use crate::ui::design::chart::LEAST_DEGREES_IN_A_GRAPH;
use crate::ui::design::sight::Sight;
use crate::ui::face::{Face, Part, SPACE_AT_THE_SIDES as SIDE, on_tap, temperatures_of};
use crate::units::{Celsius, Extent, ZeroToOne};
use crate::weather::Hour;
use rune::{El, col, el, row};
use std::ops::Range;

const LEAST_WIDTH_OF_A_DAY: f32 = 44.0;
const LEAST_WIDTH_OF_AN_HOUR: f32 = 43.0;
const LEAST_HEIGHT_OF_A_ROW: f32 = 22.0;

struct Sheet {
    page: El,
    top: f32,
}

impl Sheet {
    fn with_a_warning_over_the_chart(face: &Face, brush: Brush, behind: Option<El>) -> Sheet {
        let (width, below_the_name) = (face.size[0], height_of_the_name(face.widget));
        let behind_the_name = if behind.is_some() { Behind::TheLandscape } else { Behind::ThePage };
        let page = face
            .sheet_that_opens_the_app(|| brush.ground())
            .children(behind)
            .children(brush.name_of_a_chosen_place(face.widget, width, behind_the_name));
        match face.warning() {
            Some(title) => {
                let alarm = alarm(brush, title, None, [width, ALARM]).absolute(0.0, below_the_name);
                Sheet { page: page.child(alarm), top: below_the_name + ALARM }
            }
            None => Sheet { page, top: below_the_name },
        }
    }
}

fn looks_wet(chance: Option<ZeroToOne>) -> bool {
    const LEAST_CHANCE: ZeroToOne = 0.4;
    chance.is_some_and(|chance| chance >= LEAST_CHANCE)
}

pub fn week(face: &Face, brush: Brush) -> El {
    const CLEAR_OF_THE_ROUND_CORNERS: f32 = 8.0;
    const HEIGHT_WHERE_ROWS_READ_EASIER: f32 = 235.0;
    let [width, height] = face.size;
    let mut days = face.week();
    let Sheet { page, top } = Sheet::with_a_warning_over_the_chart(face, brush, None);
    let room = height - top;
    if !face.is_wide() || room >= HEIGHT_WHERE_ROWS_READ_EASIER {
        return table(face, brush, days);
    }
    let inner = width - 2.0 * CLEAR_OF_THE_ROUND_CORNERS;
    days.truncate(((inner / LEAST_WIDTH_OF_A_DAY) as usize).max(1));
    let wide = inner / days.len() as f32;
    let facts = face.facts_or_the_room_for_the_usual_ones(wide, &days, |fact| print_width(fact, 12.0, 400.0));
    let column = DayColumn::new([wide, room], temperatures_of(&days), facts.is_some());
    page.children(days.into_iter().enumerate().map(|(i, day)| {
        let view = column
            .draw(face, brush, &day, facts.as_ref().map_or("", |facts| &facts[i]))
            .absolute(CLEAR_OF_THE_ROUND_CORNERS + wide * i as f32, top);
        on_tap(view, day.tap, day.label)
    }))
}

struct DayColumn {
    size: [f32; 2],
    temps: Extent,
    has_icon: bool,
    has_fact: bool,
    above: f32,
    below: f32,
}

impl DayColumn {
    const TEMPERATURE: f32 = 18.0;
    const WIDTH_OF_A_BAR: usize = 10;
    const SHORTEST_BAR: i32 = 4;

    fn new(size: [f32; 2], temps: Extent, are_facts_below: bool) -> DayColumn {
        let (has_icon, has_fact) = (size[1] >= 92.0, are_facts_below && size[1] >= 130.0);
        let above = 24.0 + if has_icon { 28.0 } else { 2.0 };
        DayColumn { size, temps, has_icon, has_fact, above, below: if has_fact { 22.0 } else { 8.0 } }
    }

    fn draw(&self, face: &Face, brush: Brush, day: &Part, fact: &str) -> El {
        const LEAST_HEIGHT_FOR_BARS: f32 = 14.0;
        let ([wide, tall], units) = (self.size, face.report.units);
        let line = |y: f32, tall: f32, child: El| {
            row().absolute(0.0, y).size(wide, tall).items_center().justify_center().child(child)
        };
        let low = day.low.unwrap_or(day.high);
        let deep = tall - self.above - self.below - 2.0 * Self::TEMPERATURE;
        let bar = (deep >= LEAST_HEIGHT_FOR_BARS).then(|| self.rows_of_the_bar(brush.raster.dots_to_cover(deep), day));
        let [bar_from, bar_to] =
            bar.clone().map_or([0.0; 2], |Range { start, end }| [start, end].map(|row| brush.raster.points(row)));
        let bar = bar.map(|rows| {
            let mut dots = Dots::see_through(Self::WIDTH_OF_A_BAR, rows.len());
            let size = [Self::WIDTH_OF_A_BAR as i32, rows.len() as i32];
            dots.block([0, 0], size, brush.quiet, Fill::dotted_if(looks_wet(day.chance)));
            line(self.above + Self::TEMPERATURE + bar_from, bar_to - bar_from, dots.draw(brush.raster))
        });
        let icon = self.has_icon.then(|| Sprite::of(day.sky, false).draw(brush.raster, brush.ink));
        let high = print(units.temp(day.high), 15.0, 700.0, brush.ink);
        let low = print(units.temp(low), 14.5, 400.0, brush.quiet);
        let fact = || print(fact, 12.0, 400.0, brush.quiet);
        col()
            .size(wide, tall)
            .child(line(8.0, 16.0, print(&day.name, 13.0, 500.0, brush.ink)))
            .children(icon.map(|icon| line(26.0, 24.0, icon)))
            .children(bar)
            .child(line(self.above + bar_from, Self::TEMPERATURE, high))
            .child(line(self.above + Self::TEMPERATURE + bar_to, Self::TEMPERATURE, low))
            .children(self.has_fact.then(|| line(tall - self.below, 14.0, fact())))
    }

    fn rows_of_the_bar(&self, room: usize, day: &Part) -> Range<i32> {
        let last = room as i32 - 1 - Self::SHORTEST_BAR;
        let row =
            |temp: Celsius| ((self.temps.most - temp) / self.temps.length().max(1.0) * last as f32).round() as i32;
        row(day.high)..row(day.low.unwrap_or(day.high)) + Self::SHORTEST_BAR
    }
}

pub fn table(face: &Face, brush: Brush, mut parts: Vec<Part>) -> El {
    const LEAST_ROOM_FOR_A_FACT: f32 = 40.0;
    const CLEAR_OF_THE_ROUND_CORNERS: f32 = 8.0;
    const GAP_UNDER_A_NAME_OR_A_WARNING: f32 = 2.0;
    let [width, height] = face.size;
    let Sheet { page, top } = Sheet::with_a_warning_over_the_chart(face, brush, None);
    let is_under_something = top > 0.0;
    let above = if is_under_something { GAP_UNDER_A_NAME_OR_A_WARNING } else { CLEAR_OF_THE_ROUND_CORNERS };
    let room = height - top - (above + CLEAR_OF_THE_ROUND_CORNERS);
    parts.truncate(((room / LEAST_HEIGHT_OF_A_ROW) as usize).max(1));
    let (tall, wide) = (room / parts.len() as f32, width - 2.0 * SIDE);
    let temps = temperatures_of(&parts);
    let facts = face.facts_or_the_room_for_the_usual_ones(f32::MAX, &parts, width_in_a_table);
    let room_for_a_fact = facts.as_ref().map_or(0.0, |facts| {
        facts.iter().map(|fact| width_in_a_table(fact) + 8.0).fold(LEAST_ROOM_FOR_A_FACT, f32::max)
    });
    page.children(parts.into_iter().enumerate().map(|(i, part)| {
        let fact = (facts.as_ref().map_or("", |facts| &facts[i]), room_for_a_fact);
        let row = row_of_a_table(face, brush, &part, fact, temps, wide);
        on_tap(row.absolute(SIDE, top + above + tall * i as f32).size(wide, tall), part.tap, part.label)
    }))
}

fn width_in_a_table(fact: &str) -> f32 {
    print_width(fact, 13.0, 400.0)
}

fn row_of_a_table(
    face: &Face,
    brush: Brush,
    part: &Part,
    (fact, room_for_a_fact): (&str, f32),
    temps: Extent,
    wide: f32,
) -> El {
    const LEAST_WIDTH_FOR_AN_ICON: f32 = 130.0;
    const BESIDE_THE_BAR_AND_THE_FACT: f32 = 170.0;
    const SMALLER: f32 = 0.85;
    let units = face.report.units;
    let (is_wide, has_icon) = (face.is_wide(), face.size[0] >= LEAST_WIDTH_FOR_AN_ICON);
    let two_temperatures_leave_no_room_for_a_fact = part.low.is_some();
    let has_fact = is_wide || (has_icon && !two_temperatures_leave_no_room_for_a_fact);
    let ending = |width: f32, words: El| row().w(width).justify_end().child(words);
    let bar = part.low.filter(|_| is_wide).map(|low| {
        let colors = Colors([brush.colors.ground(), brush.dim, brush.quiet, brush.ink]);
        let size = [brush.raster.dots_to_cover(wide - BESIDE_THE_BAR_AND_THE_FACT - room_for_a_fact), 5];
        let fill = Fill::dotted_if(looks_wet(part.chance));
        bar_from_to([low, part.high], temps, size, colors, fill).draw(brush.raster).ml(12.0)
    });
    let icon = || Sprite::of(part.sky, part.is_dark).draw(brush.raster.smaller(SMALLER), brush.ink);
    let fact = || ending(room_for_a_fact, print(fact, 13.0, 400.0, brush.quiet));
    let low = part.low.filter(|_| has_icon);
    let low = low.map(|low| ending(36.0, print(units.temp(low), 14.5, 400.0, brush.quiet)));
    let space = |is_there: bool| is_there.then(|| el().grow(1.0));
    let has_bar = bar.is_some();
    row()
        .items_center()
        .child(el().w(if has_icon { 46.0 } else { 40.0 }).child(print(&part.name, 14.0, 500.0, brush.ink)))
        .children(has_icon.then(icon))
        .children(has_fact.then(fact))
        .children(space(!has_bar))
        .children(low)
        .children(bar)
        .children(space(is_wide))
        .child(ending(36.0, print(units.temp(part.high), 15.5, 700.0, brush.ink)))
}

pub fn hours(face: &Face, brush: Brush) -> El {
    const CLEAR_OF_THE_ROUND_CORNERS: f32 = 6.0;
    const NAME: f32 = 17.0;
    const TEMPERATURE: f32 = 22.0;
    const FACT: f32 = 16.0;
    let [width, height] = face.size;
    let warning = if face.warning().is_some() { ALARM } else { 0.0 };
    let top = height_of_the_name(face.widget) + warning;
    let room = height - top;
    let inner = width - 2.0 * CLEAR_OF_THE_ROUND_CORNERS;
    let mut parts = face.hours();
    let width_of = |fact: &str| print_width(fact, 12.5, 400.0);
    let least_width = face.width_of_an_hour_with_the_chosen_fact(LEAST_WIDTH_OF_AN_HOUR, width_of);
    parts.truncate(((inner / least_width) as usize).max(1));
    let wide = inner / parts.len() as f32;
    let facts = face.facts_or_the_room_for_the_usual_ones(wide, &parts, width_of);
    let icon = if room >= 100.0 { 28.0 } else { 0.0 };
    let words = NAME + icon + TEMPERATURE + if facts.is_some() { FACT } else { 0.0 } + 8.0;
    let in_the_middle_as_there_is_no_landscape_over_them = top + (room - words) / 2.0;
    let at_the_foot = height - words;
    let words_from =
        if brush.is_on_the_wallpaper { in_the_middle_as_there_is_no_landscape_over_them } else { at_the_foot };
    let sights: Vec<Sight> =
        face.report.ahead[..parts.len()].iter().map(|hour| Sight::of_hour(&face.report, hour)).collect();
    let landscape = || landscape_in_the_light_of_each(&sights, face.size, wide, words_from - 2.0, brush);
    let landscape = (!brush.is_on_the_wallpaper).then(landscape);
    let columns = parts.into_iter().zip(&sights).enumerate().map(|(i, (part, sight))| {
        let (ink, quiet) = if brush.is_on_the_wallpaper {
            (brush.ink, brush.quiet)
        } else {
            let page = Palette::under(sight).page(brush.mode);
            (page.ink(), page.quiet())
        };
        let picture = || el().h(icon).center().child(Sprite::of(part.sky, part.is_dark).draw(brush.raster, ink));
        let column = col()
            .absolute(0.0, words_from - top)
            .size(wide, words)
            .items_center()
            .child(print(&part.name, 12.5, 500.0, ink).h(NAME))
            .children((icon > 0.0).then(picture))
            .child(print(face.report.units.temp(part.high), 17.0, 700.0, ink).h(TEMPERATURE))
            .children(facts.as_ref().map(|facts| print(&facts[i], 12.5, 400.0, quiet).h(FACT)));
        let all_of_the_column = el().absolute(CLEAR_OF_THE_ROUND_CORNERS + wide * i as f32, top).size(wide, room);
        on_tap(all_of_the_column.child(column), part.tap, part.label)
    });
    Sheet::with_a_warning_over_the_chart(face, brush, landscape).page.children(columns)
}

fn landscape_in_the_light_of_each(
    sights: &[Sight],
    size: [f32; 2],
    width_of_a_column: f32,
    foot: f32,
    brush: Brush,
) -> El {
    const DOTS_TO_FADE_INTO_THE_GROUND: f32 = 10.0;
    const DOTS_FROM_ONE_LIGHT_TO_THE_NEXT: f32 = 8.0;
    const LEAST_HEIGHT_OF_THE_LANDSCAPE: usize = 40;
    let raster = brush.raster;
    let [wide, tall] = size.map(|points| raster.dots_to_cover(points));
    let foot = raster.dots_to_cover(foot.max(1.0));
    let tall_landscape = (foot * 3 / 2).max(LEAST_HEIGHT_OF_THE_LANDSCAPE);
    let left_out_at_the_top = (tall_landscape - foot) / 3;
    let mut loch = Loch::small([wide, tall_landscape], None);
    let tone_of_the_page = brush.mode.tone_of_the_page();
    let light = |sight| (loch.paint(sight, Moment::STILL, tone_of_the_page), Palette::under(sight).landscape);
    let lights: Vec<_> = sights.iter().map(light).collect();
    let column = width_of_a_column / raster.dot;
    let paint = |x: i32, y: i32| {
        let threshold = threshold(x, y);
        let scattered = (x as f32 + (threshold - 0.5) * DOTS_FROM_ONE_LIGHT_TO_THE_NEXT).max(0.0);
        let (tones, colors) = &lights[((scattered / column) as usize).min(lights.len() - 1)];
        let is_landscape = (foot as f32 - y as f32) / DOTS_TO_FADE_INTO_THE_GROUND > threshold;
        let dot = || (y as usize + left_out_at_the_top) * wide + x as usize;
        let tone = if is_landscape { tones[dot()] } else { tone_of_the_page };
        Some(color_of_a_tone(tone, x, y, *colors))
    };
    Dots::paint(wide, tall, paint).draw(raster).absolute(0.0, 0.0)
}

pub fn graph(face: &Face, brush: Brush) -> El {
    const NAMES: f32 = 22.0;
    const READING: f32 = 38.0;
    const HOURS_ON_A_NARROW_ONE: usize = 12;
    const HOURS_FROM_NAME_TO_NAME: usize = 6;
    let ([width, height], report) = (face.size, &face.report);
    let ahead = &report.ahead;
    let hours = if face.is_wide() { &ahead[..] } else { &ahead[..ahead.len().min(HOURS_ON_A_NARROW_ONE)] };
    let temps = face.temperatures_of_the_next(hours.len());
    let Sheet { page, top } = Sheet::with_a_warning_over_the_chart(face, brush, None);
    let is_under_something = top > 0.0;
    let (above, closer) = if is_under_something { (0.0, 4.0) } else { (6.0, 0.0) };
    let reading = temperature_and_facts(face, brush, hours, temps)
        .absolute(SIDE, top + above)
        .size(width - 2.0 * SIDE, READING - 6.0);
    let top = top + READING - closer;
    let size =
        [width - 2.0 * SIDE, height - top - NAMES - 2.0].map(|points| (points.max(0.0) / brush.raster.dot) as i32);
    let bars = bars(face, brush, hours, temps, size);
    let step = size[0] as f32 / hours.len() as f32 * brush.raster.dot;
    let names = hours.iter().enumerate().step_by(HOURS_FROM_NAME_TO_NAME).map(|(i, hour)| {
        print(report.name_of(hour), 12.5, 400.0, brush.quiet).absolute(SIDE + i as f32 * step, height - NAMES)
    });
    let area_of = |hours: Range<usize>| {
        el().absolute(SIDE + hours.start as f32 * step, top).size(hours.len() as f32 * step, height - top)
    };
    page.child(reading)
        .child(bars.draw(brush.raster).absolute(SIDE, top))
        .children(names)
        .children(face.taps_on_three_hours_each(hours, area_of))
}

fn temperature_and_facts(face: &Face, brush: Brush, hours: &[Hour], temps: Extent) -> El {
    let (width, units) = (face.size[0], face.report.units);
    let fact = |name: &str, value: String| {
        let name = print(name, 13.0, 400.0, brush.quiet);
        row().gap(4.0).child(name).child(print(value, 13.0, 700.0, brush.ink))
    };
    let high_and_low = || [fact("High", units.temp(temps.most)), fact("Low", units.temp(temps.least))];
    let rain = greatest_chance_in(hours).filter(|_| width >= 150.0);
    row()
        .gap(12.0)
        .items_center()
        .child(brush.letters().write(face.temperature_now(), 37.4, brush.ink))
        .child(el().grow(1.0))
        .children((width >= 250.0).then(high_and_low).into_iter().flatten())
        .children(rain.map(|rain| fact(name_of_what_falls(hours), rain)))
}

fn bars(face: &Face, brush: Brush, hours: &[Hour], temps: Extent, [wide, tall]: [i32; 2]) -> Dots {
    const LINE_OF_DAYLIGHT_AND_THE_GAP_OVER_IT: i32 = 2;
    let foot = (tall - LINE_OF_DAYLIGHT_AND_THE_GAP_OVER_IT).max(3);
    let step = wide as f32 / hours.len() as f32;
    let degrees = temps.length().max(LEAST_DEGREES_IN_A_GRAPH);
    let mut dots = Dots::see_through(wide as usize, (foot + LINE_OF_DAYLIGHT_AND_THE_GAP_OVER_IT) as usize);
    for (i, hour) in hours.iter().enumerate() {
        let is_now = i == 0;
        let high = (foot as f32 * (0.2 + (hour.temp - temps.least) / degrees * 0.8)).round().max(2.0) as i32;
        let [left, right] = [i, i + 1].map(|i| (i as f32 * step).round() as i32);
        let is_light = !face.report.is_dark(hour);
        let color = if is_now {
            brush.ink
        } else if is_light {
            brush.quiet
        } else {
            brush.dim
        };
        let fill = Fill::dotted_if(!is_now && looks_wet(hour.chance));
        dots.block([left, foot - high], [(right - left - 1).max(1), high], color, fill);
        if is_light {
            dots.block([left, foot + 1], [right - left, 1], brush.ink, Fill::Solid);
        }
    }
    dots
}

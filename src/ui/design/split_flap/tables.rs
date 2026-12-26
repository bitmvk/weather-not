use super::hours::letters_that_fit;
use super::plate::{BETWEEN_PLATES, Ink, Letters, Plate, Side, Tone, Words};
use super::stack::{FROM_THE_EDGE, Stack};
use crate::report::{Detail, NextTwoHours, Report, name_of_what_falls_on};
use crate::ui::design::row_that_opens_a_day;
use crate::ui::design::wrapping::after_a_comma;
use crate::weather::forecast::temperatures_of_days;
use rune::el;

pub fn title(stack: &mut Stack, key: &str, words: &str) {
    const ABOVE: f32 = 22.0;
    stack.skip(ABOVE);
    let place = stack.sentence(key, words, stack.sizes.letters(17.0, 500.0), 34.0 * stack.sizes.times, |plate| plate);
    stack.read_aloud(words, place);
}

pub fn week(stack: &mut Stack, report: &Report) {
    const TALL: f32 = 42.0;
    const NAMES: f32 = 18.0;
    const BESIDE_THE_STRIP: f32 = 3.0;
    const NARROWEST_STRIP: f32 = 60.0;
    const WIDTH_OF_A_FLAP: f32 = 5.75;
    const BETWEEN: f32 = 1.0;
    let (sizes, units) = (stack.sizes, report.units);
    let (start, end) = (sizes.margin, sizes.margin + sizes.inner());
    let letters = |size, weight| sizes.letters(size, weight);
    let (name, rain, low, high) =
        (letters(19.0, 600.0), letters(17.0, 500.0), letters(19.0, 500.0), letters(21.0, 600.0));
    let widest = |letters: Letters, least: f32, words: &dyn Fn(usize) -> String| {
        let widths = (0..report.days.len()).map(|i| letters.width_of(&words(i)) + 2.0 * FROM_THE_EDGE);
        widths.fold(least * sizes.times.min(1.0), f32::max)
    };
    let day = |i: usize| &report.days[i];
    let name_of = |i: usize| report.short_name(i).to_owned();
    let wide_name = widest(name, 68.0, &name_of);
    let wide_rain = widest(rain, 50.0, &|i| report.rain_on(day(i)));
    let wide_low = widest(low, 40.0, &|i| units.temp(day(i).low));
    let wide_high = widest(high, 42.0, &|i| units.temp(day(i).high));
    let x_of_the_low = start + wide_name + BETWEEN_PLATES + wide_rain + BETWEEN_PLATES;
    let strip = [x_of_the_low + wide_low + BESIDE_THE_STRIP, end - wide_high - BESIDE_THE_STRIP];
    let has_a_strip = strip[1] - strip[0] >= NARROWEST_STRIP;
    let tall = TALL * sizes.times;
    if has_a_strip {
        let small = letters(13.0, 500.0);
        let line = [stack.y, NAMES * sizes.times];
        let middle = |x: f32, wide: f32, words: &str| x + (wide - small.width_of(words)) / 2.0;
        stack.label("Day", small, start + 8.0, line);
        let falls = name_of_what_falls_on(&report.days);
        stack.label(falls, small, middle(start + wide_name + BETWEEN_PLATES, wide_rain, falls), line);
        stack.label("Low", small, middle(x_of_the_low, wide_low, "Low"), line);
        stack.label("High", small, middle(end - wide_high, wide_high, "High"), line);
        stack.skip(line[1] + BETWEEN_PLATES);
    }
    let temps = temperatures_of_days(&report.days);
    let count = ((strip[1] - strip[0]) / WIDTH_OF_A_FLAP).round().max(2.0) as usize;
    let flap_of = |celsius: f32| {
        let share = (celsius - temps.least) / temps.length().max(1.0);
        (share * (count - 1) as f32).round().clamp(0.0, (count - 1) as f32) as usize
    };
    for i in 0..report.days.len() {
        let plate = |x, wide, words: String, letters: Letters| {
            let letters = letters_that_fit(letters, &words, wide - 8.0);
            Plate::new(x, wide, Tone::Dark).saying(Words::new(words, letters, Side::Middle))
        };
        let x_of_the_high = end - wide_high;
        let named =
            Plate::new(start, if has_a_strip { wide_name } else { x_of_the_high - BETWEEN_PLATES - start }, Tone::Dark)
                .saying(Words::new(name_of(i), name, Side::Left(8.0)));
        let high_plate = plate(x_of_the_high, wide_high, units.temp(day(i).high), high);
        let from = stack.y;
        if has_a_strip {
            let [low_flap, high_flap] = [day(i).low, day(i).high].map(flap_of);
            let step = (strip[1] - strip[0] + BETWEEN) / count as f32;
            let lit = if i == 0 { Tone::Signal } else { Tone::Lit };
            let flaps = (0..count).map(|k| {
                let tone = if (low_flap..=high_flap).contains(&k) { lit } else { Tone::Blank };
                Plate::new(strip[0] + k as f32 * step, step - BETWEEN, tone)
            });
            let plates = [
                named,
                plate(start + wide_name + BETWEEN_PLATES, wide_rain, report.rain_on(day(i)), rain),
                plate(x_of_the_low, wide_low, units.temp(day(i).low), low),
                high_plate,
            ];
            stack.row(format!("day {i}"), tall, plates.into_iter().chain(flaps).collect());
        } else {
            stack.row(format!("day {i}"), tall, vec![named, high_plate]);
            let half = (sizes.inner() - BETWEEN_PLATES) / 2.0;
            let falls = plate(
                start,
                half,
                format!("{} {}", name_of_what_falls_on(&report.days[i..=i]), report.rain_on(day(i))),
                rain,
            );
            let low = plate(start + half + BETWEEN_PLATES, half, format!("Low {}", units.temp(day(i).low)), rain);
            stack.row(format!("day {i} below"), tall, vec![falls, low]);
        }
        let to = stack.y - BETWEEN_PLATES;
        stack.press(row_that_opens_a_day(report, i), [start, sizes.inner()], [from, to - from]);
    }
}

pub fn details(stack: &mut Stack, details: &[Detail]) {
    const TALL: f32 = 32.0;
    const LEAST_FOR_A_VALUE: f32 = 78.0;
    let sizes = stack.sizes;
    let (name, value_letters) = (sizes.letters(15.0, 500.0), sizes.letters(17.0, 500.0));
    let (start, inner, tall) = (sizes.margin, sizes.inner(), TALL * sizes.times);
    let widths = details.iter().map(|detail| value_letters.width_of(&detail.value) + 2.0 * FROM_THE_EDGE);
    let wide = widths.fold(LEAST_FOR_A_VALUE, f32::max).min(inner / 2.0);
    for detail in details {
        let subject = detail.subject.name();
        let with_the_note = format!("{subject}, {}", after_a_comma(&detail.note));
        let room = inner - wide - BETWEEN_PLATES - 2.0 * FROM_THE_EDGE;
        let fits = !detail.note.is_empty() && name.width_of(&with_the_note) <= room;
        let words = if fits { &with_the_note } else { subject };
        let value = letters_that_fit(value_letters, &detail.value, wide - FROM_THE_EDGE);
        let plates = vec![
            Plate::new(start, inner - wide - BETWEEN_PLATES, Tone::Dark)
                .saying(Words::new(words, letters_that_fit(name, words, room), Side::Left(FROM_THE_EDGE)).quiet()),
            Plate::new(start + inner - wide, wide, Tone::Dark).saying(Words::new(&detail.value, value, Side::Middle)),
        ];
        let place = stack.row(format!("detail {subject}"), tall, plates);
        let label = format!("{subject}: {}. {}", detail.value, detail.note);
        stack.press(el().label(label), [start, inner], place);
    }
}

pub fn rain_soon(stack: &mut Stack, soon: &NextTwoHours) {
    const FLAPS_DOWN: usize = 4;
    const TALL: f32 = 11.0;
    const FLAPS_IN_A_QUARTER: usize = 3;
    const BETWEEN: f32 = 1.0;
    const BETWEEN_TWO_NAMES: f32 = 14.0;
    let sizes = stack.sizes;
    let rates = &soon.millimetres_per_hour_by_quarter;
    let most = soon.rate_that_fills_the_height();
    let count = rates.len() * FLAPS_IN_A_QUARTER;
    let step = (sizes.inner() + BETWEEN) / count.max(1) as f32;
    for down in 0..FLAPS_DOWN {
        let flaps = (0..count).map(|i| {
            let rate = rates[i / FLAPS_IN_A_QUARTER];
            let up = if rate > 0.0 { (rate / most * FLAPS_DOWN as f32).ceil() as usize } else { 0 };
            let tone = if FLAPS_DOWN - down <= up { Tone::Lit } else { Tone::Blank };
            Plate::new(sizes.margin + i as f32 * step, step - BETWEEN, tone)
        });
        let flaps = flaps.collect();
        stack.row(format!("soon {down}"), TALL, flaps);
        stack.y -= BETWEEN_PLATES - BETWEEN;
    }
    let letters = sizes.letters(13.0, 500.0);
    let quarter = sizes.inner() / NextTwoHours::HALF_HOURS.len() as f32;
    let line = [stack.y + BETWEEN_PLATES, 18.0 * sizes.times];
    for (i, name) in NextTwoHours::HALF_HOURS.into_iter().enumerate() {
        let letters = letters_that_fit(letters, name, quarter - BETWEEN_TWO_NAMES);
        stack.label(name, letters, sizes.margin + i as f32 * quarter, line);
    }
    stack.skip(BETWEEN_PLATES + line[1]);
}

pub fn on_signal(plate: Plate) -> Plate {
    Plate { tone: Tone::Alarm, ink: Ink::Black, ..plate }
}

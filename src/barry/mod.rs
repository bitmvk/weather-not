//! Barry: a television weatherman, fired live on air over his ratings, who now lives in your
//! phone. This module decides what the weather means to him and picks what he says about it.

pub mod lines;

use crate::place::{Place, Zone};
use crate::units::Units;
use crate::weather::{Day, Forecast, HOUR, Hour, Sky, sun};
use lines::{ByLevel, Say};
use serde::{Deserialize, Serialize};

/// How far gone Barry is. The order matches the lists in `lines`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    OnAir,
    #[default]
    OffAir,
    Drunk,
    Fired,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::OnAir, Level::OffAir, Level::Drunk, Level::Fired];

    pub fn name(self) -> &'static str {
        match self {
            Level::OnAir => "On air",
            Level::OffAir => "Off air",
            Level::Drunk => "Drunk",
            Level::Fired => "Fired",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Level::OnAir => "Clean. He thinks the cameras are rolling.",
            Level::OffAir => "Swears at the weather.",
            Level::Drunk => "Filthy, and aims it at you.",
            Level::Fired => "Nothing left to lose.",
        }
    }

    /// How it sounds: one line about ordinary rain.
    pub fn taste(self) -> &'static str {
        match self {
            Level::OnAir => "Chucking it down. Grab a brolly.",
            Level::OffAir => "Strewth, it's wet.",
            Level::Drunk => "Pissing down, wet wipe!",
            Level::Fired => "The rain knows your PIN.",
        }
    }
}

/// What Barry thinks is going on right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scene {
    Storm,
    Snow,
    Ice,
    Rain,
    RainLater,
    Fog,
    Wind,
    Hot,
    Cold,
    Sunny,
    Night,
    Cloudy,
}

impl Scene {
    pub const ALL: [Scene; 12] = [
        Scene::Rain,
        Scene::RainLater,
        Scene::Storm,
        Scene::Snow,
        Scene::Ice,
        Scene::Hot,
        Scene::Cold,
        Scene::Wind,
        Scene::Fog,
        Scene::Sunny,
        Scene::Cloudy,
        Scene::Night,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Scene::Storm => "Storm",
            Scene::Snow => "Snow",
            Scene::Ice => "Ice",
            Scene::Rain => "Rain",
            Scene::RainLater => "Rain later",
            Scene::Fog => "Fog",
            Scene::Wind => "Wind",
            Scene::Hot => "Hot",
            Scene::Cold => "Cold",
            Scene::Sunny => "Sunny",
            Scene::Night => "Night",
            Scene::Cloudy => "Cloudy",
        }
    }

    /// The most noteworthy thing about the weather. `ahead` starts with the current hour.
    pub fn read(now: &Hour, ahead: &[Hour], dark: bool) -> Scene {
        let next = &ahead[..ahead.len().min(3)];
        let wet = |sky| (now.sky == sky && now.water > 0.0) || next.iter().take(2).any(|h| h.sky == sky && h.is_wet());
        if next.iter().any(|h| h.sky == Sky::Thunder) {
            Scene::Storm
        } else if wet(Sky::Snow) {
            Scene::Snow
        } else if wet(Sky::Ice) {
            Scene::Ice
        } else if now.water >= 0.1 || ahead[0].is_wet() {
            Scene::Rain
        } else if now.temp >= 30.0 || now.feels >= 32.0 {
            Scene::Hot
        } else if now.temp <= -5.0 || now.feels <= -8.0 {
            Scene::Cold
        } else if now.wind >= 45.0 || now.gust.is_some_and(|g| g >= 72.0) {
            Scene::Wind
        } else if now.sky == Sky::Fog {
            Scene::Fog
        } else if ahead.iter().take(12).any(Hour::is_wet) {
            Scene::RainLater
        } else if !matches!(now.sky, Sky::Clear | Sky::Partly) {
            Scene::Cloudy
        } else if dark {
            Scene::Night
        } else {
            Scene::Sunny
        }
    }
}

/// The story of the next 24 hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DayTale {
    /// Wet now, stops, stays dry.
    WetEnds,
    /// Wet now, stops, comes back.
    WetBack,
    WetStarts,
    WetAll,
    Snow,
    Hot,
    Cold,
    Dry,
}

impl DayTale {
    pub const ALL: [DayTale; 8] = [
        DayTale::WetEnds,
        DayTale::WetBack,
        DayTale::WetStarts,
        DayTale::WetAll,
        DayTale::Snow,
        DayTale::Hot,
        DayTale::Cold,
        DayTale::Dry,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DayTale::WetEnds => "Rain stops",
            DayTale::WetBack => "Rain stops, then returns",
            DayTale::WetStarts => "Rain starts",
            DayTale::WetAll => "Rain all day",
            DayTale::Snow => "Snow",
            DayTale::Hot => "Hot",
            DayTale::Cold => "Cold",
            DayTale::Dry => "Dry",
        }
    }
}

/// The story of the days after today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeekTale {
    Dry,
    OneDry,
    Mixed,
    Wet,
    Snow,
    Hot,
    Cold,
}

impl WeekTale {
    pub const ALL: [WeekTale; 7] = [
        WeekTale::Dry,
        WeekTale::OneDry,
        WeekTale::Mixed,
        WeekTale::Wet,
        WeekTale::Snow,
        WeekTale::Hot,
        WeekTale::Cold,
    ];

    pub fn name(self) -> &'static str {
        match self {
            WeekTale::Dry => "Dry week",
            WeekTale::OneDry => "One dry day",
            WeekTale::Mixed => "Mixed week",
            WeekTale::Wet => "Wet week",
            WeekTale::Snow => "Snowy week",
            WeekTale::Hot => "Hot week",
            WeekTale::Cold => "Cold week",
        }
    }
}

/// Values for the words in braces. An empty one means the line cannot be used.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub temp: String,
    pub feels: String,
    pub high: String,
    pub low: String,
    /// When the rain stops, starts, and comes back.
    pub end: String,
    pub start: String,
    pub back: String,
    /// The hottest hour, and the snowiest.
    pub peak: String,
    pub heavy: String,
    pub gust: String,
    /// The best and worst days of the week.
    pub dry: String,
    pub wet: String,
}

impl Facts {
    /// Made-up values, for showing every line in the developer options.
    pub fn sample(units: Units) -> Facts {
        Facts {
            temp: units.temp(4.0),
            feels: units.temp(1.0),
            high: units.temp(12.0),
            low: units.temp(-2.0),
            end: units.clock(18.0),
            start: units.clock(15.0),
            back: units.clock(4.0),
            peak: units.clock(16.0),
            heavy: units.clock(5.0),
            gust: format!("{} {}", units.wind(80.0), units.wind_unit()),
            dry: "Thursday".into(),
            wet: "Saturday".into(),
        }
    }

    fn get(&self, word: &str) -> &str {
        match word {
            "temp" => &self.temp,
            "feels" => &self.feels,
            "high" => &self.high,
            "low" => &self.low,
            "end" => &self.end,
            "start" => &self.start,
            "back" => &self.back,
            "peak" => &self.peak,
            "heavy" => &self.heavy,
            "gust" => &self.gust,
            "dry" => &self.dry,
            "wet" => &self.wet,
            _ => "",
        }
    }

    /// Fills in a line, or gives up when one of its facts is missing.
    pub fn fill(&self, line: &str) -> Option<String> {
        let mut out = String::with_capacity(line.len());
        let mut rest = line;
        while let Some((before, after)) = rest.split_once('{') {
            let (word, after) = after.split_once('}')?;
            let value = self.get(word);
            if value.is_empty() {
                return None;
            }
            out.push_str(before);
            out.push_str(value);
            rest = after;
        }
        out.push_str(rest);
        Some(out)
    }
}

/// What Barry has decided to say, ready to draw.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub head: Vec<String>,
    pub tail: String,
    pub hours: String,
    pub week: String,
}

/// Everything Barry needs to know before he opens his mouth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Briefing {
    pub scene: Scene,
    pub day: DayTale,
    pub week: WeekTale,
    now: Facts,
    ahead: Facts,
}

impl Briefing {
    pub fn new(forecast: &Forecast, place: &Place, units: Units, now: i64) -> Briefing {
        let zone = place.zone();
        let current = forecast.at(now);
        let hours = &forecast.hours[forecast.next_day(now)];
        let dark = sun::height(place.lat, place.lon, now).0 < -3.0;
        let clock = |time: i64| units.clock(zone.hour(time));

        let top = hours.iter().max_by(|a, b| a.temp.total_cmp(&b.temp)).expect("next_day is never empty");
        let low = hours.iter().map(|h| h.temp).fold(f32::MAX, f32::min);
        let spells = Spells::read(current.water >= 0.1, hours);
        let snowiest = hours.iter().max_by(|a, b| a.snow.total_cmp(&b.snow)).filter(|h| h.snow >= 0.1);
        let gust = hours.iter().take(6).filter_map(|h| h.gust).chain(current.gust).reduce(f32::max);
        let time = |t: Option<i64>| t.map(clock).unwrap_or_default();
        let facts = Facts {
            temp: units.temp(current.temp),
            feels: units.temp(current.feels),
            high: units.temp(top.temp),
            low: units.temp(low),
            end: time(spells.end),
            start: time(spells.start),
            back: time(spells.back),
            peak: clock(top.time),
            heavy: time(snowiest.map(|h| h.time)),
            gust: gust.map(|g| format!("{} {}", units.wind(g), units.wind_unit())).unwrap_or_default(),
            ..Facts::default()
        };

        let scene = Scene::read(&current, hours, dark);
        let day = if snowiest.is_some() {
            DayTale::Snow
        } else if spells.wet_hours >= 16 || (spells.wet_now && spells.end.is_none()) {
            DayTale::WetAll
        } else if spells.back.is_some() {
            DayTale::WetBack
        } else if spells.end.is_some() {
            DayTale::WetEnds
        } else if spells.start.is_some() {
            DayTale::WetStarts
        } else if top.temp >= 29.0 {
            DayTale::Hot
        } else if low <= -5.0 {
            DayTale::Cold
        } else {
            DayTale::Dry
        };
        let (week, ahead) = week(&forecast.days(&zone, now), &zone, units);
        Briefing { scene, day, week, now: facts, ahead }
    }

    /// What is known about right now.
    pub fn facts(&self) -> &Facts {
        &self.now
    }

    /// Picks lines at random, avoiding the ones already showing.
    pub fn write(&self, level: Level, shown: &Script, random: &mut Random) -> Script {
        let (head, tail) = hero(self.scene, level, &self.now, &shown.head, random);
        Script {
            head,
            tail,
            hours: pick(lines::hours(self.day), level, &self.now, &shown.hours, random),
            week: pick(lines::week(self.week), level, &self.ahead, &shown.week, random),
        }
    }
}

/// When it is wet over the next 24 hours.
struct Spells {
    wet_now: bool,
    wet_hours: usize,
    end: Option<i64>,
    start: Option<i64>,
    back: Option<i64>,
}

impl Spells {
    fn read(raining: bool, hours: &[Hour]) -> Spells {
        let wet: Vec<bool> = hours.iter().map(Hour::is_wet).collect();
        let first_wet = |from: usize| (from..wet.len()).find(|&i| wet[i]);
        // A single dry hour is a pause, not the end.
        let first_dry = |from: usize| (from..wet.len()).find(|&i| !wet[i] && !wet.get(i + 1).unwrap_or(&false));
        let wet_now = raining || wet[0];
        let end = if wet_now { first_dry(usize::from(!wet[0])) } else { None };
        Spells {
            wet_now,
            wet_hours: wet.iter().filter(|&&w| w).count(),
            end: end.map(|i| hours[i].time),
            start: if wet_now { None } else { first_wet(1).map(|i| hours[i].time) },
            back: end.and_then(first_wet).map(|i| hours[i].time),
        }
    }
}

fn week(days: &[Day], zone: &Zone, units: Units) -> (WeekTale, Facts) {
    let days = days.get(1..).filter(|rest| !rest.is_empty()).unwrap_or(days);
    let name = |day: Option<&Day>| day.map(|d| zone.weekday(d.start + 12 * HOUR).to_owned()).unwrap_or_default();
    let high = days.iter().map(|d| d.high).fold(f32::MIN, f32::max);
    let low = days.iter().map(|d| d.low).fold(f32::MAX, f32::min);
    let snowiest = days.iter().max_by(|a, b| a.snow.total_cmp(&b.snow)).filter(|d| d.snow >= 1.0);
    let wettest = days.iter().max_by(|a, b| a.water.total_cmp(&b.water));
    let wet = days.iter().filter(|d| d.is_wet()).count();
    let tale = if snowiest.is_some() {
        WeekTale::Snow
    } else if wet == days.len() {
        WeekTale::Wet
    } else if wet > 0 && days.len() - wet == 1 {
        WeekTale::OneDry
    } else if wet > 0 {
        WeekTale::Mixed
    } else if high >= 30.0 {
        WeekTale::Hot
    } else if days.iter().all(|d| d.high <= 1.0) {
        WeekTale::Cold
    } else {
        WeekTale::Dry
    };
    let facts = Facts {
        high: units.temp(high),
        low: units.temp(low),
        dry: name(days.iter().find(|d| !d.is_wet())),
        wet: name(snowiest.or(wettest)),
        ..Facts::default()
    };
    (tale, facts)
}

/// Picks a headline and its remark.
pub fn hero(scene: Scene, level: Level, facts: &Facts, shown: &[String], random: &mut Random) -> (Vec<String>, String) {
    let usable = lines::hero(scene)[level as usize].iter().filter_map(|say| fill_say(say, facts)).collect();
    choose(usable, |(head, _)| head == shown, random)
}

fn pick(table: &ByLevel<&str>, level: Level, facts: &Facts, shown: &str, random: &mut Random) -> String {
    let usable = table[level as usize].iter().filter_map(|line| facts.fill(line)).collect();
    choose(usable, |line| line == shown, random)
}

/// Fills in a headline and remark together.
pub fn fill_say((head, tail): &Say, facts: &Facts) -> Option<(Vec<String>, String)> {
    let head = head.split('|').map(|row| facts.fill(row)).collect::<Option<_>>()?;
    Some((head, facts.fill(tail)?))
}

fn choose<T: Default>(mut from: Vec<T>, shown: impl Fn(&T) -> bool, random: &mut Random) -> T {
    if from.len() > 1 {
        from.retain(|item| !shown(item));
    }
    if from.is_empty() { T::default() } else { from.swap_remove(random.below(from.len())) }
}

/// Small random numbers for picking jokes and wobbling letters (SplitMix64).
#[derive(Clone, Debug)]
pub struct Random(pub u64);

impl Random {
    /// Starts from the clock.
    pub fn new() -> Random {
        Random(jiff::Timestamp::now().as_nanosecond() as u64)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    /// Between -0.5 and 0.5.
    pub fn wobble(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32 - 0.5
    }
}

impl Default for Random {
    fn default() -> Self {
        Random::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_lines() -> Vec<(Level, String, bool)> {
        let mut out = Vec::new();
        for level in Level::ALL {
            let l = level as usize;
            for scene in Scene::ALL {
                for (head, tail) in lines::hero(scene)[l] {
                    out.push((level, (*head).to_owned(), true));
                    out.push((level, (*tail).to_owned(), false));
                }
            }
            for (head, tail) in lines::LOADING[l].iter().chain(lines::OFFLINE[l]).chain(lines::NOT_COVERED[l]) {
                out.push((level, (*head).to_owned(), true));
                out.push((level, (*tail).to_owned(), false));
            }
            let short = DayTale::ALL.iter().flat_map(|&t| lines::hours(t)[l]);
            let short = short.chain(WeekTale::ALL.iter().flat_map(|&t| lines::week(t)[l]));
            out.extend(short.map(|line| (level, (*line).to_owned(), false)));
        }
        out
    }

    #[test]
    fn lines_fit_and_use_real_facts() {
        for (_, line, headline) in all_lines() {
            let filled = Facts::sample(Units::American).fill(&line).unwrap_or_else(|| panic!("unknown fact in {line}"));
            assert!(!filled.contains(['{', '}', '—']), "{line}");
            if headline {
                assert!(line.split('|').count() <= 2, "too many rows: {line}");
                assert!(filled.split('|').all(|row| row.chars().count() <= 18), "row too long: {line}");
            } else {
                assert!(filled.chars().count() <= 104, "too long: {line}");
            }
        }
    }

    #[test]
    fn on_air_is_clean() {
        const SWEARS: [&str; 14] = [
            "fuck", "shit", "arse", "piss", "damn", "hell", "bloody", "bugger", "bastard", "twat", "prick", "dick",
            "balls", "tits",
        ];
        for (level, line, _) in all_lines() {
            let line = line.to_lowercase();
            let words: Vec<&str> = line.split(|c: char| !c.is_alphabetic()).collect();
            assert!(level != Level::OnAir || !words.iter().any(|w| SWEARS.contains(w)), "{line}");
        }
    }

    /// Barry's old hospital story is gone from every level, and should stay gone.
    #[test]
    fn no_hospital_story() {
        for (_, line, _) in all_lines() {
            let line = line.to_lowercase();
            let words: Vec<&str> = line.split(|c: char| !c.is_alphabetic()).collect();
            let dark = ["ambulance", "ward", "nurse", "paramedic", "greg"].iter().any(|w| words.contains(w));
            assert!(!dark, "{line}");
        }
    }

    #[test]
    fn something_always_fits() {
        // Even with nothing but temperatures known, no level is lost for words.
        let bare =
            Facts {
                temp: "1°".into(), feels: "1°".into(), high: "1°".into(), low: "1°".into(), ..Facts::default()
            };
        for scene in Scene::ALL.into_iter().filter(|&s| s != Scene::RainLater) {
            for level in Level::ALL {
                let (head, tail) = hero(scene, level, &bare, &[], &mut Random(1));
                assert!(!head.is_empty() && !tail.is_empty(), "{scene:?} {level:?}");
            }
        }
    }

    fn hours(wet: &[u8]) -> Vec<Hour> {
        let hour = |(i, &w): (usize, &u8)| Hour {
            time: i as i64 * HOUR,
            water: f32::from(w),
            sky: if w > 0 { Sky::Rain } else { Sky::Clear },
            temp: 12.0,
            feels: 12.0,
            ..Hour::default()
        };
        wet.iter().enumerate().map(hour).collect()
    }

    #[test]
    fn finds_wet_spells() {
        let hours = hours(&[1, 0, 1, 0, 0, 0, 1, 0]);
        let spells = Spells::read(true, &hours);
        assert_eq!((spells.end, spells.back, spells.start), (Some(3 * HOUR), Some(6 * HOUR), None));
        let spells = Spells::read(false, &hours[3..]);
        assert_eq!((spells.end, spells.start), (None, Some(6 * HOUR)));
    }

    #[test]
    fn reads_the_scene() {
        let read = |wet: &[u8], dark| {
            let hours = hours(wet);
            Scene::read(&hours[0], &hours, dark)
        };
        assert_eq!(read(&[1, 1, 0], false), Scene::Rain);
        assert_eq!(read(&[0, 0, 1], false), Scene::RainLater);
        assert_eq!(read(&[0, 0, 0], false), Scene::Sunny);
        assert_eq!(read(&[0, 0, 0], true), Scene::Night);
        let hot = Hour { temp: 36.0, ..Hour::default() };
        assert_eq!(Scene::read(&hot, std::slice::from_ref(&hot), false), Scene::Hot);
    }

    #[test]
    fn rewriting_changes_the_line() {
        let mut random = Random(7);
        let facts = Facts::sample(Units::Metric);
        let mut shown = Vec::new();
        for _ in 0..50 {
            let (head, _) = hero(Scene::Rain, Level::Drunk, &facts, &shown, &mut random);
            assert_ne!(head, shown);
            shown = head;
        }
    }
}

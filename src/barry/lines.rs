use super::{Facts, Level, Scene};
use serde::{Deserialize, Serialize};

pub const HEAD_ROW_BREAK: char = '|';
pub const HEAD_AND_TAIL_BREAK: &str = " — ";
const BLOCK_BREAK: &str = "\n\n";

pub const LOADING: Sayings = Sayings(include_str!("script/loading.txt"));
pub const OFFLINE: Sayings = Sayings(include_str!("script/offline.txt"));
pub const NOT_COVERED: Sayings = Sayings(include_str!("script/not_covered.txt"));
pub const SEVERE_WARNING: &str = "No jokes today. This warning is real. Tap to read it, and do what it says.";

pub fn about_now(scene: Scene) -> Sayings {
    Sayings(match scene {
        Scene::Storm => include_str!("script/scene/storm.txt"),
        Scene::Snow => include_str!("script/scene/snow.txt"),
        Scene::Ice => include_str!("script/scene/ice.txt"),
        Scene::Rain => include_str!("script/scene/rain.txt"),
        Scene::RainLater => include_str!("script/scene/rain_later.txt"),
        Scene::Fog => include_str!("script/scene/fog.txt"),
        Scene::Wind => include_str!("script/scene/wind.txt"),
        Scene::Hot => include_str!("script/scene/hot.txt"),
        Scene::Cold => include_str!("script/scene/cold.txt"),
        Scene::Sunny => include_str!("script/scene/sunny.txt"),
        Scene::Night => include_str!("script/scene/night.txt"),
        Scene::Cloudy => include_str!("script/scene/cloudy.txt"),
    })
}

#[derive(Clone, Copy)]
pub struct Sayings(&'static str);

impl Sayings {
    pub fn at(self, level: Level) -> impl Iterator<Item = Saying> {
        self.lines_at(level)
            .filter_map(|line| line.split_once(HEAD_AND_TAIL_BREAK))
            .map(|(head, tail)| Saying { head, tail })
    }

    fn lines_at(self, level: Level) -> impl Iterator<Item = &'static str> {
        self.0
            .split(BLOCK_BREAK)
            .filter_map(|block| block.strip_prefix('[')?.split_once("]\n"))
            .find_map(|(name, lines)| (name == level.name()).then_some(lines))
            .unwrap_or_default()
            .lines()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Saying {
    pub head: &'static str,
    pub tail: &'static str,
}

impl Saying {
    pub fn fill(self, facts: &Facts) -> Option<Spoken> {
        let head = self.head.split(HEAD_ROW_BREAK).map(|row| facts.fill(row)).collect::<Option<_>>()?;
        Some(Spoken { head, tail: facts.fill(self.tail)? })
    }
}

pub fn read_aloud(head: &[String], tail: &str) -> String {
    format!("{} {tail}", head.join(" "))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spoken {
    pub head: Vec<String>,
    pub tail: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::SetOfUnits;

    const HOUSE_RULES: &str = "House rules, whoever is writing: every joke is about the weather or the reader, and \
        Barry has no backstory beyond being sacked: no colleagues, family, illness or self-pity. Race, ethnicity, \
        religion, gender, sexuality, disability and body weight are never the target, and there are no slurs. No \
        self-harm, no telling the reader to hurt themselves, nothing sexual without consent, and threats stay \
        cartoonish. No joke type (oaths, curses, the rain watching you) more than once or twice per list.";
    const MOST_HEAD_ROWS: usize = 2;
    const LONGEST_HEAD_ROW: usize = 18;
    const LONGEST_TAIL: usize = 104;

    fn every_saying() -> Vec<(String, Sayings)> {
        let scenes = Scene::ALL.map(|scene| (format!("{scene:?}"), about_now(scene)));
        let others = [("Loading", LOADING), ("Offline", OFFLINE), ("Not covered", NOT_COVERED)];
        let others = others.map(|(name, sayings)| (name.to_owned(), sayings));
        scenes.into_iter().chain(others).collect()
    }

    fn every_line_at(level: Level) -> impl Iterator<Item = &'static str> {
        let sayings = every_saying().into_iter().flat_map(move |(_, sayings)| sayings.at(level));
        sayings.flat_map(|saying| [saying.head, saying.tail])
    }

    fn words(line: &str) -> Vec<String> {
        line.to_lowercase().split(|c: char| !c.is_alphabetic()).map(str::to_owned).collect()
    }

    #[test]
    fn every_file_has_one_block_for_each_level_and_every_line_is_read() {
        for (name, sayings) in every_saying() {
            let headings: Vec<&str> = sayings.0.lines().filter(|line| line.starts_with('[')).collect();
            assert_eq!(headings, Level::ALL.map(|level| format!("[{}]", level.name())), "{name}");
            let read: usize = Level::ALL.map(|level| sayings.lines_at(level).count()).iter().sum();
            let written = sayings.0.lines().filter(|line| !line.is_empty()).count() - headings.len();
            assert_eq!(read, written, "{name}");
            for level in Level::ALL {
                assert!(sayings.at(level).next().is_some(), "{name}");
                assert_eq!(sayings.at(level).count(), sayings.lines_at(level).count(), "{name}: a line has no remark");
            }
        }
    }

    #[test]
    fn lines_fit_and_use_real_facts() {
        let facts = Facts::made_up_to_show_every_line(SetOfUnits::American.units());
        let fill = |line: &str| {
            let filled = facts.fill(line).unwrap_or_else(|| panic!("unknown fact in {line}"));
            assert!(!filled.contains(['{', '}', '—']), "{line}");
            filled
        };
        for level in Level::ALL {
            for saying in every_saying().into_iter().flat_map(|(_, sayings)| sayings.at(level)) {
                let head = fill(saying.head);
                assert!(head.split(HEAD_ROW_BREAK).count() <= MOST_HEAD_ROWS, "too many rows: {head}");
                let fits = head.split(HEAD_ROW_BREAK).all(|row| row.chars().count() <= LONGEST_HEAD_ROW);
                assert!(fits, "row too long: {head}");
                assert!(fill(saying.tail).chars().count() <= LONGEST_TAIL, "too long: {}", saying.tail);
            }
        }
    }

    #[test]
    fn on_air_is_clean() {
        const SWEARS: [&str; 14] = [
            "fuck", "shit", "arse", "piss", "damn", "hell", "bloody", "bugger", "bastard", "twat", "prick", "dick",
            "balls", "tits",
        ];
        for line in every_line_at(Level::OnAir) {
            assert!(!words(line).iter().any(|word| SWEARS.contains(&word.as_str())), "{line}\n{HOUSE_RULES}");
        }
    }

    #[test]
    fn the_retired_hospital_story_stays_gone_at_every_level() {
        const FROM_THE_STORY: [&str; 5] = ["ambulance", "ward", "nurse", "paramedic", "greg"];
        for line in Level::ALL.into_iter().flat_map(every_line_at) {
            assert!(!words(line).iter().any(|word| FROM_THE_STORY.contains(&word.as_str())), "{line}\n{HOUSE_RULES}");
        }
    }
}

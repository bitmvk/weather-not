use super::{DayTale, Facts, Level, Scene, WeekTale};

pub const HEAD_ROW_BREAK: char = '|';
pub const HEAD_AND_TAIL_BREAK: &str = " — ";
const BLOCK_BREAK: &str = "\n\n";

pub const LOADING: Sayings = Sayings(LevelBlocks(include_str!("script/loading.txt")));
pub const OFFLINE: Sayings = Sayings(LevelBlocks(include_str!("script/offline.txt")));
pub const NOT_COVERED: Sayings = Sayings(LevelBlocks(include_str!("script/not_covered.txt")));
pub const SEVERE_WARNING: &str = "No jokes today. This warning is real. Tap to read it, and do what it says.";

pub fn about_now(scene: Scene) -> Sayings {
    Sayings(LevelBlocks(match scene {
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
    }))
}

pub fn about_next_day(tale: DayTale) -> LevelBlocks {
    LevelBlocks(match tale {
        DayTale::WetEnds => include_str!("script/hours/wet_ends.txt"),
        DayTale::WetBack => include_str!("script/hours/wet_back.txt"),
        DayTale::WetStarts => include_str!("script/hours/wet_starts.txt"),
        DayTale::WetAll => include_str!("script/hours/wet_all.txt"),
        DayTale::Snow => include_str!("script/hours/snow.txt"),
        DayTale::Hot => include_str!("script/hours/hot.txt"),
        DayTale::Cold => include_str!("script/hours/cold.txt"),
        DayTale::Dry => include_str!("script/hours/dry.txt"),
    })
}

pub fn about_week(tale: WeekTale) -> LevelBlocks {
    LevelBlocks(match tale {
        WeekTale::Dry => include_str!("script/week/dry.txt"),
        WeekTale::OneDry => include_str!("script/week/one_dry.txt"),
        WeekTale::Mixed => include_str!("script/week/mixed.txt"),
        WeekTale::Wet => include_str!("script/week/wet.txt"),
        WeekTale::Snow => include_str!("script/week/snow.txt"),
        WeekTale::Hot => include_str!("script/week/hot.txt"),
        WeekTale::Cold => include_str!("script/week/cold.txt"),
    })
}

#[derive(Clone, Copy)]
pub struct LevelBlocks(&'static str);

impl LevelBlocks {
    pub fn at(self, level: Level) -> impl Iterator<Item = &'static str> {
        self.0
            .split(BLOCK_BREAK)
            .filter_map(|block| block.strip_prefix('[')?.split_once("]\n"))
            .find_map(|(name, lines)| (name == level.name()).then_some(lines))
            .unwrap_or_default()
            .lines()
    }
}

#[derive(Clone, Copy)]
pub struct Sayings(LevelBlocks);

impl Sayings {
    pub fn at(self, level: Level) -> impl Iterator<Item = Saying> {
        self.0
            .at(level)
            .filter_map(|line| line.split_once(HEAD_AND_TAIL_BREAK))
            .map(|(head, tail)| Saying { head, tail })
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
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

    fn every_saying() -> Vec<(&'static str, Sayings)> {
        let scenes = Scene::ALL.map(|scene| (scene.name(), about_now(scene)));
        let others = [("Loading", LOADING), ("Offline", OFFLINE), ("Not covered", NOT_COVERED)];
        scenes.into_iter().chain(others).collect()
    }

    fn every_comment() -> Vec<(&'static str, LevelBlocks)> {
        let days = DayTale::ALL.map(|tale| (tale.name(), about_next_day(tale)));
        days.into_iter().chain(WeekTale::ALL.map(|tale| (tale.name(), about_week(tale)))).collect()
    }

    fn every_line_at(level: Level) -> impl Iterator<Item = &'static str> {
        let sayings = every_saying().into_iter().flat_map(move |(_, sayings)| sayings.at(level));
        let comments = every_comment().into_iter().flat_map(move |(_, blocks)| blocks.at(level));
        sayings.flat_map(|saying| [saying.head, saying.tail]).chain(comments)
    }

    fn words(line: &str) -> Vec<String> {
        line.to_lowercase().split(|c: char| !c.is_alphabetic()).map(str::to_owned).collect()
    }

    #[test]
    fn every_file_has_one_block_for_each_level_and_every_line_is_read() {
        let sayings = every_saying().into_iter().map(|(name, Sayings(blocks))| (name, blocks));
        for (name, blocks) in sayings.chain(every_comment()) {
            let headings: Vec<&str> = blocks.0.lines().filter(|line| line.starts_with('[')).collect();
            assert_eq!(headings, Level::ALL.map(|level| format!("[{}]", level.name())), "{name}");
            let read: usize = Level::ALL.map(|level| blocks.at(level).count()).iter().sum();
            let written = blocks.0.lines().filter(|line| !line.is_empty()).count() - headings.len();
            assert_eq!(read, written, "{name}");
            assert!(Level::ALL.iter().all(|&level| blocks.at(level).next().is_some()), "{name}");
        }
        for (name, sayings) in every_saying() {
            for level in Level::ALL {
                assert_eq!(sayings.at(level).count(), sayings.0.at(level).count(), "{name}: a line has no remark");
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
            for line in every_comment().into_iter().flat_map(|(_, blocks)| blocks.at(level)) {
                assert!(fill(line).chars().count() <= LONGEST_TAIL, "too long: {line}");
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

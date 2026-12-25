use super::hand::{HANDS, Hand, PRINT};
use crate::barry::{Briefing, Facts, Level, Script, SplitMix64, Spoken, lines};
use crate::net::Error;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    pub briefing: Option<Briefing>,
    pub script: Script,
    pub hand: usize,
    pub writing: u64,
    #[serde(skip)]
    pub random: SplitMix64,
}

impl Default for Desk {
    fn default() -> Desk {
        let mut random = SplitMix64::seeded_by_the_clock();
        let hand = random.below(HANDS.len());
        Desk { briefing: None, script: Script::default(), hand, writing: 1, random }
    }
}

impl Desk {
    pub fn write(&mut self, level: Level, error: Option<&Error>) {
        self.script = match &self.briefing {
            Some(briefing) => briefing.write(level, &self.script, &mut self.random),
            None => {
                let sayings = match error {
                    None => lines::LOADING,
                    Some(Error::NotCovered) => lines::NOT_COVERED,
                    Some(_) => lines::OFFLINE,
                };
                let first = sayings.at(level).next().and_then(|saying| saying.fill(&Facts::default()));
                let Spoken { head, tail } = first.unwrap_or_default();
                Script { head, tail, ..Script::default() }
            }
        };
        self.change_hand();
    }

    pub fn change_hand(&mut self) {
        let step = 1 + self.random.below(HANDS.len() - 1);
        self.hand = (self.hand + step) % HANDS.len();
        self.writing += 1;
    }
}

pub fn hand(index: usize, always_print: bool) -> &'static Hand {
    if always_print { &PRINT } else { &HANDS[index % HANDS.len()] }
}
